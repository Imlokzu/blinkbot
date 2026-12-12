//! SponsorBlock client, segment filtering, overlap merging, and auto-skip state.
//!
//! Fetches segments from `https://sponsor.ajay.app/api/skipSegments?videoID=`
//! (and caches per video ID). Filters out short (<1.0 s) and downvoted segments,
//! merges overlaps, and handles 404 as an empty segment list rather than an error.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::types::SponsorSegment;

const API_URL: &str = "https://sponsor.ajay.app/api/skipSegments";
const MIN_SEGMENT_SECS: f64 = 1.0;
const CACHE_TTL: Duration = Duration::from_secs(3600);
const CACHE_MAX: usize = 200;

/// Ordered list of known SponsorBlock categories matching Settings > Video.
pub const ALL_CATEGORIES: &[&str] = &[
    "sponsor",
    "selfpromo",
    "intro",
    "interaction",
    "outro",
    "preview",
    "filler",
    "music_offtopic",
];

/// Maps the Settings > Video preset count (2..=5) to active categories.
pub fn categories_for_preset(count: i32) -> Vec<String> {
    let n = count.clamp(2, 5) as usize;
    ALL_CATEGORIES[..n]
        .iter()
        .map(|s| (*s).to_owned())
        .collect()
}

#[derive(Debug, Deserialize)]
struct RawSegment {
    category: Option<String>,
    #[serde(rename = "actionType")]
    action_type: Option<String>,
    segment: Option<Vec<f64>>,
    #[serde(rename = "UUID")]
    uuid: Option<String>,
    votes: Option<i64>,
    locked: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct RawPrefixEntry {
    #[serde(rename = "videoID")]
    video_id: Option<String>,
    segments: Option<Vec<RawSegment>>,
}

/// Parses either the direct `?videoID=...` array or the prefix-hash response.
pub fn parse_segments_json(body: &str, video_id: &str, allowed: &[String]) -> Vec<SponsorSegment> {
    let allowed_set: HashSet<&str> = allowed.iter().map(String::as_str).collect();
    let mut out = Vec::new();

    if let Ok(direct) = serde_json::from_str::<Vec<RawSegment>>(body)
        && direct.iter().any(|s| s.segment.is_some())
    {
        collect_segments(direct, &allowed_set, &mut out);
    } else if let Ok(prefixed) = serde_json::from_str::<Vec<RawPrefixEntry>>(body) {
        for entry in prefixed {
            if entry.video_id.as_deref() == Some(video_id)
                && let Some(segs) = entry.segments
            {
                collect_segments(segs, &allowed_set, &mut out);
            }
        }
    }

    out.sort_by(|a, b| {
        a.start
            .partial_cmp(&b.start)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    merge_overlaps(out)
}

fn collect_segments(raw: Vec<RawSegment>, allowed: &HashSet<&str>, out: &mut Vec<SponsorSegment>) {
    for seg in raw {
        let Some(cat) = seg.category else { continue };
        if !allowed.is_empty() && !allowed.contains(cat.as_str()) {
            continue;
        }
        let action = seg.action_type.as_deref().unwrap_or("skip");
        if action != "skip" {
            continue;
        }
        let Some(bounds) = seg.segment else { continue };
        if bounds.len() != 2 {
            continue;
        }
        let (start, end) = (bounds[0], bounds[1]);
        if !start.is_finite() || !end.is_finite() || end <= start {
            continue;
        }
        if (end - start) < MIN_SEGMENT_SECS {
            continue;
        }
        let votes = seg.votes.unwrap_or(0);
        let locked = seg.locked.unwrap_or(0) != 0;
        if votes < 0 && !locked {
            continue;
        }
        out.push(SponsorSegment {
            category: cat,
            start,
            end,
            uuid: seg.uuid.unwrap_or_default(),
        });
    }
}

/// Merges overlapping or contiguous skip segments so playback never jumps twice.
pub fn merge_overlaps(segments: Vec<SponsorSegment>) -> Vec<SponsorSegment> {
    let mut merged: Vec<SponsorSegment> = Vec::with_capacity(segments.len());
    for seg in segments {
        if let Some(last) = merged.last_mut()
            && seg.start <= last.end
        {
            if seg.end > last.end {
                last.end = seg.end;
            }
            continue;
        }
        merged.push(seg);
    }
    merged
}

/// Checks if `pos_secs` lies inside a segment that has not already been skipped
/// during this playback pass. Returns `(seek_target_secs, segment)`.
pub fn check_auto_skip(
    pos_secs: f64,
    segments: &[SponsorSegment],
    already_skipped: &HashSet<String>,
) -> Option<(f64, SponsorSegment)> {
    for seg in segments {
        if already_skipped.contains(&seg.uuid) && !seg.uuid.is_empty() {
            continue;
        }
        // Small 0.25 s tolerance near the end avoids seeking right on exit.
        if pos_secs >= seg.start && pos_secs < (seg.end - 0.25) {
            return Some((seg.end, seg.clone()));
        }
    }
    None
}

/// Returns the active segment at `pos_secs` (for the manual "Skip" chip).
pub fn segment_at(pos_secs: f64, segments: &[SponsorSegment]) -> Option<&SponsorSegment> {
    segments
        .iter()
        .find(|s| pos_secs >= s.start && pos_secs < (s.end - 0.25))
}

/// Human-friendly short label for a SponsorBlock category.
pub fn category_label(category: &str) -> &'static str {
    match category {
        "sponsor" => "sponsor",
        "selfpromo" => "self-promo",
        "interaction" => "reminder",
        "intro" => "intro",
        "outro" => "outro",
        "preview" => "preview",
        "filler" => "filler",
        "music_offtopic" => "non-music",
        _ => "segment",
    }
}

/// In-memory per-video SponsorBlock cache + HTTP client.
pub struct SponsorBlockClient {
    http: reqwest::Client,
    cache: HashMap<String, (Instant, Vec<SponsorSegment>)>,
}

impl SponsorBlockClient {
    pub fn new(http: reqwest::Client) -> Self {
        Self {
            http,
            cache: HashMap::new(),
        }
    }

    pub async fn fetch_segments(
        &mut self,
        video_id: &str,
        categories: &[String],
    ) -> Vec<SponsorSegment> {
        let vid = video_id.trim();
        if vid.is_empty() || categories.is_empty() {
            return Vec::new();
        }
        let key = format!("{vid}|{}", categories.join(","));
        if let Some((ts, cached)) = self.cache.get(&key)
            && ts.elapsed() < CACHE_TTL
        {
            return cached.clone();
        }

        let started = Instant::now();
        let cats_json =
            serde_json::to_string(categories).unwrap_or_else(|_| "[\"sponsor\"]".into());
        let resp = self
            .http
            .get(API_URL)
            .query(&[
                ("videoID", vid),
                ("categories", &cats_json),
                ("actionTypes", "[\"skip\"]"),
            ])
            .timeout(Duration::from_secs(6))
            .send()
            .await;

        let result = match resp {
            Ok(r) if r.status().as_u16() == 404 => Ok(Vec::new()),
            Ok(r) if r.status().is_success() => match r.text().await {
                Ok(text) => match serde_json::from_str::<serde_json::Value>(&text) {
                    Ok(value) if value.is_array() => {
                        Ok(parse_segments_json(&text, vid, categories))
                    }
                    _ => Err("SponsorBlock: invalid JSON segment response".to_owned()),
                },
                Err(e) => Err(e.to_string()),
            },
            Ok(r) => Err(format!("SponsorBlock HTTP {}", r.status())),
            Err(e) => Err(e.to_string()),
        };
        super::diagnostics::record(
            "sponsorblock",
            vid,
            started,
            result.as_ref().err().map(String::as_str),
        );
        let Ok(segments) = result else {
            return Vec::new();
        };

        if self.cache.len() >= CACHE_MAX
            && let Some(oldest_key) = self
                .cache
                .iter()
                .min_by_key(|(_, (ts, _))| *ts)
                .map(|(k, _)| k.clone())
        {
            self.cache.remove(&oldest_key);
        }
        self.cache.insert(key, (Instant::now(), segments.clone()));
        segments
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_filters_and_merges_segments() {
        let json = r#"[
            {"category":"sponsor","actionType":"skip","segment":[30.0,60.0],"UUID":"u1","votes":5,"locked":0},
            {"category":"selfpromo","actionType":"skip","segment":[55.0,80.0],"UUID":"u2","votes":1,"locked":0},
            {"category":"sponsor","actionType":"skip","segment":[10.0,10.5],"UUID":"short","votes":2,"locked":0},
            {"category":"sponsor","actionType":"skip","segment":[90.0,110.0],"UUID":"downvoted","votes":-2,"locked":0},
            {"category":"intro","actionType":"mute","segment":[0.0,5.0],"UUID":"mute_ignored","votes":3,"locked":0},
            {"category":"intro","actionType":"skip","segment":[5.0,12.0],"UUID":"u3","votes":-1,"locked":1}
        ]"#;
        let allowed = vec!["sponsor".into(), "selfpromo".into(), "intro".into()];
        let segs = parse_segments_json(json, "abc", &allowed);
        assert_eq!(segs.len(), 2);
        // Locked segment survives negative votes.
        assert_eq!(segs[0].category, "intro");
        assert_eq!((segs[0].start, segs[0].end), (5.0, 12.0));
        // Overlapping sponsor + selfpromo merge cleanly.
        assert_eq!(segs[1].category, "sponsor");
        assert_eq!((segs[1].start, segs[1].end), (30.0, 80.0));
    }

    #[test]
    fn auto_skip_triggers_once_per_segment_and_handles_boundaries() {
        let segs = vec![SponsorSegment {
            category: "sponsor".into(),
            start: 15.0,
            end: 45.0,
            uuid: "seg-1".into(),
        }];
        let mut skipped = HashSet::new();
        assert!(check_auto_skip(14.9, &segs, &skipped).is_none());
        let hit = check_auto_skip(15.2, &segs, &skipped).unwrap();
        assert_eq!(hit.0, 45.0);
        skipped.insert(hit.1.uuid);
        // Does not re-trigger if user seeks back inside already-skipped segment.
        assert!(check_auto_skip(20.0, &segs, &skipped).is_none());
        // Manual chip still detects the segment if user scrubs inside it.
        assert!(segment_at(20.0, &segs).is_some());
        assert!(segment_at(44.9, &segs).is_none());
    }
}
