use super::calculator::Calculator;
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

pub fn show(ui: &crate::System, calculator: &Calculator) {
    let f = calculator.frame();
    ui.set_calculator_state(crate::CalculatorFrame {
        expression: f.expression.into(),
        message: f.message,
        error: f.error,
        size: f.size as f32,
    });
    sync(
        ui.get_calculator_buttons(),
        |model| ui.set_calculator_buttons(model),
        f.buttons.into_iter().map(|row| crate::CalcButton {
            key: row.key.into(),
            x: row.x as f32,
            y: row.y as f32,
            press: row.press as f32,
            active: row.active,
        }),
    );
    sync(
        ui.get_calculator_slots(),
        |model| ui.set_calculator_slots(model),
        f.slots.into_iter().map(|row| crate::CalcSlot {
            glyph: row.glyph.into(),
            x: row.x as f32,
            lift: row.lift as f32,
        }),
    );
}
