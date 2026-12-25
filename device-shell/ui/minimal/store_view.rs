use super::store::Store;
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

pub fn show(ui: &crate::System, store: &Store) {
    let f = store.frame();
    ui.set_store_state(crate::StoreFrame {
        count: f.count,
        moon: f.moon,
        inside: f.inside,
        back_pressed: f.back_pressed,
        remove_pressed: f.remove_pressed,
        next_pressed: f.next_pressed,
        less_pressed: f.less_pressed,
        more_pressed: f.more_pressed,
        waning: f.waning,
        focus: f.focus as f32,
        spin: f.spin as f32,
        petals: f.petals as f32,
        action_scale: f.action_scale as f32,
        play_scale: f.play_scale as f32,
        shadow: f.shadow.into(),
    });
    sync(
        ui.get_store_pages(),
        |m| ui.set_store_pages(m),
        f.pages.into_iter().map(|f| crate::StorePage {
            index: f.index,
            percent: f.percent,
            undo: f.undo,
            progress: f.progress as f32,
            offset: f.offset as f32,
            loose: f.loose as f32,
            scale: f.scale as f32,
        }),
    );
    sync(
        ui.get_store_digits(),
        |m| ui.set_store_digits(m),
        f.digits.into_iter().map(|f| slint::SharedString::from(f)),
    );
}
