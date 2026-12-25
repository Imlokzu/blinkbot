use super::translate::Translate;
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

pub fn show(ui: &crate::System, translate: &Translate) {
    let f = translate.frame();
    ui.set_translate_state(crate::TranslateFrame {
        left: f.left,
        right: f.right,
        side: f.side,
        pick: f.pick,
        sample: f.sample,
        listening: f.listening,
        translating: f.translating,
        flow: f.flow as f32,
        reveal: f.reveal as f32,
        mic_left: f.mic_left as f32,
        mic_right: f.mic_right as f32,
    });
    sync(
        ui.get_translate_bars(),
        |model| ui.set_translate_bars(model),
        f.bars.into_iter().map(|row| row as f32),
    );
}
