//! Navigation and snapshot harness for the native 1280 × 720 device UI.

use crate::{AppWindow, Device, MusicState, Route, VideoState};
use serde::Deserialize;
use slint::{ComponentHandle, Model, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

#[derive(Debug, Deserialize)]
struct Frame {
    file: String,
    hot: Vec<Hotspot>,
}

#[derive(Debug, Deserialize)]
struct Hotspot {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    to: String,
    // These are development labels, not rendered UI.
    label: String,
}

struct TourFrame {
    code: i32,
    area: &'static str,
    frame: Frame,
}

fn index(key: &str) -> Option<(i32, &'static str)> {
    let (area, ordinal) = key.rsplit_once('-')?;
    let (base, area) = match area {
        "system" => (0, "system"),
        "music" => (100, "music"),
        "video" => (200, "video"),
        "apps" => (300, "apps"),
        _ => return None,
    };
    Some((base + ordinal.parse::<i32>().ok()?, area))
}

fn frames() -> &'static [TourFrame] {
    static FRAMES: OnceLock<Vec<TourFrame>> = OnceLock::new();
    FRAMES.get_or_init(|| {
        let map: BTreeMap<String, Frame> =
            serde_json::from_str(include_str!("../ui/redesign/route-map.json"))
                .expect("valid redesign routes");
        let mut frames = map
            .into_iter()
            .map(|(key, frame)| {
                let (code, area) = index(&key).expect("known redesign area");
                TourFrame { code, area, frame }
            })
            .collect::<Vec<_>>();
        frames.sort_by_key(|frame| frame.code);
        frames
    })
}

fn at(code: i32) -> Option<&'static TourFrame> {
    frames()
        .binary_search_by_key(&code, |frame| frame.code)
        .ok()
        .map(|i| &frames()[i])
}

impl Hotspot {
    fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    fn destination(&self) -> Option<i32> {
        index(&self.to).map(|(code, _)| code)
    }
}

fn compatible_route(code: i32) -> Option<Route> {
    Some(match code {
        1 => Route::None,
        6 => Route::Controls,
        7 => Route::Alarm,
        8 | 9 => Route::Timers,
        10 => Route::NightClock,
        11 => Route::Day,
        12 => Route::Message,
        13 => Route::Offline,
        14..=16 => Route::Setup,
        101 | 108 | 114 | 115 | 116 | 122 | 124 => Route::Music,
        102 | 103 | 109 | 110 | 112 | 117 | 118 | 123 | 128 => Route::NowPlaying,
        104 | 119 | 120 | 121 => Route::Lyrics,
        105 => Route::Album,
        106 => Route::Queue,
        107 | 111 | 125 | 126 => Route::MusicSearch,
        201 => Route::VideoHome,
        202 | 203 | 213 => Route::VideoPlayer,
        204 => Route::VideoWatch,
        205 => Route::VideoComments,
        206 => Route::VideoSummary,
        207 => Route::VideoSettings,
        208 | 212 => Route::VideoSearch,
        209 => Route::VideoChannel,
        210 => Route::VideoSubscriptions,
        211 => Route::VideoLibrary,
        301 | 302 => Route::Apps,
        303 => Route::Store,
        304 => Route::AppDetail,
        305 => Route::ShoppingList,
        306 => Route::Converter,
        307..=310 => Route::Weather,
        313 => Route::SettingsWifi,
        314 => Route::SettingsSound,
        315 => Route::SettingsDisplay,
        316 => Route::SettingsVoice,
        317 => Route::SettingsPrivacy,
        318 => Route::SettingsAccounts,
        319 => Route::SettingsVideo,
        320 => Route::SettingsAbout,
        _ => return None,
    })
}

fn enter(ui: &AppWindow, destination: i32) {
    if destination == 2 {
        ui.invoke_open_face();
    } else if destination == 1 {
        ui.invoke_cancel();
    }
    if let Some(route) = compatible_route(destination) {
        ui.invoke_navigate(route);
    }
    let youtube = ui.global::<VideoState<'_>>();
    match destination {
        201 if youtube.get_feed_items().row_count() == 0 => youtube.invoke_request_feed(0),
        205 => youtube.invoke_load_comments(0),
        208 => youtube.invoke_request_search(youtube.get_search_query(), 0),
        210 => youtube.invoke_load_subscriptions(),
        211 => youtube.invoke_load_library(),
        _ => {}
    }
}

#[derive(Default)]
struct History(Vec<i32>);

