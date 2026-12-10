//! Automated UI walkthrough (`--walk <out-dir>`) and headless Slint tests.
//!
//! Drives the real `AppWindow` through synthetic pointer events (`pointer(kind, x, y)`)
//! timed with `slint::Timer`, capturing a PNG after every step and logging each
//! transition to `<out-dir>/walk.log`.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Timer, TimerMode, Weak};

use crate::{AppWindow, FaceState, Route, Shell, Theme};

const INITIAL_SETTLE_MS: u64 = 450;
const TAP_HOLD_MS: u64 = 30;
const TAP_SETTLE_MS: u64 = 240;
const NAV_SETTLE_MS: u64 = 650;
const SWIPE_DURATION_MS: u64 = 160;
const SWIPE_STEPS: usize = 10;

/// Keeps the runner and step timer alive for the duration of the walkthrough.
pub struct WalkHandle {
    _timer: Timer,
    _runner: Option<Rc<RefCell<Runner>>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Expectation {
    None,
    RouteIs(Route),
    ReturnedHome,
    OnFacePage,
    BackOnHomePage,
    ThemeDark(bool),
}

#[derive(Clone)]
struct SnapshotSpec {
    action: String,
    expect: Expectation,
}

enum Op {
    Wait(u64),
    Pointer(i32, f32, f32),
    Navigate(Route),
    BeginStep,
    EndStep(SnapshotSpec),
    Finish,
}

#[derive(Clone)]
struct UiState {
    route: Route,
    face_state: FaceState,
    page_x: f32,
    push_x: f32,
    dark: bool,
}

impl UiState {
    fn capture(ui: &AppWindow) -> Self {
        let shell = ui.global::<Shell<'_>>();
        Self {
            route: shell.get_route(),
            face_state: shell.get_face_state(),
            page_x: ui.get_page_x(),
            push_x: ui.get_push_x(),
            dark: ui.global::<Theme<'_>>().get_dark(),
        }
    }

    fn route_label(&self) -> String {
        if self.route != Route::None {
            route_slug(self.route).to_owned()
        } else if self.page_x < -400.0 {
            format!("face({})", face_slug(self.face_state))
        } else {
            "home".to_owned()
        }
    }

    fn file_route_slug(&self) -> &'static str {
        if self.route != Route::None {
            route_slug(self.route)
        } else if self.page_x < -400.0 {
            "face"
        } else {
            "home"
        }
    }
}

pub fn route_slug(r: Route) -> &'static str {
    match r {
        Route::None => "home",
        Route::Music => "music",
        Route::Timers => "timers",
        Route::Weather => "weather",
        Route::Alarm => "alarm",
        Route::Controls => "controls",
        Route::Day => "day",
        Route::NightClock => "night_clock",
        Route::NowPlaying => "now_playing",
        Route::Album => "album",
        Route::Queue => "queue",
        Route::Lyrics => "lyrics",
        Route::MusicSearch => "music_search",
        Route::VideoHome => "video_home",
        Route::VideoSearch => "video_search",
        Route::VideoSubscriptions => "video_subscriptions",
        Route::VideoChannel => "video_channel",
        Route::VideoShorts => "video_shorts",
        Route::VideoLibrary => "video_library",
        Route::VideoPlayer => "video_player",
        Route::VideoSettings => "video_settings",
        Route::VideoWatch => "video_watch",
        Route::VideoComments => "video_comments",
        Route::VideoSummary => "video_summary",
        Route::Apps => "apps",
        Route::Store => "store",
        Route::AppDetail => "app_detail",
        Route::ShoppingList => "shopping_list",
        Route::Converter => "converter",
        Route::Message => "message",
        Route::Offline => "offline",
        Route::Setup => "setup",
        Route::SettingsWifi => "settings_wifi",
        Route::SettingsSound => "settings_sound",
        Route::SettingsDisplay => "settings_display",
        Route::SettingsVoice => "settings_voice",
        Route::SettingsPrivacy => "settings_privacy",
        Route::SettingsAccounts => "settings_accounts",
        Route::SettingsVideo => "settings_video",
        Route::SettingsAbout => "settings_about",
    }
}

pub(crate) fn face_slug(f: FaceState) -> &'static str {
    match f {
        FaceState::Idle => "idle",
        FaceState::Listening => "listening",
        FaceState::Thinking => "thinking",
        FaceState::Speaking => "speaking",
        FaceState::Happy => "happy",
        FaceState::Confused => "confused",
        FaceState::Muted => "muted",
        FaceState::Asleep => "asleep",
    }
}

/// All pushed routes defined in `ui/routes.slint` (excluding `Route::None`).
pub fn all_pushed_routes() -> &'static [Route] {
    &[
        Route::Music,
        Route::Timers,
        Route::Weather,
        Route::Alarm,
        Route::Controls,
        Route::Day,
        Route::NightClock,
        Route::NowPlaying,
        Route::Album,
        Route::Queue,
        Route::Lyrics,
        Route::MusicSearch,
        Route::VideoHome,
        Route::VideoSearch,
        Route::VideoSubscriptions,
        Route::VideoChannel,
        Route::VideoShorts,
        Route::VideoLibrary,
        Route::VideoPlayer,
        Route::VideoSettings,
        Route::VideoWatch,
        Route::VideoComments,
        Route::VideoSummary,
        Route::Apps,
        Route::Store,
        Route::AppDetail,
        Route::ShoppingList,
        Route::Converter,
        Route::Message,
        Route::Offline,
        Route::Setup,
        Route::SettingsWifi,
        Route::SettingsSound,
        Route::SettingsDisplay,
        Route::SettingsVoice,
        Route::SettingsPrivacy,
        Route::SettingsAccounts,
        Route::SettingsVideo,
        Route::SettingsAbout,
    ]
}

struct PlanBuilder {
    ops: VecDeque<Op>,
}

impl PlanBuilder {
    fn new() -> Self {
        Self {
            ops: VecDeque::new(),
        }
    }

    fn wait(&mut self, ms: u64) {
        self.ops.push_back(Op::Wait(ms));
    }

    fn snap(&mut self, action: &str, expect: Expectation) {
        self.ops.push_back(Op::EndStep(SnapshotSpec {
            action: action.to_owned(),
            expect,
        }));
    }

    fn tap_expect(&mut self, action: &str, x: f32, y: f32, settle_ms: u64, expect: Expectation) {
        self.ops.push_back(Op::BeginStep);
        self.ops.push_back(Op::Pointer(0, x, y));
        self.wait(TAP_HOLD_MS);
        self.ops.push_back(Op::Pointer(2, x, y));
        self.wait(settle_ms);
        self.snap(action, expect);
    }

    fn tap(&mut self, action: &str, x: f32, y: f32) {
        self.tap_expect(action, x, y, TAP_SETTLE_MS, Expectation::None);
    }

    fn swipe_expect(
        &mut self,
        action: &str,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        settle_ms: u64,
        expect: Expectation,
    ) {
        self.ops.push_back(Op::BeginStep);
        self.ops.push_back(Op::Pointer(0, x0, y0));
        let step_ms = (SWIPE_DURATION_MS / SWIPE_STEPS as u64).max(12);
        for i in 1..=SWIPE_STEPS {
            self.wait(step_ms);
            let f = i as f32 / SWIPE_STEPS as f32;
            self.ops
                .push_back(Op::Pointer(1, x0 + (x1 - x0) * f, y0 + (y1 - y0) * f));
        }
        self.wait(16);
        self.ops.push_back(Op::Pointer(2, x1, y1));
        self.wait(settle_ms);
        self.snap(action, expect);
    }

    fn open_route(&mut self, route: Route) {
        let action = "open";
        self.ops.push_back(Op::BeginStep);
        self.ops.push_back(Op::Navigate(route));
        self.wait(NAV_SETTLE_MS);
        self.snap(action, Expectation::RouteIs(route));
    }

