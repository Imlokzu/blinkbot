use super::weather::Weather;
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

pub fn show(ui: &crate::System, screen: &Weather) {
    let f = screen.frame();
    ui.set_weather_state(crate::WeatherFrame {
        page: f.page as f32,
        sky: f.sky as f32,
        drift: f.drift as f32,
        fall: f.fall as f32,
        glow: f.glow as f32,
        evening: f.evening as f32,
        dark: f.dark as f32,
        mist: f.mist as f32,
        fog: f.fog as f32,
        storm: f.storm as f32,
        flash: f.flash as f32,
        sun: f.sun as f32,
        warmth: f.warmth as f32,
        kind: f.kind,
        offline: f.offline,
        updated: f.updated.into(),
        sunset: f.sunset.into(),
        hourly: f.hourly,
        weekly: f.weekly,
        detail: f.detail,
        prefix: f.prefix.into(),
        weekday: f.weekday,
        preview: f.preview,
        haze0: f.haze0 as f32,
        haze1: f.haze1 as f32,
        haze2: f.haze2 as f32,
    });
    sync(
        ui.get_weather_columns(),
        |m| ui.set_weather_columns(m),
        f.columns.into_iter().map(|r| crate::WeatherColumn {
            panel: r.panel,
            slot: r.slot,
            kind: r.kind,
            label: r.label.into(),
            day: r.day,
            top: r.top.into(),
            bottom: r.bottom.into(),
            lift: r.lift as f32,
            alpha: r.alpha as f32,
            primary: r.primary,
        }),
    );
    sync(
        ui.get_weather_glyphs(),
        |m| ui.set_weather_glyphs(m),
        f.glyphs.into_iter().map(|r| crate::WeatherGlyph {
            symbol: r.symbol.into(),
            left: r.left as f32,
            offset: r.offset as f32,
            alpha: r.alpha as f32,
        }),
    );
    sync(
        ui.get_weather_particles(),
        |m| ui.set_weather_particles(m),
        f.particles.into_iter().map(|r| crate::WeatherParticle {
            kind: r.kind,
            left: r.left as f32,
            top: r.top as f32,
            extent: r.extent as f32,
            thickness: r.thickness as f32,
            alpha: r.alpha as f32,
        }),
    );
}
