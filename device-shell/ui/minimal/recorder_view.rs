use super::recorder::Recorder;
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

pub fn show(ui: &crate::System, recorder: &Recorder) {
    let f = recorder.frame();
    ui.set_recorder_state(crate::RecorderFrame {
        label: f.label,
        empty: f.empty,
        recording: f.recording,
        playing: f.playing,
        undo: f.undo,
        add: f.add,
        pulse: f.pulse as f32,
        total: f.total.into(),
        head: f.head as f32,
        grip: f.grip as f32,
        button: f.button as f32,
        ink: f.ink as f32,
    });
    sync(
        ui.get_recorder_digits(),
        |model| ui.set_recorder_digits(model),
        f.digits
            .into_iter()
            .map(|row| slint::SharedString::from(row)),
    );
    sync(
        ui.get_recorder_bars(),
        |model| ui.set_recorder_bars(model),
        f.bars.into_iter().map(|row| crate::RecorderBar {
            extent: row.extent as f32,
            shade: row.shade,
        }),
    );
}
