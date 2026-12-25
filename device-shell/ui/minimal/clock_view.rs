use super::clock::Clock;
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

pub fn show(ui: &crate::System, clock: &Clock) {
    let f = clock.frame();
    ui.set_clock_state(crate::ClockFrame {
        hour: f.hour,
        minute: f.minute,
        strip: f.strip as f32,
        scale: f.scale as f32,
        fade: f.fade as f32,
        world_scale: f.world_scale as f32,
        watch_scale: f.watch_scale as f32,
        run_scale: f.run_scale as f32,
        hour_angle: f.hour_angle as f32,
        minute_angle: f.minute_angle as f32,
        second_angle: f.second_angle as f32,
        pendulum: f.pendulum as f32,
        marker: f.marker as f32,
        watch_size: f.watch_size as f32,
        world: f.world,
        watch: f.watch,
        running: f.running,
        elapsed: f.elapsed,
        back_pressed: f.back_pressed,
        world_pressed: f.world_pressed,
        watch_pressed: f.watch_pressed,
        reset_pressed: f.reset_pressed,
        calm: f.calm,
        tens: f.tens.into(),
        ones: f.ones.into(),
    });
    sync(
        ui.get_clock_slots(),
        |m| ui.set_clock_slots(m),
        f.slots.into_iter().map(|f| crate::ClockSlot {
            current: f.current,
            old: f.old,
            turn: f.turn as f32,
        }),
    );
    sync(
        ui.get_clock_cities(),
        |m| ui.set_clock_cities(m),
        f.cities.into_iter().map(|f| crate::ClockCity {
            day: f.day,
            sun: f.sun,
            h1: f.h1.into(),
            h2: f.h2.into(),
            m1: f.m1.into(),
            m2: f.m2.into(),
        }),
    );
    sync(
        ui.get_clock_digits(),
        |m| ui.set_clock_digits(m),
        f.digits.into_iter().map(|f| slint::SharedString::from(f)),
    );
}
