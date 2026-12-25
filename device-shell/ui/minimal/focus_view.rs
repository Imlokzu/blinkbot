use super::focus::Focus;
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

pub fn show(ui: &crate::System, screen: &Focus) {
    let f = screen.frame();
    ui.set_focus_state(crate::FocusFrame {
        running: f.running,
        ready: f.ready,
        finished: f.finished,
        rest: f.rest,
        action: f.action as f32,
        scale: f.scale as f32,
        seal: f.seal as f32,
    });
    sync(
        ui.get_focus_digits(),
        |m| ui.set_focus_digits(m),
        f.digits.into_iter().map(slint::SharedString::from),
    );
    sync(
        ui.get_focus_petals(),
        |m| ui.set_focus_petals(m),
        f.petals.into_iter().map(|r| crate::FocusPetal {
            angle: r.angle as f32,
            extent: r.extent as f32,
            live: r.live as f32,
            tone: r.tone as f32,
            wide: r.wide,
        }),
    );
}