    fn edge_back(&mut self) {
        self.swipe_expect(
            "edge_back",
            10.0,
            240.0,
            420.0,
            240.0,
            NAV_SETTLE_MS,
            Expectation::ReturnedHome,
        );
    }

    fn build(mut self) -> VecDeque<Op> {
        // 0. Initial home capture.
        self.ops.push_back(Op::BeginStep);
        self.wait(INITIAL_SETTLE_MS);
        self.snap("initial", Expectation::BackOnHomePage);

        // 1. Swipe Home -> Face page and back to Home.
        self.swipe_expect(
            "swipe_to_face",
            700.0,
            240.0,
            150.0,
            240.0,
            NAV_SETTLE_MS,
            Expectation::OnFacePage,
        );
        self.swipe_expect(
            "swipe_back_home",
            100.0,
            240.0,
            650.0,
            240.0,
            NAV_SETTLE_MS,
            Expectation::BackOnHomePage,
        );

        // 2. Tap Home widget: NowPlaying -> opens Route::Music, walk Music, edge_back.
        self.tap_expect(
            "tap_music_widget",
            184.0,
            387.0,
            NAV_SETTLE_MS,
            Expectation::RouteIs(Route::Music),
        );
        self.walk_music();

        // 3. Tap Home widget: Weather -> opens Route::Weather, walk Weather, edge_back.
        self.tap_expect(
            "tap_weather_widget",
            418.0,
            387.0,
            NAV_SETTLE_MS,
            Expectation::RouteIs(Route::Weather),
        );
        self.walk_weather();

        // 4. Tap Home widget: Timer -> opens Route::Timers, walk Timers, edge_back.
        self.tap_expect(
            "tap_timer_widget",
            586.0,
            387.0,
            NAV_SETTLE_MS,
            Expectation::RouteIs(Route::Timers),
        );
        self.walk_timers();

        // 5. Tap Home widget: Face -> open_face(), then tap Face cancel button.
        self.tap_expect(
            "tap_face_widget",
            718.0,
            387.0,
            NAV_SETTLE_MS,
            Expectation::OnFacePage,
        );
        self.tap_expect(
            "tap_face_cancel",
            244.0,
            416.0,
            NAV_SETTLE_MS,
            Expectation::BackOnHomePage,
        );

        // 6. Walk every remaining route in ui/routes.slint.
        self.walk_alarm();
        self.walk_controls();
        self.walk_day();
        self.walk_night_clock();
        self.walk_now_playing();
        self.walk_album();
        self.walk_queue();
        self.walk_lyrics();
        self.walk_music_search();
        self.walk_video_home();
        self.walk_video_search();
        self.walk_video_subscriptions();
        self.walk_video_channel();
        self.walk_video_shorts();
        self.walk_video_library();
        self.walk_video_player();
        self.walk_video_settings();
        self.walk_video_watch();
        self.walk_video_comments();
        self.walk_video_summary();
        self.walk_apps();
        self.walk_store();
        self.walk_app_detail();
        self.walk_shopping_list();
        self.walk_converter();
        self.walk_message();
        self.walk_offline();
        self.walk_setup();
        self.walk_settings_all();

        self.ops.push_back(Op::Finish);
        self.ops
    }

    fn walk_music(&mut self) {
        self.tap("tap_yt_music_btn", 636.0, 52.0);
        self.tap("tap_search_btn", 738.0, 52.0);
        for (i, x) in [104.0, 252.0, 400.0, 548.0, 696.0].into_iter().enumerate() {
            self.tap(&format!("tap_continue_{i}"), x, 180.0);
        }
        for (i, x) in [104.0, 252.0, 400.0, 548.0, 696.0].into_iter().enumerate() {
            self.tap(&format!("tap_mix_{i}"), x, 370.0);
        }
        self.tap("tap_mini_play", 662.0, 434.0);
        self.tap("tap_mini_next", 726.0, 434.0);
        self.edge_back();
    }

    fn walk_weather(&mut self) {
        self.tap("tap_center", 400.0, 240.0);
        self.edge_back();
    }

    fn walk_timers(&mut self) {
        self.tap("tap_pause", 442.0, 342.0);
        self.tap("tap_plus_1min", 568.0, 342.0);
        self.tap("tap_stop", 704.0, 342.0);
        self.tap("tap_plus_resume", 568.0, 342.0);
        self.tap("tap_row_0", 580.0, 134.0);
        self.tap("tap_row_1", 580.0, 222.0);
        self.edge_back();
    }

    fn walk_alarm(&mut self) {
        // The alarm screen is an editor now: wheels, Sunrise and Save.
        self.open_route(Route::Alarm);
        self.tap("hour_up", 100.0, 160.0);
        self.tap("hour_down", 100.0, 338.0);
        self.tap("minute_up", 300.0, 160.0);
        self.tap("minute_down", 300.0, 338.0);
        self.tap("toggle_sunrise", 100.0, 405.0);
        self.tap("save_alarm", 250.0, 400.0);
        self.tap("select_first_alarm", 580.0, 150.0);
        self.edge_back();
    }

    fn walk_controls(&mut self) {
        self.open_route(Route::Controls);
        self.tap("toggle_wifi", 138.0, 176.0);
        self.tap("toggle_mute", 346.0, 176.0);
        self.tap("toggle_night", 138.0, 348.0);
        self.tap("toggle_dnd", 346.0, 348.0);
        self.tap("brightness_high", 532.0, 150.0);
        self.tap("brightness_low", 532.0, 360.0);
        self.tap("volume_high", 688.0, 150.0);
        self.tap("volume_low", 688.0, 360.0);
        self.edge_back();
    }

    fn walk_day(&mut self) {
        self.open_route(Route::Day);
        self.tap("tap_chip_now", 124.0, 404.0);
        self.tap("tap_chip_rain", 302.0, 404.0);
        self.tap("tap_agenda_row0", 580.0, 130.0);
        self.edge_back();
    }

    fn walk_night_clock(&mut self) {
        // One tap only shows the hint; the second one leaves (3 AM safety).
        self.open_route(Route::NightClock);
        self.tap("tap_hint", 400.0, 240.0);
        self.tap_expect(
            "tap_leave",
            400.0,
            240.0,
            NAV_SETTLE_MS,
            Expectation::ReturnedHome,
        );
        self.open_route(Route::NightClock);
        self.edge_back();
    }

    fn walk_now_playing(&mut self) {
        self.open_route(Route::NowPlaying);
        self.tap("tap_prev", 456.0, 332.0);
        self.tap("tap_play_pause", 564.0, 332.0);
        self.tap("tap_next", 672.0, 332.0);
        self.tap("scrub_progress", 600.0, 232.0);
        self.tap("tap_volume", 650.0, 422.0);
        self.edge_back();
    }

    fn walk_album(&mut self) {
        self.open_route(Route::Album);
        self.tap("tap_track_0", 520.0, 67.0);
        self.tap("tap_track_3", 520.0, 241.0);
        self.tap("tap_track_6", 520.0, 415.0);
        self.tap("tap_play_btn", 110.0, 424.0);
        self.tap("tap_shuffle_btn", 220.0, 424.0);
        self.tap_expect(
            "tap_back_btn",
            62.0,
            46.0,
            NAV_SETTLE_MS,
            Expectation::ReturnedHome,
        );
        self.open_route(Route::Album);
        self.edge_back();
    }

    fn walk_queue(&mut self) {
        self.open_route(Route::Queue);
        self.tap("tap_shuffle", 558.0, 52.0);
        self.tap("tap_repeat", 698.0, 52.0);
        self.tap("promote_slot_1", 400.0, 186.0);
        self.tap("promote_slot_3", 400.0, 310.0);
        self.tap("promote_slot_5", 400.0, 434.0);
        self.edge_back();
    }

