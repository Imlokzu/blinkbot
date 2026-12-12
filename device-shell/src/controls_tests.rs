//! Real pointer coverage for the same single Control Center used by both entry points.
use crate::{AppWindow, Chrome, Controls, Device, Media, Route, SettingsState, Shell};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model};
use std::time::Duration;

/// Navigation springs integrate wall-clock time (`Instant`), so settling a
/// slide needs real time as well as mocked Slint time.
fn settle(ms: u64) {
    for _ in 0..(ms / 16).max(1) {
        std::thread::sleep(Duration::from_millis(8));
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(16));
        slint::platform::update_timers_and_animations();
    }
}
fn advance(ms: u64) {
    for _ in 0..(ms / 16).max(1) {
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(16));
        slint::platform::update_timers_and_animations();
    }
}
fn down(ui: &AppWindow, x: f32, y: f32) {
    ui.window().dispatch_event(WindowEvent::PointerPressed {
        position: LogicalPosition::new(x, y),
        button: PointerEventButton::Left,
    });
}
fn up(ui: &AppWindow, x: f32, y: f32) {
    ui.window().dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(x, y),
        button: PointerEventButton::Left,
    });
    advance(320);
}
fn tap(ui: &AppWindow, x: f32, y: f32) {
    down(ui, x, y);
    advance(32);
    up(ui, x, y);
}
fn drag(ui: &AppWindow, x0: f32, y0: f32, x1: f32, y1: f32) {
    down(ui, x0, y0);
    for step in 1..=12 {
        advance(16);
        let t = step as f32 / 12.0;
        ui.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t),
        });
    }
    up(ui, x1, y1);
}
fn run(test: impl FnOnce(AppWindow) + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(move || {
            i_slint_backend_testing::init_no_event_loop();
            let ui = AppWindow::new().unwrap();
            // The window size is only preferred now; pin the design size so
            // the test coordinates below are canvas pixels.
            ui.window().set_size(slint::LogicalSize::new(800., 480.));
            let _app = crate::app::wire(&ui, &crate::app::Options::default());
            ui.show().unwrap();
            ui.global::<Shell<'_>>().set_route(Route::Controls);
            ui.set_push_x(0.0);
            advance(400);
            test(ui);
        })
        .unwrap()
        .join()
        .unwrap();
}
fn order(ui: &AppWindow) -> Vec<i32> {
    ui.global::<Controls<'_>>()
        .get_tiles()
        .iter()
        .map(|tile| tile.kind)
        .collect()
}

