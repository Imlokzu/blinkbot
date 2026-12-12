//! Application state, callbacks, and timers bridging `AppWindow` to `nav.rs`.

use std::cell::RefCell;
use std::f32::consts::TAU;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel, Weak};

use crate::clock::{self, ClockParts, Lang};
use crate::gesture::Ev;
use crate::media::mock::{MockSource, SharedMock};
use crate::media::palette::{self, Palette};
use crate::media::{self, Cover, Hub, InternalSource, MediaSource};
use crate::nav::{Effect, Nav};
use crate::{
    AppWindow, Chrome, Device, FaceState, HomeData, Media, Navigator, Route, Shell, Theme,
    VideoState,
};

const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
/// After that idle return, the ambient screen takes over (nothing plays: the
/// clock; a track: the cover and its lyrics). Rust sets `Chrome.ambient`,
/// the ambient screen animates it and any touch hands it back.
const AMBIENT_TIMEOUT: Duration = Duration::from_secs(45);
/// Springs are stepped at 8 ms, faster than the display: each step uses the
/// real elapsed time, so a value written just before a frame is never more
/// than 8 ms stale, which removes the beat between a 16 ms timer and vsync.
const SPRING_INTERVAL: Duration = Duration::from_millis(8);
/// Remembered screens for back; older ones are forgotten.
const STACK_MAX: usize = 8;
const LEVEL_INTERVAL: Duration = Duration::from_millis(100);
const BLINK_CLOSE_MS: u64 = 120;
const SCREENSHOT_DELAY: Duration = Duration::from_millis(600);
/// The audio outputs the quick menu's card cycles (SettingsState.output-idx).
const OUTPUTS: i32 = 3;

/// Page or route targeted by `--screenshot`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScreenshotTarget {
    Home,
    /// Home with the side rail pulled open.
    Rail,
    /// Music, then Timers pushed over it, captured mid-swap.
    Swap,
    Face(FaceState),
    Route(Route),
    /// The ambient screen (idle takeover), captured settled.
    Ambient,
}

impl ScreenshotTarget {
    fn parse(s: &str) -> Result<Self, String> {
        match s {
            "home" => Ok(Self::Home),
            "rail" => Ok(Self::Rail),
            "swap" => Ok(Self::Swap),
            "ambient" => Ok(Self::Ambient),
            "face" | "face-listening" => Ok(Self::Face(FaceState::Listening)),
            "face-idle" => Ok(Self::Face(FaceState::Idle)),
            "face-thinking" => Ok(Self::Face(FaceState::Thinking)),
            "face-speaking" | "face-answer" => Ok(Self::Face(FaceState::Speaking)),
            "face-happy" => Ok(Self::Face(FaceState::Happy)),
            "face-confused" => Ok(Self::Face(FaceState::Confused)),
            "face-muted" => Ok(Self::Face(FaceState::Muted)),
            "face-asleep" => Ok(Self::Face(FaceState::Asleep)),
            "music" => Ok(Self::Route(Route::Music)),
            "timers" => Ok(Self::Route(Route::Timers)),
            "weather" => Ok(Self::Route(Route::Weather)),
            "alarm" => Ok(Self::Route(Route::Alarm)),
            "controls" => Ok(Self::Route(Route::Controls)),
            "day" => Ok(Self::Route(Route::Day)),
            "night-clock" | "night_clock" => Ok(Self::Route(Route::NightClock)),
            "now-playing" | "now_playing" => Ok(Self::Route(Route::NowPlaying)),
            "album" => Ok(Self::Route(Route::Album)),
            "queue" => Ok(Self::Route(Route::Queue)),
            "lyrics" => Ok(Self::Route(Route::Lyrics)),
            "music-search" | "music_search" => Ok(Self::Route(Route::MusicSearch)),
            "video-home" | "video_home" => Ok(Self::Route(Route::VideoHome)),
            "video-search" | "video_search" => Ok(Self::Route(Route::VideoSearch)),
            "video-subscriptions" | "video_subscriptions" => {
                Ok(Self::Route(Route::VideoSubscriptions))
            }
            "video-channel" | "video_channel" => Ok(Self::Route(Route::VideoChannel)),
            "video-library" | "video_library" => Ok(Self::Route(Route::VideoLibrary)),
            "video-player" | "video_player" => Ok(Self::Route(Route::VideoPlayer)),
            "video-settings" | "video_settings" => Ok(Self::Route(Route::VideoSettings)),
            "video-watch" | "video_watch" => Ok(Self::Route(Route::VideoWatch)),
            "video-comments" | "video_comments" => Ok(Self::Route(Route::VideoComments)),
            "video-summary" | "video_summary" => Ok(Self::Route(Route::VideoSummary)),
            "apps" => Ok(Self::Route(Route::Apps)),
            "store" => Ok(Self::Route(Route::Store)),
            "app-detail" | "app_detail" => Ok(Self::Route(Route::AppDetail)),
            "shopping-list" | "shopping_list" => Ok(Self::Route(Route::ShoppingList)),
            "converter" => Ok(Self::Route(Route::Converter)),
            "message" => Ok(Self::Route(Route::Message)),
            "offline" => Ok(Self::Route(Route::Offline)),
            "setup" => Ok(Self::Route(Route::Setup)),
            "settings-wifi" | "settings_wifi" => Ok(Self::Route(Route::SettingsWifi)),
            "settings-sound" | "settings_sound" => Ok(Self::Route(Route::SettingsSound)),
            "settings-display" | "settings_display" => Ok(Self::Route(Route::SettingsDisplay)),
            "settings-voice" | "settings_voice" => Ok(Self::Route(Route::SettingsVoice)),
            "settings-privacy" | "settings_privacy" => Ok(Self::Route(Route::SettingsPrivacy)),
            "settings-accounts" | "settings_accounts" => Ok(Self::Route(Route::SettingsAccounts)),
            "settings-video" | "settings_video" => Ok(Self::Route(Route::SettingsVideo)),
            "settings-about" | "settings_about" => Ok(Self::Route(Route::SettingsAbout)),
            other => Err(format!("invalid --screenshot target: {other:?}")),
        }
    }
}

