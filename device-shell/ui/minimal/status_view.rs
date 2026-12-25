use super::status::Status;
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

pub fn show(ui: &crate::System, screen: &Status) {
    let f = screen.frame();
    ui.set_status_state(crate::StatusFrame {
        page: f.page,
        alpha: f.alpha as f32,
        scale: f.scale as f32,
        push: f.push as f32,
        day: f.day as f32,
        fill: f.fill as f32,
        angle: f.angle as f32,
        heat: f.heat.into(),
    });
    sync(
        ui.get_status_rays(),
        |m| ui.set_status_rays(m),
        f.rays.into_iter().map(|v| v as f32).collect(),
    );
    sync(
        ui.get_status_digits(),
        |m| ui.set_status_digits(m),
        f.digits
            .into_iter()
            .map(|v| slint::SharedString::from(v))
            .collect(),
    );
}
