use super::radio::Radio;
use slint::{Model, ModelRc, VecModel};

fn sync<T: Clone + PartialEq + 'static>(
    current: ModelRc<T>,
    install: impl FnOnce(ModelRc<T>),
    rows: impl Iterator<Item = T>,
) {
    let Some(model) = current.as_any().downcast_ref::<VecModel<T>>() else {
        install(ModelRc::new(VecModel::from(rows.collect::<Vec<_>>())));
        return;
    };
    let mut len = 0;
    for (i, row) in rows.enumerate() {
        if i >= model.row_count() {
            model.push(row);
        } else if model.row_data(i).as_ref() != Some(&row) {
            model.set_row_data(i, row);
        }
        len += 1;
    }
    while model.row_count() > len {
        model.remove(model.row_count() - 1);
    }
}

pub fn show(ui: &crate::System, screen: &Radio) {
    let f = screen.frame();
    ui.set_radio_state(crate::RadioFrame {
        name: f.name.into(),
        lock: f.lock as f32,
        grip: f.grip as f32,
        pulse: f.pulse as f32,
        push: f.push as f32,
        playing: f.playing,
        saved: f.saved,
        scroll: f.scroll as f32,
    });
    sync(
        ui.get_radio_digits(),
        |m| ui.set_radio_digits(m),
        f.digits.into_iter().map(slint::SharedString::from),
    );
    sync(
        ui.get_radio_bars(),
        |m| ui.set_radio_bars(m),
        f.bars.into_iter().map(|r| crate::RadioBar {
            pos: r.pos as f32,
            rise: r.rise as f32,
            peak: r.peak as f32,
            heat: r.heat as f32,
            label: r.label.into(),
            selected: r.selected,
            marked: r.marked,
        }),
    );
    sync(
        ui.get_radio_presets(),
        |m| ui.set_radio_presets(m),
        f.presets.into_iter().map(|r| crate::RadioPreset {
            label: r.label.into(),
            selected: r.selected,
        }),
    );
}
