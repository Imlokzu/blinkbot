use std::cell::RefCell;
use std::rc::Rc;

mod app;
mod clock;
mod gesture;
mod nav;
mod spring;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let opt = app::Options::parse(std::env::args().skip(1))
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

    ui.run()?;

    if let Some(Err(msg)) = screenshot_result.borrow_mut().take() {
        return Err(std::io::Error::other(msg).into());
    }
    Ok(())
}
