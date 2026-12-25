use super::reminder::Reminder;
use slint::{Model, ModelRc, VecModel};

fn sync<T: Clone + PartialEq + 'static>(
    model: ModelRc<T>,
    rows: impl Iterator<Item = T>,
    install: impl FnOnce(ModelRc<T>),
) {
    if let Some(data) = model.as_any().downcast_ref::<VecModel<T>>() {
        let mut len = 0;
        for (i, row) in rows.enumerate() {
            if i >= data.row_count() {
                data.push(row);
            } else if data.row_data(i).as_ref() != Some(&row) {
                data.set_row_data(i, row);
            }
            len += 1;
        }
        while data.row_count() > len {
            data.remove(data.row_count() - 1);
        }
    } else {
        install(ModelRc::new(VecModel::from(rows.collect::<Vec<_>>())));
    }
}

pub fn show(ui: &crate::System, screen: &Reminder) {
    let frame = screen.frame();
    ui.set_reminder_state(crate::ReminderFrame {
        title: frame.title,
        pending: frame.pending,
        time: frame.time.into(),
        receipt: frame.receipt,
        preview: frame.preview,
        delay: frame.delay,
        tomorrow: frame.tomorrow,
        alpha: frame.alpha as f32,
        pop: frame.pop as f32,
        confirm: frame.confirm as f32,
        strike: frame.strike as f32,
        grip: frame.grip as f32,
        head: frame.head as f32,
        ring: frame.ring as f32,
        clapper: frame.clapper as f32,
        undo: frame.undo,
        next: frame.next,
    });
    sync(
        ui.get_reminder_stops(),
        frame.stops.into_iter().map(|row| crate::ReminderStop {
            cx: row.cx as f32,
            cy: row.cy as f32,
            angle: row.angle as f32,
            span: row.span as f32,
            filled: row.filled as f32,
            radius: row.radius as f32,
            delay: row.delay,
            lit: row.lit,
            selected: row.selected,
        }),
        |model| ui.set_reminder_stops(model),
    );
    sync(
        ui.get_reminder_digits(),
        frame.digits.into_iter().map(Into::into),
        |model| ui.set_reminder_digits(model),
    );
}
