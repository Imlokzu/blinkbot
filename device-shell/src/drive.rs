//! Interactive driver (`--drive <out-dir>`): lets a tester, human or agent,
//! use the real app with a finger from a script or a terminal.
//!
//! Commands are read from stdin, one per line. Each one is executed on the UI
//! thread with real window pointer events (the same path as the touch panel),
//! the app is given time to settle, a screenshot is saved to
//! `<out-dir>/NNN-<command>.png`, and one JSON line is printed to stdout:
//!
//! ```text
//! {"n":3,"cmd":"tap 120 400","ok":true,"shot":"/out/003-tap.png","route":"music","page":"home",...}
//! ```
//!
//! Coordinates are window pixels at the selected --size, origin top-left.
//! Type `help` for the command list. stdin EOF or `quit` closes the app.

use std::collections::VecDeque;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Timer, Weak};

use chrono::{Local, Timelike};

use crate::walk::{face_slug, route_slug};
use crate::{
    AppWindow, Chrome, Device, Media, MusicState, Route, SettingsState, Shell, Theme, VideoState,
};
use crate::{app, intents};

const HELP: &str = "\
commands (x y in window pixels at the selected --size, ms optional):
  tap X Y                 press and release (a normal finger tap)
  double X Y              two taps for the player's seek ripple
  press|move|release X Y   individual pointer event (capture a held scrub)
  long X Y [MS]           long press, default 700 ms
  swipe X0 Y0 X1 Y1 [MS]  drag in a straight line, default 220 ms
  back                    edge swipe from the left edge (system back)
  rail                    edge swipe from the right edge (opens the rail)
  wait MS                 let time pass (timers, animations)
  shot [NAME]             screenshot only
  state                   report state only, no screenshot
  video ID                open and play a YouTube video in the watch screen
  go ROUTE                jump straight to a screen by slug (debug shortcut)
  say \"TEXT\"              speak a local command, e.g. say \"таймер 5 хвилин паста\"
  ring alarm              make an alarm ring now (debug shortcut)
  ring timer [SECS]       start a timer that rings in SECS seconds, default 3
  media play \"T\" \"A\"      start the demo player on a track
  media pause|next|prev|stop|seek P   drive that player
  ambient                 show the idle (ambient) screen now
  wake                    leave it, as any touch does
  help                    this text
  quit                    close the app
every command prints one JSON line and (except state/help) saves a PNG";

const SETTLE_MS: u64 = 450;

/// One input step on the UI thread.
enum Step {
    Press(f32, f32),
    Move(f32, f32),
    Release(f32, f32),
    Wait(u64),
    Navigate(Route),
    Video(String),
    /// A local voice/text command, parsed by `intents`.
    Say(String),
    /// A ringing alarm (`alarm`) or a new timer that rings in `secs` (`timer`).
    Ring(String, i32),
}

/// What a `media` line asks the universal player to do.
enum MediaCmd {
    Play(String, String),
    Pause,
    Next,
    Previous,
    Stop,
    Seek(f32),
}

enum Cmd {
    Steps {
        steps: Vec<Step>,
        shot: Option<String>,
    },
    Media(MediaCmd),
    /// Show (true) or leave (false) the ambient screen.
    Ambient(bool),
    State,
    Help,
    Quit,
}

/// Removes one pair of surrounding quotes (`"..."`, `'...'`, `«...»`).
fn strip_quotes(s: &str) -> String {
    let mut chars = s.chars();
    if let (Some(first), Some(last)) = (chars.next(), s.chars().last()) {
        let paired = matches!(
            (first, last),
            ('"', '"') | ('\'', '\'') | ('«', '»') | ('“', '”')
        );
        if paired && s.chars().count() >= 2 {
            return s.chars().skip(1).take(s.chars().count() - 2).collect();
        }
    }
    s.to_owned()
}

/// Splits `line` into words, keeping a "quoted run" together (a track title
/// or an artist name may hold spaces).
fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut in_word = false;
    for c in line.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                in_word = true;
            }
            c if c.is_whitespace() && !quoted => {
                if in_word {
                    out.push(std::mem::take(&mut cur));
                    in_word = false;
                }
            }
            c => {
                cur.push(c);
                in_word = true;
            }
        }
    }
    if in_word {
        out.push(cur);
    }
    out
}

