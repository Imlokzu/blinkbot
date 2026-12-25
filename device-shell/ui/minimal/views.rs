//! Copies the screens that can be seen into the Slint root.
use crate::minimal::{
    alarm, calculator, calendar, clock, converter, focus, home, messages, music, quick, radio,
    recorder, reminder, settings, shell::Shell, shopping, sleep, status, store, timer, translate,
    voice, volume, weather, youtube,
};

#[path = "alarm_view.rs"]
mod alarm_view;
#[path = "calculator_view.rs"]
mod calculator_view;
#[path = "calendar_view.rs"]
mod calendar_view;
#[path = "clock_view.rs"]
mod clock_view;
#[path = "converter_view.rs"]
mod converter_view;
#[path = "focus_view.rs"]
mod focus_view;
#[path = "home_view.rs"]
mod home_view;
#[path = "messages_view.rs"]
mod messages_view;
#[path = "music_view.rs"]
mod music_view;
#[path = "quick_view.rs"]
mod quick_view;
#[path = "radio_view.rs"]
mod radio_view;
#[path = "recorder_view.rs"]
mod recorder_view;
#[path = "reminder_view.rs"]
mod reminder_view;
#[path = "settings_view.rs"]
mod settings_view;
#[path = "shopping_view.rs"]
mod shopping_view;
#[path = "sleep_view.rs"]
mod sleep_view;
#[path = "status_view.rs"]
mod status_view;
#[path = "store_view.rs"]
mod store_view;
#[path = "timer_view.rs"]
mod timer_view;
#[path = "translate_view.rs"]
mod translate_view;
#[path = "voice_view.rs"]
mod voice_view;
#[path = "volume_view.rs"]
mod volume_view;
#[path = "weather_view.rs"]
mod weather_view;
#[path = "youtube_view.rs"]
mod youtube_view;

pub fn show(ui: &crate::System, shell: &Shell) {
    let f = shell.frame();
    if f.home {
        home_view::show(ui, &shell.home);
    }
    match f.app {
        0 => timer_view::show(ui, &shell.timer),
        1 => alarm_view::show(ui, &shell.alarm),
        2 => clock_view::show(ui, &shell.clock),
        3 => weather_view::show(ui, &shell.weather),
        4 => music_view::show(ui, &shell.music),
        5 => youtube_view::show(ui, &shell.youtube),
        6 => calendar_view::show(ui, &shell.calendar),
        7 => shopping_view::show(ui, &shell.shopping),
        8 => calculator_view::show(ui, &shell.calculator),
        9 => converter_view::show(ui, &shell.converter),
        10 => translate_view::show(ui, &shell.translate),
        11 => focus_view::show(ui, &shell.focus),
        12 => radio_view::show(ui, &shell.radio),
        13 => recorder_view::show(ui, &shell.recorder),
        14 => sleep_view::show(ui, &shell.sleep),
        15 => store_view::show(ui, &shell.store),
        16 => settings_view::show(ui, &shell.settings),
        17 => reminder_view::show(ui, &shell.reminder),
        18 => messages_view::show(ui, &shell.messages),
        19 => voice_view::show(ui, &shell.voice),
        20 => status_view::show(ui, &shell.status),
        _ => {}
    }
    if f.quick {
        quick_view::show(ui, &shell.quick);
    }
    if f.wall > 0.002 {
        volume_view::show(ui, &shell.volume);
    }
    ui.set_shell(crate::ShellFrame {
        app: f.app,
        home: f.home,
        cover: f.cover as f32,
        lift: f.lift as f32,
        quick: f.quick,
        wall: f.wall as f32,
        shade: f.shade as f32,
    });
}
