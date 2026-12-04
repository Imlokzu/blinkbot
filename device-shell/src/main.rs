use std::cell::RefCell;
use std::rc::Rc;

mod app;
mod clock;
mod gesture;
mod nav;
mod spring;
mod walk;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut walk_dir: Option<std::path::PathBuf> = None;
    let mut remaining_args = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--walk" {
            let dir = args.next().ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "missing <out-dir> after --walk",
                )
            })?;
            walk_dir = Some(std::path::PathBuf::from(dir));
        } else {
            remaining_args.push(arg);
        }
    }

    let opt = app::Options::parse(remaining_args)
        .map_err(|msg| std::io::Error::new(std::io::ErrorKind::InvalidInput, msg))?;
    // The bundled translations are registered when the first component is
    // created, so the language can only be selected after AppWindow::new().
    let ui = AppWindow::new()?;
    if let Err(err) = slint::select_bundled_translation(opt.lang.translation_code()) {
        eprintln!("device-shell: translation not selected: {err}");
    }
    let _app = app::wire(&ui, &opt);

    let screenshot_result = Rc::new(RefCell::new(None));
    let _screenshot_timer = opt.screenshot.as_ref().map(|(_, path)| {
        app::schedule_screenshot(&ui, path.clone(), Rc::clone(&screenshot_result))
    });

    let walk_result = Rc::new(RefCell::new(None));
    let _walk_handle = walk_dir
        .as_ref()
        .map(|dir| walk::start(&ui, dir.clone(), Rc::clone(&walk_result)));

    ui.run()?;

    if let Some(Err(msg)) = screenshot_result.borrow_mut().take() {
        return Err(std::io::Error::other(msg).into());
    }
    if let Some(Err(msg)) = walk_result.borrow_mut().take() {
        return Err(std::io::Error::other(msg).into());
    }
    Ok(())
}