fn parse_media(rest: &str) -> Result<Cmd, String> {
    let words = words(rest);
    let Some(word) = words.first() else {
        return Err("`media` needs play|pause|next|prev|stop|seek".into());
    };
    Ok(Cmd::Media(match word.as_str() {
        "play" => {
            let title = words
                .get(1)
                .ok_or_else(|| "`media play` needs a title".to_owned())?;
            let artist = words.get(2).map_or("", String::as_str);
            MediaCmd::Play(title.clone(), artist.to_owned())
        }
        "pause" | "toggle" => MediaCmd::Pause,
        "next" => MediaCmd::Next,
        "prev" | "previous" => MediaCmd::Previous,
        "stop" => MediaCmd::Stop,
        "seek" => {
            let p = words
                .get(1)
                .and_then(|s| s.parse::<f32>().ok())
                .ok_or_else(|| "`media seek` needs 0..1".to_owned())?;
            MediaCmd::Seek(p.clamp(0.0, 1.0))
        }
        other => return Err(format!("unknown `media` command `{other}`")),
    }))
}

fn parse(line: &str) -> Result<Cmd, String> {
    let mut it = line.split_whitespace();
    let word = it.next().unwrap_or("").to_ascii_lowercase();
    if word == "media" {
        return parse_media(line.trim_start_matches(|c: char| !c.is_whitespace()));
    }
    let nums: Vec<f32> = it.clone().filter_map(|s| s.parse().ok()).collect();
    let need = |n: usize| -> Result<(), String> {
        if nums.len() < n {
            Err(format!("`{word}` needs {n} numbers"))
        } else {
            Ok(())
        }
    };
    let drag = |x0: f32, y0: f32, x1: f32, y1: f32, ms: u64| -> Vec<Step> {
        let n = ((ms / 16).max(4)) as usize;
        let mut v = vec![Step::Press(x0, y0)];
        for i in 1..=n {
            let f = i as f32 / n as f32;
            v.push(Step::Wait(ms / n as u64));
            v.push(Step::Move(x0 + (x1 - x0) * f, y0 + (y1 - y0) * f));
        }
        v.push(Step::Wait(16));
        v.push(Step::Release(x1, y1));
        v
    };
    let ms = |i: usize, d: u64| nums.get(i).map_or(d, |v| v.max(0.0) as u64);
    let with_settle = |mut v: Vec<Step>, settle: u64| {
        v.push(Step::Wait(settle));
        v
    };
    Ok(match word.as_str() {
        "video" => {
            let id = it.next().ok_or("`video` needs a YouTube video ID")?;
            if id.len() != 11
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
            {
                return Err("`video` needs an 11-character YouTube video ID".into());
            }
            Cmd::Steps {
                steps: vec![Step::Video(id.to_owned()), Step::Wait(700)],
                shot: Some("video".into()),
            }
        }
        "tap" => {
            need(2)?;
            let (x, y) = (nums[0], nums[1]);
            Cmd::Steps {
                steps: with_settle(
                    vec![Step::Press(x, y), Step::Wait(40), Step::Release(x, y)],
                    SETTLE_MS,
                ),
                shot: Some("tap".into()),
            }
        }
        "double" => {
            need(2)?;
            let (x, y) = (nums[0], nums[1]);
            Cmd::Steps {
                steps: with_settle(
                    vec![
                        Step::Press(x, y),
                        Step::Wait(35),
                        Step::Release(x, y),
                        Step::Wait(100),
                        Step::Press(x, y),
                        Step::Wait(35),
                        Step::Release(x, y),
                    ],
                    100,
                ),
                shot: Some("double".into()),
            }
        }
        "press" | "move" | "release" => {
            need(2)?;
            let (x, y) = (nums[0], nums[1]);
            let event = match word.as_str() {
                "press" => Step::Press(x, y),
                "move" => Step::Move(x, y),
                _ => Step::Release(x, y),
            };
            Cmd::Steps {
                steps: with_settle(vec![event], 100),
                shot: Some(word.clone()),
            }
        }
        "long" => {
            need(2)?;
            let (x, y) = (nums[0], nums[1]);
            Cmd::Steps {
                steps: with_settle(
                    vec![
                        Step::Press(x, y),
                        Step::Wait(ms(2, 700)),
                        Step::Release(x, y),
                    ],
                    SETTLE_MS,
                ),
                shot: Some("long".into()),
            }
        }
        "swipe" => {
            need(4)?;
            Cmd::Steps {
                steps: with_settle(drag(nums[0], nums[1], nums[2], nums[3], ms(4, 220)), 700),
                shot: Some("swipe".into()),
            }
        }
        "back" => Cmd::Steps {
            steps: with_settle(drag(4.0, 240.0, 420.0, 240.0, 220), 700),
            shot: Some("back".into()),
        },
        "rail" => Cmd::Steps {
            steps: with_settle(drag(797.0, 240.0, 560.0, 240.0, 220), 700),
            shot: Some("rail".into()),
        },
        "wait" => {
            need(1)?;
            Cmd::Steps {
                steps: vec![Step::Wait(ms(0, 0))],
                shot: Some("wait".into()),
            }
        }
        "shot" => {
            let name = line.split_whitespace().nth(1).unwrap_or("shot");
            let clean: String = name
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            Cmd::Steps {
                steps: vec![],
                shot: Some(clean),
            }
        }
        "go" => {
            let slug = line
                .split_whitespace()
                .nth(1)
                .ok_or("`go` needs a route slug")?;
            // Both spellings work: `video-home` (docs, scripts) and
            // `video_home` (the canonical slug).
            let normalized = slug.replace('-', "_");
            let route = crate::walk::all_pushed_routes()
                .iter()
                .copied()
                .find(|r| route_slug(*r) == normalized)
                .ok_or_else(|| format!("unknown route `{slug}`"))?;
            Cmd::Steps {
                steps: vec![Step::Navigate(route), Step::Wait(700)],
                shot: Some(format!("go-{slug}")),
            }
        }
        "say" => {
            // Everything after the word, one pair of quotes removed.
            let rest = line
                .trim()
                .split_once(char::is_whitespace)
                .map_or("", |(_, r)| r.trim());
            let text = strip_quotes(rest);
            if text.is_empty() {
                return Err("`say` needs text, e.g. say \"timer 5 minutes\"".into());
            }
            Cmd::Steps {
                steps: with_settle(vec![Step::Say(text)], 600),
                shot: Some("say".into()),
            }
        }
        "ring" => {
            let what = line
                .split_whitespace()
                .nth(1)
                .unwrap_or("alarm")
                .to_ascii_lowercase();
            if what != "alarm" && what != "timer" {
                return Err(format!(
                    "`ring {what}`: try `ring alarm` or `ring timer [SECS]`"
                ));
            }
            let secs = nums.first().map_or(3, |v| v.max(1.0) as i32);
            let settle = if what == "timer" {
                secs as u64 * 1000 + 600
            } else {
                900
            };
            Cmd::Steps {
                steps: with_settle(vec![Step::Ring(what.clone(), secs)], settle),
                shot: Some(format!("ring-{what}")),
            }
        }
        "ambient" => Cmd::Ambient(true),
        "wake" => Cmd::Ambient(false),
        "state" => Cmd::State,
        "help" | "?" => Cmd::Help,
        "quit" | "exit" => Cmd::Quit,
        "" => return Err("empty".into()),
        other => return Err(format!("unknown command `{other}` (try `help`)")),
    })
}

