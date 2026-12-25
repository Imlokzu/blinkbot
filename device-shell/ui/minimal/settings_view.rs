use super::settings::Settings;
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

pub fn show(ui: &crate::System, screen: &Settings) {
    let f = screen.frame();
    ui.set_settings_state(crate::SettingsFrame {
        page: f.page as f32,
        press: f.press as f32,
        loud: f.loud as f32,
        night: f.night as f32,
        light: f.light as f32,
        mic: f.mic as f32,
        camera: f.camera as f32,
        water: f.water as f32,
        focus: f.focus,
        volume: f.volume,
        night_volume: f.night_volume,
        brightness: f.brightness,
        held: f.held,
        wifi: f.wifi,
        online: f.online,
        count: f.count,
        language: f.language,
        account: f.account,
        free: f.free,
        empty: f.empty,
        muted: f.muted,
        closed: f.closed,
        ssid: f.ssid.into(),
        studio: f.studio.into(),
        arc: f.arc.into(),
        storage: f.storage.into(),
    });
    sync(
        ui.get_settings_rows(),
        f.rows.into_iter().map(|r| crate::SettingsRow {
            y: r.y as f32,
            size: r.size as f32,
            alpha: r.alpha as f32,
            secondary: r.secondary as f32,
            category: r.category,
            option: r.option,
            right: r.right,
            active: r.active,
        }),
        |m| ui.set_settings_rows(m),
    );
    sync(
        ui.get_settings_ticks(),
        f.ticks.into_iter().map(|r| crate::SettingsTick {
            x: r.x as f32,
            y: r.y as f32,
            angle: r.angle as f32,
            major: r.major,
            handle: r.handle,
        }),
        |m| ui.set_settings_ticks(m),
    );
    sync(
        ui.get_settings_main(),
        f.main.into_iter().map(|r| r.into()),
        |m| ui.set_settings_main(m),
    );
    sync(
        ui.get_settings_low(),
        f.low.into_iter().map(|r| r.into()),
        |m| ui.set_settings_low(m),
    );
    sync(
        ui.get_settings_bright(),
        f.bright.into_iter().map(|r| r.into()),
        |m| ui.set_settings_bright(m),
    );
    sync(
        ui.get_settings_start(),
        f.start.into_iter().map(|r| r.into()),
        |m| ui.set_settings_start(m),
    );
    sync(
        ui.get_settings_end(),
        f.end.into_iter().map(|r| r.into()),
        |m| ui.set_settings_end(m),
    );
}