    fn walk_lyrics(&mut self) {
        self.open_route(Route::Lyrics);
        self.tap("jump_prev_line", 400.0, 140.0);
        self.tap("jump_next_line", 400.0, 320.0);
        self.tap("scrub_lyrics", 480.0, 421.0);
        self.tap_expect(
            "tap_close_btn",
            738.0,
            52.0,
            NAV_SETTLE_MS,
            Expectation::ReturnedHome,
        );
        self.open_route(Route::Lyrics);
        self.edge_back();
    }

    fn walk_music_search(&mut self) {
        self.open_route(Route::MusicSearch);
        self.tap("tap_mic", 730.0, 58.0);
        for (i, x) in [68.0, 137.0, 224.0, 331.0, 445.0].into_iter().enumerate() {
            self.tap(&format!("tap_chip_{i}"), x, 124.0);
        }
        self.tap("tap_top_play", 296.0, 256.0);
        for (i, y) in [224.0, 286.0, 348.0, 410.0].into_iter().enumerate() {
            self.tap(&format!("tap_song_{i}"), 560.0, y);
        }
        self.edge_back();
    }

    fn walk_video_home(&mut self) {
        self.open_route(Route::VideoHome);
        self.tap("tap_search_pill", 500.0, 52.0);
        self.tap("tap_search_mic", 675.0, 52.0);
        for (i, x) in [68.0, 153.0, 246.0, 334.0, 414.0, 491.0]
            .into_iter()
            .enumerate()
        {
            self.tap(&format!("tap_chip_{i}"), x, 112.0);
        }
        self.tap("tap_chip_reset", 68.0, 112.0);
        self.tap("tap_card_0", 216.0, 280.0);
        self.tap("tap_card_1", 584.0, 280.0);
        self.tap("tap_scroll_down", 216.0, 455.0);
        self.tap("tap_card_2", 216.0, 280.0);
        self.tap("tap_card_3", 584.0, 280.0);
        self.tap("tap_header_top", 100.0, 52.0);
        self.edge_back();
    }

    fn walk_video_search(&mut self) {
        self.open_route(Route::VideoSearch);
        self.tap("tap_search_pill", 400.0, 58.0);
        self.tap("tap_search_mic", 730.0, 58.0);
        for (i, x) in [74.0, 156.0, 257.0, 377.0, 469.0].into_iter().enumerate() {
            self.tap(&format!("tap_chip_{i}"), x, 124.0);
        }
        self.tap("tap_chip_reset", 74.0, 124.0);
        for (i, y) in [209.0, 311.0, 413.0].into_iter().enumerate() {
            self.tap(&format!("tap_row_{i}"), 400.0, y);
        }
        self.edge_back();
    }

    fn walk_video_subscriptions(&mut self) {
        self.open_route(Route::VideoSubscriptions);
        self.tap("tap_channel_0", 86.0, 135.0);
        self.tap("tap_channel_3", 398.0, 135.0);
        self.tap("tap_channel_5", 606.0, 135.0);
        self.tap("tap_all_btn", 720.0, 52.0);
        self.tap("tap_video_0", 152.0, 320.0);
        self.tap("tap_video_1", 400.0, 320.0);
        self.tap("tap_video_2", 648.0, 320.0);
        self.edge_back();
    }

    fn walk_video_channel(&mut self) {
        self.open_route(Route::VideoChannel);
        self.tap("tap_subscribe", 690.0, 170.0);
        self.tap("tap_upload_0", 152.0, 350.0);
        self.tap("tap_upload_1", 400.0, 350.0);
        self.tap("tap_tab_playlists", 174.0, 230.0);
        self.tap("tap_tab_about", 294.0, 230.0);
        self.tap("tap_tab_videos", 73.0, 230.0);
        self.tap_expect(
            "tap_back_btn",
            46.0,
            42.0,
            NAV_SETTLE_MS,
            Expectation::ReturnedHome,
        );
        self.open_route(Route::VideoChannel);
        self.edge_back();
    }

    fn walk_video_shorts(&mut self) {
        self.open_route(Route::VideoShorts);
        self.tap("tap_like", 576.0, 148.0);
        self.tap("tap_dislike", 576.0, 232.0);
        self.tap("tap_comments", 576.0, 316.0);
        self.tap("tap_share", 576.0, 400.0);
        self.tap("tap_next_clip_1", 72.0, 280.0);
        self.tap("tap_next_clip_2", 72.0, 280.0);
        self.tap("tap_prev_clip", 72.0, 204.0);
        self.edge_back();
    }

    fn walk_video_library(&mut self) {
        self.open_route(Route::VideoLibrary);
        for (i, x) in [124.0, 308.0, 492.0, 676.0].into_iter().enumerate() {
            self.tap(&format!("tap_continue_{i}"), x, 170.0);
        }
        for (i, x) in [152.0, 400.0, 648.0].into_iter().enumerate() {
            self.tap(&format!("tap_playlist_{i}"), x, 375.0);
        }
        self.edge_back();
    }

    fn walk_video_player(&mut self) {
        self.open_route(Route::VideoPlayer);
        self.tap("tap_play_pause", 368.0, 240.0);
        self.tap("tap_rewind", 256.0, 240.0);
        self.tap("tap_forward", 480.0, 240.0);
        self.tap("tap_captions", 620.0, 52.0);
        self.tap("tap_settings", 684.0, 52.0);
        self.tap("close_settings", 280.0, 180.0);
        self.tap("tap_bar_scrub", 320.0, 410.0);
        self.tap_expect(
            "tap_back_btn",
            56.0,
            48.0,
            NAV_SETTLE_MS,
            Expectation::ReturnedHome,
        );
        self.open_route(Route::VideoPlayer);
        self.edge_back();
    }

    fn walk_video_settings(&mut self) {
        self.open_route(Route::VideoSettings);
        self.tap("open_quality", 576.0, 120.0);
        self.tap("pick_720p", 576.0, 178.0);
        self.tap("open_speed", 576.0, 176.0);
        self.tap("pick_125x", 576.0, 229.0);
        self.tap("open_subtitles", 576.0, 232.0);
        self.tap("subpage_back", 420.0, 60.0);
        self.tap("toggle_sponsorblock", 576.0, 288.0);
        self.tap("open_cookie_browser", 576.0, 344.0);
        self.tap("pick_none", 576.0, 290.0);
        self.tap("close_settings", 280.0, 180.0);
        self.edge_back();
    }

    fn walk_video_watch(&mut self) {
        self.open_route(Route::VideoWatch);
        self.tap("tap_subscribe", 370.0, 350.0);
        self.tap("tap_like", 70.0, 418.0);
        self.tap("tap_dislike", 138.0, 418.0);
        self.tap("tap_summarize", 262.0, 418.0);
        self.tap("tap_save", 398.0, 418.0);
        for (i, y) in [102.0, 200.0, 298.0, 396.0].into_iter().enumerate() {
            self.tap(&format!("tap_up_next_{i}"), 616.0, y);
        }
        self.tap("tap_play_thumb", 240.0, 144.0);
        self.edge_back();
    }

    fn walk_video_comments(&mut self) {
        self.open_route(Route::VideoComments);
        self.tap("tap_sort_newest", 695.0, 57.0);
        self.tap("tap_sort_top", 605.0, 57.0);
        for (i, y) in [136.0, 234.0, 332.0].into_iter().enumerate() {
            self.tap(&format!("tap_comment_{i}"), 560.0, y);
        }
        self.tap("tap_voice_reply", 562.0, 416.0);
        self.edge_back();
    }

    fn walk_video_summary(&mut self) {
        self.open_route(Route::VideoSummary);
        self.tap("tap_shorter", 302.0, 418.0);
        for (i, y) in [133.0, 215.0, 297.0, 379.0].into_iter().enumerate() {
            self.tap(&format!("tap_part_{i}"), 588.0, y);
        }
        self.tap("tap_watch_video", 133.0, 418.0);
        self.edge_back();
    }

