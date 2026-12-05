//! MPRIS: whatever plays on the Pi, not only our Music app.
//!
//! YouTube Music, a browser, a podcast player: every player on the session
//! bus publishes `org.mpris.MediaPlayer2`. This source lists them, follows
//! the one that plays, reads its track and position, and sends
//! PlayPause/Next/Previous/Seek. Linux only: on the Mac there is no session
//! bus, and the mock source stands in (`--fake-media`).

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

use super::{Cover, MediaSource, NowPlaying, Origin};

const OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";
const ROOT_IFACE: &str = "org.mpris.MediaPlayer2";
const PLAYER_IFACE: &str = "org.mpris.MediaPlayer2.Player";
const PREFIX: &str = "org.mpris.MediaPlayer2.";

pub struct MprisSource {
    conn: Option<Connection>,
    /// The player the device follows, by bus name. Kept while it plays, so a
    /// second player that is only loaded does not steal the Now Bar.
    player: Option<String>,
    playing: bool,
    /// When the followed player last started playing.
    started: Instant,
    /// Its position and length as of the last poll, for a relative seek.
    position: Duration,
    duration: Duration,
}

impl MprisSource {
    pub fn new() -> Self {
        Self {
            conn: Connection::session().ok(),
            player: None,
            playing: false,
            started: Instant::now(),
            position: Duration::ZERO,
            duration: Duration::ZERO,
        }
    }

    fn proxy(&self, player: &str, interface: &'static str) -> Option<Proxy<'static>> {
        let conn = self.conn.as_ref()?;
        Proxy::new(conn, player.to_owned(), OBJECT_PATH, interface).ok()
    }

    /// Which player to follow: one that is playing (the bus order decides
    /// between several), else ours from the last poll while it is still on
    /// the bus, else the first that is loaded.
    fn pick(&mut self) -> Option<String> {
        let conn = self.conn.clone()?;
        let names = players(&conn);
        if names.is_empty() {
            self.player = None;
            return None;
        }
        let mut loaded: Option<String> = None;
        for name in &names {
            if loaded.is_none() {
                loaded = Some(name.clone());
            }
            if status_of(&conn, name).as_deref() == Some("Playing") {
                self.player = Some(name.clone());
                return Some(name.clone());
            }
        }
        match &self.player {
            Some(held) if names.contains(held) => Some(held.clone()),
            _ => {
                self.player = loaded.clone();
                loaded
            }
        }
    }

    fn identity(&self, player: &str) -> String {
        self.proxy(player, ROOT_IFACE)
            .and_then(|p| p.get_property::<String>("Identity").ok())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| Origin::Mpris.app().to_owned())
    }
}

impl Default for MprisSource {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaSource for MprisSource {
    fn snapshot(&mut self) -> Option<NowPlaying> {
        let player = self.pick()?;
        let proxy = self.proxy(&player, PLAYER_IFACE)?;
        let status = proxy
            .get_property::<String>("PlaybackStatus")
            .unwrap_or_default();
        if status == "Stopped" {
            return None;
        }
        let playing = status == "Playing";
        if playing && !self.playing {
            // A start here is a start on the device: it wins the merge.
            self.started = Instant::now();
        }
        self.playing = playing;

        let metadata: HashMap<String, OwnedValue> =
            proxy.get_property("Metadata").unwrap_or_default();
        let title = metadata
            .get("xesam:title")
            .and_then(as_string)
            .unwrap_or_default();
        if title.is_empty() {
            // A player with no track (a browser tab, a stopped queue).
            return None;
        }
        let artist = metadata
            .get("xesam:artist")
            .and_then(as_artists)
            .unwrap_or_default();
        let album = metadata
            .get("xesam:album")
            .and_then(as_string)
            .unwrap_or_default();
        let duration = metadata
            .get("mpris:length")
            .and_then(as_micros)
            .map_or(Duration::ZERO, Duration::from_micros);
        let position = proxy
            .get_property::<i64>("Position")
            .ok()
            .filter(|us| *us >= 0)
            .map_or(Duration::ZERO, |us| Duration::from_micros(us as u64));
        self.position = position;
        self.duration = duration;
        let cover = metadata
            .get("mpris:artUrl")
            .and_then(as_string)
            .and_then(|url| art_path(&url))
            .map_or(Cover::None, Cover::File);

        Some(NowPlaying {
            title,
            artist,
            album,
            cover,
            duration,
            position,
            playing,
            app: self.identity(&player),
            origin: Origin::Mpris,
            // External lyrics are not fetched: only our own tracks have them.
            lyrics: 0,
            started: self.started,
        })
    }

