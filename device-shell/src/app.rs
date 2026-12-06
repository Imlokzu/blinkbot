//! Application state, callbacks, and timers bridging `AppWindow` to `nav.rs`.

use std::cell::RefCell;
use std::f32::consts::TAU;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use slint::{ComponentHandle, SharedString, Timer, TimerMode, Weak};

use crate::clock::{self, ClockParts, Lang};
use crate::gesture::Ev;
use crate::nav::{Effect, Nav};
use crate::{AppWindow, Device, FaceState, HomeData, Navigator, Route, Shell, Theme, VideoState};

const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
/// Springs are stepped at 8 ms, faster than the display: each step uses the
/// real elapsed time, so a value written just before a frame is never more
/// than 8 ms stale, which removes the beat between a 16 ms timer and vsync.
const SPRING_INTERVAL: Duration = Duration::from_millis(8);
/// Remembered screens for back; older ones are forgotten.
const STACK_MAX: usize = 8;
const LEVEL_INTERVAL: Duration = Duration::from_millis(100);
const BLINK_CLOSE_MS: u64 = 120;
const SCREENSHOT_DELAY: Duration = Duration::from_millis(600);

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
}

impl ScreenshotTarget {
    fn parse(s: &str) -> Result<Self, String> {
        match s {
            "home" => Ok(Self::Home),
            "rail" => Ok(Self::Rail),
            "swap" => Ok(Self::Swap),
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
            "video-shorts" | "video_shorts" => Ok(Self::Route(Route::VideoShorts)),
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
    pub screenshot: Option<(ScreenshotTarget, PathBuf)>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            lang: Lang::Uk,
            dark: true,
            reduced_motion: false,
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
}

struct Timers {
    spring: Timer,
    clock_align: Timer,
    clock: Timer,
    blink_wait: Timer,
    blink_open: Timer,
    level: Timer,
    idle: Timer,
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
        }
    }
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
                }
                self.under = Route::None;
            }
            Effect::SwapDone { popped: false } => self.under = Route::None,
            Effect::None | Effect::Tap { .. } | Effect::Page(_) | Effect::LongPress { .. }
            | Effect::HomeSwipe | Effect::Drag { .. } => {}
        }
        self.sync_history();
    }

    /// Open `route`: from Home the sheet slides in; over another screen the
    /// new one pushes in on top and the old one is remembered for back.
    /// `Route::None` goes Home and forgets the history.
    fn navigate(&mut self, route: Route) {
        self.settle_swap_now();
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
    if st.pressed {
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

/// Restarts the 30 s idle-return timer whenever the user is off the Home screen.
fn refresh_idle_timer(
    ui_weak: &Weak<AppWindow>,
    state: &Rc<RefCell<AppState>>,
    timers: &Rc<Timers>,
) {
    let hold = ui_weak
        .upgrade()
        .is_some_and(|ui| idle_hold(&state.borrow(), &ui));
    if !state.borrow().is_away_from_home() || hold {
        timers.idle.stop();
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
            if let Some(t) = timers_weak.upgrade() {
                sync_spring_timer(&ui_weak_cb, &state_rc, &t);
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
    let timers = Rc::new(Timers::new());
    let ui_weak = ui.as_weak();

    // Initial UI state sync.
    let initial_delay = {
        let mut st = state.borrow_mut();
        if let Some((target, _)) = &opt.screenshot {
            match *target {
                ScreenshotTarget::Home | ScreenshotTarget::Rail => {}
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
            if let Effect::Tap { x, y } = effect {
                ui.invoke_tapped(x, y);
            }
            if let Effect::LongPress { x, y } = effect {
                ui.invoke_long_pressed(x, y);
            }
            if let Effect::Drag { phase, x0, y0, x, y } = effect {
                ui.invoke_dragged(phase, x0, y0, x, y);
            }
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

    // 3. 1 Hz clock timer phase-aligned to the whole second.
    {
        let ui_weak_align = ui_weak.clone();
        let state_rc = Rc::clone(&state);
        let timers_weak = Rc::downgrade(&timers);
        timers
            .clock_align
            .start(TimerMode::SingleShot, initial_delay, move || {
                if let Some(ui) = ui_weak_align.upgrade() {
                    apply_clock(&ui, &mut state_rc.borrow_mut());
                }
                let Some(t) = timers_weak.upgrade() else {
                    return;
                };
                let ui_tick = ui_weak_align.clone();
                let state_tick = Rc::clone(&state_rc);
                t.clock
                    .start(TimerMode::Repeated, Duration::from_secs(1), move || {
                        if let Some(ui) = ui_tick.upgrade() {
                            apply_clock(&ui, &mut state_tick.borrow_mut());
                        }
                    });
            });
    }

    // 4. Blink timer (3-7 s random interval, 120 ms close).
    schedule_blink(&ui_weak, &state, &timers);

    // 4b. The launcher: load ~/.config/blink/launcher.json, the owner's
    // wallpaper, and wire Done / Cancel and the widget row's edits.
    crate::launcher::wire(ui);

    // 5. 100 ms synthetic mic level: runs only while the face listens or
    // speaks (started by `sync_level_timer`), so idle Home wakes nobody.
    sync_level_timer(&ui_weak, &state, &timers);

    AppHandle { _timers: timers }
}

/// Captures the rendered window framebuffer and saves it as an RGBA PNG file.
fn save_window_snapshot(ui: &AppWindow, path: &Path) -> Result<(), String> {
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
                screenshot: Some((
                    ScreenshotTarget::Route(Route::NightClock),
                    PathBuf::from("out.png"),
                )),
            }
        );
    }
}