    fn walk_apps(&mut self) {
        // One page of 12 real apps now: every tile opens its screen, the
        // header reaches the Store, the back button goes Home. Each launch is
        // popped back to the grid (the edge swipe keeps the sheet open).
        self.open_route(Route::Apps);
        self.tap("tap_store_btn", 690.0, 52.0);
        self.swipe_expect(
            "edge_back_to_apps",
            10.0,
            240.0,
            420.0,
            240.0,
            NAV_SETTLE_MS,
            Expectation::RouteIs(Route::Apps),
        );
        for (name, x, y) in [
            ("launch_alarm", 88.0, 152.0),
            ("launch_timer", 213.0, 152.0),
            ("launch_video", 337.0, 342.0),
        ] {
            self.tap(name, x, y);
            self.swipe_expect(
                "edge_back_to_apps",
                10.0,
                240.0,
                420.0,
                240.0,
                NAV_SETTLE_MS,
                Expectation::RouteIs(Route::Apps),
            );
        }
        self.tap_expect(
            "apps_back_home",
            62.0,
            50.0,
            NAV_SETTLE_MS,
            Expectation::ReturnedHome,
        );
    }

    fn walk_store(&mut self) {
        self.open_route(Route::Store);
        self.tap("tap_mic", 734.0, 52.0);
        self.tap_expect("install_featured", 628.0, 166.0, 700, Expectation::None);
        self.tap("tap_open_0", 336.0, 326.0);
        self.tap("tap_open_1", 704.0, 326.0);
        self.tap_expect("get_radio", 336.0, 410.0, 700, Expectation::None);
        self.tap_expect("get_calendar", 704.0, 410.0, 700, Expectation::None);
        self.edge_back();
    }

    fn walk_app_detail(&mut self) {
        self.open_route(Route::AppDetail);
        self.tap_expect("tap_install", 234.0, 188.0, 700, Expectation::None);
        self.tap_expect(
            "tap_back_btn",
            62.0,
            46.0,
            NAV_SETTLE_MS,
            Expectation::ReturnedHome,
        );
        self.open_route(Route::AppDetail);
        self.edge_back();
    }

    fn walk_shopping_list(&mut self) {
        self.open_route(Route::ShoppingList);
        self.tap("toggle_row_0", 268.0, 132.0);
        self.tap("toggle_row_4", 268.0, 324.0);
        self.tap_expect("tap_voice_add", 636.0, 396.0, 1550, Expectation::None);
        self.edge_back();
    }

    fn walk_converter(&mut self) {
        self.open_route(Route::Converter);
        self.tap("cat_length", 160.0, 108.0);
        self.tap("cat_volume", 253.0, 108.0);
        self.tap("cat_temp", 360.0, 108.0);
        self.tap("cat_weight", 72.0, 108.0);
        self.tap("key_bs", 710.0, 410.0);
        self.tap("key_1", 494.0, 334.0);
        self.tap("key_2", 602.0, 334.0);
        self.tap("key_decimal", 494.0, 410.0);
        self.tap("key_5", 602.0, 258.0);
        self.tap("tap_swap", 372.0, 296.0);
        self.edge_back();
    }

    fn walk_message(&mut self) {
        self.open_route(Route::Message);
        self.tap("tap_reply", 658.0, 80.0);
        self.tap_expect(
            "tap_outside_dismiss",
            400.0,
            300.0,
            NAV_SETTLE_MS,
            Expectation::ReturnedHome,
        );
        self.open_route(Route::Message);
        self.edge_back();
    }

    fn walk_offline(&mut self) {
        self.open_route(Route::Offline);
        self.tap("tap_retry", 281.0, 374.0);
        self.tap("tap_wifi_settings", 511.0, 374.0);
        self.edge_back();
    }

    fn walk_setup(&mut self) {
        self.open_route(Route::Setup);
        self.tap("tap_qr_card", 608.0, 240.0);
        self.tap("tap_step_bar", 150.0, 422.0);
        self.tap("tap_qr_next", 608.0, 240.0);
        self.edge_back();
    }

    fn walk_settings_all(&mut self) {
        // 1. SettingsSound
        self.open_route(Route::SettingsSound);
        self.tap("slider_volume", 550.0, 134.0);
        self.tap("slider_alarm", 620.0, 212.0);
        self.tap("toggle_quiet", 538.0, 271.0);
        self.tap("toggle_touch_sounds", 538.0, 337.0);
        self.tap("cycle_output", 538.0, 403.0);
        self.edge_back();

        // 2. SettingsDisplay
        self.open_route(Route::SettingsDisplay);
        self.tap_expect(
            "theme_light",
            538.0,
            140.0,
            TAP_SETTLE_MS,
            Expectation::ThemeDark(false),
        );
        self.tap_expect(
            "theme_dark",
            686.0,
            140.0,
            TAP_SETTLE_MS,
            Expectation::ThemeDark(true),
        );
        self.tap("theme_auto", 390.0, 140.0);
        self.tap("toggle_auto_brightness", 538.0, 235.0);
        self.tap("toggle_night_clock", 538.0, 301.0);
        self.tap("cycle_backdrop", 538.0, 367.0);
        self.edge_back();

        // 3. SettingsVoice
        self.open_route(Route::SettingsVoice);
        self.tap("wake_hey_bot", 538.0, 140.0);
        self.tap("wake_button_only", 686.0, 140.0);
        self.tap("wake_blink", 390.0, 140.0);
        self.tap("cycle_voice", 538.0, 207.0);
        self.tap("cycle_lang", 538.0, 273.0);
        self.tap("cycle_rate", 538.0, 339.0);
        self.tap("toggle_followup", 538.0, 405.0);
        self.edge_back();

        // 4. SettingsPrivacy
        self.open_route(Route::SettingsPrivacy);
        self.tap("toggle_mic", 538.0, 132.0);
        self.tap("toggle_mic_restore", 538.0, 132.0);
        self.tap("toggle_camera", 538.0, 217.0);
        self.tap("tap_memory", 538.0, 283.0);
        self.tap("cycle_history", 538.0, 349.0);
        self.tap("forget_step1", 538.0, 415.0);
        self.tap("forget_confirm", 538.0, 415.0);
        self.edge_back();

        // 5. SettingsAccounts
        self.open_route(Route::SettingsAccounts);
        self.tap("toggle_youtube", 538.0, 141.0);
        self.tap("toggle_yt_music", 538.0, 207.0);
        self.tap("toggle_telegram", 538.0, 273.0);
        self.tap("toggle_calendar", 538.0, 339.0);
        self.tap("toggle_phone", 538.0, 405.0);
        self.edge_back();

        // 6. SettingsVideo
        self.open_route(Route::SettingsVideo);
        self.tap("toggle_skip_segments", 538.0, 115.0);
        self.tap("cycle_skip_cats", 538.0, 181.0);
        self.tap("toggle_announce", 538.0, 247.0);
        self.tap("toggle_dislikes", 538.0, 313.0);
        self.tap("toggle_proxy_thumbs", 538.0, 379.0);
        self.edge_back();

        // 7. SettingsAbout
        self.open_route(Route::SettingsAbout);
        self.tap("tap_check_update", 538.0, 221.0);
        self.tap("tap_network", 538.0, 287.0);
        self.tap("tap_restart", 538.0, 353.0);
        self.tap("tap_factory_reset", 538.0, 419.0);
        self.edge_back();

        // 8. SettingsWifi + QR overlay + rail switching + reopen check
        self.open_route(Route::SettingsWifi);
        self.tap("toggle_wifi_off", 700.0, 53.0);
        self.tap("toggle_wifi_on", 700.0, 53.0);
        self.tap("tap_net1", 538.0, 241.0);
        self.tap("tap_net2", 538.0, 307.0);
        self.tap("open_qr_overlay", 538.0, 373.0);
        self.tap("close_qr_overlay", 400.0, 385.0);
        self.tap("rail_switch_sound", 164.0, 117.0);
        self.edge_back();

        // Re-open SettingsWifi to observe whether left-rail selection persisted.
        self.open_route(Route::SettingsWifi);
        self.edge_back();
    }
}

