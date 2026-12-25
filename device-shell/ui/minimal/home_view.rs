use super::home::Home;
use slint::{Model, ModelRc, VecModel};
fn sync<T: Clone + PartialEq + 'static>(
    current: ModelRc<T>,
    set: impl FnOnce(ModelRc<T>),
    rows: impl Iterator<Item = T>,
) {
    if let Some(m) = current.as_any().downcast_ref::<VecModel<T>>() {
        let mut count = 0;
        for (i, row) in rows.enumerate() {
            if i >= m.row_count() {
                m.push(row)
            } else if m.row_data(i).as_ref() != Some(&row) {
                m.set_row_data(i, row)
            }
            count += 1;
        }
        while m.row_count() > count {
            m.remove(m.row_count() - 1);
        }
    } else {
        set(ModelRc::new(VecModel::from(rows.collect::<Vec<_>>())))
    }
}
pub fn show(ui: &crate::System, screen: &Home) {
    let f = screen.frame();
    ui.set_home_state(crate::HomeFrame {
        cue: f.cue,
        timer: f.timer.into(),
        alarm: f.alarm.into(),
        rain: f.rain,
        song: f.song.into(),
        day: f.day.into(),
        temp: f.temp,
        fraction: f.fraction as f32,
        hour: f.hour as f32,
        minute: f.minute as f32,
        beat: f.beat as f32,
        playing: f.playing,
        clock_y: f.clock_y as f32,
        clock_scale: f.clock_scale as f32,
        clock_alpha: f.clock_alpha as f32,
        line_y: f.line_y as f32,
        line_scale: f.line_scale as f32,
        line_alpha: f.line_alpha as f32,
        menu: f.menu as f32,
        page: f.page as f32,
        fade: f.fade as f32,
        back: f.back as f32,
        held: f.held,
        press: f.press as f32,
        long_name: f.long_name,
    });
    sync(
        ui.get_home_icons(),
        |m| ui.set_home_icons(m),
        f.icons.into_iter().map(|r| crate::HomeIcon {
            id: r.id,
            x: r.x as f32,
            y: r.y as f32,
            scale: r.scale as f32,
            alpha: r.alpha as f32,
            dot: r.dot as f32,
            radius: r.radius as f32,
            label: r.label as f32,
            offset: r.offset as f32,
            title: r.title as f32,
            push: r.push as f32,
        }),
    );
    sync(
        ui.get_home_digits(),
        |m| ui.set_home_digits(m),
        f.digits.into_iter().map(|r| crate::HomeDigit {
            x: r.x as f32,
            old: r.old.into(),
            new: r.new.into(),
            roll: r.roll as f32,
        }),
    );
}
