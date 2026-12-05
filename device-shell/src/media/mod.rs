//! One "now playing" for the whole device.
//!
//! Whatever plays on the bot drives the Now Bar, the quick menu's player and
//! the ambient screen: our own Music app, and on the Pi any MPRIS player
//! running beside it (YouTube Music, a browser, another player). Each of those
//! is a [`MediaSource`]; [`Hub`] merges what they report into a single
//! [`NowPlaying`], which `app.rs` copies into the `Media` global the UI reads.
//!
//! The Mac has no session bus, so there the [`mock::MockSource`] stands in for
//! a real player: `--fake-media` at start, or the drive's `media` command.
//! Nothing here touches Slint but the sources that read a Slint global, so the
//! merge is pure and unit tested.

use std::path::PathBuf;
use std::time::{Duration, Instant};

pub mod internal;
pub mod mock;
pub mod palette;

pub use internal::InternalSource;

#[cfg(any(target_os = "linux", feature = "mpris"))]
pub mod mpris;

/// How often the sources are asked. One second matches the clock timer that
/// already runs; every progress bar animates linearly between two samples, so
/// nothing looks stepped, and the idle CPU stays at one wake-up per second.
pub const POLL: Duration = Duration::from_secs(1);

/// Which family of player a track comes from. The order is the tie-break
/// strength: our own Music wins, because the device is made for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    Music,
    Mock,
    /// Only an MPRIS player builds this, and MPRIS is Linux only.
    #[cfg_attr(not(any(target_os = "linux", feature = "mpris")), allow(dead_code))]
    Mpris,
}

impl Origin {
    /// The app name shown when the source does not name itself. Proper
    /// nouns only (a player's own name is never translated).
    pub fn app(self) -> &'static str {
        match self {
            Origin::Music => "Music",
            Origin::Mock => "YouTube Music",
            Origin::Mpris => "MPRIS",
        }
    }
}

/// Cover art: one of our bundled images (1..8, see `ui/assets/music`) or a
/// file a player named (MPRIS `mpris:artUrl`, a `file://` URL or a path).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Cover {
    #[default]
    None,
    Bundled(u8),
    /// A file an MPRIS player named (Linux only).
    #[cfg_attr(not(any(target_os = "linux", feature = "mpris")), allow(dead_code))]
    File(PathBuf),
}

impl Cover {
    /// True when two covers are the same picture, so the palette is only
    /// recomputed when the art really changed (MPRIS repeats the same URL for
    /// every track of an album).
    pub fn same_art(&self, other: &Self) -> bool {
        match (self, other) {
            (Cover::File(a), Cover::File(b)) => a == b,
            _ => self == other,
        }
    }
}

/// One track, as one source sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover: Cover,
    pub duration: Duration,
    pub position: Duration,
    pub playing: bool,
    /// The source app's own name, shown as is ("Music", "YouTube Music").
    pub app: String,
    pub origin: Origin,
    /// Our own lyrics id (1..3) when the track is one of ours; the ambient
    /// screen shows synced lines only for those. 0 otherwise.
    pub lyrics: u8,
    /// When this player last started playing. Two players that are both
    /// playing are separated by it: the one pressed last wins.
    pub started: Instant,
}

/// A player the hub can ask, play and skip.
pub trait MediaSource {
    /// What this source plays now, or `None` when it has nothing loaded.
    fn snapshot(&mut self) -> Option<NowPlaying>;

    fn play_pause(&mut self);
    fn next(&mut self);
    fn previous(&mut self);

    /// Jump to `progress` (0..1) of the track.
    fn seek(&mut self, progress: f32);

    /// End the session: the Now Bar goes away until something plays again.
    fn stop(&mut self) {}

    /// Cycle the audio output and report the new one; `None` when the
    /// source has no say in it (our own Music follows `SettingsState`).
    fn cycle_output(&mut self) -> Option<i32> {
        None
    }
}