/// Startup configuration parsed from CLI arguments.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub lang: Lang,
    pub dark: bool,
    pub reduced_motion: bool,
    /// Start the demo player with a track, so the Now Bar, the quick menu's
    /// card and the ambient screen have something to show on the Mac (the Pi
    /// gets its track from a real player over MPRIS).
    pub fake_media: bool,
    pub screenshot: Option<(ScreenshotTarget, PathBuf)>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            lang: Lang::Uk,
            dark: true,
            reduced_motion: false,
            fake_media: false,
            screenshot: None,
        }
    }
}

impl Options {
    pub fn parse<I>(args: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = String>,
    {
        let mut opt = Self::default();
        let mut it = args.into_iter();
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "--lang" => match it.next().as_deref() {
                    Some("uk") => opt.lang = Lang::Uk,
                    Some("en") => opt.lang = Lang::En,
                    other => return Err(format!("invalid --lang: {other:?} (expected uk|en)")),
                },
                "--mode" => match it.next().as_deref() {
                    Some("dark") => opt.dark = true,
                    Some("light") => opt.dark = false,
                    other => {
                        return Err(format!("invalid --mode: {other:?} (expected dark|light)"));
                    }
                },
                "--reduced-motion" => opt.reduced_motion = true,
                "--fake-media" => opt.fake_media = true,
                "--screenshot" => {
                    let target_arg = it.next().ok_or_else(|| {
                        "missing <route-slug|home|face> after --screenshot".to_owned()
                    })?;
                    let target = ScreenshotTarget::parse(&target_arg)?;
                    let out_arg = it.next().ok_or_else(|| {
                        "missing <out.png> after --screenshot <target>".to_owned()
                    })?;
                    opt.screenshot = Some((target, PathBuf::from(out_arg)));
                }
                "--help" | "-h" => {
                    return Err(
                        "usage: device-shell [--lang uk|en] [--mode dark|light] [--reduced-motion] [--screenshot <route-slug|home|face> <out.png>]"
                            .to_owned(),
                    );
                }
                other => return Err(format!("unknown argument: {other}")),
            }
        }
        Ok(opt)
    }
}

/// Keeps all `slint::Timer` instances alive for the lifetime of `AppWindow`.
pub struct AppHandle {
    _timers: Rc<Timers>,
    _youtube: crate::youtube::YoutubeHandle,
}

struct Timers {
    spring: Timer,
    clock_align: Timer,
    clock: Timer,
    blink_wait: Timer,
    blink_open: Timer,
    level: Timer,
    idle: Timer,
    ambient: Timer,
}

impl Timers {
    fn new() -> Self {
        Self {
            spring: Timer::default(),
            clock_align: Timer::default(),
            clock: Timer::default(),
            blink_wait: Timer::default(),
            blink_open: Timer::default(),
            level: Timer::default(),
            idle: Timer::default(),
            ambient: Timer::default(),
        }
    }
}

/// The universal player (`src/media`): every source merged into one track,
/// copied into the `Media` global the UI reads.
///
/// The sources are our Music app, the demo player (the Mac's stand-in for a
/// real MPRIS player), and on the Pi every MPRIS player on the session bus.
/// The cover's colours and its file image are computed once per track, never
/// per frame.
pub struct AppMedia {
    hub: Rc<RefCell<Hub>>,
    demo: Rc<RefCell<MockSource>>,
    /// What `Media.tint-*` and `Media.art` currently show.
    paint: RefCell<MediaPaint>,
    /// The mode the cover's colours are deepened for. Light mode lifts the
    /// same hues (the ambient screen paints the cover under a white scrim),
    /// dark mode keeps them deep enough for white type.
    dark: bool,
}

struct MediaPaint {
    cover: Cover,
    palette: Palette,
    image: Option<slint::Image>,
    live_image: Option<slint::Image>,
}

impl AppMedia {
    fn new(ui: &AppWindow, opt: &Options) -> Self {
        let demo = Rc::new(RefCell::new(MockSource::new()));
        #[cfg_attr(not(any(target_os = "linux", feature = "mpris")), allow(unused_mut))]
        let mut sources: Vec<Box<dyn MediaSource>> = Vec::from([
            Box::new(InternalSource::new(ui.as_weak())) as Box<dyn MediaSource>,
            Box::new(SharedMock(Rc::clone(&demo))),
        ]);
        #[cfg(any(target_os = "linux", feature = "mpris"))]
        sources.push(Box::new(crate::media::mpris::MprisSource::new()));
        if opt.fake_media {
            demo.borrow_mut().seed(Instant::now());
        }
        let media = Self {
            hub: Rc::new(RefCell::new(Hub::new(sources))),
            demo,
            paint: RefCell::new(MediaPaint {
                cover: Cover::None,
                palette: palette::deepen(palette::NEUTRAL, opt.dark),
                image: None,
                live_image: None,
            }),
            dark: opt.dark,
        };
        media.sync(ui);
        media
    }

