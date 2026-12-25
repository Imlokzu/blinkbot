use super::volume::Volume;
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
pub fn show(ui: &crate::System, screen: &Volume) {
    let f = screen.frame();
    ui.set_volume_state(crate::VolumeFrame {
        level: f.level as f32,
        wall: f.wall as f32,
        face: f.face as f32,
        mute: f.mute as f32,
    });
    sync(
        ui.get_volume_bars(),
        |m| ui.set_volume_bars(m),
        f.bars.into_iter().map(|r| crate::VolumeBar {
            x: r.x as f32,
            width: r.width as f32,
            height: r.height as f32,
            red: r.red,
            green: r.green,
            blue: r.blue,
            thread: r.thread as f32,
        }),
    );
    sync(
        ui.get_volume_digits(),
        |m| ui.set_volume_digits(m),
        f.digits.into_iter().map(|r| crate::VolumeDigit {
            x: r.x as f32,
            y: r.y as f32,
            glyph: r.glyph.into(),
        }),
    );
}
