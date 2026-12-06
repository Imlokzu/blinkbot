//! Shared domain types for YouTube and YouTube Music inside `device-shell`.
//!
//! Kept independent of Slint types so backend clients, caches, and unit tests
//! remain pure Rust.

use serde::{Deserialize, Serialize};

/// Category tabs on the Video Home screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FeedCategory {
    All,
    Subscriptions,
    Science,
    Nature,
    Code,
    Music,
}

impl FeedCategory {
    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => Self::Subscriptions,
            2 => Self::Science,
            3 => Self::Nature,
            4 => Self::Code,
            5 => Self::Music,
            _ => Self::All,
        }
    }
}

/// Filter chips on the Video Search screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VideoSearchFilter {
    Videos,
    Channels,
    Playlists,
    Over20Min,
    FourK,
}

impl VideoSearchFilter {
    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => Self::Channels,
            2 => Self::Playlists,
            3 => Self::Over20Min,
            4 => Self::FourK,
            _ => Self::Videos,
        }
    }
}

/// Filter chips on the Music Search screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MusicSearchFilterKind {
    All,
    Songs,
    Albums,
    Artists,
    Playlists,
}

impl MusicSearchFilterKind {
    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => Self::Songs,
            2 => Self::Albums,
            3 => Self::Artists,
            4 => Self::Playlists,
            _ => Self::All,
        }
    }
}

/// Lightweight video item used in feeds, search, channel uploads, and related lists.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoItemData {
    pub id: String,
    pub title: String,
    pub channel_id: String,
    pub channel_name: String,
    pub view_count: Option<u64>,
    pub duration_secs: u32,
    pub duration_text: String,
    pub thumb_url: String,
    pub avatar_url: String,
    pub is_short: bool,
    pub is_live: bool,
    pub is_4k: bool,
    pub watched_progress: f32_wrapper::F32Wrap,
}

/// Wrapper or helper avoided: keep plain f32 in non-Eq structs when needed.
pub mod f32_wrapper {
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
    pub struct F32Wrap(pub f32);

    impl PartialEq for F32Wrap {
        fn eq(&self, other: &Self) -> bool {
            self.0.to_bits() == other.0.to_bits()
        }
    }

    impl Eq for F32Wrap {}
}

/// Channel list entry for Subscriptions or Search -> Channels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelEntry {
    pub id: String,
    pub name: String,
    pub avatar_url: String,
    pub subtitle: String,
    pub has_new: bool,
}

/// Playlist summary for Library / Channel Playlists / Search -> Playlists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistEntry {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub video_count: u64,
    pub thumb_url: String,
}

/// Chapter inside a video description/timeline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChapterEntry {
    pub title: String,
    pub start_secs: u32,
    pub thumb_url: String,
}

/// Full video details for Watch, Comments, and Summary screens.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoDetailsData {
    pub id: String,
    pub title: String,
    pub channel_id: String,
    pub channel_name: String,
    pub channel_avatar_url: String,
    pub subscriber_count: Option<u64>,
    pub view_count: u64,
    pub like_count: Option<u32>,
    pub duration_secs: u32,
    pub thumb_url: String,
    pub description: String,
    pub chapters: Vec<ChapterEntry>,
    pub related: Vec<VideoItemData>,
    pub top_comments_token: Option<String>,
    pub latest_comments_token: Option<String>,
    pub visitor_data: Option<String>,
}

/// Single comment row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentEntry {
    pub id: String,
    pub author: String,
    pub author_initial: String,
    pub body: String,
    pub likes: u32,
    pub published_text: String,
}

/// Channel page payload.
#[derive(Clone, Debug, PartialEq)]
pub struct ChannelPageData {
    pub id: String,
    pub name: String,
    pub handle: Option<String>,
    pub subscriber_count: Option<u64>,
    pub video_count: Option<u64>,
    pub description: String,
    pub avatar_url: String,
    pub banner_url: String,
    pub videos: Vec<VideoItemData>,
    pub playlists: Vec<PlaylistEntry>,
}

/// Resolved playback streams for `mpv`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedStream {
    pub video_id: String,
    pub video_url: Option<String>,
    pub audio_url: Option<String>,
    pub subtitle_url: Option<String>,
    pub subtitle_tracks: Vec<(String, String)>,
    pub title: String,
    pub duration_secs: u32,
}

/// SponsorBlock segment in seconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SponsorSegment {
    pub category: String,
    pub start: f64,
    pub end: f64,
    pub uuid: String,
}

/// Return YouTube Dislike vote data (`None` means 404 / unknown, NOT zero).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoteCounts {
    pub likes: Option<u64>,
    pub dislikes: Option<u64>,
    pub rating: Option<u32>,
}

/// YouTube Music track.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct YtmTrack {
    pub id: String,
    pub title: String,
    pub artists: String,
    pub album: String,
    pub album_id: Option<String>,
    pub duration_secs: u32,
    pub duration_text: String,
    pub cover_url: String,
}

/// YouTube Music album or playlist card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YtmAlbumCard {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub year: Option<u16>,
    pub cover_url: String,
    pub is_playlist: bool,
}