    /// Asks every player and copies the merged track into `Media`. Called
    /// once a second from the clock timer (no extra wake-up) and right after
    /// every transport command, so a button feels immediate.
    pub fn sync(&self, ui: &AppWindow) {
        let current = {
            let mut hub = self.hub.borrow_mut();
            hub.poll(Instant::now());
            hub.current().cloned()
        };
        let media = ui.global::<Media<'_>>();
        let Some(np) = current else {
            media.set_present(false);
            media.set_playing(false);
            return;
        };
        let music = ui.global::<crate::MusicState<'_>>();
        let live_image = if np.origin == media::Origin::Music
            && music.get_yt_source()
            && music.get_has_current_cover()
        {
            Some(music.get_current_cover())
        } else {
            None
        };

        let mut paint = self.paint.borrow_mut();
        if !np.cover.same_art(&paint.cover) || live_image != paint.live_image {
            // Once per track: decode the cover, take its colours, and load
            // the file an MPRIS player named (Slint cannot fetch a URL).
            paint.palette =
                if let Some(pixels) = live_image.as_ref().and_then(slint::Image::to_rgba8) {
                    palette::from_pixels(
                        pixels.width(),
                        pixels.height(),
                        pixels.as_bytes(),
                        self.dark,
                    )
                } else {
                    palette::of(&np.cover, self.dark)
                };
            paint.image = live_image.clone().or_else(|| match &np.cover {
                Cover::File(path) => slint::Image::load_from_path(path).ok(),
                _ => None,
            });
            paint.live_image = live_image;
            paint.cover = np.cover.clone();
            let [a, b, c] = paint.palette.colors;
            media.set_tint_a(a);
            media.set_tint_b(b);
            media.set_tint_c(c);
            if let Some(image) = &paint.image {
                media.set_art(image.clone());
            }
            media.set_has_art(paint.image.is_some());
        }

        media.set_cover_id(match np.cover {
            Cover::Bundled(id) => i32::from(id),
            Cover::None | Cover::File(_) => 0,
        });
        media.set_present(true);
        media.set_playing(np.playing);
        media.set_title(np.title.as_str().into());
        media.set_artist(np.artist.as_str().into());
        media.set_album(np.album.as_str().into());
        media.set_app(np.app.as_str().into());
        media.set_position(np.position.as_secs_f32());
        media.set_duration(np.duration.as_secs_f32());
        media.set_lyrics_id(i32::from(np.lyrics));
    }

    pub fn play_pause(&self, ui: &AppWindow) {
        self.hub.borrow_mut().play_pause();
        self.sync(ui);
    }

    pub fn next(&self, ui: &AppWindow) {
        self.hub.borrow_mut().next();
        self.sync(ui);
    }

    pub fn previous(&self, ui: &AppWindow) {
        self.hub.borrow_mut().previous();
        self.sync(ui);
    }

    pub fn seek(&self, ui: &AppWindow, progress: f32) {
        self.hub.borrow_mut().seek(progress);
        self.sync(ui);
    }

    /// End the session: the bar, the card and the ambient go back to
    /// showing nothing until a player starts again.
    pub fn stop(&self, ui: &AppWindow) {
        self.hub.borrow_mut().stop();
        self.sync(ui);
    }

    /// Cycle the device's audio output (the quick menu's card shows its
    /// name). The players that own one (MPRIS) are told first.
    pub fn cycle_output(&self, ui: &AppWindow) {
        let state = ui.global::<crate::SettingsState<'_>>();
        let next = (state.get_output_idx() + 1).rem_euclid(OUTPUTS);
        state.set_output_idx(next);
        if let Some(idx) = self.hub.borrow_mut().cycle_output() {
            state.set_output_idx(idx.rem_euclid(OUTPUTS));
        }
    }

    /// The drive's `media play "Title" "Artist"`: starts the demo player.
    pub fn play_demo(&self, ui: &AppWindow, title: &str, artist: &str) {
        self.demo.borrow_mut().play(title, artist, Instant::now());
        self.sync(ui);
    }
}

/// Shows the ambient screen now, as the idle timer would (`--screenshot
/// ambient` and the drive's `ambient` command, so it can be captured at once).
pub fn show_ambient(ui: &AppWindow) {
    ui.global::<Chrome<'_>>().set_ambient(true);
}

/// Leaves the ambient screen (`Chrome.ambient` false, which the screen
/// animates out); the caller then restarts the idle timers.
fn hide_ambient(ui: &AppWindow, timers: &Rc<Timers>) {
    ui.global::<Chrome<'_>>().set_ambient(false);
    timers.ambient.stop();
}

struct Xorshift64(u64);

impl Xorshift64 {
    fn from_time() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1, |d| u64::from(d.subsec_nanos()));
        Self(nanos | 1)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

struct AppState {
    nav: Nav,
    face_state: FaceState,
    route: Route,
    /// The screen under `route` during a swap (Shell.under).
    under: Route,
    /// Screens to go back to, most recent last.
    stack: Vec<Route>,
    /// Bounded MRU survives Home/back; unlike `stack`, it is not navigation state.
    recents: Vec<Route>,
    level: f32,
    level_walk: f32,
    last_clock: Option<ClockParts>,
    lang: Lang,
    epoch: Instant,
    last_spring_tick: Instant,
    rng: Xorshift64,
    /// A finger is down right now. The idle-return timer must not fire under
    /// a held finger (a long slider drag or a wheel hold is still "touching").
    pressed: bool,
}

impl AppState {
    fn new(lang: Lang) -> Self {
        let now = Instant::now();
        Self {
            nav: Nav::new(),
            face_state: FaceState::Idle,
            route: Route::None,
            under: Route::None,
            stack: Vec::new(),
            recents: Vec::new(),
            level: 0.0,
            level_walk: 0.0,
            last_clock: None,
            lang,
            epoch: now,
            last_spring_tick: now,
            rng: Xorshift64::from_time(),
            pressed: false,
        }
    }

    fn is_away_from_home(&self) -> bool {
        self.nav.page != 0 || self.nav.route_open
    }

    fn sync_history(&mut self) {
        self.nav.has_history = !self.stack.is_empty();
    }

