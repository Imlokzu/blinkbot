//! Frame-time bench (`--bench`): drives the real `AppWindow` through the
//! shell's motion (pager, push/back, route swaps, the rail) and holds every
//! pushed screen still for a moment, printing a marker line before each
//! scenario.
//!
//! The frame counts come from Slint itself: run with
//! `SLINT_DEBUG_PERFORMANCE=refresh_full_speed,console`, which redraws as
//! fast as the renderer can and prints "average frames per second: N" once a
//! second. With the software renderer (`SLINT_BACKEND=winit-software`) that
//! number is CPU-bound, so 1000 / N is the cost of one frame of the scene
//! that was on screen. `scripts/bench_frames.py` pairs the markers with the
//! fps lines and writes the table that goes into docs/MOTION-PASS.md.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Timer, TimerMode, Weak};

use crate::walk::{all_pushed_routes, route_slug};
use crate::{AppWindow, Route};

const TICK: Duration = Duration::from_millis(20);
/// Long enough for three of Slint's once-a-second reports; the script drops
/// the first one because it straddles the previous scenario.
const MOTION_SECS: f32 = 4.2;
const STATIC_SECS: f32 = 3.2;
/// How often a looping scenario fires its action (open/close etc.). Long
/// enough for each transition to finish, short enough that most frames are
/// in motion.
const LOOP_EVERY: f32 = 0.55;

#[derive(Clone, Copy)]
enum Scenario {
    Still(&'static str),
    Pager,
    Push(Route),
    Swap(Route, Route),
    Rail,
    StillRoute(Route),
}

struct Runner {
    ui: Weak<AppWindow>,
    plan: Vec<Scenario>,
    idx: usize,
    started: Instant,
    last_fire: Instant,
    flip: bool,
}

pub struct BenchHandle {
    _timer: Timer,
    _runner: Rc<RefCell<Runner>>,
}

fn plan() -> Vec<Scenario> {
    let mut p = vec![
        Scenario::Still("home"),
        Scenario::Pager,
        Scenario::Push(Route::Music),
        Scenario::Push(Route::VideoHome),
        Scenario::Push(Route::Timers),
        Scenario::Push(Route::Apps),
        Scenario::Swap(Route::Music, Route::Timers),
        Scenario::Rail,
    ];
    p.extend(all_pushed_routes().iter().map(|r| Scenario::StillRoute(*r)));
    p
}

fn label(s: Scenario) -> String {
    match s {
        Scenario::Still(n) => format!("still:{n}"),
        Scenario::Pager => "motion:pager home<->face".to_owned(),
        Scenario::Push(r) => format!("motion:push {}", route_slug(r)),
        Scenario::Swap(a, b) => format!("motion:swap {}<->{}", route_slug(a), route_slug(b)),
        Scenario::Rail => "motion:rail open/close".to_owned(),
        Scenario::StillRoute(r) => format!("still:{}", route_slug(r)),
    }
}

fn secs(s: Scenario) -> f32 {
    match s {
        Scenario::Still(_) | Scenario::StillRoute(_) => STATIC_SECS,
        _ => MOTION_SECS,
    }
}

fn send(ui: &AppWindow, ev: WindowEvent) {
    ui.window().dispatch_event(ev);
}

pub(crate) fn press(ui: &AppWindow, x: f32, y: f32) {
    send(
        ui,
        WindowEvent::PointerPressed {
            position: LogicalPosition::new(x, y),
            button: PointerEventButton::Left,
        },
    );
}

pub(crate) fn release(ui: &AppWindow, x: f32, y: f32) {
    send(
        ui,
        WindowEvent::PointerReleased {
            position: LogicalPosition::new(x, y),
            button: PointerEventButton::Left,
        },
    );
}

pub(crate) fn moved(ui: &AppWindow, x: f32, y: f32) {
    send(
        ui,
        WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        },
    );
}

/// A right-edge swipe that opens the side rail, as a finger would do it.
pub(crate) fn open_rail(ui: &AppWindow) {
    press(ui, 796.0, 240.0);
    for i in 1..=8 {
        moved(ui, 796.0 - 20.0 * i as f32, 240.0);
    }
    release(ui, 636.0, 240.0);
}

/// Puts the shell in the scenario's starting state.
fn enter(ui: &AppWindow, s: Scenario) {
    // Every scenario starts from Home with nothing pushed.
    ui.invoke_navigate(Route::None);
    ui.invoke_cancel();
    match s {
        Scenario::Swap(a, _) => ui.invoke_navigate(a),
        Scenario::StillRoute(r) => ui.invoke_navigate(r),
        _ => {}
    }
}

/// One step of a looping scenario.
fn fire(ui: &AppWindow, s: Scenario, flip: bool) {
    match s {
        Scenario::Pager => {
            if flip {
                ui.invoke_open_face()
            } else {
                ui.invoke_cancel()
            }
        }
        Scenario::Push(r) => {
            if flip {
                ui.invoke_navigate(r)
            } else {
                ui.invoke_back()
            }
        }
        Scenario::Swap(a, b) => ui.invoke_navigate(if flip { b } else { a }),
        Scenario::Rail => {
            if flip {
                open_rail(ui);
            } else {
                // Tap on the scrim, left of the panel.
                press(ui, 200.0, 240.0);
                release(ui, 200.0, 240.0);
            }
        }
        Scenario::Still(_) | Scenario::StillRoute(_) => {}
    }
}

pub fn start(ui: &AppWindow) -> BenchHandle {
    let now = Instant::now();
    let runner = Rc::new(RefCell::new(Runner {
        ui: ui.as_weak(),
        plan: plan(),
        idx: 0,
        started: now,
        last_fire: now,
        flip: true,
    }));
    ui.set_bench_full_repaint(true);
    if let Some(first) = runner.borrow().plan.first().copied() {
        eprintln!("[bench] begin {}", label(first));
        enter(ui, first);
    }
    let timer = Timer::default();
    let r = Rc::clone(&runner);
    timer.start(TimerMode::Repeated, TICK, move || {
        let mut st = r.borrow_mut();
        let Some(ui) = st.ui.upgrade() else { return };
        let Some(cur) = st.plan.get(st.idx).copied() else {
            return;
        };
        let now = Instant::now();
        if (now - st.started).as_secs_f32() >= secs(cur) {
            st.idx += 1;
            st.started = now;
            st.last_fire = now;
            st.flip = true;
            match st.plan.get(st.idx).copied() {
                Some(next) => {
                    eprintln!("[bench] begin {}", label(next));
                    drop(st);
                    enter(&ui, next);
                }
                None => {
                    eprintln!("[bench] end");
                    drop(st);
                    let _ = slint::quit_event_loop();
                }
            }
            return;
        }
        if (now - st.last_fire).as_secs_f32() >= LOOP_EVERY {
            st.last_fire = now;
            let flip = st.flip;
            st.flip = !flip;
            drop(st);
            fire(&ui, cur, flip);
        }
    });
    BenchHandle {
        _timer: timer,
        _runner: runner,
    }
}
