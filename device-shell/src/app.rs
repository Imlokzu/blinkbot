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
use crate::{AppWindow, FaceState, HomeData, Route, Shell, Theme};

const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const SPRING_INTERVAL: Duration = Duration::from_millis(16);
const LEVEL_INTERVAL: Duration = Duration::from_millis(100);
const BLINK_CLOSE_MS: u64 = 120;
const SCREENSHOT_DELAY: Duration = Duration::from_millis(600);

/// Page or route targeted by `--screenshot`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScreenshotTarget {
    Home,
    Face(FaceState),
    Route(Route),
}

impl ScreenshotTarget {
    fn parse(s: &str) -> Result<Self, String> {
        match s {
            "home" => Ok(Self::Home),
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
            "video-subscriptions" | "video_subscriptions" => Ok(Self::Route(Route::VideoSubscriptions)),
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
                    other => return Err(format!("invalid --mode: {other:?} (expected dark|light)")),
                },
                "--reduced-motion" => opt.reduced_motion = true,
                "--screenshot" => {
                    let target_arg = it
                        .next()
                        .ok_or_else(|| "missing <route-slug|home|face> after --screenshot".to_owned())?;
                    let target = ScreenshotTarget::parse(&target_arg)?;
                    let out_arg = it
                        .next()
                        .ok_or_else(|| "missing <out.png> after --screenshot <target>".to_owned())?;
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
    level: f32,
    level_walk: f32,
    last_clock: Option<ClockParts>,
    lang: Lang,
    epoch: Instant,
    last_spring_tick: Instant,
    rng: Xorshift64,
}

impl AppState {
    fn new(lang: Lang) -> Self {
        let now = Instant::now();
        Self {
            nav: Nav::new(),
            face_state: FaceState::Idle,
            route: Route::None,
            level: 0.0,
            level_walk: 0.0,
            last_clock: None,
            lang,
            epoch: now,
            last_spring_tick: now,
            rng: Xorshift64::from_time(),
        }
    }

    fn is_away_from_home(&self) -> bool {
        self.nav.page != 0 || self.nav.route_open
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
                let (effect, still_animating, away, page_x, push_x, page_vel) = {
                    let mut st = state_rc.borrow_mut();
                    let now = Instant::now();
                    let dt = (now - st.last_spring_tick).as_secs_f32();
                    st.last_spring_tick = now;
                    let effect = st.nav.tick(dt);
                    if effect == Effect::RouteClosed {
                        st.route = Route::None;
                    }
                    (
                        effect,
                        st.nav.animating(),
                        st.is_away_from_home(),
                        st.nav.page_x(),
                        st.nav.push_x(),
                        st.nav.pager.vel,
                    )
                };
                ui.set_page_x(page_x);
                ui.set_push_x(push_x);
                let shell = ui.global::<Shell<'_>>();
                shell.set_page_vel(page_vel);
                if effect == Effect::RouteClosed {
                    shell.set_route(Route::None);
                    if !away {
                        if let Some(t) = timers_weak.upgrade() {
                            t.idle.stop();
                        }
                    }
                }
                if !still_animating {
                    if let Some(t) = timers_weak.upgrade() {
                        t.spring.stop();
                    }
                }
            });
    } else if !animating && timers.spring.running() {
        timers.spring.stop();
    }
}