fn save_png(ui: &AppWindow, path: &Path) -> Result<bool, String> {
    let buf = ui
        .window()
        .take_snapshot()
        .map_err(|e| format!("Window::take_snapshot failed: {e}"))?;
    let bytes = buf.as_bytes();
    let uniform = bytes.as_chunks::<4>().0.iter().all(|px| px == &bytes[..4]);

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
        .write_image_data(bytes)
        .map_err(|e| format!("failed to write PNG data: {e}"))?;
    Ok(uniform)
}

fn check_expectation(expect: Expectation, after: &UiState) -> Option<String> {
    match expect {
        Expectation::None => None,
        Expectation::RouteIs(expected) => {
            if after.route != expected || after.push_x.abs() > 1.0 {
                Some(format!(
                    "expected route {:?} at push_x=0, got {:?} (push_x={:.1})",
                    expected, after.route, after.push_x
                ))
            } else {
                None
            }
        }
        Expectation::ReturnedHome => {
            if after.route != Route::None || (after.push_x - 800.0).abs() > 1.0 {
                Some(format!(
                    "did not return home: route={:?} push_x={:.1} page_x={:.1}",
                    after.route, after.push_x, after.page_x
                ))
            } else {
                None
            }
        }
        Expectation::OnFacePage => {
            if after.route != Route::None || (after.page_x + 800.0).abs() > 1.0 {
                Some(format!(
                    "expected face page (page_x=-800), got page_x={:.1} route={:?}",
                    after.page_x, after.route
                ))
            } else {
                None
            }
        }
        Expectation::BackOnHomePage => {
            if after.route != Route::None || after.page_x.abs() > 1.0 {
                Some(format!(
                    "expected home page (page_x=0), got page_x={:.1} route={:?}",
                    after.page_x, after.route
                ))
            } else {
                None
            }
        }
        Expectation::ThemeDark(expected_dark) => {
            if after.dark != expected_dark {
                Some(format!(
                    "expected Theme.dark={expected_dark}, got {}",
                    after.dark
                ))
            } else {
                None
            }
        }
    }
}

struct Runner {
    ui_weak: Weak<AppWindow>,
    out_dir: PathBuf,
    log: BufWriter<File>,
    ops: VecDeque<Op>,
    step_num: usize,
    before: Option<UiState>,
    result: Rc<RefCell<Option<Result<(), String>>>>,
    timer: Timer,
}

impl Runner {
    fn schedule_next(rc: &Rc<RefCell<Self>>, delay_ms: u64) {
        let weak_self = Rc::downgrade(rc);
        rc.borrow().timer.start(
            TimerMode::SingleShot,
            Duration::from_millis(delay_ms),
            move || {
                let Some(runner_rc) = weak_self.upgrade() else {
                    return;
                };
                Self::pump(&runner_rc);
            },
        );
    }

    fn pump(rc: &Rc<RefCell<Self>>) {
        loop {
            let op = {
                let mut r = rc.borrow_mut();
                r.ops.pop_front()
            };
            let Some(op) = op else {
                return;
            };

            let ui = {
                let r = rc.borrow();
                r.ui_weak.upgrade()
            };
            let Some(ui) = ui else {
                return;
            };

            match op {
                Op::Wait(ms) => {
                    Self::schedule_next(rc, ms);
                    return;
                }
                Op::Pointer(kind, x, y) => {
                    ui.invoke_pointer(kind, x, y);
                }
                Op::Navigate(route) => {
                    ui.invoke_navigate(route);
                }
                Op::BeginStep => {
                    let st = UiState::capture(&ui);
                    rc.borrow_mut().before = Some(st);
                }
                Op::EndStep(spec) => {
                    let after = UiState::capture(&ui);
                    let mut r = rc.borrow_mut();
                    r.step_num += 1;
                    let idx = r.step_num;
                    let before_label = r
                        .before
                        .take()
                        .map_or_else(|| "unknown".to_owned(), |b| b.route_label());
                    let after_label = after.route_label();
                    let filename =
                        format!("{idx:03}-{}-{}.png", after.file_route_slug(), spec.action);
                    let png_path = r.out_dir.join(&filename);
                    let mut odd_notes = Vec::new();

                    match save_png(&ui, &png_path) {
                        Ok(true) => odd_notes.push("blank/uniform framebuffer".to_owned()),
                        Ok(false) => {}
                        Err(e) => odd_notes.push(format!("snapshot error: {e}")),
                    }
                    if let Some(msg) = check_expectation(spec.expect, &after) {
                        odd_notes.push(msg);
                    }
                    let status = if odd_notes.is_empty() {
                        "ok".to_owned()
                    } else {
                        format!("ODD: {}", odd_notes.join("; "))
                    };
                    let line = format!(
                        "{idx:03} | before={before_label} | action={} | after={after_label} | push_x={:.1} page_x={:.1} dark={} | {status} | {filename}",
                        spec.action, after.push_x, after.page_x, after.dark
                    );
                    let _ = writeln!(r.log, "{line}");
                    let _ = r.log.flush();
                }
                Op::Finish => {
                    let mut r = rc.borrow_mut();
                    let _ = r.log.flush();
                    *r.result.borrow_mut() = Some(Ok(()));
                    let _ = slint::quit_event_loop();
                    return;
                }
            }
        }
    }
}

