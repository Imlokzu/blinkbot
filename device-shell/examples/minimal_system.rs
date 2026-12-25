//! The minimal screens as one device, in a desktop window with sample data.
//!
//!     cargo run --locked --example minimal_system -- [--lang uk] [--calm] [--capture DIR]
//!
//! Build with SLINT_BUNDLE_TRANSLATIONS pointing to `i18n` for Ukrainian.

#[path = "../ui/minimal/mod.rs"]
#[allow(dead_code)]
mod minimal;
#[path = "../ui/minimal/views.rs"]
mod views;

use minimal::home::App;
use minimal::motion::HZ;
use minimal::shell::{Route, Shell};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

slint::slint! {
    export * from "../ui/minimal/system.slint";
}

// Also invalidate the macro expansion when switching translation bundles.
const BUNDLE: Option<&str> = option_env!("SLINT_BUNDLE_TRANSLATIONS");

const SCREENS: [(&str, Route); 21] = [
    ("timer", Route::App(App::Timer)),
    ("alarm", Route::App(App::Alarm)),
    ("clock", Route::App(App::Clock)),
    ("weather", Route::App(App::Weather)),
    ("music", Route::App(App::Music)),
    ("youtube", Route::App(App::YouTube)),
    ("calendar", Route::App(App::Calendar)),
    ("shopping", Route::App(App::Shopping)),
    ("calculator", Route::App(App::Calculator)),
    ("converter", Route::App(App::Converter)),
    ("translate", Route::App(App::Translate)),
    ("focus", Route::App(App::Focus)),
    ("radio", Route::App(App::Radio)),
    ("recorder", Route::App(App::Recorder)),
    ("sleep", Route::App(App::Sleep)),
    ("store", Route::App(App::Store)),
    ("settings", Route::App(App::Settings)),
    ("reminder", Route::Reminder),
    ("messages", Route::Messages),
    ("voice", Route::Voice),
    ("status", Route::Status),
];

fn run(shell: &mut Shell, seconds: f64) {
    for _ in 0..(seconds * f64::from(HZ)) as u32 {
        shell.step();
    }
}

fn tap(shell: &mut Shell, x: f64, y: f64) {
    shell.down(x, y);
    run(shell, 0.05);
    shell.up();
}

/// Photographs home, the menu, every screen, quick controls and the volume wall.
fn capture(ui: &System, shell: &mut Shell, dir: &Path) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(dir)?;
    let snap = |shell: &Shell, name: &str| -> Result<(), Box<dyn Error>> {
        views::show(ui, shell);
        let picture = ui.window().take_snapshot()?;
        let file = std::io::BufWriter::new(std::fs::File::create(dir.join(format!("{name}.png")))?);
        let mut encoder = png::Encoder::new(file, picture.width(), picture.height());
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()?
            .write_image_data(picture.as_bytes())?;
        println!("{name}");
        Ok(())
    };
    run(shell, 0.5);
    snap(shell, "home")?;
    tap(shell, 640.0, 640.0);
    run(shell, 1.5);
    snap(shell, "menu-1")?;
    tap(shell, 790.0, 630.0);
    run(shell, 1.5);
    snap(shell, "menu-2")?;
    shell.back();
    for (name, route) in SCREENS {
        shell.go(route);
        run(shell, 1.6);
        snap(shell, name)?;
    }
    shell.down(640.0, 700.0);
    shell.drag(640.0, 560.0);
    snap(shell, "going-home")?;
    shell.up();
    run(shell, 1.5);
    shell.quick.toggle();
    run(shell, 1.0);
    snap(shell, "quick")?;
    shell.quick.toggle();
    run(shell, 1.0);
    shell.volume_press(1);
    run(shell, 0.6);
    snap(shell, "volume")
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let mut calm = false;
    let mut output: Option<PathBuf> = None;
    let mut lang = String::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--lang" => lang = args.next().ok_or("expected en or uk")?,
            "--calm" => calm = true,
            "--capture" => output = Some(args.next().ok_or("expected a directory")?.into()),
            _ => return Err(format!("unknown argument {arg}").into()),
        }
    }
    if lang == "en" {
        lang.clear();
    }
    if !lang.is_empty() && BUNDLE.is_none() {
        return Err("build with SLINT_BUNDLE_TRANSLATIONS pointing to device-shell/i18n".into());
    }
    let ui = System::new()?;
    if BUNDLE.is_some() {
        slint::select_bundled_translation(&lang)?;
    }
    ui.window().set_size(slint::PhysicalSize::new(1280, 720));
    let shell = Rc::new(RefCell::new(Shell::new(calm)));
    shell
        .borrow_mut()
        .set_time(19.0 * 3600.0 + 8.0 * 60.0, 18, 3);
    views::show(&ui, &shell.borrow());

    let input = shell.clone();
    ui.on_pointer(move |kind, x, y| {
        let mut shell = input.borrow_mut();
        match kind {
            Pointer::Down => shell.down(x.into(), y.into()),
            Pointer::Move => shell.drag(x.into(), y.into()),
            Pointer::Up => shell.up(),
        }
    });

    ui.show()?;
    let weak = ui.as_weak();
    let clock = slint::Timer::default();
    let result = Rc::new(RefCell::new(Ok(())));
    if let Some(dir) = output {
        let outcome = result.clone();
        slint::Timer::single_shot(Duration::from_millis(300), move || {
            *outcome.borrow_mut() = capture(&weak.unwrap(), &mut shell.borrow_mut(), &dir);
            slint::quit_event_loop().unwrap();
        });
    } else {
        let start = Instant::now();
        let mut done = 0u64;
        clock.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(8),
            move || {
                let Some(ui) = weak.upgrade() else { return };
                let mut shell = shell.borrow_mut();
                let due = (start.elapsed().as_secs_f64() * f64::from(HZ)) as u64;
                // After a stall, catch up a little instead of replaying it all.
                for _ in 0..(due - done).min(u64::from(HZ) / 4) {
                    shell.step();
                }
                done = due;
                views::show(&ui, &shell);
            },
        );
    }
    slint::run_event_loop()?;
    ui.hide()?;
    result.replace(Ok(()))
}
