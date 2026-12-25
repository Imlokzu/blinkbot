use super::sleep::Sleep;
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

pub fn show(ui: &crate::System, screen: &Sleep) {
    let f = screen.frame();
    ui.set_sleep_state(crate::SleepFrame {
        moon: f.moon as f32,
        light: f.light as f32,
        ended: f.ended,
        unlimited: f.unlimited,
        minutes: f.minutes as i32,
    });
    sync(
        ui.get_sleep_digits(),
        |m| ui.set_sleep_digits(m),
        f.digits.into_iter().map(slint::SharedString::from),
    );
    sync(
        ui.get_sleep_sounds(),
        |m| ui.set_sleep_sounds(m),
        f.sounds.into_iter().map(|r| crate::SleepSound {
            value: r.value as f32,
            lift: r.lift as f32,
            held: r.held,
            percent: r.percent as i32,
            main: r.main.into(),
            detail: r.detail.into(),
            phase: r.phase as f32,
        }),
    );
}
