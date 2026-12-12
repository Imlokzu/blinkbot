//! `yt-dlp -J` fallback for video details, search, and playable stream URLs.
//!
//! Used when `rustypipe` encounters bot checks or cannot extract a playable
//! stream, and works with `~/.config/blink/youtube/cookies.txt` when present.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::types::{ResolvedStream, VideoItemData, f32_wrapper::F32Wrap, format_duration};

/// Finds `yt-dlp` at `/opt/homebrew/bin/yt-dlp` or on `PATH`.
pub fn find_ytdlp_binary() -> Option<PathBuf> {
    let fixed = PathBuf::from("/opt/homebrew/bin/yt-dlp");
    if fixed.is_file() {
        return Some(fixed);
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let cand = dir.join("yt-dlp");
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

#[derive(Debug, Deserialize)]
struct YtdlpFormat {
    url: Option<String>,
    vcodec: Option<String>,
    acodec: Option<String>,
    height: Option<u32>,
    tbr: Option<f64>,
    protocol: Option<String>,
}

#[derive(Debug, Deserialize)]
struct YtdlpInfo {
    id: Option<String>,
    title: Option<String>,
    duration: Option<f64>,
    channel: Option<String>,
    uploader: Option<String>,
    channel_id: Option<String>,
    view_count: Option<u64>,
    thumbnail: Option<String>,
    url: Option<String>,
    formats: Option<Vec<YtdlpFormat>>,
    subtitles: Option<std::collections::BTreeMap<String, Vec<YtdlpSubtitle>>>,
    automatic_captions: Option<std::collections::BTreeMap<String, Vec<YtdlpSubtitle>>>,
    entries: Option<Vec<YtdlpInfo>>,
}
#[derive(Debug, Deserialize)]
struct YtdlpSubtitle {
    url: String,
    ext: Option<String>,
}

/// Parses `yt-dlp -J` output for a single video into a playable `ResolvedStream`.
pub fn parse_stream_json(
    body: &str,
    max_height: u32,
    audio_only: bool,
) -> Result<ResolvedStream, String> {
    let info: YtdlpInfo =
        serde_json::from_str(body).map_err(|e| format!("invalid yt-dlp JSON: {e}"))?;
    let vid = info.id.unwrap_or_default();
    let title = info.title.unwrap_or_default();
    let duration_secs = info.duration.unwrap_or(0.0).max(0.0) as u32;
    let mut subtitle_tracks = Vec::new();
    for tracks in [&info.subtitles, &info.automatic_captions]
        .into_iter()
        .flatten()
    {
        for (lang, entries) in tracks {
            if !subtitle_tracks.iter().any(|(l, _)| l == lang)
                && let Some(s) = entries.iter().find(|s| s.ext.as_deref() == Some("vtt"))
            {
                subtitle_tracks.push((lang.clone(), s.url.clone()));
            }
        }
    }
    let subtitle_url = subtitle_tracks
        .iter()
        .find(|(l, _)| l.starts_with("uk"))
        .or_else(|| subtitle_tracks.iter().find(|(l, _)| l.starts_with("en")))
        .map(|(_, url)| url.clone());

    let formats = info.formats.unwrap_or_default();
    let is_http = |f: &&YtdlpFormat| {
        f.url.as_deref().is_some_and(|u| u.starts_with("http"))
            && f.protocol.as_deref() != Some("mhtml")
    };

    let best_audio = formats
        .iter()
        .filter(is_http)
        .filter(|f| {
            f.vcodec.as_deref() == Some("none") && f.acodec.as_deref().is_some_and(|a| a != "none")
        })
        .max_by(|a, b| {
            a.tbr
                .unwrap_or(0.0)
                .partial_cmp(&b.tbr.unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .and_then(|f| f.url.clone());

    if audio_only {
        let chosen = best_audio
            .or_else(|| {
                formats
                    .iter()
                    .filter(is_http)
                    .filter(|f| f.acodec.as_deref().is_some_and(|a| a != "none"))
                    .filter_map(|f| f.url.clone())
                    .next()
            })
            .or(info.url);

        return Ok(ResolvedStream {
            video_id: vid,
            video_url: None,
            audio_url: chosen,
            subtitle_url,
            subtitle_tracks,
            title,
            duration_secs,
        });
    }

    // Highest resolution within the physical panel cap; muxed wins a tie.
    let best = formats
        .iter()
        .filter(is_http)
        .filter(|f| {
            f.vcodec.as_deref().is_some_and(|v| v != "none") && f.height.unwrap_or(0) <= max_height
        })
        .max_by_key(|f| {
            (
                f.height.unwrap_or(0),
                f.acodec.as_deref().is_some_and(|a| a != "none"),
            )
        });
    let split = best.is_some_and(|f| f.acodec.as_deref() == Some("none"));
    let video_url = best
        .and_then(|f| f.url.clone())
        .or_else(|| if formats.is_empty() { info.url } else { None });
    Ok(ResolvedStream {
        video_id: vid,
        video_url,
        audio_url: if split { best_audio } else { None },
        subtitle_url,
        subtitle_tracks,
        title,
        duration_secs,
    })
}

/// Parses `yt-dlp -J --flat-playlist ytsearchN:...` JSON into `VideoItemData`.
pub fn parse_search_json(body: &str) -> Result<Vec<VideoItemData>, String> {
    let info: YtdlpInfo =
        serde_json::from_str(body).map_err(|e| format!("invalid yt-dlp search JSON: {e}"))?;
    let entries = info.entries.unwrap_or_default();
    let mut out = Vec::with_capacity(entries.len());
    for e in entries {
        let Some(id) = e.id else { continue };
        let dur = e.duration.unwrap_or(0.0).max(0.0) as u32;
        let thumb = e
            .thumbnail
            .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"));
        out.push(VideoItemData {
            id,
            title: e.title.unwrap_or_default(),
            channel_id: e.channel_id.unwrap_or_default(),
            channel_name: e.channel.or(e.uploader).unwrap_or_default(),
            view_count: e.view_count,
            duration_secs: dur,
            duration_text: format_duration(dur),
            thumb_url: thumb,
            avatar_url: String::new(),
            is_short: dur > 0 && dur <= 60,
            is_live: dur == 0,
            is_4k: false,
            watched_progress: F32Wrap(0.0),
        });
    }
    Ok(out)
}

const PROCESS_TIMEOUT: Duration = Duration::from_secs(30);

/// Drain both pipes concurrently so a full stderr pipe cannot deadlock JSON output.
/// Killing and reaping the child is mandatory on every deadline/error path.
fn run_with_timeout(cmd: &mut Command, timeout: Duration) -> Result<Output, String> {
    let started = Instant::now();
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to run yt-dlp: {e}"))?;
    let (tx, rx) = mpsc::channel();
    drain_pipe(child.stdout.take().unwrap(), 0, tx.clone());
    drain_pipe(child.stderr.take().unwrap(), 1, tx);
    let result = (|| {
        let status = loop {
            if started.elapsed() >= timeout {
                return Err(format!("yt-dlp timed out after {} ms", timeout.as_millis()));
            }
            match child
                .try_wait()
                .map_err(|e| format!("yt-dlp wait failed: {e}"))?
            {
                Some(status) => break status,
                None => std::thread::sleep(Duration::from_millis(10)),
            }
        };
        let mut output = [Vec::new(), Vec::new()];
        for _ in 0..2 {
            let (idx, bytes) = rx
                .recv_timeout(timeout.saturating_sub(started.elapsed()))
                .map_err(|_| "yt-dlp timed out reading output".to_owned())?;
            output[idx] = bytes.map_err(|e| format!("yt-dlp output failed: {e}"))?;
        }
        let [stdout, stderr] = output;
        Ok(Output {
            status,
            stdout,
            stderr,
        })
    })();
    if result.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();
    result
}

fn drain_pipe(
    mut pipe: impl Read + Send + 'static,
    idx: usize,
    tx: mpsc::Sender<(usize, Result<Vec<u8>, String>)>,
) {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut buf = [0; 8192];
        let mut overflow = false;
        let result = loop {
            match pipe.read(&mut buf) {
                Ok(0) if overflow => break Err("yt-dlp output exceeded 32 MB".to_owned()),
                Ok(0) => break Ok(bytes),
                Ok(n) => {
                    if bytes.len() + n <= 32 * 1024 * 1024 {
                        bytes.extend_from_slice(&buf[..n]);
                    } else {
                        overflow = true;
                    }
                }
                Err(e) => break Err(e.to_string()),
            }
        };
        let _ = tx.send((idx, result));
    });
}

fn checked_output(cmd: &mut Command) -> Result<Output, String> {
    let out = run_with_timeout(cmd, PROCESS_TIMEOUT)?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "yt-dlp failed (exit {}): {}",
            out.status
                .code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "signal".into()),
            stderr
                .lines()
                .rev()
                .find(|line| !line.trim().is_empty())
                .unwrap_or("no stderr")
        ));
    }
    Ok(out)
}

