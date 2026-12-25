use super::alarm::Alarm;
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
    let mut count = 0;
    for (i, row) in rows.enumerate() {
        if i >= model.row_count() {
            model.push(row);
        } else if model.row_data(i).as_ref() != Some(&row) {
            model.set_row_data(i, row);
        }
        count += 1;
    }
    while model.row_count() > count {
        model.remove(model.row_count() - 1);
    }
}

pub fn show(ui: &crate::System, alarm: &Alarm) {
    let f = alarm.frame();
    ui.set_alarm_state(crate::AlarmFrame {
        count: f.count,
        days: f.days,
        wait_days: f.wait_days,
        hours: f.hours,
        minutes: f.minutes,
        pressed: f.pressed,
        enabled: f.enabled,
        ringing: f.ringing,
        snoozed: f.snoozed,
        listing: f.listing,
        previous: f.previous,
        next: f.next,
        rise: f.rise as f32,
        swell: f.swell as f32,
        light: f.light as f32,
        push: f.push as f32,
        mask: f.mask.into(),
        wave: f.wave.into(),
    });
    sync(
        ui.get_alarm_digits(),
        |m| ui.set_alarm_digits(m),
        f.digits.into_iter().map(|f| slint::SharedString::from(f)),
    );
    sync(
        ui.get_alarm_rays(),
        |m| ui.set_alarm_rays(m),
        f.rays.into_iter().map(|f| f as f32),
    );
    sync(
        ui.get_alarm_rows(),
        |m| ui.set_alarm_rows(m),
        f.rows.into_iter().map(|f| crate::AlarmRow {
            days: f.days,
            enabled: f.enabled,
            picked: f.picked,
            switching: f.switching,
            deleting: f.deleting,
            h1: f.h1.into(),
            h2: f.h2.into(),
            m1: f.m1.into(),
            m2: f.m2.into(),
        }),
    );
}
