use super::calendar::Calendar;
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

fn time(value: super::calendar::CalendarTime) -> crate::CalendarTime {
    crate::CalendarTime {
        a: value.a.into(),
        b: value.b.into(),
        c: value.c.into(),
        d: value.d.into(),
    }
}

pub fn show(ui: &crate::System, screen: &Calendar) {
    let frame = screen.frame();
    ui.set_calendar_state(crate::CalendarFrame {
        day: frame.day,
        date: frame.date,
        weekday: frame.weekday,
        month: frame.month,
        title: frame.title,
        other: frame.other,
        other_time: frame.other_time.into(),
        start: time(frame.start),
        end: time(frame.end),
        duration: frame.duration,
        progress: frame.progress as f32,
        remaining: frame.remaining,
        hours: frame.hours,
        minutes: frame.minutes,
        days: frame.days,
        ended: frame.ended,
        live: frame.live,
        zoom: frame.zoom as f32,
        offset: frame.offset as f32,
        press: frame.press as f32,
        today: frame.today,
        scale: frame.scale as f32,
        cord: frame.cord.into(),
        arc: frame.arc.into(),
        clash_x: frame.clash_x as f32,
    });
    sync(
        ui.get_calendar_dates(),
        frame.dates.into_iter().map(|row| crate::CalendarDate {
            cx: row.cx as f32,
            cy: row.cy as f32,
            angle: row.angle as f32,
            radius: row.radius as f32,
            size: row.size as f32,
            alpha: row.alpha as f32,
            shade: row.shade as f32,
            selected: row.selected,
            today: row.today,
            muted: row.muted,
            dot: row.dot,
            tens: row.tens.into(),
            ones: row.ones.into(),
        }),
        |model| ui.set_calendar_dates(model),
    );
    sync(
        ui.get_calendar_ticks(),
        frame.ticks.into_iter().map(|row| crate::CalendarTick {
            cx: row.cx as f32,
            cy: row.cy as f32,
            angle: row.angle as f32,
            extent: row.extent as f32,
            major: row.major,
        }),
        |model| ui.set_calendar_ticks(model),
    );
    sync(
        ui.get_calendar_events(),
        frame.events.into_iter().map(|row| crate::CalendarEvent {
            cx: row.cx as f32,
            cy: row.cy as f32,
            radius: row.radius as f32,
            backing: row.backing as f32,
            selected: row.selected,
            conflict: row.conflict,
            time: time(row.time),
        }),
        |model| ui.set_calendar_events(model),
    );
}