/// Browser export output is deliberately discarded: it can contain secrets.
pub fn export_browser_cookies(browser: &str, path: &Path, video_id: &str) -> Result<(), String> {
    let bin = find_ytdlp_binary().ok_or_else(|| "yt-dlp not found".to_owned())?;
    let mut cmd = Command::new(bin);
    cmd.args([
        "--ignore-config",
        "--no-update",
        "--cookies-from-browser",
        browser,
        "--cookies",
    ])
    .arg(path)
    .args(["--skip-download", "--simulate", "--ignore-errors"])
    .arg(format!("https://www.youtube.com/watch?v={video_id}"));
    let _ = run_with_timeout(&mut cmd, PROCESS_TIMEOUT);
    if path.is_file() {
        Ok(())
    } else {
        Err("browser cookies could not be exported".into())
    }
}

pub fn version() -> Result<String, String> {
    let bin = find_ytdlp_binary().ok_or_else(|| "yt-dlp not found".to_owned())?;
    let out = run_with_timeout(Command::new(bin).arg("--version"), Duration::from_secs(3))?;
    if !out.status.success() {
        return Err(format!(
            "yt-dlp --version failed (exit {:?})",
            out.status.code()
        ));
    }
    Ok(super::diagnostics::redact(
        &String::from_utf8_lossy(&out.stdout),
        80,
    ))
}

