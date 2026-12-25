use super::voice::Voice;
use slint::{Model, ModelRc, VecModel};

fn sync<T: Clone + PartialEq + 'static>(
    current: ModelRc<T>,
    install: impl FnOnce(ModelRc<T>),
    rows: Vec<T>,
) {
    if let Some(model) = current.as_any().downcast_ref::<VecModel<T>>() {
        while model.row_count() > rows.len() {
            model.remove(model.row_count() - 1);
        }
        for (i, row) in rows.into_iter().enumerate() {
            if i >= model.row_count() {
                model.push(row);
            } else if model.row_data(i).as_ref() != Some(&row) {
                model.set_row_data(i, row);
            }
        }
    } else {
        install(ModelRc::new(VecModel::from(rows)));
    }
}

pub fn show(ui: &crate::System, screen: &Voice) {
    let f = screen.frame();
    ui.set_voice_state(crate::VoiceFrame {
        cx: f.cx as f32,
        cy: f.cy as f32,
        span: f.span as f32,
        wide: f.wide as f32,
        left: f.left as f32,
        right: f.right as f32,
        scale: f.scale as f32,
        alpha: f.alpha as f32,
        offset: f.offset as f32,
        thinking: f.thinking as f32,
        press: f.press as f32,
        red: f.red,
        green: f.green,
        blue: f.blue,
        sheet: f.sheet,
        highlight: f.highlight,
    });
    sync(
        ui.get_voice_waves(),
        |m| ui.set_voice_waves(m),
        f.waves.into_iter().map(|v| v as f32).collect(),
    );
}