#[test]
fn headless_controls_shared_toggles_vertical_drag_and_media() {
    run(|ui| {
        ui.global::<Media<'_>>()
            .invoke_demo_play("Control test".into(), "Artist".into());
        let settings = ui.global::<SettingsState<'_>>();
        tap(&ui, 596.0, 156.0);
        assert!(!settings.get_wifi_on());
        let initial_volume = settings.get_volume();
        tap(&ui, 596.0, 268.0);
        assert_eq!(settings.get_volume(), 0.0);
        tap(&ui, 596.0, 268.0);
        assert_eq!(settings.get_volume(), initial_volume);
        tap(&ui, 148.0, 380.0);
        assert!(settings.get_dnd_on());
        let night = settings.get_night_clock();
        tap(&ui, 260.0, 380.0);
        assert_ne!(settings.get_night_clock(), night);
        tap(&ui, 372.0, 380.0);
        assert!(!settings.get_mic_on());
        let output = settings.get_output_idx();
        tap(&ui, 484.0, 380.0);
        assert_eq!(settings.get_output_idx(), (output + 1) % 3);
        drag(&ui, 372.0, 290.0, 372.0, 130.0);
        assert!(ui.global::<Device<'_>>().get_brightness() > 0.85);
        drag(&ui, 484.0, 130.0, 484.0, 290.0);
        assert!(settings.get_volume() < 0.2);
        // Media transports go to the source that owns Media, not screen data.
        let media = ui.global::<Media<'_>>();
        media.invoke_demo_play("Control test".into(), "Artist".into());
        assert!(media.get_playing());
        tap(&ui, 204.0, 254.0);
        assert!(!media.get_playing());
        media.invoke_play_pause();
        assert!(media.get_playing());
        tap(&ui, 280.0, 296.0);
        assert!(media.get_progress() > 0.8);
        // Open the sheet over Home and observe the very same device values.
        ui.global::<Shell<'_>>().set_route(Route::None);
        ui.set_push_x(800.0);
        advance(320);
        drag(&ui, 400.0, 2.0, 400.0, 250.0);
        assert!(ui.global::<Chrome<'_>>().get_quick_open());
        tap(&ui, 624.0, 156.0);
        assert!(settings.get_wifi_on());
        // Outside closes without toggling anything behind it.
        tap(&ui, 30.0, 240.0);
        assert!(!ui.global::<Chrome<'_>>().get_quick_open());
        assert!(!settings.get_mic_on());
    });
}

#[test]
fn headless_controls_long_press_remove_add_reorder_cancel_done() {
    run(|ui| {
        ui.global::<Media<'_>>()
            .invoke_demo_play("Control test".into(), "Artist".into());
        let original = order(&ui);
        down(&ui, 148.0, 380.0);
        advance(720);
        up(&ui, 148.0, 380.0);
        let controls = ui.global::<Controls<'_>>();
        assert!(controls.get_editing());
        // Edit interactions must not also change device state.
        assert!(!ui.global::<SettingsState<'_>>().get_dnd_on());
        // Remove Wi-Fi using its corner's >=44px target.
        tap(&ui, 624.0, 126.0);
        assert!(!order(&ui).contains(&3));
        tap(&ui, 520.0, 64.0);
        assert!(controls.get_tray());
        // Tray: second row, first column is Wi-Fi.
        tap(&ui, 180.0, 252.0);
        assert!(order(&ui).contains(&3));
        assert!(!controls.get_tray());
        let before = order(&ui);
        let cells = controls.get_tiles();
        let from = cells.row_data(3).unwrap();
        let to = cells.row_data(4).unwrap();
        drag(
            &ui,
            98.0 + from.column as f32 * 112.0 + 30.0,
            106.0 + from.row as f32 * 112.0 + 60.0,
            98.0 + to.column as f32 * 112.0 + 30.0,
            106.0 + to.row as f32 * 112.0 + 60.0,
        );
        let mut expected = before;
        let moved = expected.remove(3);
        expected.insert(4, moved);
        assert_eq!(order(&ui), expected);
        tap(&ui, 140.0, 64.0);
        assert!(!controls.get_editing());
        assert_eq!(order(&ui), original);
        // Done establishes the next Cancel snapshot even in isolated headless mode.
        controls.invoke_begin();
        controls.invoke_remove(3);
        controls.invoke_done();
        let committed = order(&ui);
        controls.invoke_begin();
        controls.invoke_remove(2);
        controls.invoke_cancel();
        assert_eq!(order(&ui), committed);
    });
}

#[test]
fn headless_wide_controls_drag_continuously_and_leave_edge_back_available() {
    run(|ui| {
        ui.window().set_size(slint::LogicalSize::new(1280., 720.));
        advance(400);
        ui.global::<Shell<'_>>().set_route(Route::Controls);
        ui.set_push_x(0.0);
        let width = ui.global::<crate::Theme<'_>>().get_design_w();
        assert!((width - 853.3333).abs() < 0.01);
        // Idle media is absent; brightness is the first tall tile after repacking.
        let x = ((width - 56. - 608.) / 2. + 30. + 50.) * 1.5;
        down(&ui, x, 280. * 1.5);
        ui.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, 150. * 1.5),
        });
        advance(32);
        let level = ui.global::<Device<'_>>().get_brightness();
        assert!(level > 0.7, "continuous brightness: {level}");
        up(&ui, x, 150. * 1.5);
        // The strip at the top must not steal a left-edge swipe.
        ui.invoke_navigate(Route::Music);
        advance(600);
        drag(&ui, 4. * 1.5, 12. * 1.5, 600. * 1.5, 12. * 1.5);
        settle(800);
        assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::None);
    });
}

#[test]
fn headless_now_playing_sliders_update_before_release_and_clamp() {
    // Finger-style drags (timed steps, like `drag`) on the Now Playing
    // scrubber (x 380..760, y 229) and volume bar (x 416..760, y ~420):
    // the value follows the finger before release and clamps past the ends.
    fn move_to(ui: &AppWindow, from: (f32, f32), to: (f32, f32)) {
        for step in 1..=10 {
            advance(16);
            let t = step as f32 / 10.0;
            ui.window().dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(
                    from.0 + (to.0 - from.0) * t,
                    from.1 + (to.1 - from.1) * t,
                ),
            });
        }
    }
    run(|ui| {
        let music = ui.global::<crate::MusicState<'_>>();
        music.set_yt_source(false);
        music.set_track_title("Pointer fixture".into());
        music.set_duration_secs(240);
        ui.invoke_navigate(Route::NowPlaying);
        settle(800);
        down(&ui, 420., 232.);
        move_to(&ui, (420., 232.), (665., 232.));
        // Window pixels map through the dock's fit scale, so only require that
        // the value moved with the finger before release, not an exact level.
        let mid = music.get_progress();
        assert!(mid > 0.4 && mid < 0.99, "progress mid-drag {mid}");
        move_to(&ui, (665., 232.), (790., 232.));
        up(&ui, 790., 232.);
        assert!(
            music.get_progress() > 0.99,
            "progress {}",
            music.get_progress()
        );
        down(&ui, 450., 420.);
        move_to(&ui, (450., 420.), (674., 420.));
        let mid = music.get_volume();
        assert!(mid > 0.4 && mid < 0.99, "volume mid-drag {mid}");
        move_to(&ui, (674., 420.), (390., 420.));
        up(&ui, 390., 420.);
        assert!(music.get_volume() < 0.01, "volume {}", music.get_volume());
    });
}

#[test]
fn headless_back_closes_settings_modal_before_popping_history() {
    run(|ui| {
        ui.invoke_navigate(Route::SettingsPrivacy);
        advance(600);
        let settings = ui.global::<SettingsState<'_>>();
        settings.set_memory_open(true);
        assert!(ui.invoke_has_overlay());
        ui.invoke_back();
        assert!(!settings.get_memory_open());
        assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::SettingsPrivacy);
        assert!(!ui.invoke_has_overlay());
        ui.invoke_back();
        settle(800);
        assert_eq!(ui.global::<Shell<'_>>().get_route(), Route::None);
    });
}
