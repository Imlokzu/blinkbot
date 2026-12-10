//! JSON-lines diagnostics. The same sanitized events feed stderr and the UI.
use std::collections::VecDeque;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use super::error::YoutubeError;
use serde::Serialize;

const MAX_BYTES: u64 = 1024 * 1024;
#[derive(Clone, Debug, Serialize)]
pub struct Event {
    pub sequence: u64,
    pub timestamp: String,
    pub operation: String,
    pub id: String,
    pub duration_ms: u64,
    pub result: String,
    pub category: String,
    pub detail: String,
}

static SEQUENCE: AtomicU64 = AtomicU64::new(0);
static EVENTS: LazyLock<Mutex<VecDeque<Event>>> = LazyLock::new(|| Mutex::new(VecDeque::new()));
fn events() -> &'static Mutex<VecDeque<Event>> {
    &EVENTS
}

/// Never emit URLs or authentication-bearing text, even in nested backend errors.
/// Redact before truncating so a long prefix cannot expose a partial secret.
pub fn redact(input: &str, limit: usize) -> String {
    let lower = input.to_ascii_lowercase();
    // Header dumps and cookie Debug output may span lines. Do not retain
    // following lines that no longer carry the sensitive field's name.
    if [
        "authorization",
        "cookie:",
        "cookies:",
        "set-cookie",
        "bearer ",
        "token",
        "sapisid",
        "apisid",
        "__secure",
        "cookie header",
        "auth=",
        "sid=",
        "visitor_data",
        "visitordata",
        "x-goog-",
    ]
    .iter()
    .any(|key| lower.contains(key))
        || (lower.contains("cookie") && input.contains(['=', '{', '[']))
        || ((input.contains('\t') || input.contains("\\t"))
            && (lower.contains("youtube.com") || lower.contains("google.com")))
    {
        return "[authentication detail redacted]"
            .chars()
            .take(limit)
            .collect();
    }
    let mut words = Vec::new();
    for word in input.split_whitespace() {
        let lower = word.to_ascii_lowercase();
        if lower.contains("http://")
            || lower.contains("https://")
            || lower.contains("www.youtube.com/")
        {
            words.push("[URL redacted]".to_owned());
        } else if lower.contains("signature=") || lower.contains("sig=") {
            words.push("[authentication detail redacted]".to_owned());
        } else {
            words.push(word.chars().filter(|c| !c.is_control()).collect());
        }
    }
    let text = words.join(" ");
    let mut out: String = text.chars().take(limit).collect();
    if text.chars().count() > limit {
        out.push('…');
    }
    out
}

pub fn log_path() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")
        })
        .join("blink/youtube.log")
}

fn append(path: &Path, line: &[u8], max_bytes: u64) -> io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if std::fs::metadata(path).map(|m| m.len()).unwrap_or(0) + line.len() as u64 > max_bytes {
        let _ = std::fs::remove_file(path.with_extension("log.3"));
        for n in (1..3).rev() {
            let from = path.with_extension(format!("log.{n}"));
            if from.exists() {
                std::fs::rename(from, path.with_extension(format!("log.{}", n + 1)))?;
            }
        }
        if path.exists() {
            std::fs::rename(path, path.with_extension("log.1"))?;
        }
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(line)
}

pub fn record(operation: &str, id: &str, started: Instant, error: Option<&str>) {
    let mapped = error.map(|reason| YoutubeError::new(operation, reason));
    let event = Event {
        sequence: SEQUENCE.fetch_add(1, Ordering::Relaxed) + 1,
        timestamp: chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, false),
        operation: redact(operation, 48),
        id: redact(id, 64),
        duration_ms: started.elapsed().as_millis().min(u64::MAX as u128) as u64,
        result: if mapped.is_some() { "error" } else { "ok" }.into(),
        category: mapped
            .as_ref()
            .map(|e| e.category.key())
            .unwrap_or("ok")
            .into(),
        detail: mapped.map(|e| e.detail).unwrap_or_default(),
    };
    if let Ok(mut events) = events().lock() {
        // Serialize writes as well as ring updates: rotation must not race.
        if !cfg!(test) {
            let mut line = serde_json::to_vec(&event).unwrap_or_default();
            line.push(b'\n');
            let _ = io::stderr().lock().write_all(&line);
            if let Err(e) = append(&log_path(), &line, MAX_BYTES) {
                eprintln!(
                    "youtube diagnostics: cannot append log: {}",
                    redact(&e.to_string(), 120)
                );
            }
        }
        events.push_back(event);
        while events.len() > 20 {
            events.pop_front();
        }
    }
}

pub fn sequence() -> u64 {
    SEQUENCE.load(Ordering::Relaxed)
}

pub fn recent() -> Vec<Event> {
    events()
        .lock()
        .map(|e| e.iter().cloned().collect())
        .unwrap_or_default()
}

/// Bound every foreground network operation; blocking yt-dlp has its own kill deadline.
pub async fn observe<T>(
    operation: &str,
    id: &str,
    future: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    let started = Instant::now();
    let result = tokio::time::timeout(Duration::from_secs(45), future)
        .await
        .unwrap_or_else(|_| Err(format!("{operation} timed out after 45 seconds")));
    record(
        operation,
        id,
        started,
        result.as_ref().err().map(String::as_str),
    );
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn removes_secrets_before_truncating_and_flattens_lines() {
        for text in [
            "Cookie: arbitrary=SECRET; other=SECRET",
            "Authorization: Bearer SECRET",
            "{\"access_token\":\"SECRET\"}",
            ".youtube.com\tTRUE\t/\tTRUE\t123\tSID\tSECRET",
            "request https://cdn.example/v?signature=SECRET failed",
            "SAPISIDHASH SECRET",
            "cookie header: custom=SECRET",
            "https://cdn.example/SECRET?x=y",
            "Cookie { name: custom, value: SECRET }",
            "Cookie {\nname: custom,\nvalue: SECRET\n}",
            "Authorization:\n Bearer SECRET",
            r#"{"Cookie":"custom=SECRET"}"#,
            "x-goog-authuser: SECRET",
            "visitorData=SECRET",
        ] {
            assert!(!redact(text, 400).contains("SECRET"), "{text}");
            assert!(!redact(text, 9).contains("SECRET"));
        }
        assert_eq!(
            redact("dns failed\nsecond\tline", 100),
            "dns failed second line"
        );
        assert_eq!(
            redact(
                "yt-dlp failed (exit 7): HTTP 403 https://cdn.example/v?signature=SECRET",
                200
            ),
            "yt-dlp failed (exit 7): HTTP 403 [URL redacted]"
        );
        assert_eq!(redact("ї".repeat(30).as_str(), 4), "їїїї…");
    }
    #[test]
    fn rotation_keeps_three_archives() {
        let dir = std::env::temp_dir().join(format!("blink-yt-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("youtube.log");
        for n in 0..7 {
            append(&path, format!("event{n}\n").as_bytes(), 8).unwrap();
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "event6\n");
        assert_eq!(
            std::fs::read_to_string(path.with_extension("log.3")).unwrap(),
            "event3\n"
        );
        assert!(!path.with_extension("log.4").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