    fn remember_route(&mut self, route: Route) {
        // These are destinations, not resumable apps. Never offer setup, transient
        // errors/messages, or the drawer itself as recent-app cards.
        if matches!(
            route,
            Route::None | Route::Apps | Route::Setup | Route::Message | Route::Offline
        ) {
            return;
        }
        // Keep related subpages as a single app, resuming its most recent route.
        let family = |r| match r {
            Route::Music
            | Route::NowPlaying
            | Route::Album
            | Route::Queue
            | Route::Lyrics
            | Route::MusicSearch => Route::Music,
            Route::VideoHome
            | Route::VideoSearch
            | Route::VideoSubscriptions
            | Route::VideoChannel
            | Route::VideoLibrary
            | Route::VideoPlayer
            | Route::VideoSettings
            | Route::VideoWatch
            | Route::VideoComments
            | Route::VideoSummary => Route::VideoHome,
            Route::SettingsWifi
            | Route::SettingsSound
            | Route::SettingsDisplay
            | Route::SettingsVoice
            | Route::SettingsPrivacy
            | Route::SettingsAccounts
            | Route::SettingsVideo
            | Route::SettingsAbout => Route::SettingsWifi,
            Route::AppDetail => Route::Store,
            _ => r,
        };
        self.recents.retain(|r| family(*r) != family(route));
        self.recents.insert(0, route);
        self.recents.truncate(4);
    }

    /// Ends a swap that is still running, as if it had settled.
    fn settle_swap_now(&mut self) {
        if !self.nav.swapping() {
            return;
        }
        let pops = self.nav.swap_pops();
        self.nav.finish_swap();
        self.apply(Effect::SwapDone { popped: pops });
    }

    /// State changes for the effects that come out of `Nav`.
    fn apply(&mut self, effect: Effect) {
        match effect {
            Effect::RouteClosed => {
                self.route = Route::None;
                self.under = Route::None;
                self.stack.clear();
            }
            Effect::PopStarted => {
                self.under = self.stack.last().copied().unwrap_or(Route::None);
            }
            Effect::SwapDone { popped: true } => {
                if let Some(prev) = self.stack.pop() {
                    self.route = prev;
                    self.remember_route(prev);
                }
                self.under = Route::None;
            }
            Effect::SwapDone { popped: false } => self.under = Route::None,
            Effect::None
            | Effect::Tap { .. }
            | Effect::Page(_)
            | Effect::LongPress { .. }
            | Effect::HomeSwipe
            | Effect::DismissOverlay
            | Effect::Drag { .. } => {}
        }
        self.sync_history();
    }

    /// Open `route`: from Home the sheet slides in; over another screen the
    /// new one pushes in on top and the old one is remembered for back.
    /// `Route::None` goes Home and forgets the history.
    fn navigate(&mut self, route: Route) {
        self.settle_swap_now();
        self.remember_route(route);
        if route == Route::None {
            self.stack.clear();
            self.nav.close_route();
        } else if !self.nav.route_open || self.nav.closing() {
            self.stack.clear();
            self.route = route;
            self.nav.open_route();
        } else if route != self.route {
            self.stack.retain(|r| *r != route);
            self.stack.push(self.route);
            if self.stack.len() > STACK_MAX {
                self.stack.remove(0);
            }
            self.under = self.route;
            self.route = route;
            self.nav.swap_forward();
        }
        self.sync_history();
    }

    /// Back: to the previous screen if there is one, else Home.
    fn back(&mut self) {
        self.settle_swap_now();
        if let Some(prev) = self.stack.last().copied() {
            self.under = prev;
            self.nav.swap_back();
        } else {
            self.nav.close_route();
        }
    }
}

/// Writes every navigation value Slint shows. Cheap: Slint ignores sets
/// that do not change a value.
fn sync_ui(ui: &AppWindow, st: &AppState) {
    ui.set_page_x(st.nav.page_x());
    ui.set_push_x(st.nav.push_x());
    let shell = ui.global::<Shell<'_>>();
    shell.set_page_vel(st.nav.pager.vel);
    shell.set_swap_x(st.nav.swap_x());
    shell.set_route(st.route);
    shell.set_under(st.under);
    let recents = ui.global::<crate::RecentApps<'_>>();
    use slint::Model;
    if !recents.get_routes().iter().eq(st.recents.iter().copied()) {
        recents.set_routes(ModelRc::new(VecModel::from(st.recents.clone())));
    }
}

/// Synthetic mic envelope (PLAN §4.2) until real audio DSP replaces it.
fn synthetic_level(t: f32, walk: &mut f32, rng: &mut Xorshift64) -> f32 {
    let step = ((rng.next_u64() % 201) as f32 / 100.0 - 1.0) * 0.04;
    *walk = (*walk * 0.9 + step).clamp(-0.15, 0.15);
    let wave = 0.45 + 0.35 * (t * TAU * 0.7).sin() * (t * TAU * 0.13).sin();
    (wave + *walk).clamp(0.0, 1.0)
}

fn apply_clock(ui: &AppWindow, state: &mut AppState) -> Duration {
    let (parts, delay) = clock::current(state.lang);
    if state.last_clock.as_ref() != Some(&parts) {
        let home = ui.global::<HomeData<'_>>();
        home.set_h0(SharedString::from(parts.h0));
        home.set_h1(SharedString::from(parts.h1));
        home.set_m0(SharedString::from(parts.m0));
        home.set_m1(SharedString::from(parts.m1));
        home.set_date_line(SharedString::from(parts.date_line.as_str()));
        // The launcher's analog clock and the day widget need numbers, not
        // digits: an angle cannot be read out of "14".
        home.set_hour(parts.hour);
        home.set_minute(parts.minute);
        home.set_second(parts.second);
        state.last_clock = Some(parts);
    }
    delay
}

