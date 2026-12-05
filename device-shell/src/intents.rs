//! Local intent parser: Ukrainian and English commands into device actions.
//!
//! This is the fast, offline voice/text front end (station research "avoid"
//! #3): `parse` is pure and unit-tested, `apply` drives the real Slint state
//! (timers, alarms, volume, playback, Quiet, mics, Wi-Fi) exactly like a finger
//! on the screen would. `--drive` exposes it as `say "<text>"`, so a tester can
//! "speak" to the device without any audio stack.

use slint::{ComponentHandle, SharedString};

use crate::{AppWindow, Device, Hud, HudKind, MusicState, SettingsState};

/// One understood command. `Option<bool>` means: `Some` = set, `None` = flip.
#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    Timer { seconds: i32, label: String },
    Alarm { hour: i32, minute: i32 },
    Volume { level: f32 },
    Louder,
    Quieter,
    Play,
    Pause,
    Next,
    Previous,
    Like,
    Quiet(Option<bool>),
    Mic(Option<bool>),
    Wifi(Option<bool>),
    Nothing,
}

/// Lowercase and unify the apostrophes Ukrainian number words use
/// (`п'ять`, `дев'ять`), so one spelling reaches the matcher.
fn norm(text: &str) -> String {
    text.to_lowercase()
        .replace(['’', 'ʼ', '`'], "'")
        .replace('’', "'")
}

/// Words of the text, keeping `:` (clock times), `'` (п'ять), `.` (0.25) and
/// `-` (wi-fi); a trailing full stop is dropped.
fn tokens(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == ':' || c == '\'' || c == '.' || c == '-'))
        .filter(|t| !t.is_empty())
        .map(|t| t.trim_end_matches('.').to_owned())
        .filter(|t| !t.is_empty())
        .collect()
}

/// Digits or a small number word, as a float.
fn number(tok: &str) -> Option<f32> {
    Some(match tok {
        "один" | "одна" | "одну" | "one" => 1.0,
        "два" | "дві" | "двох" | "two" => 2.0,
        "три" | "three" => 3.0,
        "чотири" | "four" => 4.0,
        "п'ять" | "пять" | "five" => 5.0,
        "шість" | "six" => 6.0,
        "сім" | "seven" => 7.0,
        "вісім" | "eight" => 8.0,
        "дев'ять" | "nine" => 9.0,
        "десять" | "ten" => 10.0,
        "п'ятнадцять" | "fifteen" => 15.0,
        "двадцять" | "twenty" => 20.0,
        "тридцять" | "thirty" => 30.0,
        "сорок" | "forty" => 40.0,
        "п'ятдесят" | "fifty" => 50.0,
        _ => return tok.parse::<f32>().ok(),
    })
}

/// Seconds in one unit token, if it is a time unit ("хвилин", "min", "год").
fn unit_secs(tok: &str) -> Option<f32> {
    if tok.starts_with("сек") || tok == "s" || tok.starts_with("second") {
        Some(1.0)
    } else if tok.starts_with("хвилин") || tok == "хв" || tok.starts_with("min") || tok == "m" {
        Some(60.0)
    } else if tok.starts_with("годин") || tok == "год" || tok.starts_with("hour") || tok == "h" {
        Some(3600.0)
    } else {
        None
    }
}

/// Duration in seconds and the index just after the last unit token.
/// "5 хвилин" -> (300, 2); "1 hour 30 minutes" -> (5400, 4).
fn duration(toks: &[String]) -> Option<(i32, usize)> {
    let mut total = 0.0;
    let mut end = 0;
    let mut used = false;
    let mut i = 0;
    while i < toks.len() {
        let t = toks[i].as_str();
        // "півгодини" / "півхвилини" are one word.
        if t.starts_with("півгод") {
            total += 1800.0;
            used = true;
            end = i + 1;
            i += 1;
            continue;
        }
        if t.starts_with("півхвилин") {
            total += 30.0;
            used = true;
            end = i + 1;
            i += 1;
            continue;
        }
        if let Some(n) = number(t)
            && let Some(unit) = toks.get(i + 1).and_then(|u| unit_secs(u))
        {
            total += n * unit;
            used = true;
            end = i + 2;
            i += 2;
            continue;
        }
        i += 1;
    }
    used.then(|| (total.max(1.0) as i32, end))
}

