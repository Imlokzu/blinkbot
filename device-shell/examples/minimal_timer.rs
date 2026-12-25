//! Standalone desktop harness. See docs/MINIMAL-TIMER.md.
#[path = "../ui/minimal/mod.rs"]
mod minimal;

use minimal::motion::HZ;
use minimal::timer::{Phase, Timer};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, RenderingState, VecModel};
use std::cell::RefCell;
use std::error::Error;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

slint::slint! {
    export { TimerPreview, TimerFrame, TimerInput } from "../ui/minimal/preview.slint";
}

// Also invalidate the macro expansion when switching translation bundles.
const BUNDLE: Option<&str> = option_env!("SLINT_BUNDLE_TRANSLATIONS");

struct Playback {
    timer: Timer,
    lifts: Rc<VecModel<f32>>,
    seconds: Option<u32>,
    start: Option<Instant>,
    ticks: u64,
}

impl Playback {
    fn sync(&mut self) {
        if let Some(start) = self.start {
            let ticks = (start.elapsed().as_nanos() * HZ as u128 / 1_000_000_000) as u64;
            self.timer.advance(ticks - self.ticks);
            self.ticks = ticks;
        }
    }

    fn update(&mut self, ui: &TimerPreview) {
        let t = &self.timer;
        let seconds = t.seconds();
        if self.seconds != Some(seconds) {
            let mm = seconds / 60 % 60;
            let ss = seconds % 60;
            let text = if seconds >= 3600 {
                format!("{}:{mm:02}:{ss:02}", seconds / 3600)
            } else {
                format!("{mm:02}:{ss:02}")
            };
            ui.set_digits(
                Rc::new(VecModel::from(
                    text.chars()
                        .map(|c| slint::SharedString::from(c.to_string()))
                        .collect::<Vec<_>>(),
                ))
                .into(),
            );
            self.seconds = Some(seconds);
        }
        for (i, rib) in t.ribs.lift.iter().enumerate() {
            let value = rib.x as f32;
            if self.lifts.row_data(i) != Some(value) {
                self.lifts.set_row_data(i, value);
            }
        }
        let held = t.phase == Phase::Pulling;
        let head = if held { t.ribs.head.x } else { t.lit.x };
        ui.set_state(TimerFrame {
            face: t.face.x as f32,
            grip: t.grip.x as f32,
            head: head.clamp(0.0, (t.ribs.lift.len() - 1) as f64) as f32,
            lit: t.lit.x as f32,
            dim: t.dim.x as f32,
            controls: t.controls.x as f32,
            held,
            paused: t.phase == Phase::Paused,
            active: seconds > 0,
            finished: t.phase == Phase::Finished,
            hint: !t.touched,
        });
    }
}

type Player = Rc<RefCell<Playback>>;

fn connect(ui: &TimerPreview, calm: bool, realtime: bool) -> Player {
    let timer = Timer::new(calm);
    let lifts = Rc::new(VecModel::from(vec![0.0; timer.ribs.lift.len()]));
    ui.set_lifts(lifts.clone().into());
    let player = Rc::new(RefCell::new(Playback {
        timer,
        lifts,
        seconds: None,
        start: realtime.then(Instant::now),
        ticks: 0,
    }));
    player.borrow_mut().update(ui);
    let weak = ui.as_weak();
    let controller = player.clone();
    ui.on_input(move |action, x, y| {
        let mut p = controller.borrow_mut();
        p.sync();
        match action {
            TimerInput::Down => p.timer.down(x.into(), y.into()),
            TimerInput::Drag => p.timer.drag(x.into(), y.into()),
            TimerInput::Up => p.timer.up(),
            TimerInput::Toggle => p.timer.toggle(),
            TimerInput::Cancel => p.timer.cancel(),
            TimerInput::Again => p.timer.another_minute(),
        }
        p.update(&weak.unwrap());
    });
    player
}

#[derive(Clone, Copy)]
enum Pointer {
    Down,
    Move,
    Up,
}

fn send(ui: &TimerPreview, kind: Pointer, x: f32, y: f32) {
    let size = ui.window().size().to_logical(ui.window().scale_factor());
    let scale = (size.width / 1280.).min(size.height / 720.);
    let position = LogicalPosition::new(
        size.width / 2. + (x - 640.) * scale,
        size.height / 2. + (y - 360.) * scale,
    );
    let button = PointerEventButton::Left;
    ui.window().dispatch_event(match kind {
        Pointer::Down => WindowEvent::PointerPressed { position, button },
        Pointer::Move => WindowEvent::PointerMoved { position },
        Pointer::Up => WindowEvent::PointerReleased { position, button },
    });
}