/// Starts the ~60 Hz spring timer when a spring needs stepping, and stops it as
/// soon as both springs settle so idle CPU drops to 0%.
fn sync_spring_timer(
    ui_weak: &Weak<AppWindow>,
    state: &Rc<RefCell<AppState>>,
    timers: &Rc<Timers>,
) {
    let animating = state.borrow().nav.animating();
    if animating && !timers.spring.running() {
        state.borrow_mut().last_spring_tick = Instant::now();
        let ui_weak = ui_weak.clone();
        let state_rc = Rc::clone(state);
        let timers_weak = Rc::downgrade(timers);
        timers
            .spring
            .start(TimerMode::Repeated, SPRING_INTERVAL, move || {
                let Some(ui) = ui_weak.upgrade() else { return };
                let (effect, still_animating, away) = {
                    let mut st = state_rc.borrow_mut();
                    let now = Instant::now();
                    let dt = (now - st.last_spring_tick).as_secs_f32();
                    st.last_spring_tick = now;
                    let effect = st.nav.tick(dt);
                    st.apply(effect);
                    sync_ui(&ui, &st);
                    (effect, st.nav.animating(), st.is_away_from_home())
                };
                if effect == Effect::RouteClosed
                    && !away
                    && let Some(t) = timers_weak.upgrade()
                {
                    t.idle.stop();
                }
                if !still_animating && let Some(t) = timers_weak.upgrade() {
                    t.spring.stop();
                }
            });
    } else if !animating && timers.spring.running() {
        timers.spring.stop();
    }
}

/// Starts the synthetic level timer when the face needs it; the timer stops
/// itself once the face is quiet and the level is back at 0.
fn sync_level_timer(ui_weak: &Weak<AppWindow>, state: &Rc<RefCell<AppState>>, timers: &Rc<Timers>) {
    let live = matches!(
        state.borrow().face_state,
        FaceState::Listening | FaceState::Speaking
    );
    if !live || timers.level.running() {
        return;
    }
    let ui_weak = ui_weak.clone();
    let state_rc = Rc::clone(state);
    let timers_weak = Rc::downgrade(timers);
    timers
        .level
        .start(TimerMode::Repeated, LEVEL_INTERVAL, move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let (next_level, done) = {
                let mut st = state_rc.borrow_mut();
                if matches!(st.face_state, FaceState::Listening | FaceState::Speaking) {
                    let t = st.epoch.elapsed().as_secs_f32();
                    let mut walk = st.level_walk;
                    let lvl = synthetic_level(t, &mut walk, &mut st.rng);
                    st.level_walk = walk;
                    st.level = lvl;
                    (Some(lvl), false)
                } else if st.level != 0.0 {
                    st.level = 0.0;
                    (Some(0.0), true)
                } else {
                    (None, true)
                }
            };
            if let Some(lvl) = next_level {
                ui.global::<Shell<'_>>().set_level(lvl);
            }
            if done && let Some(t) = timers_weak.upgrade() {
                t.level.stop();
            }
        });
}

/// True while the current screen must not be kicked Home by the idle timer.
/// Screens that a person leaves open on purpose: the night clock, timers and
/// alarms (including their ringing overlays), a playing video, and anything
/// while a finger is still down. Settings is handled by the timer restart on
/// every pointer event (30 s of real inactivity, never mid-drag).
fn idle_hold(st: &AppState, ui: &AppWindow) -> bool {
    if st.pressed
        || ui.global::<crate::Launcher<'_>>().get_editing()
        || ui.global::<crate::Controls<'_>>().get_editing()
        || ui.global::<crate::Controls<'_>>().get_interacting()
        || ui.global::<Chrome<'_>>().get_quick_open()
        || ui.global::<Chrome<'_>>().get_rail_open()
    {
        return true;
    }
    let dev = ui.global::<Device<'_>>();
    if dev.get_timer_ringing() || dev.get_alarm_ringing() {
        return true;
    }
    match st.route {
        Route::NightClock | Route::Timers | Route::Alarm => true,
        Route::VideoPlayer => ui.global::<VideoState<'_>>().get_playing(),
        _ => false,
    }
}

fn schedule_ambient(ui_weak: &Weak<AppWindow>, state: &Rc<RefCell<AppState>>, timers: &Rc<Timers>) {
    let ui_weak = ui_weak.clone();
    let state_weak = Rc::downgrade(state);
    timers
        .ambient
        .start(TimerMode::SingleShot, AMBIENT_TIMEOUT, move || {
            if let (Some(ui), Some(state)) = (ui_weak.upgrade(), state_weak.upgrade()) {
                if !idle_hold(&state.borrow(), &ui) {
                    show_ambient(&ui);
                }
            }
        });
}

/// Restarts the 30 s idle-return timer whenever the user is off the Home screen.
fn refresh_idle_timer(
    ui_weak: &Weak<AppWindow>,
    state: &Rc<RefCell<AppState>>,
    timers: &Rc<Timers>,
) {
    timers.ambient.stop();
    let hold = ui_weak
        .upgrade()
        .is_some_and(|ui| idle_hold(&state.borrow(), &ui));
    if hold {
        timers.idle.stop();
        return;
    }
    if !state.borrow().is_away_from_home() {
        timers.idle.stop();
        schedule_ambient(ui_weak, state, timers);
        return;
    }
    let ui_weak_cb = ui_weak.clone();
    let state_rc = Rc::clone(state);
    let timers_weak = Rc::downgrade(timers);
    timers
        .idle
        .start(TimerMode::SingleShot, IDLE_TIMEOUT, move || {
            let Some(ui) = ui_weak_cb.upgrade() else {
                return;
            };
            // The state may have changed without a pointer event (a video
            // started playing, an alarm began ringing): re-check before
            // throwing the screen away.
            if idle_hold(&state_rc.borrow(), &ui) {
                return;
            }
            {
                let mut st = state_rc.borrow_mut();
                if st.nav.route_open {
                    st.navigate(Route::None);
                }
                if st.nav.page != 0 {
                    st.nav.go_to_page(0);
                }
                st.face_state = FaceState::Idle;
                st.level = 0.0;
            }
            let shell = ui.global::<Shell<'_>>();
            shell.set_face_state(FaceState::Idle);
            shell.set_level(0.0);
            let Some(t) = timers_weak.upgrade() else {
                return;
            };
            sync_spring_timer(&ui_weak_cb, &state_rc, &t);
            schedule_ambient(&ui_weak_cb, &state_rc, &t);
            if ui.get_redesign_enabled() {
                ui.invoke_redesign_home();
            }
        });
}