/// Starts the automated pointer walkthrough and quits the event loop when done.
pub fn start(
    ui: &AppWindow,
    out_dir: PathBuf,
    result: Rc<RefCell<Option<Result<(), String>>>>,
) -> WalkHandle {
    if let Err(e) = fs::create_dir_all(&out_dir) {
        *result.borrow_mut() = Some(Err(format!(
            "failed to create walk directory {}: {e}",
            out_dir.display()
        )));
        let _ = slint::quit_event_loop();
        return WalkHandle {
            _timer: Timer::default(),
            _runner: None,
        };
    }

    let log_path = out_dir.join("walk.log");
    let log_file = match File::create(&log_path) {
        Ok(f) => BufWriter::new(f),
        Err(e) => {
            *result.borrow_mut() =
                Some(Err(format!("failed to create {}: {e}", log_path.display())));
            let _ = slint::quit_event_loop();
            return WalkHandle {
                _timer: Timer::default(),
                _runner: None,
            };
        }
    };

    let runner = Rc::new(RefCell::new(Runner {
        ui_weak: ui.as_weak(),
        out_dir,
        log: log_file,
        ops: PlanBuilder::new().build(),
        step_num: 0,
        before: None,
        result,
        timer: Timer::default(),
    }));

    let timer = Timer::default();
    let weak_runner = Rc::downgrade(&runner);
    timer.start(
        TimerMode::SingleShot,
        Duration::from_millis(50),
        move || {
            if let Some(r) = weak_runner.upgrade() {
                Runner::pump(&r);
            }
        },
    );

    WalkHandle {
        _timer: timer,
        _runner: Some(runner),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn advance_ms(total_ms: u64, with_wall_clock: bool) {
        let steps = (total_ms / 16).max(1);
        for _ in 0..steps {
            if with_wall_clock {
                std::thread::sleep(Duration::from_millis(8));
            }
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(16));
        }
    }

    fn tap(ui: &AppWindow, x: f32, y: f32) {
        ui.invoke_pointer(0, x, y);
        advance_ms(32, false);
        ui.invoke_pointer(2, x, y);
        advance_ms(240, true);
    }

    fn swipe(ui: &AppWindow, x0: f32, y0: f32, x1: f32, y1: f32) {
        ui.invoke_pointer(0, x0, y0);
        for i in 1..=8 {
            advance_ms(16, true);
            let f = i as f32 / 8.0;
            ui.invoke_pointer(1, x0 + (x1 - x0) * f, y0 + (y1 - y0) * f);
        }
        advance_ms(16, true);
        ui.invoke_pointer(2, x1, y1);
        advance_ms(800, true);
    }

    fn edge_back(ui: &AppWindow) {
        swipe(ui, 10.0, 240.0, 420.0, 240.0);
    }

    fn make_app() -> (AppWindow, crate::app::AppHandle) {
        i_slint_backend_testing::init_no_event_loop();
        let ui = AppWindow::new().expect("AppWindow::new failed");
        // Preferred, not fixed, window size: pin the 800x480 design canvas.
        ui.window().set_size(slint::LogicalSize::new(800., 480.));
        let _ = slint::select_bundled_translation("uk");
        let handle = crate::app::wire(&ui, &crate::app::Options::default());
        (ui, handle)
    }

    fn run_on_large_stack<F: FnOnce() + Send + 'static>(f: F) {
        let handle = std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(f)
            .expect("failed to spawn test thread");
        handle.join().unwrap();
    }

    // Real window pointer events (not the Rust gesture callback), so the
    // Slint-side rail TouchAreas are exercised exactly as on the panel.
    fn real_drag(ui: &AppWindow, x0: f32, y0: f32, x1: f32, y1: f32) {
        use slint::LogicalPosition;
        use slint::platform::{PointerEventButton, WindowEvent};
        let w = ui.window();
        w.dispatch_event(WindowEvent::PointerPressed {
            position: LogicalPosition::new(x0, y0),
            button: PointerEventButton::Left,
        });
        for i in 1..=8 {
            advance_ms(16, true);
            let f = i as f32 / 8.0;
            w.dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(x0 + (x1 - x0) * f, y0 + (y1 - y0) * f),
            });
        }
        w.dispatch_event(WindowEvent::PointerReleased {
            position: LogicalPosition::new(x1, y1),
            button: PointerEventButton::Left,
        });
        advance_ms(600, true);
    }

    fn real_tap(ui: &AppWindow, x: f32, y: f32) {
        real_drag(ui, x, y, x, y);
    }

    #[test]
    fn headless_rail_edge_swipe_and_buttons() {
        run_on_large_stack(|| {
            let (ui, _app) = make_app();
            let route = |ui: &AppWindow| ui.global::<Shell<'_>>().get_route();
            // Dock at x 744..800 (56 px). Button centres (rail.slint):
            // Back (772, 68), Home (772, 128), Settings (772, 196),
            // Controls (772, 256), Apps (772, 316), and the bot (772, 380).
            // The full panel is 240 px wide at x 560..800; its shortcut
            // centres are Settings (622, 144), Controls (738, 144),
            // Wi-Fi (622, 204), Night clock (738, 204), Timers (622, 264),
            // Apps (738, 264). The way in is the 14 px dock-edge strip at
            // x 730..744, below the dock buttons.
            const APPS: (f32, f32) = (738.0, 264.0);
            let open = |ui: &AppWindow| {
                // Dock-on pages use the 14 px strip; immersive pages (notably
                // Night clock) expose the standard 30 px right-edge strip.
                if route(ui) == Route::NightClock {
                    real_drag(ui, 790.0, 147.0, 600.0, 147.0);
                } else {
                    real_drag(ui, 737.0, 440.0, 560.0, 440.0);
                }
            };

            // Closed: tapping the empty space below the dock shortcuts does nothing.
            real_tap(&ui, 772.0, 440.0);
            assert_eq!(route(&ui), Route::None);

            // Edge swipe right-to-left opens the rail; Apps opens Apps.
            open(&ui);
            real_tap(&ui, APPS.0, APPS.1);
            advance_ms(800, true);
            assert_eq!(route(&ui), Route::Apps);

            // From Apps, Settings pushes over it; Back returns to Apps (the
            // back stack), and Back again goes Home.
            open(&ui);
            real_tap(&ui, 622.0, 144.0);
            advance_ms(800, true);
            assert_eq!(route(&ui), Route::SettingsWifi);
            open(&ui);
            real_tap(&ui, 644.0, 82.0);
            advance_ms(800, true);
            assert_eq!(route(&ui), Route::Apps);
            open(&ui);
            real_tap(&ui, 644.0, 82.0);
            advance_ms(800, true);
            assert_eq!(route(&ui), Route::None);

            // A short drag that does not pass the threshold leaves it closed.
            real_drag(&ui, 790.0, 147.0, 768.0, 147.0);
            real_tap(&ui, APPS.0, APPS.1);
            assert_eq!(route(&ui), Route::None);

            // Open, then tap outside: closed, and the tap does not reach Home.
            open(&ui);
            real_tap(&ui, 180.0, 240.0);
            real_tap(&ui, APPS.0, APPS.1);
            assert_eq!(route(&ui), Route::None);

            // The other navigation shortcuts.
            for (x, y, want) in [
                (738.0, 144.0, Route::Controls),
                (738.0, 204.0, Route::NightClock),
                (622.0, 264.0, Route::Timers),
            ] {
                open(&ui);
                real_tap(&ui, x, y);
                advance_ms(800, true);
                assert_eq!(route(&ui), want);
            }

            // Home clears the whole stack in one tap.
            open(&ui);
            real_tap(&ui, 716.0, 82.0);
            advance_ms(800, true);
            assert_eq!(route(&ui), Route::None);
        });
    }

    #[test]
    fn headless_home_clock_swipe_preserves_pager_taps_and_edges() {
        run_on_large_stack(|| {
            let (ui, _app) = make_app();
            let launcher = ui.global::<crate::Launcher<'_>>();
            real_drag(&ui, 400.0, 200.0, 240.0, 200.0);
            assert_eq!(launcher.get_clock_style(), 1);
            assert!(ui.get_page_x().abs() < 1.0);
            real_drag(&ui, 300.0, 200.0, 460.0, 200.0);
            assert_eq!(launcher.get_clock_style(), 0);
            real_drag(&ui, 300.0, 200.0, 460.0, 200.0);
            assert_eq!(launcher.get_clock_style(), 19);
            // A later editor Cancel keeps the directly saved face.
            launcher.set_editing(true);
            launcher.set_clock_style(3);
            launcher.invoke_cancel();
            assert_eq!(launcher.get_clock_style(), 19);
            launcher.set_clock_style(0);
            real_drag(&ui, 700.0, 240.0, 150.0, 240.0);
            assert!((ui.get_page_x() + 800.0).abs() < 1.0);
            real_drag(&ui, 100.0, 240.0, 650.0, 240.0);
            assert!(ui.get_page_x().abs() < 1.0);
            real_tap(&ui, 476.0, 387.0);
            advance_ms(800, true);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::Weather);
            real_drag(&ui, 3.0, 240.0, 650.0, 240.0);
            advance_ms(800, true);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::None);
            real_drag(&ui, 737.0, 440.0, 560.0, 440.0);
            real_tap(&ui, 738.0, 264.0);
            advance_ms(800, true);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::Apps);
        });
    }

    #[test]
    fn headless_home_widget_swipe_opens_apps_without_losing_taps() {
        run_on_large_stack(|| {
            let (ui, _app) = make_app();
            real_drag(&ui, 476.0, 387.0, 476.0, 220.0);
            advance_ms(800, true);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::Apps);
            edge_back(&ui);
            real_tap(&ui, 476.0, 387.0);
            advance_ms(800, true);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::Weather);
            edge_back(&ui);
            // Downward drags are not drawer gestures.
            real_drag(&ui, 476.0, 350.0, 476.0, 430.0);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::None);
        });
    }

    #[test]
    fn headless_recent_apps_records_resumes_and_clears_without_losing_back() {
        run_on_large_stack(|| {
            use slint::Model;
            let (ui, _app) = make_app();
            let recents = || ui.global::<crate::RecentApps<'_>>().get_routes().iter().collect::<Vec<_>>();
            for route in [Route::Music, Route::Weather, Route::Timers, Route::ShoppingList, Route::Converter] {
                ui.invoke_navigate(route);
                advance_ms(800, true);
            }
            assert_eq!(recents(), vec![Route::Converter, Route::ShoppingList, Route::Timers, Route::Weather]);
            ui.invoke_navigate(Route::None);
            advance_ms(800, true);
            assert_eq!(recents().len(), 4, "Home preserves recent apps");
            real_drag(&ui, 737.0, 440.0, 560.0, 440.0);
            // The companion column spans x=268..548; second card resumes Shopping.
            real_tap(&ui, 400.0, 254.0);
            advance_ms(800, true);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::ShoppingList);
            assert_eq!(recents()[0], Route::ShoppingList);
            real_drag(&ui, 737.0, 440.0, 560.0, 440.0);
            real_tap(&ui, 400.0, 100.0);
            assert!(recents().is_empty());
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::ShoppingList);
            real_tap(&ui, 180.0, 200.0); // Dismiss outside both columns.
            ui.invoke_navigate(Route::Music);
            ui.invoke_navigate(Route::Queue);
            advance_ms(800, true);
            assert_eq!(recents(), vec![Route::Queue], "one card per app family");
            ui.global::<crate::RecentApps<'_>>().invoke_clear();
            ui.invoke_back();
            advance_ms(800, true);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::Music);
            assert_eq!(recents(), vec![Route::Music], "back visits are recorded too");
        });
    }

    #[test]
    fn headless_home_pager_and_widgets() {
        run_on_large_stack(|| {
            let (ui, _app) = make_app();

            // Swipe Home -> Face and back.
            swipe(&ui, 700.0, 240.0, 150.0, 240.0);
            assert!(
                (ui.get_page_x() + 800.0).abs() < 1.0,
                "page_x = {}",
                ui.get_page_x()
            );
            assert_eq!(
                ui.global::<Shell<'_>>().get_face_state(),
                FaceState::Listening
            );

            swipe(&ui, 100.0, 240.0, 650.0, 240.0);
            assert!(ui.get_page_x().abs() < 1.0, "page_x = {}", ui.get_page_x());
            assert_eq!(ui.global::<Shell<'_>>().get_face_state(), FaceState::Idle);

            // Music widget -> Route::Music -> edge back.
            tap(&ui, 184.0, 387.0);
            advance_ms(800, true);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::Music);
            edge_back(&ui);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::None);

            // Weather widget -> Route::Weather -> edge back.
            tap(&ui, 476.0, 387.0);
            advance_ms(800, true);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::Weather);
            edge_back(&ui);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::None);

            // The default third card is the next alarm, not the mini face.
            tap(&ui, 600.0, 387.0);
            advance_ms(800, true);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::Alarm);
            edge_back(&ui);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::None);
        });
    }

    #[test]
    fn headless_launcher_editor_carousels_widgets_and_cancel() {
        run_on_large_stack(|| {
            use crate::Launcher;
            use slint::Model;

            let (ui, _app) = make_app();
            let launcher = ui.global::<Launcher<'_>>();
            let original_clock = launcher.get_clock_style();
            let original_scene = launcher.get_background();
            let original_widgets: Vec<_> = launcher.get_widgets().iter().collect();
            ui.invoke_long_pressed(400.0, 240.0);
            advance_ms(400, false);
            assert!(launcher.get_editing());

            // Each face remembers its own hue. Cancel must restore all slots,
            // not only the face visible when Cancel was pressed.
            let options = ui.global::<crate::ClockOptions<'_>>();
            real_tap(&ui, 228.0, 184.0);
            assert_eq!(options.get_colors().row_data(0), Some(3));
            real_drag(&ui, 580.0, 400.0, 396.0, 400.0);
            real_tap(&ui, 340.0, 184.0);
            assert_eq!(options.get_colors().row_data(1), Some(5));
            assert_eq!(options.get_colors().row_data(0), Some(3));
            real_tap(&ui, 90.0, 40.0);
            assert_eq!(options.get_colors().row_data(0), Some(0));
            assert_eq!(options.get_colors().row_data(1), Some(0));
            ui.invoke_long_pressed(400.0, 240.0);
            advance_ms(400, false);

            // A swipe must select the real face without paging to the bot.
            // Walking to the last face also catches an unreachable tail.
            assert_eq!(launcher.get_clock_styles(), 20);
            for face in 1..launcher.get_clock_styles() {
                real_drag(&ui, 580.0, 400.0, 396.0, 400.0);
                assert_eq!(launcher.get_clock_style(), face);
                assert!(ui.get_page_x().abs() < 1.0);
            }
            // Both tap hit-testing and drag bounds must include appended slots.
            real_tap(&ui, 188.0, 400.0);
            assert_eq!(launcher.get_clock_style(), 18);
            real_tap(&ui, 556.0, 400.0);
            assert_eq!(launcher.get_clock_style(), 19);
            real_tap(&ui, 372.0, 328.0);
            real_drag(&ui, 580.0, 400.0, 396.0, 400.0);
            assert_eq!(launcher.get_background(), 10);

            real_tap(&ui, 526.0, 328.0);
            // Exercise four cards by adding the narrow face from the tray.
            // The default alarm card uses the available space, so scroll to the
            // narrow face instead of adding another full-width widget.
            real_drag(&ui, 580.0, 400.0, 316.0, 400.0);
            real_tap(&ui, 636.0, 400.0);
            assert_eq!(launcher.get_widgets().row_count(), 4);
            real_drag(&ui, 222.0, 295.0, 430.0, 295.0);
            assert_eq!(launcher.get_widgets().row_data(1).unwrap().kind, 0);
            // The selected music size icon is a full 44px target.
            real_tap(&ui, 251.0, 214.0);
            assert!(!launcher.get_widgets().row_data(1).unwrap().wide);
            // Remove weather at its corner, then restore it from the tray.
            real_tap(&ui, 257.0, 214.0);
            assert_eq!(launcher.get_widgets().row_count(), 3);
            // Adding the face moved the tray to its slot; bring Weather back
            // to the center before selecting it again.
            real_drag(&ui, 316.0, 400.0, 712.0, 400.0);
            real_tap(&ui, 372.0, 400.0);
            assert!(launcher.get_widgets().iter().any(|w| w.kind == 1));

            real_tap(&ui, 90.0, 40.0);
            assert!(!launcher.get_editing());
            assert_eq!(launcher.get_clock_style(), original_clock);
            assert_eq!(launcher.get_background(), original_scene);
            let restored: Vec<_> = launcher.get_widgets().iter().collect();
            assert_eq!(restored, original_widgets);

            // Done establishes the next Cancel snapshot, even without a file
            // in headless tests (the production drive checks disk persistence).
            ui.invoke_long_pressed(400.0, 240.0);
            real_tap(&ui, 556.0, 400.0);
            real_tap(&ui, 660.0, 40.0);
            assert!(!launcher.get_editing());
            assert_eq!(launcher.get_clock_style(), 1);
            ui.invoke_long_pressed(400.0, 240.0);
            real_tap(&ui, 556.0, 400.0);
            real_tap(&ui, 90.0, 40.0);
            assert_eq!(launcher.get_clock_style(), 1);

            // The tall face keeps a 56px music control and real widget routes.
            ui.invoke_long_pressed(400.0, 180.0);
            real_drag(&ui, 580.0, 400.0, 396.0, 400.0);
            real_tap(&ui, 284.0, 184.0);
            real_tap(&ui, 580.0, 194.0);
            assert_eq!(options.get_variants().row_data(2), Some(1));
            real_tap(&ui, 660.0, 40.0);
            assert_eq!(launcher.get_clock_style(), 2);
            real_tap(&ui, 476.0, 410.0);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::Weather);
            edge_back(&ui);
            ui.invoke_long_pressed(400.0, 180.0);
            real_drag(&ui, 580.0, 400.0, 396.0, 400.0);
            real_tap(&ui, 580.0, 194.0);
            assert_eq!(options.get_variants().row_data(3), Some(1));
            real_tap(&ui, 90.0, 40.0);
            assert_eq!(options.get_variants().row_data(3), Some(0));
            assert_eq!(options.get_variants().row_data(2), Some(1));
            assert_eq!(options.get_colors().row_data(2), Some(4));
        });
    }

    #[test]
    fn headless_all_routes_tap_and_edge_back() {
        run_on_large_stack(|| {
            let (ui, _app) = make_app();

            let main_taps: &[(Route, &[(f32, f32)])] = &[
                (
                    Route::Music,
                    &[(636.0, 52.0), (104.0, 180.0), (662.0, 434.0)],
                ),
                (
                    Route::Timers,
                    &[(442.0, 342.0), (568.0, 342.0), (704.0, 342.0)],
                ),
                (Route::Weather, &[(400.0, 240.0)]),
                (Route::Alarm, &[(200.0, 410.0)]),
                (
                    Route::Controls,
                    &[(138.0, 176.0), (346.0, 176.0), (532.0, 200.0)],
                ),
                (Route::Day, &[(124.0, 404.0), (302.0, 404.0)]),
                (Route::NightClock, &[]),
                (
                    Route::NowPlaying,
                    &[(564.0, 332.0), (672.0, 332.0), (600.0, 232.0)],
                ),
                (
                    Route::Album,
                    &[(520.0, 67.0), (110.0, 424.0), (220.0, 424.0)],
                ),
                (
                    Route::Queue,
                    &[(558.0, 52.0), (698.0, 52.0), (400.0, 186.0)],
                ),
                (
                    Route::Lyrics,
                    &[(400.0, 140.0), (400.0, 320.0), (480.0, 421.0)],
                ),
                (
                    Route::MusicSearch,
                    &[(730.0, 58.0), (137.0, 124.0), (560.0, 224.0)],
                ),
                (
                    Route::VideoHome,
                    &[(153.0, 112.0), (216.0, 280.0), (216.0, 455.0)],
                ),
                (Route::VideoSearch, &[(156.0, 124.0), (400.0, 209.0)]),
                (
                    Route::VideoSubscriptions,
                    &[(86.0, 135.0), (720.0, 52.0), (152.0, 320.0)],
                ),
                (
                    Route::VideoChannel,
                    &[(690.0, 170.0), (174.0, 230.0), (294.0, 230.0)],
                ),
                (
                    Route::VideoShorts,
                    &[(576.0, 148.0), (72.0, 280.0), (72.0, 204.0)],
                ),
                (Route::VideoLibrary, &[(124.0, 170.0), (152.0, 375.0)]),
                (
                    Route::VideoPlayer,
                    &[(404.0, 208.0), (300.0, 208.0), (670.0, 426.0)],
                ),
                (
                    Route::VideoSettings,
                    &[(576.0, 120.0), (576.0, 178.0), (576.0, 288.0)],
                ),
                (
                    Route::VideoWatch,
                    &[(370.0, 350.0), (70.0, 418.0), (616.0, 102.0)],
                ),
                (
                    Route::VideoComments,
                    &[(695.0, 57.0), (560.0, 136.0), (562.0, 416.0)],
                ),
                (Route::VideoSummary, &[(302.0, 418.0), (588.0, 133.0)]),
                // One page of real apps, every tile opens a screen: tap only
                // dead space here so the edge swipe at the end still goes Home
                // (a tile tap would push a screen under the sliding sheet).
                (Route::Apps, &[(400.0, 460.0), (760.0, 470.0)]),
                (Route::Store, &[(734.0, 52.0), (336.0, 326.0)]),
                (Route::AppDetail, &[(234.0, 188.0)]),
                (Route::ShoppingList, &[(268.0, 132.0), (268.0, 324.0)]),
                (
                    Route::Converter,
                    &[(160.0, 108.0), (710.0, 410.0), (494.0, 334.0)],
                ),
                (Route::Message, &[(658.0, 80.0)]),
                (Route::Offline, &[(281.0, 374.0), (511.0, 374.0)]),
                (Route::Setup, &[(608.0, 240.0), (150.0, 422.0)]),
                (
                    Route::SettingsWifi,
                    &[(700.0, 53.0), (538.0, 241.0), (538.0, 373.0)],
                ),
                (Route::SettingsSound, &[(550.0, 134.0), (538.0, 271.0)]),
                (Route::SettingsDisplay, &[(538.0, 140.0), (686.0, 140.0)]),
                (Route::SettingsVoice, &[(538.0, 140.0), (538.0, 207.0)]),
                (Route::SettingsPrivacy, &[(538.0, 132.0), (538.0, 217.0)]),
                (Route::SettingsAccounts, &[(538.0, 141.0), (538.0, 207.0)]),
                (Route::SettingsVideo, &[(538.0, 115.0), (538.0, 181.0)]),
                (Route::SettingsAbout, &[(538.0, 221.0), (538.0, 353.0)]),
            ];

            assert_eq!(main_taps.len(), all_pushed_routes().len());

            for &(route, points) in main_taps {
                ui.invoke_navigate(route);
                advance_ms(800, true);
                assert_eq!(ui.global::<Shell<'_>>().get_route(), route);
                assert!(
                    ui.get_push_x().abs() < 1.0,
                    "route {:?} push_x = {}",
                    route,
                    ui.get_push_x()
                );

                for &(x, y) in points {
                    tap(&ui, x, y);
                }
                if route == Route::Store {
                    assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::VideoHome);
                    edge_back(&ui);
                    assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::Store);
                }

                // A tap may have opened a screen-owned modal; the first edge
                // swipe closes it (modal-first back), the next one goes Home.
                if ui.invoke_has_overlay() {
                    edge_back(&ui);
                    assert!(!ui.invoke_has_overlay(), "modal stayed open on {:?}", route);
                }
                edge_back(&ui);
                assert_eq!(
                    ui.global::<Shell<'_>>().get_route(),
                    Route::None,
                    "edge_back failed for {:?}",
                    route
                );
                assert!(
                    (ui.get_push_x() - 800.0).abs() < 1.0,
                    "route {:?} push_x after back = {}",
                    route,
                    ui.get_push_x()
                );
            }

            // Verify explicit state-changing taps on screens that close or change theme.
            // The night clock asks before it leaves: one tap is only a hint.
            ui.invoke_navigate(Route::NightClock);
            advance_ms(800, true);
            tap(&ui, 400.0, 240.0);
            advance_ms(800, true);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::NightClock);
            tap(&ui, 400.0, 240.0);
            advance_ms(800, true);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::None);

            // The alarm screen's back button (top left).
            ui.invoke_navigate(Route::Alarm);
            advance_ms(800, true);
            tap(&ui, 64.0, 48.0);
            advance_ms(800, true);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::None);

            ui.invoke_navigate(Route::SettingsDisplay);
            advance_ms(800, true);
            tap(&ui, 538.0, 140.0);
            assert!(!ui.global::<Theme<'_>>().get_dark());
            tap(&ui, 686.0, 140.0);
            assert!(ui.global::<Theme<'_>>().get_dark());
            edge_back(&ui);
            assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::None);
        });
    }
}
