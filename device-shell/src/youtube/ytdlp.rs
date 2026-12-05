//! `yt-dlp -J` fallback for video details, search, and playable stream URLs.
//!
//! Used when `rustypipe` encounters bot checks or cannot extract a playable
//! stream, and works with `~/.config/blink/youtube/cookies.txt` when present.

use std::path::{Path, PathBuf};
use std::process::Command;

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
    entries: Option<Vec<YtdlpInfo>>,
}

/// Parses `yt-dlp -J` output for a single video into a playable `ResolvedStream`.
pub fn parse_stream_json(body: &str, max_height: u32, audio_only: bool) -> Result<ResolvedStream, String> {
    let info: YtdlpInfo =
        serde_json::from_str(body).map_err(|e| format!("invalid yt-dlp JSON: {e}"))?;
    let vid = info.id.unwrap_or_default();
    let title = info.title.unwrap_or_default();
    let duration_secs = info.duration.unwrap_or(0.0).max(0.0) as u32;

    let formats = info.formats.unwrap_or_default();
    let is_http = |f: &&YtdlpFormat| {
        f.url.as_deref().is_some_and(|u| u.starts_with("http"))
            && f.protocol.as_deref() != Some("mhtml")
    };

    let best_audio = formats
        .iter()
        .filter(is_http)
        .filter(|f| {
            f.vcodec.as_deref() == Some("none")
                && f.acodec.as_deref().is_some_and(|a| a != "none")
        })
        .max_by(|a, b| {
            a.tbr
                .unwrap_or(0.0)
                .partial_cmp(&b.tbr.unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .and_then(|f| f.url.clone());

    if audio_only {
        let chosen = best_audio.or_else(|| {
            formats
                .iter()
                .filter(is_http)
                .filter(|f| f.acodec.as_deref().is_some_and(|a| a != "none"))
                .filter_map(|f| f.url.clone())
                .next()
        }).or(info.url);

        return Ok(ResolvedStream {
            video_id: vid,
            video_url: None,
            audio_url: chosen,
            subtitle_url: None,
            title,
            duration_secs,
        });
    }

    // Prefer muxed HTTP stream <= max_height first (simplest for mpv), then split video+audio.
    let best_muxed = formats
        .iter()
        .filter(is_http)
        .filter(|f| {
            f.vcodec.as_deref().is_some_and(|v| v != "none")
                && f.acodec.as_deref().is_some_and(|a| a != "none")
                && f.height.unwrap_or(0) <= max_height
        })
        .max_by_key(|f| f.height.unwrap_or(0))
        .and_then(|f| f.url.clone());

    if let Some(muxed) = best_muxed {
        return Ok(ResolvedStream {
            video_id: vid,
            video_url: Some(muxed),
            audio_url: None,
            subtitle_url: None,
            title,
            duration_secs,
        });
    }

    let best_video = formats
        .iter()
        .filter(is_http)
        .filter(|f| {
            f.vcodec.as_deref().is_some_and(|v| v != "none")
                && f.height.unwrap_or(0) <= max_height
        })
        .max_by_key(|f| f.height.unwrap_or(0))
        .and_then(|f| f.url.clone())
        .or(info.url);

    Ok(ResolvedStream {
        video_id: vid,
        video_url: best_video,
        audio_url: best_audio,
        subtitle_url: None,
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
    let out = cmd
        .output()
        .map_err(|e| format!("failed to run yt-dlp: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "yt-dlp failed: {}",
            stderr.lines().last().unwrap_or("unknown error")
        ));
    }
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
    let out = cmd
        .output()
        .map_err(|e| format!("failed to run yt-dlp search: {e}"))?;
    if !out.status.success() {
        return Err("yt-dlp search failed".to_owned());
    }
    let body = String::from_utf8_lossy(&out.stdout);
    parse_search_json(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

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