fn schedule_blink(ui_weak: &Weak<AppWindow>, state: &Rc<RefCell<AppState>>, timers: &Rc<Timers>) {
    let wait_ms = 3000 + (state.borrow_mut().rng.next_u64() % 4001);
    let ui_weak_cb = ui_weak.clone();
    let state_rc = Rc::clone(state);
    let timers_weak = Rc::downgrade(timers);
    timers.blink_wait.start(
        TimerMode::SingleShot,
        Duration::from_millis(wait_ms),
        move || {
            let Some(ui) = ui_weak_cb.upgrade() else {
                return;
            };
            ui.global::<Shell<'_>>().set_eye_open(0.0);
            let Some(t) = timers_weak.upgrade() else {
                return;
            };
            let ui_open = ui_weak_cb.clone();
            t.blink_open.start(
                TimerMode::SingleShot,
                Duration::from_millis(BLINK_CLOSE_MS),
                move || {
                    if let Some(ui) = ui_open.upgrade() {
                        ui.global::<Shell<'_>>().set_eye_open(1.0);
                    }
                },
            );
            schedule_blink(&ui_weak_cb, &state_rc, &t);
        },
    );
}

/// Wires `AppWindow` callbacks, initial state, and background timers.
pub fn wire(ui: &AppWindow, opt: &Options) -> AppHandle {
    ui.global::<Theme<'_>>().set_dark(opt.dark);
    ui.set_reduced_motion(opt.reduced_motion);

    let state = Rc::new(RefCell::new(AppState::new(opt.lang)));
    state.borrow_mut().nav.set_width(ui.get_canvas_width());
    {
        let state = Rc::clone(&state);
        let weak = ui.as_weak();
        ui.on_viewport_changed(move |width| {
            let Some(ui) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.nav.set_width(width);
            sync_ui(&ui, &st);
        });
    }
    let timers = Rc::new(Timers::new());
    let youtube = crate::youtube::wire(ui);
    if opt.screenshot.is_none() {
        crate::weather::wire(ui);
    }
    let ui_weak = ui.as_weak();
    // The universal player, before any screen is shown, so the Now Bar and
    // the ambient screen have their track from the first frame.
    let app_media = Rc::new(AppMedia::new(ui, opt));

    // Initial UI state sync.
    let initial_delay = {
        let mut st = state.borrow_mut();
        if let Some((target, _)) = &opt.screenshot {
            match *target {
                ScreenshotTarget::Home | ScreenshotTarget::Rail => {}
                ScreenshotTarget::Ambient => show_ambient(ui),
                ScreenshotTarget::Swap => {
                    st.route = Route::Music;
                    st.nav.open_route();
                    st.nav.push.pos = 0.0;
                }
                ScreenshotTarget::Face(face) => {
                    st.nav.go_to_page(1);
                    st.nav.pager.pos = st.nav.pager.target;
                    st.face_state = face;
                }
                ScreenshotTarget::Route(route) => {
                    st.route = route;
                    st.nav.open_route();
                    st.nav.push.pos = 0.0;
                }
            }
        }
        sync_ui(ui, &st);
        let shell = ui.global::<Shell<'_>>();
        shell.set_face_state(st.face_state);
        shell.set_eye_open(1.0);
        shell.set_level(0.0);
        apply_clock(ui, &mut st)
    };

    // 1. Pointer events -> gesture.rs -> nav.rs -> Slint positions & taps.
    {
        let ui_weak = ui_weak.clone();
        let state_rc = Rc::clone(&state);
        let timers_rc = Rc::clone(&timers);
        ui.on_pointer(move |kind, x, y| {
            let Some(ui) = ui_weak.upgrade() else { return };
            // The editor owns drags while open; never feed those samples to
            // the Home/Face pager or a carousel swipe becomes navigation.
            if ui.global::<crate::Launcher<'_>>().get_editing()
                && ui.global::<Shell<'_>>().get_route() == Route::None
                && ui.get_page_x().abs() < 1.0
            {
                ui.invoke_edit_pointer(kind, x, y);
                return;
            }
            let (effect, face_state, level) = {
                let mut st = state_rc.borrow_mut();
                let t = st.epoch.elapsed().as_secs_f64();
                let ev = match kind {
                    0 => Ev::Down(x, y, t),
                    1 => Ev::Move(x, y, t),
                    2 => Ev::Up(x, y, t),
                    _ => Ev::Cancel,
                };
                match kind {
                    0 => st.pressed = true,
                    2 | 3 => st.pressed = false,
                    _ => {}
                }
                if kind == 0 {
                    st.nav.overlay_open = ui.invoke_has_overlay();
                    st.nav.home_clock_drag = ui.invoke_home_clock_hit(x, y);
                    st.nav.home_widget_drag = ui.invoke_home_widget_row_hit(x, y);
                }
                let effect = st.nav.pointer(ev);
                st.apply(effect);
                if let Effect::Page(page) = effect {
                    if page == 1 && st.face_state == FaceState::Idle {
                        st.face_state = FaceState::Listening;
                    } else if page == 0 {
                        st.face_state = FaceState::Idle;
                        st.level = 0.0;
                    }
                }
                // The system edge gesture: a swipe up from the bottom edge
                // goes Home from anywhere (nav.rs EDGE_BOTTOM).
                match effect {
                    Effect::HomeSwipe => {
                        if st.nav.route_open {
                            st.navigate(Route::None);
                        }
                        if st.nav.page != 0 {
                            st.nav.go_to_page(0);
                        }
                        st.face_state = FaceState::Idle;
                        st.level = 0.0;
                    }
                    _ => {}
                }
                sync_ui(&ui, &st);
                (effect, st.face_state, st.level)
            };

            let shell = ui.global::<Shell<'_>>();
            shell.set_face_state(face_state);
            shell.set_level(level);

            refresh_idle_timer(&ui_weak, &state_rc, &timers_rc);
            sync_spring_timer(&ui_weak, &state_rc, &timers_rc);
            sync_level_timer(&ui_weak, &state_rc, &timers_rc);

            // Borrow must be dropped before invoke_tapped because Slint routes
            // taps synchronously back into open-face / navigate / cancel / back.
            if effect == Effect::DismissOverlay {
                ui.invoke_dismiss_overlay();
            }
            if let Effect::Tap { x, y } = effect {
                ui.invoke_tapped(x, y);
            }
            if let Effect::LongPress { x, y } = effect {
                ui.invoke_long_pressed(x, y);
            }
            if let Effect::Drag {
                phase,
                x0,
                y0,
                x,
                y,
            } = effect
            {
                ui.invoke_dragged(phase, x0, y0, x, y);
            }
        });
    }

    // Clearing the switcher does not alter the back stack or the active app.
    {
        let ui_weak = ui_weak.clone();
        let state_rc = Rc::clone(&state);
        ui.global::<crate::RecentApps<'_>>().on_clear(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state_rc.borrow_mut();
            st.recents.clear();
            sync_ui(&ui, &st);
        });
    }

    // 2. Screen callbacks -> nav.rs.
    {
        let ui_weak = ui_weak.clone();
        let state_rc = Rc::clone(&state);
        let timers_rc = Rc::clone(&timers);
        ui.on_open_face(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            {
                let mut st = state_rc.borrow_mut();
                st.nav.go_to_page(1);
                st.face_state = FaceState::Listening;
            }
            ui.global::<Shell<'_>>()
                .set_face_state(FaceState::Listening);
            refresh_idle_timer(&ui_weak, &state_rc, &timers_rc);
            sync_spring_timer(&ui_weak, &state_rc, &timers_rc);
            sync_level_timer(&ui_weak, &state_rc, &timers_rc);
        });
    }

    {
        let ui_weak = ui_weak.clone();
        let state_rc = Rc::clone(&state);
        let timers_rc = Rc::clone(&timers);
        ui.on_cancel(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            {
                let mut st = state_rc.borrow_mut();
                st.nav.go_to_page(0);
                st.face_state = FaceState::Idle;
                st.level = 0.0;
            }
            let shell = ui.global::<Shell<'_>>();
            shell.set_face_state(FaceState::Idle);
            shell.set_level(0.0);
            refresh_idle_timer(&ui_weak, &state_rc, &timers_rc);
            sync_spring_timer(&ui_weak, &state_rc, &timers_rc);
        });
    }

    {
        let ui_weak = ui_weak.clone();
        let state_rc = Rc::clone(&state);
        let timers_rc = Rc::clone(&timers);
        let navigate = move |route: Route| {
            let Some(ui) = ui_weak.upgrade() else { return };
            {
                let mut st = state_rc.borrow_mut();
                st.navigate(route);
                sync_ui(&ui, &st);
            }
            refresh_idle_timer(&ui_weak, &state_rc, &timers_rc);
            sync_spring_timer(&ui_weak, &state_rc, &timers_rc);
        };
        // Screens deep in the tree reach the same handler via the global.
        let nav2 = navigate.clone();
        ui.global::<Navigator<'_>>().on_go(nav2);
        ui.on_navigate(navigate);
    }

    {
        let ui_weak = ui_weak.clone();
        let state_rc = Rc::clone(&state);
        let timers_rc = Rc::clone(&timers);
        let back = move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            if ui.invoke_has_overlay() {
                ui.invoke_dismiss_overlay();
                return;
            }
            {
                let mut st = state_rc.borrow_mut();
                st.back();
                sync_ui(&ui, &st);
            }
            refresh_idle_timer(&ui_weak, &state_rc, &timers_rc);
            sync_spring_timer(&ui_weak, &state_rc, &timers_rc);
        };
        ui.global::<Navigator<'_>>().on_back(back.clone());
        ui.on_back(back);
    }

    // 3. The universal player: every transport button in the UI lands here
    // and goes to the source that owns the track (src/media).
    {
        let ui_weak = ui_weak.clone();
        let media_rc = Rc::clone(&app_media);
        let media = ui.global::<Media<'_>>();
        {
            let ui_weak = ui_weak.clone();
            let media_rc = Rc::clone(&media_rc);
            media.on_play_pause(move || {
                if let Some(ui) = ui_weak.upgrade() {
                    media_rc.play_pause(&ui);
                }
            });
        }
        {
            let ui_weak = ui_weak.clone();
            let media_rc = Rc::clone(&media_rc);
            media.on_next(move || {
                if let Some(ui) = ui_weak.upgrade() {
                    media_rc.next(&ui);
                }
            });
        }
        {
            let ui_weak = ui_weak.clone();
            let media_rc = Rc::clone(&media_rc);
            media.on_previous(move || {
                if let Some(ui) = ui_weak.upgrade() {
                    media_rc.previous(&ui);
                }
            });
        }
        {
            let ui_weak = ui_weak.clone();
            let media_rc = Rc::clone(&media_rc);
            media.on_seek(move |progress| {
                if let Some(ui) = ui_weak.upgrade() {
                    media_rc.seek(&ui, progress);
                }
            });
        }
        {
            let ui_weak = ui_weak.clone();
            let media_rc = Rc::clone(&media_rc);
            media.on_cycle_output(move || {
                if let Some(ui) = ui_weak.upgrade() {
                    media_rc.cycle_output(&ui);
                }
            });
        }
        {
            let ui_weak = ui_weak.clone();
            let media_rc = Rc::clone(&media_rc);
            media.on_session_stop(move || {
                if let Some(ui) = ui_weak.upgrade() {
                    media_rc.stop(&ui);
                }
            });
        }
        {
            let ui_weak = ui_weak.clone();
            let media_rc = Rc::clone(&media_rc);
            media.on_demo_play(move |title, artist| {
                if let Some(ui) = ui_weak.upgrade() {
                    media_rc.play_demo(&ui, &title, &artist);
                }
            });
        }
    }

    // The ambient screen was touched: it leaves, and the idle timers start
    // again from now (the screen underneath never moved).
    {
        let ui_weak = ui_weak.clone();
        let state_rc = Rc::clone(&state);
        let timers_rc = Rc::clone(&timers);
        ui.on_ambient_dismissed(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            hide_ambient(&ui, &timers_rc);
            refresh_idle_timer(&ui_weak, &state_rc, &timers_rc);
        });
    }

    // 4. 1 Hz clock timer phase-aligned to the whole second. The media
    // sources are asked from here too, so the poll costs no wake-up of its
    // own (the clock already wakes the app once a second).
    {
        let ui_weak_align = ui_weak.clone();
        let state_rc = Rc::clone(&state);
        let timers_weak = Rc::downgrade(&timers);
        let media_rc = Rc::clone(&app_media);
        timers
            .clock_align
            .start(TimerMode::SingleShot, initial_delay, move || {
                if let Some(ui) = ui_weak_align.upgrade() {
                    apply_clock(&ui, &mut state_rc.borrow_mut());
                    media_rc.sync(&ui);
                }
                let Some(t) = timers_weak.upgrade() else {
                    return;
                };
                let ui_tick = ui_weak_align.clone();
                let state_tick = Rc::clone(&state_rc);
                let media_tick = Rc::clone(&media_rc);
                t.clock.start(TimerMode::Repeated, media::POLL, move || {
                    if let Some(ui) = ui_tick.upgrade() {
                        apply_clock(&ui, &mut state_tick.borrow_mut());
                        media_tick.sync(&ui);
                    }
                });
            });
    }

    // 5. Blink timer (3-7 s random interval, 120 ms close).
    schedule_blink(&ui_weak, &state, &timers);

    // 4b. The launcher: load ~/.config/blink/launcher.json, the owner's
    // wallpaper, and wire Done / Cancel and the widget row's edits.
    crate::launcher::wire(ui);
    crate::controls::wire(ui);
    {
        let weak = ui_weak.clone();
        let state = Rc::clone(&state);
        let timers = Rc::clone(&timers);
        ui.global::<crate::Controls<'_>>().on_activity(move || {
            refresh_idle_timer(&weak, &state, &timers);
        });
    }

    // 5. 100 ms synthetic mic level: runs only while the face listens or
    // speaks (started by `sync_level_timer`), so idle Home wakes nobody.
    sync_level_timer(&ui_weak, &state, &timers);

    AppHandle {
        _timers: timers,
        _youtube: youtube,
    }
}