/// Invokes `yt-dlp -J` for a video ID (blocking; run on worker thread).
pub fn fetch_stream(
    video_id: &str,
    max_height: u32,
    audio_only: bool,
    cookies_path: Option<&Path>,
) -> Result<ResolvedStream, String> {
    let bin = find_ytdlp_binary().ok_or_else(|| "yt-dlp not found".to_owned())?;
    let url = format!("https://www.youtube.com/watch?v={video_id}");
    let mut cmd = Command::new(bin);
    cmd.args(["--no-update", "--no-warnings", "--no-playlist", "-J"]);
    if let Some(cp) = cookies_path
        && cp.is_file()
    {
        cmd.arg("--cookies").arg(cp);
    }
    cmd.arg(&url);
    let out = checked_output(&mut cmd)?;
    let body = String::from_utf8_lossy(&out.stdout);
    parse_stream_json(&body, max_height, audio_only)
}

/// Invokes `yt-dlp -J --flat-playlist ytsearchN:query` as a search fallback.
pub fn search_videos(
    query: &str,
    limit: usize,
    cookies_path: Option<&Path>,
) -> Result<Vec<VideoItemData>, String> {
    let bin = find_ytdlp_binary().ok_or_else(|| "yt-dlp not found".to_owned())?;
    let search_url = format!("ytsearch{}:{query}", limit.clamp(1, 20));
    let mut cmd = Command::new(bin);
    cmd.args(["--no-update", "--no-warnings", "--flat-playlist", "-J"]);
    if let Some(cp) = cookies_path
        && cp.is_file()
    {
        cmd.arg("--cookies").arg(cp);
    }
    cmd.arg(&search_url);
    let out = checked_output(&mut cmd)?;
    let body = String::from_utf8_lossy(&out.stdout);
    parse_search_json(&body)
}