fn esc(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            '"' => vec!['\\', '"'],
            '\\' => vec!['\\', '\\'],
            '\n' => vec!['\\', 'n'],
            c => vec![c],
        })
        .collect()
}

/// What a tester needs to know about where they are, as JSON fields.
fn state_fields(ui: &AppWindow) -> String {
    let shell = ui.global::<Shell<'_>>();
    let route = shell.get_route();
    let page_x = ui.get_page_x();
    let push_x = ui.get_push_x();
    let page = if route != Route::None && push_x < 400.0 {
        "pushed"
    } else if page_x < -400.0 {
        "face"
    } else {
        "home"
    };
    let set = ui.global::<SettingsState<'_>>();
    let music = ui.global::<MusicState<'_>>();
    let chrome = ui.global::<Chrome<'_>>();
    let media = ui.global::<Media<'_>>();
    format!(
        "\"route\":\"{}\",\"page\":\"{page}\",\"face\":\"{}\",\"push_x\":{push_x:.0},\"page_x\":{page_x:.0},\"dark\":{},\"quiet\":{},\"mic_on\":{},\"playing\":{},\"track\":\"{}\",\"bright\":{:.2},\"vol\":{:.2},\"quick\":{},\"ambient\":{},\"now\":{},\"media_playing\":{},\"media\":\"{}\",\"source\":\"{}\",\"pos\":{:.1},\"out\":{},\"video_frame\":{},\"video_playing\":{},\"video_progress\":{:.4},\"video_hud\":{},\"video_captions\":{},\"video_quality\":{},\"video_speed\":{},\"video_subtitle\":{},\"video_ripple\":{},\"video_subtitle_text\":\"{}\"",
        if route == Route::None {
            "none"
        } else {
            route_slug(route)
        },
        face_slug(shell.get_face_state()),
        ui.global::<Theme<'_>>().get_dark(),
        set.get_dnd_on(),
        set.get_mic_on(),
        music.get_playing(),
        esc(&music.get_track_title()),
        set.get_brightness(),
        set.get_volume(),
        chrome.get_quick_open(),
        chrome.get_ambient(),
        media.get_present(),
        media.get_playing(),
        esc(&media.get_title()),
        esc(&media.get_app()),
        media.get_position(),
        set.get_output_idx(),
        ui.global::<VideoState<'_>>().get_has_video_frame(),
        ui.global::<VideoState<'_>>().get_playing(),
        ui.global::<VideoState<'_>>().get_progress(),
        ui.global::<VideoState<'_>>().get_hud_visible(),
        ui.global::<VideoState<'_>>().get_captions_on(),
        ui.global::<VideoState<'_>>().get_quality_idx(),
        ui.global::<VideoState<'_>>().get_speed_idx(),
        ui.global::<VideoState<'_>>().get_subtitle_idx(),
        ui.global::<VideoState<'_>>().get_seek_ripple(),
        esc(&ui.global::<VideoState<'_>>().get_subtitle_text()),
        // Extra fields below retain full clock precision for switch evidence.
    ) + &format!(
        ",\"timestamp_ms\":{},\"video_position\":{:.3},\"video_switching\":{},\"video_loading\":{},\"video_buffering\":{}",
        chrono::Utc::now().timestamp_millis(),
        ui.global::<VideoState<'_>>().get_progress()
            * ui.global::<VideoState<'_>>().get_duration_secs() as f32,
        ui.global::<VideoState<'_>>().get_switching_quality(),
        ui.global::<VideoState<'_>>().get_loading(),
        ui.global::<VideoState<'_>>().get_buffering()
    )
}

/// Saves the screen at the current window size, so a pixel in the PNG is the
/// coordinate to tap. HiDPI snapshots are box-filtered down.
fn save_logical_png(ui: &AppWindow, path: &std::path::Path) -> Result<(), String> {
    let buf = ui
        .window()
        .take_snapshot()
        .map_err(|e| format!("take_snapshot failed: {e}"))?;
    let (w, h) = (buf.width() as usize, buf.height() as usize);
    let src = buf.as_bytes();
    let scale = ui.window().scale_factor();
    let (ow, oh) = (
        (w as f32 / scale).round() as usize,
        (h as f32 / scale).round() as usize,
    );
    let mut out = vec![0u8; ow * oh * 4];
    for y in 0..oh {
        for x in 0..ow {
            let (x0, x1) = (x * w / ow, ((x + 1) * w / ow).max(x * w / ow + 1));
            let (y0, y1) = (y * h / oh, ((y + 1) * h / oh).max(y * h / oh + 1));
            for c in 0..4 {
                let mut sum = 0u32;
                for sy in y0..y1 {
                    for sx in x0..x1 {
                        sum += u32::from(src[(sy * w + sx) * 4 + c]);
                    }
                }
                out[(y * ow + x) * 4 + c] = (sum / ((x1 - x0) * (y1 - y0)) as u32) as u8;
            }
        }
    }
    let file = std::fs::File::create(path)
        .map_err(|e| format!("failed to create {}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), ow as u32, oh as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .and_then(|mut wr| wr.write_image_data(&out))
        .map_err(|e| format!("PNG write failed: {e}"))
}

fn run_steps(
    ui_weak: Weak<AppWindow>,
    mut steps: VecDeque<Step>,
    mut note: Option<String>,
    done: Box<dyn FnOnce(&AppWindow, Option<String>)>,
) {
    let Some(ui) = ui_weak.upgrade() else { return };
    while let Some(step) = steps.pop_front() {
        let w = ui.window();
        match step {
            Step::Press(x, y) => w.dispatch_event(WindowEvent::PointerPressed {
                position: LogicalPosition::new(x, y),
                button: PointerEventButton::Left,
            }),
            Step::Move(x, y) => w.dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(x, y),
            }),
            Step::Release(x, y) => {
                w.dispatch_event(WindowEvent::PointerReleased {
                    position: LogicalPosition::new(x, y),
                    button: PointerEventButton::Left,
                });
                w.dispatch_event(WindowEvent::PointerExited);
            }
            Step::Navigate(r) => ui.invoke_navigate(r),
            Step::Video(id) => {
                let vs = ui.global::<VideoState<'_>>();
                vs.invoke_open_video(
                    id.as_str().into(),
                    "".into(),
                    "".into(),
                    "".into(),
                    0,
                    "".into(),
                );
                vs.invoke_play_current(false);
                ui.invoke_navigate(Route::VideoWatch);
            }
            Step::Say(text) => note = Some(intents::handle(&ui, &text)),
            Step::Ring(what, secs) => {
                let dev = ui.global::<Device<'_>>();
                if what == "timer" {
                    dev.invoke_timer_add(secs, slint::SharedString::from("Test"));
                } else {
                    let now = Local::now();
                    dev.invoke_alarm_set(-1, now.hour() as i32, now.minute() as i32);
                }
            }
            Step::Wait(ms) => {
                let weak = ui_weak.clone();
                Timer::single_shot(Duration::from_millis(ms.max(1)), move || {
                    run_steps(weak, steps, note, done)
                });
                return;
            }
        }
    }
    done(&ui, note);
}

/// Spawns the stdin reader. The app keeps running until `quit` or EOF.
pub fn start(ui: &AppWindow, out_dir: PathBuf) -> Result<(), String> {
    std::fs::create_dir_all(&out_dir)
        .map_err(|e| format!("failed to create {}: {e}", out_dir.display()))?;
    let ui_weak = ui.as_weak();
    let size = ui.window().size().to_logical(ui.window().scale_factor());
    let (window_width, window_height) = (size.width, size.height);
    let (canvas_width, _) =
        crate::viewport::canvas_point(window_width, window_height, window_height);
    let scale = window_height / crate::viewport::DESIGN_HEIGHT;
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        let mut out = std::io::stdout();
        let _ = writeln!(
            out,
            "{{\"ready\":true,\"screen\":[{window_width},{window_height}],\"out\":\"{}\",\"hint\":\"type help\"}}",
            esc(&out_dir.display().to_string())
        );
        let _ = out.flush();
        let mut n = 0usize;
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            let line = line.trim().to_owned();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            n += 1;
            let command = match line.as_str() {
                "back" => format!(
                    "swipe {} {} {} {}",
                    4.0 * scale,
                    240.0 * scale,
                    canvas_width * 0.6 * scale,
                    240.0 * scale
                ),
                "rail" => format!(
                    "swipe {} {} {} {}",
                    (canvas_width - 3.0) * scale,
                    240.0 * scale,
                    (canvas_width - 240.0) * scale,
                    240.0 * scale
                ),
                _ => line.clone(),
            };
            let reply = match parse(&command) {
                Err(e) => format!(
                    "{{\"n\":{n},\"cmd\":\"{}\",\"ok\":false,\"error\":\"{}\"}}",
                    esc(&line),
                    esc(&e)
                ),
                Ok(Cmd::Help) => format!(
                    "{{\"n\":{n},\"cmd\":\"help\",\"ok\":true,\"help\":\"{}\"}}",
                    esc(HELP)
                ),
                Ok(Cmd::Quit) => {
                    let _ = slint::quit_event_loop();
                    break;
                }
                Ok(cmd) => {
                    let (tx, rx) = mpsc::channel::<String>();
                    let dir = out_dir.clone();
                    let cmd_text = esc(&line);
                    let posted = ui_weak.upgrade_in_event_loop(move |ui| {
                        // A media line drives the player first, then the
                        // screenshot catches what the UI made of it. The
                        // callbacks are the ones the screens use, so the
                        // drive takes exactly the user's path.
                        match &cmd {
                            Cmd::Media(action) => {
                                let media = ui.global::<Media<'_>>();
                                match action {
                                    MediaCmd::Play(title, artist) => media.invoke_demo_play(
                                        title.as_str().into(),
                                        artist.as_str().into(),
                                    ),
                                    MediaCmd::Pause => media.invoke_play_pause(),
                                    MediaCmd::Next => media.invoke_next(),
                                    MediaCmd::Previous => media.invoke_previous(),
                                    MediaCmd::Stop => media.invoke_session_stop(),
                                    MediaCmd::Seek(p) => media.invoke_seek(*p),
                                }
                            }
                            Cmd::Ambient(show) => {
                                if *show {
                                    app::show_ambient(&ui);
                                } else {
                                    ui.invoke_ambient_dismissed();
                                }
                            }
                            _ => {}
                        }
                        let (steps, shot) = match cmd {
                            Cmd::Steps { steps, shot } => (steps, shot),
                            Cmd::Media(_) => (vec![Step::Wait(SETTLE_MS)], Some("media".to_owned())),
                            Cmd::Ambient(true) => {
                                (vec![Step::Wait(SETTLE_MS)], Some("ambient".to_owned()))
                            }
                            Cmd::Ambient(false) => {
                                (vec![Step::Wait(SETTLE_MS)], Some("wake".to_owned()))
                            }
                            _ => (vec![], None),
                        };
                        let weak = ui.as_weak();
                        run_steps(weak, steps.into(), None, Box::new(move |ui: &AppWindow, note: Option<String>| {
                            let shot_field = match shot {
                                Some(name) => {
                                    let path = dir.join(format!("{n:03}-{name}.png"));
                                    match save_logical_png(ui, &path) {
                                        Ok(_) => format!(",\"shot\":\"{}\"", esc(&path.display().to_string())),
                                        Err(e) => format!(",\"shot_error\":\"{}\"", esc(&e)),
                                    }
                                }
                                None => String::new(),
                            };
                            let intent_field = note
                                .map(|n| format!(",\"intent\":\"{}\"", esc(&n)))
                                .unwrap_or_default();
                            let _ = tx.send(format!("{{\"n\":{n},\"cmd\":\"{cmd_text}\",\"ok\":true{shot_field}{intent_field},{}}}", state_fields(ui)));
                        }));
                    });
                    match posted {
                        Ok(()) => rx
                            .recv_timeout(Duration::from_secs(30))
                            .unwrap_or_else(|_| {
                                format!("{{\"n\":{n},\"ok\":false,\"error\":\"timed out\"}}")
                            }),
                        Err(e) => {
                            format!("{{\"n\":{n},\"ok\":false,\"error\":\"event loop gone: {e}\"}}")
                        }
                    }
                }
            };
            let _ = writeln!(out, "{reply}");
            let _ = out.flush();
        }
        let _ = slint::invoke_from_event_loop(|| {
            let _ = slint::quit_event_loop();
        });
    });
    Ok(())
}
