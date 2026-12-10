//! Safe, stable categories shared by diagnostics and translated UI messages.
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Network,
    Timeout,
    SignIn,
    CookiesMissing,
    CookiesInvalid,
    CookiesExpired,
    Unavailable,
    InnerTube,
    YtdlpMissing,
    YtdlpFailed,
    MpvMissing,
    MpvIpc,
    Ryd,
    SponsorBlock,
    LyricsNotFound,
}

impl Category {
    pub fn key(self) -> &'static str {
        match self {
            Self::Network => "network",
            Self::Timeout => "timeout",
            Self::SignIn => "sign_in",
            Self::CookiesMissing => "cookies_missing",
            Self::CookiesInvalid => "cookies_invalid",
            Self::CookiesExpired => "cookies_expired",
            Self::Unavailable => "unavailable",
            Self::InnerTube => "innertube",
            Self::YtdlpMissing => "ytdlp_missing",
            Self::YtdlpFailed => "ytdlp_failed",
            Self::MpvMissing => "mpv_missing",
            Self::MpvIpc => "mpv_ipc",
            Self::Ryd => "ryd",
            Self::SponsorBlock => "sponsorblock",
            Self::LyricsNotFound => "lyrics_not_found",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YoutubeError {
    pub category: Category,
    pub detail: String,
}

impl YoutubeError {
    pub fn new(operation: &str, reason: &str) -> Self {
        let text = reason.to_lowercase().replace('’', "'");
        let has = |needles: &[&str]| needles.iter().any(|s| text.contains(s));
        // Specific dependency/auth failures precede generic transport text.
        let category = if has(&["mpv missing", "mpv not found", "spawn mpv: no such file"]) {
            Category::MpvMissing
        } else if operation.starts_with("mpv") || has(&["mpv ipc", "mpv playback"]) {
            Category::MpvIpc
        } else if text.contains("cookie") && has(&["expired", "rotated", "no longer valid"]) {
            Category::CookiesExpired
        } else if text.contains("cookie")
            && has(&[
                "missing",
                "not found",
                "no such file",
                "not present",
                "does not exist",
                "could not find",
                "no cookies",
            ])
        {
            Category::CookiesMissing
        } else if text.contains("cookie")
            && has(&[
                "invalid",
                "rejected",
                "empty",
                "netscape",
                "parse",
                "malformed",
            ])
        {
            Category::CookiesInvalid
        } else if has(&[
            "not a bot",
            "bot check",
            "sign in",
            "sign-in",
            "login required",
            "not signed in",
            "login_required",
        ]) {
            Category::SignIn
        } else if has(&[
            "age-restricted",
            "age restricted",
            "unavailable",
            "private video",
            "video removed",
            "not available",
            "copyright",
            "members-only",
        ]) {
            Category::Unavailable
        } else if operation == "ryd" {
            Category::Ryd
        } else if operation == "sponsorblock" {
            Category::SponsorBlock
        } else if has(&["timed out", "timeout", "deadline has elapsed"]) {
            Category::Timeout
        } else if has(&[
            "dns",
            "failed to lookup",
            "name or service not known",
            "nodename nor servname",
            "network is unreachable",
            "no route to host",
            "connection refused",
            "connection reset",
            "error sending request",
            "unable to download",
            "temporary failure in name resolution",
            "could not resolve",
            "network error",
            "no network",
            "failed to connect",
            "connection error",
            "internet connection",
        ]) {
            Category::Network
        } else if has(&[
            "yt-dlp not found",
            "yt-dlp missing",
            "run yt-dlp: no such file",
        ]) {
            Category::YtdlpMissing
        } else if has(&["lyrics not found"]) {
            Category::LyricsNotFound
        } else if text.contains("yt-dlp") {
            Category::YtdlpFailed
        } else {
            Category::InnerTube
        };
        Self {
            category,
            detail: super::diagnostics::redact(reason, 360),
        }
    }
}

impl fmt::Display for YoutubeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.category.key(), self.detail)
    }
}
impl std::error::Error for YoutubeError {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maps_real_backend_failures() {
        for (op, text, expected) in [
            (
                "resolve",
                "ERROR: Sign in to confirm you’re not a bot",
                Category::SignIn,
            ),
            (
                "resolve",
                "LOGIN_REQUIRED: Sign in to confirm your age",
                Category::SignIn,
            ),
            (
                "search",
                "Temporary failure in name resolution",
                Category::Network,
            ),
            (
                "search",
                "dns error: failed to lookup address",
                Category::Network,
            ),
            (
                "search",
                "yt-dlp timed out after 30 seconds",
                Category::Timeout,
            ),
            ("cookies", "cookies missing", Category::CookiesMissing),
            (
                "cookies",
                "invalid Netscape cookies file",
                Category::CookiesInvalid,
            ),
            (
                "resolve",
                "cookies are no longer valid; likely expired or rotated",
                Category::CookiesExpired,
            ),
            (
                "resolve",
                "This video is age-restricted",
                Category::Unavailable,
            ),
            (
                "resolve",
                "Video unavailable. This video is private",
                Category::Unavailable,
            ),
            (
                "details",
                "RustyPipe: invalid response: missing playerResponse",
                Category::InnerTube,
            ),
            ("resolve", "yt-dlp not found", Category::YtdlpMissing),
            (
                "resolve",
                "yt-dlp failed (exit 1): ERROR: extractor failed",
                Category::YtdlpFailed,
            ),
            ("mpv_load", "mpv missing", Category::MpvMissing),
            ("mpv_load", "Broken pipe (os error 32)", Category::MpvIpc),
            ("ryd", "HTTP 503", Category::Ryd),
            (
                "sponsorblock",
                "invalid JSON response",
                Category::SponsorBlock,
            ),
            ("lyrics", "lyrics not found", Category::LyricsNotFound),
        ] {
            assert_eq!(YoutubeError::new(op, text).category, expected, "{text}");
        }
    }
}
