use super::shopping::Shopping;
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

pub fn show(ui: &crate::System, screen: &Shopping) {
    let frame = screen.frame();
    ui.set_shopping_state(crate::ShoppingFrame {
        bounce: frame.bounce as f32,
        finish: frame.finish as f32,
        level: frame.level as f32,
        page: frame.page,
        pages: frame.pages,
        left: frame.left,
        undo: frame.undo,
    });
    sync(
        ui.get_shopping_rows(),
        frame.rows.into_iter().map(|row| crate::ShoppingRow {
            item: row.item,
            cy: row.cy as f32,
            ink: row.ink as f32,
            lift: row.lift as f32,
            radius: row.radius as f32,
        }),
        |model| ui.set_shopping_rows(model),
    );
}