/// Full YouTube Music album/playlist detail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YtmAlbumDetail {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub cover_url: String,
    pub tracks: Vec<YtmTrack>,
}

/// Time-synced LRC line.
#[derive(Clone, Debug, PartialEq)]
pub struct SyncedLyricLine {
    pub time_secs: f32,
    pub text: String,
}

/// Lyrics payload for a track.
#[derive(Clone, Debug, PartialEq)]
pub enum LyricsPayload {
    Synced {
        source: String,
        lines: Vec<SyncedLyricLine>,
    },
    Plain {
        source: String,
        lines: Vec<String>,
    },
    None,
}

/// Persisted user settings for the Video section (matches Settings > Video).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VideoPrefs {
    pub sponsorblock_enabled: bool,
    /// 2..=5 preset count matching `SettingsState.skip-cats` or explicit categories.
    pub skip_categories: Vec<String>,
    pub announce_skip: bool,
    pub show_dislikes: bool,
    pub proxy_thumbs: bool,
    /// 0 = Safari (with Firefox/Zen fallback), 1 = Firefox, 2 = Zen, 3 = none.
    pub cookie_browser: i32,
}

impl Default for VideoPrefs {
    fn default() -> Self {
        Self {
            sponsorblock_enabled: true,
            skip_categories: vec![
                "sponsor".to_owned(),
                "selfpromo".to_owned(),
                "intro".to_owned(),
                "interaction".to_owned(),
            ],
            announce_skip: true,
            show_dislikes: true,
            proxy_thumbs: true,
            cookie_browser: 0,
        }
    }
}

/// Current state of `mpv` playback backend.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MpvStatus {
    Idle,
    Playing,
    Paused,
    Missing,
    #[allow(dead_code)]
    Error(String),
}

/// Format seconds as `m:ss` or `h:mm:ss`.
pub fn format_duration(total_secs: u32) -> String {
    let h = total_secs / 3600;
    let m = (total_secs % 3600) / 60;
    let s = total_secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Format large counts compactly, in the screen's language: Ukrainian units
/// with a decimal comma (`734`, `1,5 тис.`, `144 тис.`, `5,1 млн`, `2,3 млрд`).
pub fn format_compact_count(count: u64) -> String {
    fn unit(v: f64, suffix: &str) -> String {
        if v >= 10.0 {
            format!("{:.0} {suffix}", v)
        } else {
            format!("{:.1}", v).replace(".0", "").replace('.', ",") + " " + suffix
        }
    }
    if count >= 1_000_000_000 {
        unit(count as f64 / 1_000_000_000.0, "млрд")
    } else if count >= 1_000_000 {
        unit(count as f64 / 1_000_000.0, "млн")
    } else if count >= 1_000 {
        unit(count as f64 / 1_000.0, "тис.")
    } else {
        count.to_string()
    }
}

/// A view count in Ukrainian words: `1 перегляд`, `2 перегляди`,
/// `5,1 млн переглядів`. Zero means the count is unknown, so nothing shows.
pub fn format_views(count: u64) -> String {
    if count == 0 {
        return String::new();
    }
    let word = if count % 100 >= 11 && count % 100 <= 14 {
        "переглядів"
    } else {
        match count % 10 {
            1 => "перегляд",
            2..=4 => "перегляди",
            _ => "переглядів",
        }
    };
    format!("{} {word}", format_compact_count(count))
}

/// A subscriber count in Ukrainian words (`1 підписник`, `2 підписники`,
/// `5,1 млн підписників`).
pub fn format_subscribers(count: u64) -> String {
    let word = if count % 100 >= 11 && count % 100 <= 14 {
        "підписників"
    } else {
        match count % 10 {
            1 => "підписник",
            2..=4 => "підписники",
            _ => "підписників",
        }
    };
    format!("{} {word}", format_compact_count(count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_durations_cleanly() {
        assert_eq!(format_duration(0), "0:00");
        assert_eq!(format_duration(7), "0:07");
        assert_eq!(format_duration(429), "7:09");
        assert_eq!(format_duration(3626), "1:00:26");
    }

    #[test]
    fn formats_compact_counts() {
        assert_eq!(format_compact_count(0), "0");
        assert_eq!(format_compact_count(734), "734");
        assert_eq!(format_compact_count(1_500), "1,5 тис.");
        assert_eq!(format_compact_count(144_200), "144 тис.");
        assert_eq!(format_compact_count(5_100_000), "5,1 млн");
        assert_eq!(format_compact_count(23_000_000), "23 млн");
        assert_eq!(format_compact_count(2_300_000_000), "2,3 млрд");
    }

    #[test]
    fn pluralizes_views_and_subscribers_in_ukrainian() {
        assert_eq!(format_views(0), "");
        assert_eq!(format_views(1), "1 перегляд");
        assert_eq!(format_views(3), "3 перегляди");
        assert_eq!(format_views(5_100_000), "5,1 млн переглядів");
        assert_eq!(format_views(21), "21 перегляд");
        assert_eq!(format_views(114), "114 переглядів");
        assert_eq!(format_subscribers(2), "2 підписники");
        assert_eq!(format_subscribers(11), "11 підписників");
    }
}
