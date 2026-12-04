mod app;
mod clock;
mod gesture;
mod nav;
mod spring;

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let opt = app::Options::parse(std::env::args().skip(1))
        .map_err(|msg| std::io::Error::new(std::io::ErrorKind::InvalidInput, msg))?;
    let _ = slint::select_bundled_translation(opt.lang.translation_code());

    let ui = AppWindow::new()?;
    let _app = app::wire(&ui, &opt);
    ui.run()?;
    Ok(())
}