#[cfg(test)]
mod tests {
    #[test]
    fn extracts_vtt_tracks_preferring_ukrainian() {
        let body = r#"{"id":"clip","url":"https://example.test/video", "subtitles":{"en":[{"url":"https://example.test/en","ext":"vtt"}]},"automatic_captions":{"uk":[{"url":"https://example.test/uk","ext":"vtt"}]}}"#;
        let stream = parse_stream_json(body, 480, false).unwrap();
        assert_eq!(
            stream.subtitle_url.as_deref(),
            Some("https://example.test/uk")
        );
        assert_eq!(stream.subtitle_tracks.len(), 2);
    }
    use super::*;

    #[test]
    fn timeout_kills_and_reaps_child() {
        let dir = std::env::temp_dir().join(format!("blink-ytdlp-timeout-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pid_file = dir.join("pid");
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", "echo $$ > \"$1\"; exec sleep 10", "test"])
            .arg(&pid_file);
        let started = Instant::now();
        let error = run_with_timeout(&mut cmd, Duration::from_millis(150)).unwrap_err();
        assert!(error.contains("timed out"));
        assert!(started.elapsed() < Duration::from_secs(2));
        let pid = std::fs::read_to_string(&pid_file).unwrap();
        assert!(
            !Command::new("/bin/kill")
                .args(["-0", pid.trim()])
                .stderr(Stdio::null())
                .status()
                .unwrap()
                .success()
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn drains_large_stderr_and_preserves_exit_reason() {
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", "i=0; while [ $i -lt 3000 ]; do echo diagnostic-line >&2; i=$((i+1)); done; echo final-reason >&2; exit 7"]);
        let error = checked_output(&mut cmd).unwrap_err();
        assert_eq!(error, "yt-dlp failed (exit 7): final-reason");
    }

    #[test]
    fn parses_ytdlp_formats_for_video_and_audio_only() {
        let json = r#"{
            "id": "abc123",
            "title": "Test Video",
            "duration": 185.4,
            "formats": [
                {"url": "https://cdn.example/v1080", "vcodec": "avc1", "acodec": "none", "height": 1080, "tbr": 3000.0},
                {"url": "https://cdn.example/v720", "vcodec": "avc1", "acodec": "none", "height": 720, "tbr": 1500.0},
                {"url": "https://cdn.example/a128", "vcodec": "none", "acodec": "opus", "tbr": 128.0}
            ]
        }"#;
        let v = parse_stream_json(json, 720, false).unwrap();
        assert_eq!(v.video_url.as_deref(), Some("https://cdn.example/v720"));
        assert_eq!(v.audio_url.as_deref(), Some("https://cdn.example/a128"));
        assert_eq!(v.duration_secs, 185);

        let a = parse_stream_json(json, 720, true).unwrap();
        assert_eq!(a.video_url, None);
        assert_eq!(a.audio_url.as_deref(), Some("https://cdn.example/a128"));
    }

    #[test]
    fn parses_ytdlp_search_entries() {
        let json = r#"{
            "entries": [
                {"id": "v1", "title": "First", "duration": 90, "channel": "Ch", "view_count": 1234}
            ]
        }"#;
        let items = parse_search_json(json).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "v1");
        assert_eq!(items[0].duration_text, "1:30");
    }
}
