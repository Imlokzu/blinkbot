use std::cell::RefCell;
use std::rc::Rc;

mod app;
mod bench;
mod clock;
mod clock_jobs;
mod controls;
#[cfg(test)]
mod controls_tests;
mod drive;
mod gesture;
mod intents;
mod launcher;
mod media;
mod nav;
mod redesign;
mod redesign_halo;
mod spring;
mod viewport;
mod walk;
mod weather;
mod youtube;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut tour = false;
    let mut tour_output = None;
    let mut legacy_ui = false;
    let mut walk_dir: Option<std::path::PathBuf> = None;
    let mut bench = false;
    let mut window_size = None;
    let mut drive_dir: Option<std::path::PathBuf> = None;
    let mut remaining_args = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--tour" {
            tour = true;
        } else if arg == "--tour-out" {
            tour = true;
            tour_output = Some(std::path::PathBuf::from(
                args.next()
                    .ok_or("missing output folder after --tour-out")?,
            ));
        } else if arg == "--legacy-ui" {
            legacy_ui = true;
        } else if arg == "--walk" {
            let dir = args.next().ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "missing <out-dir> after --walk",
                )
            })?;
            walk_dir = Some(std::path::PathBuf::from(dir));
        } else if arg == "--drive" {
            let dir = args.next().ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "missing <out-dir> after --drive",
                )
            })?;
            drive_dir = Some(std::path::PathBuf::from(dir));
        } else if arg == "--size" {
            let value = args.next().ok_or("missing WIDTHxHEIGHT after --size")?;
            window_size = Some(viewport::parse_size(&value).map_err(std::io::Error::other)?);
        } else if arg == "--bench" {
            bench = true;
        } else {
            remaining_args.push(arg);
        }
    }

    let opt = app::Options::parse(remaining_args)
        .map_err(|msg| std::io::Error::new(std::io::ErrorKind::InvalidInput, msg))?;
    // The bundled translations are registered when the first component is
    // created, so the language can only be selected after AppWindow::new().
    let ui = AppWindow::new()?;
    if let Some((width, height)) = window_size {
        use slint::ComponentHandle;
        ui.window()
            .set_size(slint::LogicalSize::new(width as f32, height as f32));
    }
    let language = if tour {
        ""
    } else {
        opt.lang.translation_code()
    };
    if let Err(err) = slint::select_bundled_translation(language) {
        eprintln!("device-shell: translation not selected: {err}");
    }
    if tour {
        return redesign::capture_tour(ui, tour_output);
    }
    let use_redesign = !legacy_ui
        && walk_dir.is_none()
        && drive_dir.is_none()
        && !bench
        && opt.screenshot.is_none();
    ui.set_redesign_enabled(use_redesign);
    youtube::types::set_english_counts(opt.lang.translation_code().is_empty());
    let _app = app::wire(&ui, &opt);
    let _clock_jobs = clock_jobs::wire(&ui, opt.lang);
    let _redesign = use_redesign.then(|| redesign::wire(&ui, opt.reduced_motion));

    let screenshot_result = Rc::new(RefCell::new(None));
    let _screenshot_timer = opt
        .screenshot
        .as_ref()
        .filter(|(t, _)| *t != app::ScreenshotTarget::Swap)
        .map(|(target, path)| {
            app::schedule_screenshot(&ui, *target, path.clone(), Rc::clone(&screenshot_result))
        });

    // `--screenshot rail`: pull the rail open shortly after start, so the
    // 600 ms screenshot delay catches it settled.
    let _rail_timer = matches!(opt.screenshot, Some((app::ScreenshotTarget::Rail, _))).then(|| {
        let ui_weak = slint::ComponentHandle::as_weak(&ui);
        let t = slint::Timer::default();
        t.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(60),
            move || {
                if let Some(ui) = ui_weak.upgrade() {
                    bench::open_rail(&ui);
                }
            },
        );
        t
    });

    // `--screenshot swap`: push Timers over Music, then capture ~90 ms
    // later, mid-flight. The capture timer starts only after the navigation
    // (startup can delay the first timers by hundreds of ms).
    let swap_shot: Rc<RefCell<Option<slint::Timer>>> = Rc::new(RefCell::new(None));
    let _swap_timer = matches!(opt.screenshot, Some((app::ScreenshotTarget::Swap, _))).then(|| {
        let ui_weak = slint::ComponentHandle::as_weak(&ui);
        let path = opt
            .screenshot
            .as_ref()
            .map(|(_, p)| p.clone())
            .unwrap_or_default();
        let result = Rc::clone(&screenshot_result);
        let holder = Rc::clone(&swap_shot);
        let t = slint::Timer::default();
        t.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(300),
            move || {
                if let Some(ui) = ui_weak.upgrade() {
                    ui.invoke_navigate(Route::Timers);
                    *holder.borrow_mut() = Some(app::schedule_screenshot(
                        &ui,
                        app::ScreenshotTarget::Swap,
                        path.clone(),
                        Rc::clone(&result),
                    ));
                }
            },
        );
        t
    });

    let walk_result = Rc::new(RefCell::new(None));
    let _walk_handle = walk_dir
        .as_ref()
        .map(|dir| walk::start(&ui, dir.clone(), Rc::clone(&walk_result)));

    let _bench_handle = bench.then(|| bench::start(&ui));

    if let Some(dir) = drive_dir {
        drive::start(&ui, dir).map_err(std::io::Error::other)?;
    }

    ui.run()?;

    if let Some(Err(msg)) = screenshot_result.borrow_mut().take() {
        return Err(std::io::Error::other(msg).into());
    }
    if let Some(Err(msg)) = walk_result.borrow_mut().take() {
        return Err(std::io::Error::other(msg).into());
    }
    Ok(())
}
