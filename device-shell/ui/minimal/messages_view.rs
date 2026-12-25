use super::messages::Messages;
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

pub fn show(ui: &crate::System, screen: &Messages) {
    let f = screen.frame();
    ui.set_messages_state(crate::MessagesFrame {
        open: f.open as f32,
        badge: f.badge as f32,
        alpha: f.alpha as f32,
        dy: f.dy as f32,
        pull: f.pull as f32,
        lean: f.lean as f32,
        travel: f.travel as f32,
        reveal: f.reveal as f32,
        offset: f.offset as f32,
        cy: f.cy as f32,
        size: f.size as f32,
        waiting: f.waiting as f32,
        hint: f.hint as f32,
        button: f.button as f32,
        item: f.item,
        second: f.second,
        third: f.third,
        stage: f.stage,
        pressed: f.pressed,
        running: f.running,
        tail: f.tail.into(),
    });
    sync(
        ui.get_messages_digits(),
        |m| ui.set_messages_digits(m),
        f.digits
            .into_iter()
            .map(|v| slint::SharedString::from(v))
            .collect(),
    );
    sync(
        ui.get_messages_extra(),
        |m| ui.set_messages_extra(m),
        f.extra
            .into_iter()
            .map(|v| slint::SharedString::from(v))
            .collect(),
    );
}