impl History {
    fn push(&mut self, current: i32, next: i32) -> bool {
        if at(next).is_none() || current == next {
            return false;
        }
        if self.0.len() == 128 {
            self.0.remove(0);
        }
        self.0.push(current);
        true
    }

    fn back(&mut self) -> i32 {
        self.0.pop().unwrap_or(1)
    }
}

fn show(ui: &AppWindow, history: &RefCell<History>, next: i32) {
    if history.borrow_mut().push(ui.get_redesign_index(), next) {
        ui.set_redesign_index(next);
        enter(ui, next);
    }
}

fn current(ui: &AppWindow) -> i32 {
    let device = ui.global::<Device<'_>>();
    if device.get_alarm_ringing() || device.get_timer_ringing() {
        7
    } else {
        ui.get_redesign_index()
    }
}

fn video_index(x: f32, y: f32) -> usize {
    let column = ((x - 116.0) / 388.0).floor().clamp(0.0, 2.0) as usize;
    column + if y >= 385.0 { 3 } else { 0 }
}

fn transport(ui: &AppWindow, from: i32, next: i32, label: &str, x: f32, y: f32) -> bool {
    let music = ui.global::<MusicState<'_>>();
    let video = ui.global::<VideoState<'_>>();
    // Activation belongs to actual media models; fixture cards never launch a
    // made-up stream when the data source is empty.
    if next == 202 && matches!(from, 201 | 204 | 208 | 209 | 210 | 211) {
        let (model, row) = match from {
            201 => (video.get_feed_items(), video_index(x, y)),
            204 => (
                video.get_up_next(),
                ((x - 56.0) / 400.0).floor().clamp(0.0, 2.0) as usize,
            ),
            208 => (
                video.get_search_videos(),
                ((x - 56.0) / 400.0).floor().clamp(0.0, 2.0) as usize,
            ),
            209 => (
                video.get_channel_videos(),
                ((x - 56.0) / 300.0).floor().clamp(0.0, 3.0) as usize,
            ),
            210 => (
                video.get_subs_videos(),
                ((x - 56.0) / 400.0).floor().clamp(0.0, 2.0) as usize,
            ),
            _ => (video.get_library_continue(), 0),
        };
        if let Some(card) = model.row_data(row) {
            video.invoke_open_video(
                card.vid,
                card.cid,
                card.title,
                card.channel,
                card.duration_secs,
                card.thumb_url,
            );
        }
    }
    if from == 203 || from == 213 {
        if label.contains("Back 10") {
            video.invoke_seek_seconds(-10);
            return true;
        } else if label.contains("Forward 10") {
            video.invoke_seek_seconds(10);
            return true;
        } else if label.contains("Scrub") {
            video.invoke_set_progress((x - 56.0) / 1168.0);
        } else if next == 202 && x > 470.0 && x < 820.0 && y > 235.0 && y < 470.0 {
            video.invoke_toggle_play();
            return true;
        }
    }
    if from == 207 && next == 203 && (469.0..649.0).contains(&y) {
        let row = ((y - 469.0) / 60.0).floor().clamp(0.0, 2.0) as usize;
        if x < 436.0 {
            let speed = [0, 1, 3][row];
            video.set_speed_idx(speed);
            video.invoke_player_set_speed(speed);
        } else if x < 825.0 {
            let quality = [0, 1, 2][row];
            video.set_quality_idx(quality);
            video.invoke_player_set_quality(quality);
        } else {
            video.invoke_select_subtitles([3, 2, 1][row]);
        }
    }
    if next == 209 {
        let card = if from == 201 {
            video.get_feed_items().row_data(video_index(x, y))
        } else {
            None
        };
        let (cid, channel) = card.map_or_else(
            || (video.get_current_cid(), video.get_current_channel()),
            |card| (card.cid, card.channel),
        );
        if !cid.is_empty() {
            video.invoke_open_channel(cid, channel);
        }
    }
    if from == 206
        && next == 203
        && let Some(chapter) = video
            .get_chapters()
            .row_data(((x - 56.0) / 400.0).floor().clamp(0.0, 2.0) as usize)
    {
        video.invoke_set_progress(
            chapter.start_secs as f32 / video.get_duration_secs().max(1) as f32,
        );
    }
    if matches!(from, 101 | 107) && next == 105 {
        let albums = if from == 107 {
            music.get_ytm_search_albums()
        } else {
            music.get_ytm_mixes()
        };
        if let Some(album) = albums.row_data(0) {
            music.invoke_open_ytm_album(
                album.id,
                album.is_playlist,
                album.title,
                album.subtitle,
                album.cover_url,
            );
        }
    }
    if matches!(from, 101 | 105 | 106 | 107) && next == 102 && label.starts_with("Play") {
        let (model, row) = match from {
            105 => (
                music.get_album_tracks(),
                if x < 565.0 {
                    0
                } else {
                    ((y - 64.0) / 119.0).max(0.0) as usize
                },
            ),
            106 => (
                music.get_queue_tracks(),
                ((y - 128.0) / 134.0).max(0.0) as usize,
            ),
            107 => (music.get_ytm_search_tracks(), 0),
            _ => (music.get_ytm_continue(), 0),
        };
        if let Some(track) = model.row_data(row) {
            music.invoke_play_ytm_track(
                track.id,
                track.title,
                track.artists,
                track.album,
                track.duration_secs,
                track.cover_url,
            );
        }
    }
    if from == 103 || from == 112 {
        if label.starts_with("Pause") {
            music.invoke_toggle_play();
        } else if label.starts_with("Previous") {
            music.invoke_playback_step(-1);
            return true;
        } else if label.starts_with("Next") {
            music.invoke_playback_step(1);
            return true;
        } else if label.starts_with("Scrub") {
            music.invoke_set_progress((x - 616.0) / 520.0);
        }
    }
    if next == 104 && !music.get_current_track_id().is_empty() {
        music.invoke_load_lyrics(
            music.get_current_track_id(),
            music.get_track_title(),
            music.get_track_artist(),
            music.get_duration_secs(),
        );
    }
    false
}

