//! A stand-in player for the Mac and for `--drive` runs.
//!
//! The Mac has no session bus, so the universal path would never be seen
//! there: this source plays a small catalog with its own clock, started by
//! `--fake-media` or by the drive's `media play "Title" "Artist"`. The app
//! names itself "YouTube Music", because that is the case the Now Bar exists
//! for (a player that is not ours), and it is the Mac's stand-in for the
//! Pi's real MPRIS players.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use super::{Cover, MediaSource, NowPlaying, Origin};

/// One demo track: a real duration, a bundled cover and one of our lyric
/// sets when the title is one of ours.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: Duration,
    pub cover: u8,
    pub lyrics: u8,
}

pub fn catalog() -> Vec<Track> {
    [
        ("Night Tram", "Solomiia Veres", "Rain on Glass", 228, 4, 1),
        ("Paper Wing", "Hanna Koval", "Lighter Than Air", 216, 8, 2),
        ("Golden Field", "Orest Melnyk", "Late August", 244, 5, 3),
        ("Harbour Fog", "Astrid Holm", "Cold Fjord", 258, 2, 0),
        (
            "Concrete Echoes",
            "Klara Novak",
            "North Stairwell",
            312,
            6,
            0,
        ),
    ]
    .into_iter()
    .map(|(title, artist, album, secs, cover, lyrics)| Track {
        title: title.to_owned(),
        artist: artist.to_owned(),
        album: album.to_owned(),
        duration: Duration::from_secs(secs),
        cover,
        lyrics,
    })
    .collect()
}

pub struct MockSource {
    tracks: Vec<Track>,
    index: usize,
    loaded: bool,
    /// Seconds already played when `since` was taken.
    base: f64,
    since: Instant,
    playing: bool,
    /// When the current track last started playing.
    started: Instant,
}

impl MockSource {
    pub fn new() -> Self {
        Self::at(Instant::now())
    }

    /// `now` is only for the clock the position is measured with.
    pub fn at(now: Instant) -> Self {
        Self {
            tracks: catalog(),
            index: 0,
            loaded: false,
            base: 0.0,
            since: now,
            playing: false,
            started: now,
        }
    }

    /// Starts a track by title (adding it when it is not in the catalog),
    /// as the drive's `media play "Title" "Artist"` does. Returns its title.
    pub fn play(&mut self, title: &str, artist: &str, now: Instant) -> String {
        let index = match self
            .tracks
            .iter()
            .position(|t| t.title.eq_ignore_ascii_case(title))
        {
            Some(i) => i,
            None => {
                self.tracks.push(Track {
                    title: title.to_owned(),
                    artist: artist.to_owned(),
                    album: Origin::Mock.app().to_owned(),
                    duration: Duration::from_secs(210),
                    // Any cover so a drive run always has art.
                    cover: 1 + (title.len() % 8) as u8,
                    lyrics: 0,
                });
                self.tracks.len() - 1
            }
        };
        if !artist.is_empty() {
            self.tracks[index].artist = artist.to_owned();
        }
        self.index = index;
        self.loaded = true;
        self.base = 0.0;
        self.since = now;
        self.playing = true;
        self.started = now;
        self.tracks[index].title.clone()
    }

    /// `--fake-media`: a track already a little way in, so the Now Bar,
    /// the quick menu's card and the ambient screen have something to show.
    pub fn seed(&mut self, now: Instant) {
        self.play("Night Tram", "Solomiia Veres", now);
        self.base = 42.0;
        self.since = now;
    }

    fn track(&self) -> &Track {
        &self.tracks[self.index]
    }

    /// Position now, with the clock folded in only while playing.
    fn position(&self) -> Duration {
        let played = if self.playing {
            self.since.elapsed().as_secs_f64()
        } else {
            0.0
        };
        let secs = (self.base + played).min(self.track().duration.as_secs_f64());
        Duration::from_secs_f64(secs)
    }

    /// Folds the elapsed time into `base`, for a pause or a jump.
    fn freeze(&mut self) {
        self.base = self.position().as_secs_f64();
        self.since = Instant::now();
    }

    fn step(&mut self, delta: isize) {
        let n = self.tracks.len() as isize;
        let index = (self.index as isize + delta).rem_euclid(n) as usize;
        self.index = index;
        self.base = 0.0;
        self.since = Instant::now();
        self.playing = true;
        self.started = Instant::now();
    }
}

impl MediaSource for MockSource {
    fn snapshot(&mut self) -> Option<NowPlaying> {
        if !self.loaded {
            return None;
        }
        let track = self.track();
        Some(NowPlaying {
            title: track.title.clone(),
            artist: track.artist.clone(),
            album: track.album.clone(),
            cover: Cover::Bundled(track.cover.clamp(1, 8)),
            duration: track.duration,
            position: self.position(),
            playing: self.playing,
            app: Origin::Mock.app().to_owned(),
            origin: Origin::Mock,
            lyrics: track.lyrics,
            started: self.started,
        })
    }