/// Captures the rendered window framebuffer and saves it as an RGBA PNG file.
pub(crate) fn save_window_snapshot(ui: &AppWindow, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
    }
    let buf = ui
        .window()
        .take_snapshot()
        .map_err(|e| format!("Window::take_snapshot failed: {e}"))?;
    let file =
        File::create(path).map_err(|e| format!("failed to create {}: {e}", path.display()))?;
    let writer = BufWriter::new(file);
    let mut encoder = png::Encoder::new(writer, buf.width(), buf.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut png_writer = encoder
        .write_header()
        .map_err(|e| format!("failed to write PNG header: {e}"))?;
    png_writer
        .write_image_data(buf.as_bytes())
        .map_err(|e| format!("failed to write PNG data: {e}"))?;
    Ok(())
}

/// Waits ~600 ms for animations to settle, snapshots the window to `path`, and
/// quits the Slint event loop.
pub fn schedule_screenshot(
    ui: &AppWindow,
    target: ScreenshotTarget,
    path: PathBuf,
    result: Rc<RefCell<Option<Result<(), String>>>>,
) -> Timer {
    let ui_weak = ui.as_weak();
    let timer = Timer::default();
    // The swap target is scheduled by main.rs right after it navigates, and
    // captured ~90 ms in, while both screens are on the canvas.
    let delay = if target == ScreenshotTarget::Swap {
        Duration::from_millis(90)
    } else {
        SCREENSHOT_DELAY
    };
    timer.start(TimerMode::SingleShot, delay, move || {
        let outcome = match ui_weak.upgrade() {
            Some(ui) => save_window_snapshot(&ui, &path),
            None => Err("AppWindow dropped before screenshot timer fired".to_owned()),
        };
        *result.borrow_mut() = Some(outcome);
        let _ = slint::quit_event_loop();
    });
    timer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xorshift_cycles_and_stays_in_blink_range() {
        let mut rng = Xorshift64(0x1234_5678_9abc_def1);
        let mut prev = rng.next_u64();
        for _ in 0..100 {
            let v = rng.next_u64();
            assert_ne!(v, 0);
            assert_ne!(v, prev);
            let ms = 3000 + (v % 4001);
            assert!((3000..=7000).contains(&ms));
            prev = v;
        }
    }

    #[test]
    fn synthetic_level_stays_clamped() {
        let mut rng = Xorshift64(42);
        let mut walk = 0.0;
        for i in 0..200 {
            let lvl = synthetic_level(i as f32 * 0.1, &mut walk, &mut rng);
            assert!((0.0..=1.0).contains(&lvl), "lvl = {lvl}");
        }
    }

    #[test]
    fn options_parse_defaults_and_flags() {
        assert_eq!(
            Options::parse(Vec::<String>::new()).unwrap(),
            Options::default()
        );
        let parsed = Options::parse(
            [
                "--lang",
                "en",
                "--mode",
                "light",
                "--reduced-motion",
                "--screenshot",
                "night-clock",
                "out.png",
            ]
            .into_iter()
            .map(str::to_owned),
        )
        .unwrap();
        assert_eq!(
            parsed,
            Options {
                lang: Lang::En,
                dark: false,
                reduced_motion: true,
                fake_media: false,
                screenshot: Some((
                    ScreenshotTarget::Route(Route::NightClock),
                    PathBuf::from("out.png"),
                )),
            }
        );
    }
}