fn hit(ui: &AppWindow, history: &RefCell<History>, code: i32, hot: &Hotspot, x: f32, y: f32) {
    if let Some(next) = hot.destination()
        && !transport(ui, code, next, &hot.label, x, y)
    {
        show(ui, history, next);
    }
}

pub struct Runtime {
    _boot: Timer,
    _cover: Timer,
}

pub fn wire(ui: &AppWindow, reduced_motion: bool) -> Runtime {
    let history = Rc::new(RefCell::new(History::default()));
    let ui_weak = ui.as_weak();
    let tap_history = history.clone();
    ui.on_redesign_tap(move |x, y| {
        let Some(ui) = ui_weak.upgrade() else { return };
        let code = current(&ui);
        if let Some(spot) =
            at(code).and_then(|frame| frame.frame.hot.iter().find(|h| h.contains(x, y)))
        {
            hit(&ui, &tap_history, code, spot, x, y);
        }
    });

    let ui_weak = ui.as_weak();
    let drag_history = history.clone();
    ui.on_redesign_drag(move |x0, y0, x, y| {
        let Some(ui) = ui_weak.upgrade() else { return };
        let code = current(&ui);
        let dx = x - x0;
        let dy = y - y0;
        if matches!(code, 103 | 112 | 203 | 213)
            && let Some(spot) = at(code).and_then(|frame| {
                frame
                    .frame
                    .hot
                    .iter()
                    .find(|h| h.label.starts_with("Scrub") && h.contains(x0, y0))
            })
        {
            hit(&ui, &drag_history, code, spot, x, y);
            return;
        }
        if code == 6 && y0 > 630.0 && dy < -56.0 && dy.abs() > dx.abs() {
            ui.invoke_redesign_back();
        } else if code == 301 && dx < -64.0 && dx.abs() > dy.abs() {
            show(&ui, &drag_history, 302);
        } else if x0 < 62.0 && dx > 62.0 && dx > dy.abs() {
            ui.invoke_redesign_back();
        } else if y0 > 648.0 && dy < -56.0 && dy.abs() > dx.abs() {
            show(&ui, &drag_history, if code == 1 { 301 } else { 1 });
        } else if y0 < 60.0 && dy > 56.0 && dy > dx.abs() && code == 1 {
            show(&ui, &drag_history, 6);
        } else if let Some(frame) = at(code) {
            let keyword = if dy.abs() > dx.abs() {
                if dy < 0.0 { "swipe up" } else { "pull down" }
            } else if dx < 0.0 {
                "swipe left"
            } else {
                "swipe right"
            };
            if let Some(spot) = frame
                .frame
                .hot
                .iter()
                .find(|h| h.label.to_ascii_lowercase().contains(keyword))
            {
                hit(&ui, &drag_history, code, spot, x, y);
            }
        }
    });
    let reset_history = history.clone();
    let ui_weak = ui.as_weak();
    ui.on_redesign_home(move || {
        if let Some(ui) = ui_weak.upgrade() {
            reset_history.borrow_mut().0.clear();
            ui.set_redesign_index(1);
        }
    });
    let ui_weak = ui.as_weak();
    ui.on_redesign_back(move || {
        let Some(ui) = ui_weak.upgrade() else { return };
        let next = history.borrow_mut().back();
        ui.set_redesign_index(next);
        enter(&ui, next);
    });
    let boot = Timer::default();
    if !reduced_motion {
        ui.set_redesign_intro(true);
        let ui_weak = ui.as_weak();
        boot.start(
            TimerMode::SingleShot,
            Duration::from_millis(570),
            move || {
                if let Some(ui) = ui_weak.upgrade() {
                    ui.set_redesign_intro(false);
                }
            },
        );
    }
    let cover = Timer::default();
    let last = RefCell::new(None);
    let ui_weak = ui.as_weak();
    cover.start(TimerMode::Repeated, Duration::from_millis(450), move || {
        let Some(ui) = ui_weak.upgrade() else { return };
        if !(100..200).contains(&ui.get_redesign_index()) {
            return;
        }
        let music = ui.global::<MusicState<'_>>();
        if !music.get_has_current_cover() {
            ui.set_redesign_has_cover_halo(false);
            last.borrow_mut().take();
            return;
        }
        let cover = music.get_current_cover();
        if last.borrow().as_ref() == Some(&cover) {
            return;
        }
        let halo = crate::redesign_halo::cover_halo(&cover);
        ui.set_redesign_has_cover_halo(halo.is_some());
        if let Some(halo) = halo {
            ui.set_redesign_cover_halo(halo);
        }
        *last.borrow_mut() = Some(cover);
    });
    Runtime {
        _boot: boot,
        _cover: cover,
    }
}