/// A clock time in the text: "7:30", "07:30", "7 pm", "7 ранку".
fn clock_time(toks: &[String]) -> Option<(i32, i32)> {
    for (i, t) in toks.iter().enumerate() {
        if let Some((h, m)) = t.split_once(':')
            && let (Ok(h), Ok(m)) = (h.parse::<i32>(), m.parse::<i32>())
        {
            return Some((h.rem_euclid(24), m.rem_euclid(60)));
        }
        if let Some(n) = number(t)
            && let Some(suffix) = toks.get(i + 1)
        {
            let pm = suffix.starts_with("веч") || suffix.starts_with("післ") || suffix == "pm";
            let am = suffix.starts_with("ранк") || suffix.starts_with("до-обід") || suffix == "am";
            if pm || am {
                let h = n as i32;
                let h = if pm && h < 12 { h + 12 } else { h };
                return Some((h.rem_euclid(24), 0));
            }
        }
    }
    None
}

/// `Some(true/false)` when the words say on or off, `None` when it is a flip.
fn on_off(toks: &[String]) -> Option<bool> {
    for t in toks {
        let t = t.as_str();
        if t.starts_with("вимк") || t == "off" || t == "mute" || t.starts_with("заглуш") {
            return Some(false);
        }
        if t.starts_with("увімк") || t.starts_with("вкл") || t == "on" || t == "unmute" {
            return Some(true);
        }
    }
    None
}

/// The first number in the text (a percentage when above 1).
fn first_number(toks: &[String]) -> Option<f32> {
    toks.iter().find_map(|t| number(t.trim_end_matches('%')))
}

