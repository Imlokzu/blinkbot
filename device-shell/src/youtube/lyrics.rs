//! Lyrics fetcher and LRC parser for YouTube Music.
//!
//! Priority:
//! 1. LRCLIB (`https://lrclib.net/api`) for time-synced LRC lines.
//! 2. YouTube Music plain lyrics via `rustypipe` (`music_details` + `music_lyrics`).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::types::{LyricsPayload, SyncedLyricLine};

const LRCLIB_BASE: &str = "https://lrclib.net/api";
const CACHE_TTL: Duration = Duration::from_secs(86400);
const MISS_TTL: Duration = Duration::from_secs(600);
const DURATION_SLACK_SECS: f64 = 4.0;

/// Parses `[mm:ss.xx]` LRC timestamps into sorted `SyncedLyricLine` entries.
pub fn parse_lrc(text: &str) -> Vec<SyncedLyricLine> {
    let mut lines = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        while let Some(after_open) = rest.strip_prefix('[') {
            let Some(close_idx) = after_open.find(']') else {
                break;
            };
            let tag = &after_open[..close_idx];
            if let Some(secs) = parse_lrc_timestamp(tag) {
                stamps.push(secs);
                rest = after_open[close_idx + 1..].trim_start();
            } else {
                break;
            }
        }
        if stamps.is_empty() {
            continue;
        }
        let words = rest.trim().to_owned();
        for t in stamps {
            lines.push(SyncedLyricLine {
                time_secs: t,
                text: words.clone(),
            });
        }
    }
    lines.sort_by(|a, b| {
        a.time_secs
            .partial_cmp(&b.time_secs)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    lines
}

fn parse_lrc_timestamp(tag: &str) -> Option<f32> {
    let (min_s, sec_part) = tag.split_once(':')?;
    let mins: u32 = min_s.trim().parse().ok()?;
    let (sec_s, frac_s) = if let Some((a, b)) = sec_part.split_once('.') {
        (a, Some(b))
    } else if let Some((a, b)) = sec_part.split_once(':') {
        (a, Some(b))
    } else {
        (sec_part, None)
    };
    let secs: u32 = sec_s.trim().parse().ok()?;
    if secs >= 60 {
        return None;
    }
    let frac = match frac_s {
        Some(f) if !f.is_empty() => {
            let val: f32 = f.parse().ok()?;
            val / 10_f32.powi(f.len() as i32)
        }
        _ => 0.0,
    };
    Some(mins as f32 * 60.0 + secs as f32 + frac)
}

/// Strips common YouTube noise (`(Official Video)`, `[4K]`, `feat. ...`) from song titles.
pub fn clean_title(title: &str) -> String {
    let mut s = title.trim().to_owned();
    for (open, close) in [('(', ')'), ('[', ']')] {
        loop {
            let Some(start) = s.find(open) else { break };
            let Some(end_rel) = s[start..].find(close) else {
                break;
            };
            let inside = s[start + 1..start + end_rel].to_ascii_lowercase();
            let is_noise = [
                "official",
                "lyric",
                "audio",
                "video",
                "visualizer",
                "visualiser",
                "live",
                "hd",
                "4k",
                "mv",
                "clip",
                "feat",
                "ft.",
            ]
            .iter()
            .any(|kw| inside.contains(kw));
            if is_noise {
                s.replace_range(start..=start + end_rel, "");
            } else {
                break;
            }
        }
    }
    let lower = s.to_ascii_lowercase();
    for marker in [" feat. ", " ft. ", " prod. "] {
        if let Some(idx) = lower.find(marker) {
            s.truncate(idx);
            break;
        }
    }
    let cleaned = s.trim_matches(|c: char| c.is_whitespace() || c == '-' || c == '–' || c == '—');
    if cleaned.is_empty() {
        title.trim().to_owned()
    } else {
        cleaned.to_owned()
    }
}

/// Splits `"Artist - Song"` if the title carries the artist prefix.
pub fn split_artist_title(title: &str, artist: &str) -> (String, String) {
    for sep in [" - ", " – ", " — "] {
        if let Some((left, right)) = title.split_once(sep) {
            let l = left.trim();
            let r = right.trim();
            if !l.is_empty() && !r.is_empty() {
                return (l.to_owned(), r.to_owned());
            }
        }
    }
    (artist.trim().to_owned(), title.trim().to_owned())
}

#[derive(Debug, Deserialize)]
struct LrclibHit {
    #[serde(rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
    #[serde(rename = "plainLyrics")]
    plain_lyrics: Option<String>,
    duration: Option<f64>,
}

pub struct LyricsCache {
    http: reqwest::Client,
    entries: HashMap<String, (Instant, Duration, LyricsPayload)>,
}

impl LyricsCache {
    pub fn new(http: reqwest::Client) -> Self {
        Self {
            http,
            entries: HashMap::new(),
        }
    }

    pub fn get_cached(&mut self, video_id: &str) -> Option<LyricsPayload> {
        if let Some((ts, ttl, payload)) = self.entries.get(video_id)
            && ts.elapsed() < *ttl
        {
            return Some(payload.clone());
        }
        self.entries.remove(video_id);
        None
    }

    pub fn put_cached(&mut self, video_id: &str, payload: LyricsPayload) {
        let ttl = match payload {
            LyricsPayload::None => MISS_TTL,
            _ => CACHE_TTL,
        };
        if self.entries.len() >= 200
            && let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (ts, _, _))| *ts)
                .map(|(k, _)| k.clone())
        {
            self.entries.remove(&oldest);
        }
        self.entries
            .insert(video_id.to_owned(), (Instant::now(), ttl, payload));
    }

    pub async fn fetch_lrclib(
        &self,
        title: &str,
        artist: &str,
        duration_secs: u32,
    ) -> Option<LyricsPayload> {
        let (artist_guess, raw_song) = split_artist_title(title, artist);
        let song = clean_title(&raw_song);
        if song.is_empty() {
            return None;
        }
        let primary_artist = artist_guess
            .split([',', '&'])
            .next()
            .unwrap_or("")
            .trim()
            .to_owned();

        if !primary_artist.is_empty() {
            let mut params = vec![
                ("artist_name", primary_artist.clone()),
                ("track_name", song.clone()),
            ];
            if duration_secs > 0 {
                params.push(("duration", duration_secs.to_string()));
            }
            if let Ok(resp) = self
                .http
                .get(format!("{LRCLIB_BASE}/get"))
                .header(
                    "User-Agent",
                    "device-shell/0.1 (https://github.com/Imlokzu)",
                )
                .query(&params)
                .timeout(Duration::from_secs(7))
                .send()
                .await
                && resp.status().is_success()
                && let Ok(hit) = resp.json::<LrclibHit>().await
                && let Some(synced) = hit.synced_lyrics
            {
                let lines = parse_lrc(&synced);
                if !lines.is_empty() {
                    return Some(LyricsPayload::Synced {
                        source: "LRCLIB".into(),
                        lines,
                    });
                }
            }
        }

        let mut search_params = vec![("track_name", song)];
        if !primary_artist.is_empty() {
            search_params.push(("artist_name", primary_artist));
        }
        let resp = self
            .http
            .get(format!("{LRCLIB_BASE}/search"))
            .header(
                "User-Agent",
                "device-shell/0.1 (https://github.com/Imlokzu)",
            )
            .query(&search_params)
            .timeout(Duration::from_secs(7))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let hits: Vec<LrclibHit> = resp.json().await.ok()?;
        let synced_hit = hits
            .iter()
            .filter(|h| h.synced_lyrics.as_deref().is_some_and(|s| !s.is_empty()))
            .filter(|h| {
                duration_secs == 0
                    || h.duration
                        .map(|d| (d - duration_secs as f64).abs() <= DURATION_SLACK_SECS)
                        .unwrap_or(false)
            })
            .min_by(|a, b| {
                let da = (a.duration.unwrap_or(0.0) - duration_secs as f64).abs();
                let db = (b.duration.unwrap_or(0.0) - duration_secs as f64).abs();
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })
            .or_else(|| {
                hits.iter()
                    .find(|h| h.synced_lyrics.as_deref().is_some_and(|s| !s.is_empty()))
            });

        if let Some(hit) = synced_hit
            && let Some(synced) = &hit.synced_lyrics
        {
            let lines = parse_lrc(synced);
            if !lines.is_empty() {
                return Some(LyricsPayload::Synced {
                    source: "LRCLIB".into(),
                    lines,
                });
            }
        }

        if let Some(plain) = hits.iter().find_map(|h| h.plain_lyrics.as_deref()) {
            let lines: Vec<String> = plain
                .lines()
                .map(|l| l.trim().to_owned())
                .filter(|l| !l.is_empty())
                .collect();
            if !lines.is_empty() {
                return Some(LyricsPayload::Plain {
                    source: "LRCLIB".into(),
                    lines,
                });
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synced_lrc_lines() {
        let lrc = "\
[ar:Solomiia]
[00:12.50]First line
[00:05.00][00:45.25]Repeated chorus
[01:02.10]
";
        let lines = parse_lrc(lrc);
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0].text, "Repeated chorus");
        assert!((lines[0].time_secs - 5.0).abs() < 1e-4);
        assert_eq!(lines[1].text, "First line");
        assert!((lines[1].time_secs - 12.5).abs() < 1e-4);
        assert_eq!(lines[2].text, "Repeated chorus");
        assert!((lines[2].time_secs - 45.25).abs() < 1e-4);
        assert_eq!(lines[3].text, "");
        assert!((lines[3].time_secs - 62.1).abs() < 1e-4);
    }

    #[test]
    fn cleans_youtube_noise_from_titles() {
        assert_eq!(
            clean_title("Night Tram (Official Video) [4K]"),
            "Night Tram"
        );
        assert_eq!(
            split_artist_title("Marek Sadowski - Soft Pedals", "Channel"),
            ("Marek Sadowski".into(), "Soft Pedals".into())
        );
    }
}