    fn play_pause(&mut self) {
        self.send("PlayPause");
    }

    fn next(&mut self) {
        self.send("Next");
    }

    fn previous(&mut self) {
        self.send("Previous");
    }

    fn seek(&mut self, progress: f32) {
        if self.duration.is_zero() {
            return;
        }
        let target = self.duration.as_micros() as f64 * f64::from(progress.clamp(0.0, 1.0));
        let offset = (target - self.position.as_micros() as f64).round() as i64;
        if let Some(proxy) = self
            .player
            .as_deref()
            .and_then(|p| self.proxy(p, PLAYER_IFACE))
        {
            let _ = proxy.call_noreply("Seek", &(offset));
        }
    }

    fn stop(&mut self) {
        self.send("Pause");
    }
}

impl MprisSource {
    fn send(&self, method: &str) {
        if let Some(proxy) = self
            .player
            .as_deref()
            .and_then(|p| self.proxy(p, PLAYER_IFACE))
        {
            // A player may not take a method (or may be gone): the next poll
            // simply reports what it really did.
            let _ = proxy.call_noreply(method, &());
        }
    }
}

/// Every MPRIS player on the session bus.
fn players(conn: &Connection) -> Vec<String> {
    let Ok(dbus) = zbus::blocking::fdo::DBusProxy::new(conn) else {
        return Vec::new();
    };
    match dbus.list_names() {
        Ok(names) => names
            .iter()
            .map(|n| n.as_str().to_owned())
            .filter(|n| n.starts_with(PREFIX))
            .collect(),
        Err(_) => Vec::new(),
    }
}

fn status_of(conn: &Connection, player: &str) -> Option<String> {
    let proxy: Proxy<'_> = Proxy::new(conn, player, OBJECT_PATH, PLAYER_IFACE).ok()?;
    proxy.get_property::<String>("PlaybackStatus").ok()
}

/// A metadata field as a string.
fn as_string(value: &OwnedValue) -> Option<String> {
    match &**value {
        Value::Str(s) => Some(s.as_str().to_owned()),
        _ => None,
    }
}

/// `xesam:artist` is an array of strings; join them the way players show it.
fn as_artists(value: &OwnedValue) -> Option<String> {
    let Value::Array(list) = &**value else {
        return as_string(value);
    };
    let names: Vec<String> = list.iter().filter_map(|v| as_string_of(v)).collect();
    (!names.is_empty()).then(|| names.join(", "))
}

fn as_string_of(value: &Value<'_>) -> Option<String> {
    match value {
        Value::Str(s) => Some(s.as_str().to_owned()),
        _ => None,
    }
}

/// `mpris:length` is in microseconds, as i64 (a few players send u64).
fn as_micros(value: &OwnedValue) -> Option<u64> {
    match &**value {
        Value::I64(us) if *us > 0 => Some(*us as u64),
        Value::U64(us) if *us > 0 => Some(*us),
        _ => None,
    }
}

/// `mpris:artUrl` is a URL: a file on this device, or an http address that
/// cannot be read here (no network fetch, no cover).
fn art_path(url: &str) -> Option<PathBuf> {
    let path = url.strip_prefix("file://")?;
    // file:///path is absolute; file://host/path is not ours.
    let path = path.strip_prefix("localhost").unwrap_or(path);
    if !path.starts_with('/') {
        return None;
    }
    Some(PathBuf::from(percent_decode(path)))
}

/// `%20` and friends in a file URL.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(hi * 16 + lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_url_becomes_a_path() {
        let path = art_path("file:///home/bot/.cache/ytmusic/Cold%20Fjord.jpg").unwrap();
        assert_eq!(
            path,
            PathBuf::from("/home/bot/.cache/ytmusic/Cold Fjord.jpg")
        );
    }

    #[test]
    fn an_http_url_has_no_local_cover() {
        assert_eq!(art_path("https://i.ytimg.com/vi/abc/hq.jpg"), None);
        assert_eq!(art_path("file://otherhost/cover.jpg"), None);
    }

    #[test]
    fn broken_percent_escapes_are_kept_as_they_are() {
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz%20"), "%zz ");
    }
}