/// The words after the duration, capitalised: "5 хвилин паста" -> "Паста".
fn label(toks: &[String], start: usize) -> String {
    let filler = ["на", "for", "a", "the", "будь", "ласка", "please"];
    let words: Vec<&str> = toks[start..]
        .iter()
        .filter(|t| !filler.contains(&t.as_str()))
        .map(String::as_str)
        .collect();
    let s = words.join(" ");
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// Understand one command; `Intent::Nothing` when nothing matches.
pub fn parse(text: &str) -> Intent {
    let toks = tokens(&norm(text));
    if toks.is_empty() {
        return Intent::Nothing;
    }
    let has = |w: &str| toks.iter().any(|t| t.starts_with(w));
    let joined = toks.join(" ");

    // Mics and Wi-Fi first: "вимкни мікрофон" also contains "вимкни".
    if has("мікрофон") || has("mic") || has("мікро") {
        return Intent::Mic(on_off(&toks));
    }
    if has("wi-fi") || has("wifi") || has("вай") || has("вайфай") {
        return Intent::Wifi(on_off(&toks));
    }
    // Quiet, before volume ("тихіше" is volume, "тихо" is Quiet).
    if joined.contains("не турбувати")
        || joined.contains("тихий режим")
        || joined.contains("do not disturb")
        || toks
            .iter()
            .any(|t| matches!(t.as_str(), "quiet" | "dnd" | "тихо" | "тихий"))
    {
        return Intent::Quiet(on_off(&toks));
    }

    if has("таймер") || has("timer") {
        if let Some((seconds, end)) = duration(&toks) {
            return Intent::Timer {
                seconds,
                label: label(&toks, end),
            };
        }
        return Intent::Nothing;
    }
    if has("будильник") || has("alarm") || joined.contains("wake me") {
        if let Some((hour, minute)) = clock_time(&toks) {
            return Intent::Alarm { hour, minute };
        }
        return Intent::Nothing;
    }

    // Playback.
    if has("пауза") || has("pause") || joined.contains("зупини музику") {
        return Intent::Pause;
    }
    if has("грай") || has("play") || has("продовж") || joined.contains("увімкни музику") {
        return Intent::Play;
    }
    if has("наступн") || has("next") || joined.contains("наступна пісня") {
        return Intent::Next;
    }
    if has("попередн") || has("previous") {
        return Intent::Previous;
    }
    if has("подоба") || has("вподоба") || has("like") || has("серце") {
        return Intent::Like;
    }

    // Volume: absolute ("гучність 80", "volume 30") or a nudge.
    if has("гучніше") || has("louder") || joined.contains("volume up") {
        return Intent::Louder;
    }
    if has("тихіше") || has("quieter") || joined.contains("volume down") {
        return Intent::Quieter;
    }
    if has("гучність") || has("звук") || has("volume") || has("vol") {
        if let Some(n) = first_number(&toks) {
            let level = if n > 1.0 { n / 100.0 } else { n };
            return Intent::Volume {
                level: level.clamp(0.0, 1.0),
            };
        }
    }

    Intent::Nothing
}

/// Drive the real UI state for one intent; returns a short report for the
/// driver log ("timer 300s", "volume 0.8", ...).
pub fn apply(ui: &AppWindow, intent: &Intent) -> String {
    let hud = ui.global::<Hud<'_>>();
    let settings = ui.global::<SettingsState<'_>>();
    let music = ui.global::<MusicState<'_>>();
    let dev = ui.global::<Device<'_>>();
    match intent {
        Intent::Timer { seconds, label } => {
            dev.invoke_timer_add(*seconds, SharedString::from(label.as_str()));
            format!("timer {seconds}s")
        }
        Intent::Alarm { hour, minute } => {
            dev.invoke_alarm_set(-1, *hour, *minute);
            format!("alarm {hour:02}:{minute:02}")
        }
        Intent::Volume { level } => {
            settings.set_volume(*level);
            hud.invoke_show(HudKind::Volume, *level, SharedString::from(""));
            format!("volume {level:.2}")
        }
        Intent::Louder | Intent::Quieter => {
            let step = if *intent == Intent::Louder { 0.1 } else { -0.1 };
            let level = (settings.get_volume() + step).clamp(0.0, 1.0);
            settings.set_volume(level);
            hud.invoke_show(HudKind::Volume, level, SharedString::from(""));
            format!("volume {level:.2}")
        }
        Intent::Play | Intent::Pause => {
            let want = *intent == Intent::Play;
            if music.get_playing() != want {
                music.invoke_toggle_play();
            }
            hud.invoke_show(
                if want { HudKind::Play } else { HudKind::Pause },
                0.0,
                SharedString::from(""),
            );
            if want { "play" } else { "pause" }.to_owned()
        }
        Intent::Next | Intent::Previous => {
            let step = if *intent == Intent::Next { 1 } else { -1 };
            music.invoke_step_track(step);
            hud.invoke_show(
                if step > 0 {
                    HudKind::Next
                } else {
                    HudKind::Previous
                },
                0.0,
                SharedString::from(""),
            );
            if step > 0 { "next" } else { "previous" }.to_owned()
        }
        Intent::Like => {
            music.invoke_toggle_like();
            hud.invoke_show(HudKind::Like, 0.0, SharedString::from(""));
            "like".to_owned()
        }
        Intent::Quiet(on) => {
            let target = on.unwrap_or(!settings.get_dnd_on());
            settings.set_dnd_on(target);
            hud.invoke_show(
                if target {
                    HudKind::QuietOn
                } else {
                    HudKind::QuietOff
                },
                0.0,
                SharedString::from(""),
            );
            format!("quiet {}", if target { "on" } else { "off" })
        }
        Intent::Mic(on) => {
            let target = on.unwrap_or(!settings.get_mic_on());
            settings.set_mic_on(target);
            hud.invoke_show(
                if target {
                    HudKind::MicOn
                } else {
                    HudKind::MicOff
                },
                0.0,
                SharedString::from(""),
            );
            format!("mic {}", if target { "on" } else { "off" })
        }
        Intent::Wifi(on) => {
            let target = on.unwrap_or(!settings.get_wifi_on());
            settings.set_wifi_on(target);
            hud.invoke_show(
                if target {
                    HudKind::WifiOn
                } else {
                    HudKind::WifiOff
                },
                0.0,
                SharedString::from(""),
            );
            format!("wifi {}", if target { "on" } else { "off" })
        }
        Intent::Nothing => String::new(),
    }
}

/// Parse and apply in one step (what `say` runs).
pub fn handle(ui: &AppWindow, text: &str) -> String {
    apply(ui, &parse(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timer(seconds: i32, label: &str) -> Intent {
        Intent::Timer {
            seconds,
            label: label.to_owned(),
        }
    }

    #[test]
    fn uk_timer_with_a_label() {
        assert_eq!(
            parse("постав таймер на 5 хвилин паста"),
            timer(300, "Паста")
        );
        assert_eq!(parse("таймер 10 хв"), timer(600, ""));
        assert_eq!(parse("таймер на півгодини"), timer(1800, ""));
    }

    #[test]
    fn en_timer_sums_units() {
        assert_eq!(
            parse("set a timer for 1 hour 30 minutes soup"),
            timer(5400, "Soup")
        );
        assert_eq!(parse("timer 45 seconds eggs"), timer(45, "Eggs"));
    }

    #[test]
    fn timer_without_a_duration_is_not_understood() {
        assert_eq!(parse("постав таймер"), Intent::Nothing);
    }

    #[test]
    fn alarms_take_a_clock_time() {
        assert_eq!(
            parse("постав будильник на 7:30"),
            Intent::Alarm {
                hour: 7,
                minute: 30
            }
        );
        assert_eq!(
            parse("wake me at 7 pm"),
            Intent::Alarm {
                hour: 19,
                minute: 0
            }
        );
        assert_eq!(
            parse("будильник на 6 ранку"),
            Intent::Alarm {
                hour: 6,
                minute: 0
            }
        );
        assert_eq!(parse("будильник"), Intent::Nothing);
    }

    #[test]
    fn volume_absolute_and_relative() {
        assert_eq!(
            parse("гучність 80"),
            Intent::Volume { level: 0.8 }
        );
        assert_eq!(
            parse("volume 30%"),
            Intent::Volume { level: 0.3 }
        );
        assert_eq!(
            parse("volume 0.25"),
            Intent::Volume { level: 0.25 }
        );
        assert_eq!(parse("зроби гучніше"), Intent::Louder);
        assert_eq!(parse("a bit quieter"), Intent::Quieter);
    }

    #[test]
    fn playback_words() {
        assert_eq!(parse("пауза"), Intent::Pause);
        assert_eq!(parse("play"), Intent::Play);
        assert_eq!(parse("наступна пісня"), Intent::Next);
        assert_eq!(parse("previous track"), Intent::Previous);
        assert_eq!(parse("мені подобається ця пісня"), Intent::Like);
    }

    #[test]
    fn quiet_mic_and_wifi_toggle_or_set() {
        assert_eq!(parse("тихий режим"), Intent::Quiet(None));
        assert_eq!(parse("do not disturb on"), Intent::Quiet(Some(true)));
        assert_eq!(parse("вимкни мікрофон"), Intent::Mic(Some(false)));
        assert_eq!(parse("mic"), Intent::Mic(None));
        assert_eq!(parse("wi-fi off"), Intent::Wifi(Some(false)));
        assert_eq!(parse("wifi"), Intent::Wifi(None));
    }

    #[test]
    fn unknown_text_changes_nothing() {
        assert_eq!(parse("що там на вечерю"), Intent::Nothing);
        assert_eq!(parse(""), Intent::Nothing);
        assert_eq!(parse("!!!"), Intent::Nothing);
    }
}