pub fn capture_tour(
    ui: AppWindow,
    output: Option<PathBuf>,
) -> Result<(), Box<dyn std::error::Error>> {
    let ui_weak = ui.as_weak();
    ui.set_redesign_preview(true);
    ui.set_redesign_enabled(true);
    ui.set_reduced_motion(true);
    ui.window().set_size(slint::PhysicalSize::new(1280, 720));
    let out = output.unwrap_or_else(|| PathBuf::from("redesign-captures"));
    let issue = Rc::new(RefCell::new(None));
    let issue_timer = issue.clone();
    let shot = Cell::new(0);
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_millis(270), move || {
        let Some(ui) = ui_weak.upgrade() else { return };
        let next = shot.get();
        let Some(frame) = frames().get(next) else {
            let _ = slint::quit_event_loop();
            return;
        };
        let destination = out.join(frame.area).join(&frame.frame.file);
        if let Err(failure) = crate::app::save_window_snapshot(&ui, &destination) {
            *issue_timer.borrow_mut() = Some(failure);
            let _ = slint::quit_event_loop();
            return;
        }
        println!("Captured {}", destination.display());
        shot.set(next + 1);
        if let Some(upcoming) = frames().get(next + 1) {
            ui.set_redesign_index(upcoming.code);
        }
    });
    ui.run()?;
    if let Some(failure) = issue.borrow_mut().take() {
        return Err(std::io::Error::other(failure).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeSet, VecDeque};

    #[test]
    fn design_routes_are_reachable_and_inside_the_panel() {
        assert_eq!(frames().len(), 82);
        let mut seen = BTreeSet::from([1]);
        let mut pending = VecDeque::from([1]);
        while let Some(code) = pending.pop_front() {
            let frame = at(code).expect("known frame");
            assert!(
                frame
                    .frame
                    .hot
                    .iter()
                    .any(|spot| spot.destination() != Some(code))
            );
            for hot in &frame.frame.hot {
                let destination = hot.destination().expect("native route");
                assert!(at(destination).is_some());
                assert!(hot.x >= 0.0 && hot.y >= 0.0 && hot.w > 0.0 && hot.h > 0.0);
                assert!(hot.x + hot.w <= 1280.0 && hot.y + hot.h <= 720.0);
                if seen.insert(destination) {
                    pending.push_back(destination);
                }
            }
        }
        assert_eq!(seen.len(), frames().len());
    }

    #[test]
    fn navigation_rejects_bad_routes_and_remembers_back() {
        let mut history = History::default();
        assert!(!history.push(1, 999));
        assert!(!history.push(1, 1));
        assert!(history.push(1, 301));
        assert!(history.push(301, 101));
        assert_eq!(
            (history.back(), history.back(), history.back()),
            (301, 1, 1)
        );
    }
}