    fn play_pause(&mut self) {
        if !self.loaded {
            return;
        }
        self.freeze();
        self.playing = !self.playing;
        if self.playing {
            self.started = Instant::now();
        }
    }

    fn next(&mut self) {
        if self.loaded {
            self.step(1);
        }
    }

    fn previous(&mut self) {
        if self.loaded {
            self.step(-1);
        }
    }

    fn seek(&mut self, progress: f32) {
        if !self.loaded {
            return;
        }
        let duration = self.track().duration.as_secs_f64();
        self.base = duration * f64::from(progress.clamp(0.0, 1.0));
        self.since = Instant::now();
    }

    fn stop(&mut self) {
        if self.loaded {
            self.freeze();
            self.playing = false;
        }
    }
}

/// The demo player, shared with `app.rs` and the drive, so the drive can
/// start a track in it (`media play "Title" "Artist"`).
#[derive(Clone)]
pub struct SharedMock(pub Rc<RefCell<MockSource>>);

impl MediaSource for SharedMock {
    fn snapshot(&mut self) -> Option<NowPlaying> {
        self.0.borrow_mut().snapshot()
    }

    fn play_pause(&mut self) {
        self.0.borrow_mut().play_pause();
    }

    fn next(&mut self) {
        self.0.borrow_mut().next();
    }

    fn previous(&mut self) {
        self.0.borrow_mut().previous();
    }

    fn seek(&mut self, progress: f32) {
        self.0.borrow_mut().seek(progress);
    }

    fn stop(&mut self) {
        self.0.borrow_mut().stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_loaded_at_first() {
        let mut mock = MockSource::new();
        assert_eq!(mock.snapshot(), None);
        // Commands without a track do nothing.
        mock.play_pause();
        mock.next();
        mock.seek(0.5);
        assert_eq!(mock.snapshot(), None);
    }

    #[test]
    fn play_starts_the_named_track() {
        let now = Instant::now();
        let mut mock = MockSource::at(now);
        assert_eq!(mock.play("Paper Wing", "Hanna Koval", now), "Paper Wing");
        let np = mock.snapshot().unwrap();
        assert_eq!(np.title, "Paper Wing");
        assert_eq!(np.cover, Cover::Bundled(8));
        assert_eq!(np.lyrics, 2);
        assert!(np.playing);
        assert_eq!(np.app, "YouTube Music");
    }

    #[test]
    fn an_unknown_title_gets_a_track_with_art() {
        let now = Instant::now();
        let mut mock = MockSource::at(now);
        mock.play("Live at the Depot", "Some Band", now);
        let np = mock.snapshot().unwrap();
        assert_eq!(np.title, "Live at the Depot");
        assert_eq!(np.artist, "Some Band");
        assert!(matches!(np.cover, Cover::Bundled(c) if (1..=8).contains(&c)));
        assert_eq!(np.duration, Duration::from_secs(210));
    }

    #[test]
    fn pause_keeps_the_position_and_play_resumes() {
        let now = Instant::now();
        let mut mock = MockSource::at(now);
        mock.play("Night Tram", "Solomiia Veres", now);
        mock.seek(0.5);
        let half = mock.snapshot().unwrap().position;
        assert!((half.as_secs_f64() - 114.0).abs() < 0.05, "{half:?}");
        mock.play_pause();
        assert!(!mock.snapshot().unwrap().playing);
        let paused = mock.snapshot().unwrap().position;
        // Paused, the clock is folded in: the position holds still.
        std::thread::sleep(Duration::from_millis(20));
        let later = mock.snapshot().unwrap().position;
        assert!((later.as_secs_f64() - paused.as_secs_f64()).abs() < 0.005);
        mock.play_pause();
        assert!(mock.snapshot().unwrap().playing);
    }

    #[test]
    fn next_and_previous_wrap_the_catalog() {
        let now = Instant::now();
        let mut mock = MockSource::at(now);
        mock.play("Night Tram", "Solomiia Veres", now);
        mock.next();
        assert_eq!(mock.snapshot().unwrap().title, "Paper Wing");
        mock.previous();
        mock.previous();
        assert_eq!(mock.snapshot().unwrap().title, "Concrete Echoes");
    }

    #[test]
    fn stopping_pauses_the_demo_player() {
        let now = Instant::now();
        let mut mock = MockSource::at(now);
        mock.play("Night Tram", "Solomiia Veres", now);
        mock.stop();
        assert!(!mock.snapshot().unwrap().playing);
    }

    #[test]
    fn seed_starts_a_little_way_in() {
        let mut mock = MockSource::new();
        mock.seed(Instant::now());
        let np = mock.snapshot().unwrap();
        assert_eq!(np.title, "Night Tram");
        assert!(np.playing);
        assert!(np.position >= Duration::from_secs(42));
        assert!(np.position < np.duration);
    }
}