/// Which source wins when more than one has a track loaded. Pure, so the
/// rule is unit tested.
///
/// 1. A playing source beats a paused one: pressing play somewhere is the
///    latest thing the user did, whatever started earlier.
/// 2. Between two of the same, the one that started playing last wins.
/// 3. A tie (both started in the same instant) goes to the stronger
///    origin: our own Music, then the demo player, then MPRIS.
pub fn pick(snaps: &[Option<NowPlaying>]) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (i, snap) in snaps.iter().enumerate() {
        let Some(np) = snap else { continue };
        match best {
            None => best = Some(i),
            Some(b) => {
                let held = snaps[b].as_ref().expect("picked index is loaded");
                if wins(np, held) {
                    best = Some(i);
                }
            }
        }
    }
    best
}

/// Does `a` beat `b`? See [`pick`].
fn wins(a: &NowPlaying, b: &NowPlaying) -> bool {
    if a.playing != b.playing {
        return a.playing;
    }
    if a.started != b.started {
        return a.started > b.started;
    }
    a.origin < b.origin
}

/// Every source, merged into the one track the device shows.
pub struct Hub {
    sources: Vec<Box<dyn MediaSource>>,
    /// Index of the source that owns `current`.
    owner: Option<usize>,
    current: Option<NowPlaying>,
    /// The user ended the session (`media stop`): no Now Bar until a source
    /// starts playing again.
    stopped: bool,
}

impl Hub {
    pub fn new(sources: Vec<Box<dyn MediaSource>>) -> Self {
        Self {
            sources,
            owner: None,
            current: None,
            stopped: false,
        }
    }

    /// The merged track, if anything is loaded (and not stopped).
    pub fn current(&self) -> Option<&NowPlaying> {
        self.current.as_ref()
    }

    /// Asks every source and merges; call once a second (`app.rs` runs it
    /// from the clock timer, so it costs no wake-up of its own).
    pub fn poll(&mut self, now: Instant) {
        let mut snaps: Vec<Option<NowPlaying>> = Vec::with_capacity(self.sources.len());
        for src in &mut self.sources {
            snaps.push(src.snapshot());
        }
        // A source that started playing is the user asking for sound again.
        if snaps.iter().flatten().any(|np| np.playing) {
            self.stopped = false;
        }
        let winner = pick(&snaps);
        let current = match winner {
            // A paused track is still shown, unless the user stopped it.
            Some(i) if !self.stopped => snaps[i].clone(),
            _ => None,
        };
        if !self.stopped {
            self.owner = winner;
        }
        self.current = current;
        let _ = now;
    }

    fn active(&mut self) -> Option<&mut Box<dyn MediaSource>> {
        let owner = self.owner?;
        self.sources.get_mut(owner)
    }

    pub fn play_pause(&mut self) {
        if let Some(src) = self.active() {
            src.play_pause();
        }
    }

    pub fn next(&mut self) {
        if let Some(src) = self.active() {
            src.next();
        }
    }

    pub fn previous(&mut self) {
        if let Some(src) = self.active() {
            src.previous();
        }
    }

    pub fn seek(&mut self, progress: f32) {
        if let Some(src) = self.active() {
            src.seek(progress);
        }
    }

    /// Ends the session: the bar, the card and the ambient screen go back to
    /// showing nothing until a source starts playing again. The source is
    /// still remembered, so play resumes the same track.
    pub fn stop(&mut self) {
        if let Some(src) = self.active() {
            src.stop();
        }
        self.stopped = true;
        self.current = None;
    }