/// Restarts the 30 s idle-return timer whenever the user is off the Home screen.
fn refresh_idle_timer(
    ui_weak: &Weak<AppWindow>,
    state: &Rc<RefCell<AppState>>,
    timers: &Rc<Timers>,
) {
    if !state.borrow().is_away_from_home() {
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
            {
                let mut st = state_rc.borrow_mut();
                if st.nav.route_open {
                    st.nav.close_route();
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

fn schedule_blink(
    ui_weak: &Weak<AppWindow>,
    state: &Rc<RefCell<AppState>>,
    timers: &Rc<Timers>,
) {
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
                ScreenshotTarget::Home => {}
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
        ui.set_page_x(st.nav.page_x());
        ui.set_push_x(st.nav.push_x());
        let shell = ui.global::<Shell<'_>>();
        shell.set_face_state(st.face_state);
        shell.set_route(st.route);
        shell.set_eye_open(1.0);
        shell.set_level(0.0);
        shell.set_page_vel(0.0);
        apply_clock(ui, &mut st)
    };

    // 1. Pointer events -> gesture.rs -> nav.rs -> Slint positions & taps.
    {
        let ui_weak = ui_weak.clone();
        let state_rc = Rc::clone(&state);
        let timers_rc = Rc::clone(&timers);
        ui.on_pointer(move |kind, x, y| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let (effect, page_x, push_x, page_vel, face_state, level) = {
                let mut st = state_rc.borrow_mut();
                let t = st.epoch.elapsed().as_secs_f64();
                let ev = match kind {
                    0 => Ev::Down(x, y, t),
                    1 => Ev::Move(x, y, t),
                    2 => Ev::Up(x, y, t),
                    _ => Ev::Cancel,
                };
                let effect = st.nav.pointer(ev);
                if let Effect::Page(page) = effect {
                    if page == 1 && st.face_state == FaceState::Idle {
                        st.face_state = FaceState::Listening;
                    } else if page == 0 {
                        st.face_state = FaceState::Idle;
                        st.level = 0.0;
                    }
                }
                (
                    effect,
                    st.nav.page_x(),
                    st.nav.push_x(),
                    st.nav.pager.vel,
                    st.face_state,
                    st.level,
                )
            };

            ui.set_page_x(page_x);
            ui.set_push_x(push_x);
            let shell = ui.global::<Shell<'_>>();
            shell.set_page_vel(page_vel);
            shell.set_face_state(face_state);
            shell.set_level(level);

            refresh_idle_timer(&ui_weak, &state_rc, &timers_rc);
            sync_spring_timer(&ui_weak, &state_rc, &timers_rc);

            // Borrow must be dropped before invoke_tapped because Slint routes
            // taps synchronously back into open-face / navigate / cancel / back.
            if let Effect::Tap { x, y } = effect {
                ui.invoke_tapped(x, y);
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
        ui.on_navigate(move |route| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let opening = route != Route::None;
            {
                let mut st = state_rc.borrow_mut();
                if opening {
                    st.route = route;
                    st.nav.open_route();
                } else {
                    st.nav.close_route();
                }
            }
            if opening {
                ui.global::<Shell<'_>>().set_route(route);
            }
            refresh_idle_timer(&ui_weak, &state_rc, &timers_rc);
            sync_spring_timer(&ui_weak, &state_rc, &timers_rc);
        });
    }

    {
        let ui_weak = ui_weak.clone();
        let state_rc = Rc::clone(&state);
        let timers_rc = Rc::clone(&timers);
        ui.on_back(move || {
            state_rc.borrow_mut().nav.close_route();
            refresh_idle_timer(&ui_weak, &state_rc, &timers_rc);
            sync_spring_timer(&ui_weak, &state_rc, &timers_rc);
        });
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

    // 5. 100 ms synthetic mic level (only writes to Slint while active).
    {
        let ui_weak = ui_weak.clone();
        let state_rc = Rc::clone(&state);
        timers
            .level
            .start(TimerMode::Repeated, LEVEL_INTERVAL, move || {
                let Some(ui) = ui_weak.upgrade() else { return };
                let next_level = {
                    let mut st = state_rc.borrow_mut();
                    if matches!(st.face_state, FaceState::Listening | FaceState::Speaking) {
                        let t = st.epoch.elapsed().as_secs_f32();
                        let mut walk = st.level_walk;
                        let lvl = synthetic_level(t, &mut walk, &mut st.rng);
                        st.level_walk = walk;
                        st.level = lvl;
                        Some(lvl)
                    } else if st.level != 0.0 {
                        st.level = 0.0;
                        Some(0.0)
                    } else {
                        None
                    }
                };
                if let Some(lvl) = next_level {
                    ui.global::<Shell<'_>>().set_level(lvl);
                }
            });
    }

    AppHandle { _timers: timers }
}

/// Captures the rendered window framebuffer and saves it as an RGBA PNG file.
fn save_window_snapshot(ui: &AppWindow, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
        }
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
    path: PathBuf,
    result: Rc<RefCell<Option<Result<(), String>>>>,
) -> Timer {
    let ui_weak = ui.as_weak();
    let timer = Timer::default();
    timer.start(TimerMode::SingleShot, SCREENSHOT_DELAY, move || {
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
        assert_eq!(Options::parse(Vec::<String>::new()).unwrap(), Options::default());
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