fn capture(ui: &TimerPreview, player: &Player, dir: &Path) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(dir)?;
    let advance = |ticks| {
        let mut p = player.borrow_mut();
        p.timer.advance(ticks);
        p.update(ui);
    };
    let snap = |name: &str| -> Result<(), Box<dyn Error>> {
        let buf = ui.window().take_snapshot()?;
        let path = dir.join(format!("{name}.png"));
        let file = std::io::BufWriter::new(std::fs::File::create(&path)?);
        let mut encoder = png::Encoder::new(file, buf.width(), buf.height());
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(buf.as_bytes())?;
        writer.finish()?;
        println!(
            "{}  {}x{}  {}s",
            path.display(),
            buf.width(),
            buf.height(),
            player.borrow().timer.seconds()
        );
        Ok(())
    };
    let tap = |x, y| {
        send(ui, Pointer::Down, x, y);
        send(ui, Pointer::Up, x, y);
    };
    advance(72);
    snap("open")?;
    send(ui, Pointer::Down, 215., 640.);
    for i in 1..=30 {
        advance(3);
        let f = i as f32 / 30.;
        send(ui, Pointer::Move, 215. + 305. * f, 640. - 390. * f);
    }
    assert_eq!(player.borrow().timer.phase, Phase::Pulling);
    snap("pulling")?;
    send(ui, Pointer::Up, 520., 250.);
    advance(24);
    snap("release")?;
    advance(216);
    assert_eq!(player.borrow().timer.seconds(), 1499);
    snap("running")?;
    // Advance the real countdown instead of injecting a finished state.
    advance(1499 * 240 + 24);
    snap("split")?;
    advance(24);
    snap("done")?;
    advance(240);
    snap("settled")?;
    tap(742., 610.);
    advance(240);
    assert_eq!(player.borrow().timer.seconds(), 59);
    tap(550., 616.);
    advance(240);
    assert_eq!(player.borrow().timer.phase, Phase::Paused);
    snap("paused")?;
    tap(550., 616.);
    assert_eq!(player.borrow().timer.phase, Phase::Running);
    send(ui, Pointer::Down, 1072., 664.);
    advance(960);
    assert_eq!(player.borrow().timer.seconds(), 10800);
    snap("maximum")?;
    send(ui, Pointer::Up, 1072., 664.);
    advance(240);
    tap(730., 616.);
    assert_eq!(player.borrow().timer.phase, Phase::Idle);
    tap(640., 232.);
    advance(1801 * 240);
    tap(522., 610.);
    assert_eq!(player.borrow().timer.phase, Phase::Idle);
    Ok(())
}

fn benchmark(ui: &TimerPreview) -> Result<(), Box<dyn Error>> {
    let mut before = None;
    let mut previous = None;
    let mut draws = Vec::new();
    let mut frames = Vec::new();
    let start = Instant::now();
    ui.window().set_rendering_notifier(move |state, _| {
        let now = Instant::now();
        match state {
            RenderingState::BeforeRendering if start.elapsed().as_secs_f64() > 0.5 => {
                before = Some(now);
                if let Some(last) = previous.replace(now) {
                    frames.push(now.duration_since(last));
                }
            }
            RenderingState::AfterRendering => {
                if let Some(last) = before.take() {
                    draws.push(now.duration_since(last));
                }
                if frames.len() == 240 {
                    for (label, values) in [("draw", &mut draws), ("interval", &mut frames)] {
                        values.sort_unstable();
                        let ms = |d: Duration| d.as_secs_f64() * 1000.;
                        println!(
                            "{label} n={} mean={:.2}ms median={:.2}ms p95={:.2}ms",
                            values.len(),
                            ms(values.iter().sum()) / values.len() as f64,
                            ms(values[values.len() / 2]),
                            ms(values[values.len() * 95 / 100])
                        );
                    }
                    slint::quit_event_loop().unwrap();
                }
            }
            _ => {}
        }
    })?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let mut calm = false;
    let mut bench = false;
    let mut output = None;
    let mut lang = String::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--lang" => lang = args.next().ok_or("expected en or uk")?,
            "--calm" => calm = true,
            "--bench" => bench = true,
            "--capture" => output = Some(args.next().ok_or("expected a directory")?),
            _ => return Err(format!("unknown argument {arg}").into()),
        }
    }
    if bench && output.is_some() {
        return Err("choose --bench or --capture".into());
    }
    let ui = TimerPreview::new()?;
    if lang == "en" {
        lang.clear();
    }
    if !lang.is_empty() && BUNDLE.is_none() {
        return Err("build with SLINT_BUNDLE_TRANSLATIONS pointing to device-shell/i18n".into());
    }
    if BUNDLE.is_some() {
        slint::select_bundled_translation(&lang)?;
    }
    ui.window().set_size(slint::PhysicalSize::new(1280, 720));
    let player = connect(&ui, calm, output.is_none());
    if bench {
        benchmark(&ui)?;
    }
    ui.show()?;
    let weak = ui.as_weak();
    let clock = slint::Timer::default();
    let result = Rc::new(RefCell::new(Ok(())));
    if let Some(dir) = output {
        let outcome = result.clone();
        slint::Timer::single_shot(Duration::from_millis(200), move || {
            *outcome.borrow_mut() = capture(&weak.unwrap(), &player, Path::new(&dir));
            slint::quit_event_loop().unwrap();
        });
    } else {
        let start = Instant::now();
        let mut pressed = false;
        clock.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(8),
            move || {
                let Some(ui) = weak.upgrade() else { return };
                if bench {
                    let angle = 1.56 + 1.42 * (start.elapsed().as_secs_f32() * 3.).sin();
                    send(
                        &ui,
                        if pressed {
                            Pointer::Move
                        } else {
                            Pointer::Down
                        },
                        640. - 432. * angle.cos(),
                        664. - 432. * angle.sin(),
                    );
                    pressed = true;
                    return;
                }
                let mut p = player.borrow_mut();
                p.sync();
                p.update(&ui);
            },
        );
    }
    slint::run_event_loop()?;
    ui.hide()?;
    result.replace(Ok(()))
}