    /// Cycle the audio output; reports the new index for `SettingsState`.
    pub fn cycle_output(&mut self) -> Option<i32> {
        self.active().and_then(|src| src.cycle_output())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(origin: Origin, playing: bool, started_s: u64) -> Option<NowPlaying> {
        Some(NowPlaying {
            title: "Night Tram".into(),
            artist: "Solomiia Veres".into(),
            album: "Rain on Glass".into(),
            cover: Cover::Bundled(4),
            duration: Duration::from_secs(228),
            position: Duration::from_secs(102),
            playing,
            app: origin.app().into(),
            origin,
            lyrics: 1,
            started: Instant::now() - Duration::from_secs(started_s),
        })
    }

    struct FakeSource(Option<NowPlaying>);

    impl MediaSource for FakeSource {
        fn snapshot(&mut self) -> Option<NowPlaying> {
            self.0.clone()
        }
        fn play_pause(&mut self) {
            if let Some(np) = &mut self.0 {
                np.playing = !np.playing;
            }
        }
        fn next(&mut self) {
            if let Some(np) = &mut self.0 {
                np.title = "Paper Wing".into();
            }
        }
        fn previous(&mut self) {
            if let Some(np) = &mut self.0 {
                np.title = "Golden Field".into();
            }
        }
        fn seek(&mut self, progress: f32) {
            if let Some(np) = &mut self.0 {
                np.position = np.duration.mul_f32(progress.clamp(0.0, 1.0));
            }
        }
        fn stop(&mut self) {
            if let Some(np) = &mut self.0 {
                np.playing = false;
            }
        }
    }

    #[test]
    fn nothing_loaded_picks_nothing() {
        assert_eq!(pick(&[None, None, None]), None);
        assert_eq!(pick(&[]), None);
    }

    #[test]
    fn the_only_loaded_source_wins() {
        let snaps = [None, track(Origin::Mpris, false, 10), None];
        assert_eq!(pick(&snaps), Some(1));
    }

    #[test]
    fn playing_beats_a_later_paused_source() {
        // The paused MPRIS player was started more recently, but the user
        // pressed pause there: the one that is still playing wins.
        let snaps = [
            track(Origin::Music, true, 90),
            track(Origin::Mpris, false, 5),
        ];
        assert_eq!(pick(&snaps), Some(0));
    }

    #[test]
    fn the_newest_start_wins_between_two_playing() {
        let snaps = [
            track(Origin::Music, true, 90),
            track(Origin::Mpris, true, 5),
        ];
        assert_eq!(pick(&snaps), Some(1));
        let snaps = [
            track(Origin::Music, true, 5),
            track(Origin::Mpris, true, 90),
        ];
        assert_eq!(pick(&snaps), Some(0));
    }

    #[test]
    fn a_tie_goes_to_our_own_music() {
        let same = Instant::now();
        let mut snaps = [
            track(Origin::Mpris, true, 0),
            track(Origin::Music, true, 0),
            track(Origin::Mock, true, 0),
        ];
        for snap in snaps.iter_mut().flatten() {
            snap.started = same;
        }
        assert_eq!(pick(&snaps), Some(1));
    }

    #[test]
    fn hub_merges_and_routes_commands_to_the_winner() {
        let now = Instant::now();
        let mut hub = Hub::new(vec![
            Box::new(FakeSource(track(Origin::Music, true, 90))),
            Box::new(FakeSource(track(Origin::Mpris, true, 5))),
        ]);
        hub.poll(now);
        // The MPRIS player started last, so it owns the transport: the next
        // track is its own, not our Music's.
        assert_eq!(hub.current().unwrap().app, "MPRIS");
        hub.next();
        hub.poll(now);
        assert_eq!(hub.current().unwrap().title, "Paper Wing");
        hub.seek(0.5);
        hub.poll(now);
        assert_eq!(hub.current().unwrap().position, Duration::from_secs(114));
    }

    #[test]
    fn stop_hides_the_track_until_something_plays_again() {
        let now = Instant::now();
        let mut hub = Hub::new(vec![Box::new(FakeSource(track(Origin::Mpris, true, 5)))]);
        hub.poll(now);
        assert!(hub.current().is_some());
        hub.stop();
        assert!(hub.current().is_none());
        // Still paused: nothing to show, so the ambient screen keeps the clock.
        hub.poll(now);
        assert!(hub.current().is_none());
        // Play again: the bar comes back.
        hub.play_pause();
        hub.poll(now);
        assert!(hub.current().is_some_and(|np| np.playing));
    }

    #[test]
    fn a_paused_track_stays_on_screen() {
        let now = Instant::now();
        let mut hub = Hub::new(vec![Box::new(FakeSource(track(Origin::Mock, false, 5)))]);
        hub.poll(now);
        assert!(hub.current().is_some_and(|np| !np.playing));
    }

    #[test]
    fn commands_go_nowhere_without_a_track() {
        let mut hub = Hub::new(vec![Box::new(FakeSource(None))]);
        hub.play_pause();
        hub.next();
        hub.previous();
        hub.seek(0.5);
        hub.stop();
        assert_eq!(hub.cycle_output(), None);
        assert!(hub.current().is_none());
    }
}
