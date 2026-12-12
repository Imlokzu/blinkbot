//! Our own Music app, as one media source (screens 10-15).
//!
//! The catalog and the playback clock live in the `MusicState` Slint global,
//! because the music screens own them; this source reads that global and calls
//! its public functions, so the track list, the covers and the lyrics are not
//! copied into Rust. The position advances from the timers that already run
//! (1 Hz on Home, 4 Hz while a music screen is open).

use std::time::{Duration, Instant};

use slint::{ComponentHandle, Weak};

use crate::AppWindow;
use crate::MusicState;

use super::{Cover, MediaSource, NowPlaying, Origin};

pub struct InternalSource {
    ui: Weak<AppWindow>,
    /// The track index of the last snapshot, to notice a new track ("the
    /// user pressed next somewhere").
    track: i32,
    track_id: slint::SharedString,
    playing: bool,
    /// When the current track last started playing.
    started: Instant,
    /// The user ended the session from the Now Bar: the track is still
    /// loaded, but it no longer shows until something plays again.
    stopped: bool,
}

impl InternalSource {
    pub fn new(ui: Weak<AppWindow>) -> Self {
        let track = ui
            .upgrade()
            .map_or(-1, |ui| ui.global::<MusicState<'_>>().get_track_index());
        Self {
            ui,
            track,
            track_id: slint::SharedString::new(),
            playing: false,
            started: Instant::now(),
            stopped: false,
        }
    }
}

impl MediaSource for InternalSource {
    fn snapshot(&mut self) -> Option<NowPlaying> {
        let ui = self.ui.upgrade()?;
        let m = ui.global::<MusicState<'_>>();
        if m.get_track_title().is_empty() {
            return None;
        }
        let track = m.get_track_index();
        let playing = m.get_playing();
        let track_id = m.get_current_track_id();
        if track != self.track || track_id != self.track_id || (playing && !self.playing) {
            // A new track, or play after a pause: the newest start on the
            // device, so the Now Bar switches to us from another player.
            self.track = track;
            self.track_id = track_id;
            self.started = Instant::now();
            self.stopped = false;
        }
        self.playing = playing;
        Some(NowPlaying {
            title: m.get_track_title().to_string(),
            artist: m.get_track_artist().to_string(),
            album: m.get_track_album().to_string(),
            cover: if m.get_yt_source() {
                Cover::None
            } else {
                Cover::Bundled(m.get_cover_id().clamp(0, 8) as u8)
            },
            duration: Duration::from_secs(m.get_duration_secs().max(0) as u64),
            position: Duration::from_secs_f32(m.get_elapsed_secs().max(0.0)),
            playing: playing && !self.stopped,
            app: if m.get_yt_source() {
                "YouTube Music"
            } else {
                Origin::Music.app()
            }
            .to_owned(),
            origin: Origin::Music,
            lyrics: if m.get_yt_source() {
                0
            } else {
                m.get_lyrics_id().clamp(0, 3) as u8
            },
            started: self.started,
        })
    }

    fn play_pause(&mut self) {
        let Some(ui) = self.ui.upgrade() else { return };
        self.stopped = false;
        ui.global::<MusicState<'_>>().invoke_toggle_play();
    }

    fn next(&mut self) {
        let Some(ui) = self.ui.upgrade() else { return };
        ui.global::<MusicState<'_>>().invoke_step_track(1);
    }

    fn previous(&mut self) {
        let Some(ui) = self.ui.upgrade() else { return };
        ui.global::<MusicState<'_>>().invoke_step_track(-1);
    }

    fn seek(&mut self, progress: f32) {
        let Some(ui) = self.ui.upgrade() else { return };
        ui.global::<MusicState<'_>>()
            .invoke_set_progress(progress.clamp(0.0, 1.0));
    }

    fn stop(&mut self) {
        self.stopped = true;
        if let Some(ui) = self.ui.upgrade() {
            let m = ui.global::<MusicState<'_>>();
            if m.get_playing() {
                m.invoke_toggle_play();
            }
        }
        self.playing = false;
    }
}
