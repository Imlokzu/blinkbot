use super::converter::Converter;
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

pub fn show(ui: &crate::System, converter: &Converter) {
    let f = converter.frame();
    ui.set_converter_state(crate::ConverterFrame {
        pair: f.pair,
        tug: f.tug as f32,
    });
    sync(
        ui.get_converter_tabs(),
        |model| ui.set_converter_tabs(model),
        f.tabs.into_iter().map(|row| row as f32),
    );
    sync(
        ui.get_converter_pads(),
        |model| ui.set_converter_pads(model),
        f.pads.into_iter().map(|row| row as f32),
    );
    sync(
        ui.get_converter_numbers(),
        |model| ui.set_converter_numbers(model),
        f.numbers.into_iter().map(|row| crate::ConverterDigit {
            glyph: row.glyph.into(),
            x: row.x as f32,
            y: row.y as f32,
            size: row.size as f32,
        }),
    );
    sync(
        ui.get_converter_units(),
        |model| ui.set_converter_units(model),
        f.units.into_iter().map(|row| crate::ConverterUnit {
            x: row.x as f32,
            baseline: row.baseline as f32,
        }),
    );
    sync(
        ui.get_converter_ticks(),
        |model| ui.set_converter_ticks(model),
        f.ticks.into_iter().map(|row| crate::ConverterTick {
            x: row.x as f32,
            extent: row.extent as f32,
            alpha: row.alpha as f32,
            lower: row.lower,
        }),
    );
}
