//! Live weather from Open-Meteo (free, no API key) for the Weather screen,
//! the Home weather widget and the clocks.
//!
//! A background thread fetches every 30 minutes and publishes into the
//! `WeatherData` and `HomeData` globals. Until the first fetch succeeds,
//! the demo forecast in `ui/weather-data.slint` stays. A failed fetch keeps
//! the last good forecast instead of blanking the screen.
//!
//! Location: `BLINK_WEATHER_LAT` / `BLINK_WEATHER_LON` (default Lviv).
//! `BLINK_WEATHER=off` disables fetching (screenshots, offline demos).

use std::time::Duration;

use chrono::{Datelike, NaiveDate};
use serde::Deserialize;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::{AppWindow, HomeData, WeatherData, WeatherDay, WeatherHour};

const LVIV: (f64, f64) = (49.8397, 24.0297);
const REFRESH: Duration = Duration::from_secs(30 * 60);
const RETRY: Duration = Duration::from_secs(2 * 60);

#[derive(Debug, Deserialize)]
struct Response {
    current: Current,
    hourly: Hourly,
    daily: Daily,
}

#[derive(Debug, Deserialize)]
struct Current {
    time: String,
    temperature_2m: f64,
    apparent_temperature: f64,
    relative_humidity_2m: f64,
    wind_speed_10m: f64,
    weather_code: i32,
}

#[derive(Debug, Deserialize)]
struct Hourly {
    time: Vec<String>,
    temperature_2m: Vec<f64>,
    weather_code: Vec<i32>,
}

#[derive(Debug, Deserialize)]
struct Daily {
    time: Vec<String>,
    weather_code: Vec<i32>,
    temperature_2m_max: Vec<f64>,
    temperature_2m_min: Vec<f64>,
}

/// Plain, UI-free forecast, so parsing and formatting are unit-testable.
#[derive(Debug, Clone, PartialEq)]
pub struct Forecast {
    pub kind: i32,
    pub temp: String,
    pub feels_like: String,
    pub range: String,
    pub wind_ms: i32,
    pub humidity_pct: i32,
    /// (time "HH:00" or "" for now, temp, kind)
    pub hourly: Vec<(String, String, i32)>,
    /// (weekday 0=Mon..6 or -1 for tomorrow, high, low, kind)
    pub days: Vec<(i32, String, String, i32)>,
}

/// WMO weather code -> the glyph kinds of `WeatherGlyph`.
pub fn kind_of(code: i32) -> i32 {
    match code {
        0 | 1 => 0,
        2 => 4,
        51..=67 | 80..=82 | 95..=99 => 2,
        71..=77 | 85 | 86 => 3,
        _ => 1,
    }
}

/// "3°", "−1°" (true minus sign, as in the design), "0°".
pub fn temp(t: f64) -> String {
    let r = t.round() as i64;
    if r < 0 {
        format!("\u{2212}{}°", -r)
    } else {
        format!("{r}°")
    }
}

/// Signed form for highs and lows: "+4°", "−1°", "0°".
pub fn signed(t: f64) -> String {
    let r = t.round() as i64;
    if r > 0 { format!("+{r}°") } else { temp(t) }
}

fn parse(body: &str) -> Result<Forecast, String> {
    let r: Response = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let c = &r.current;

    // The strip starts at the current hour: "2026-12-10T14:15" -> "2026-12-10T14:00".
    let hour_key = c
        .time
        .get(..13)
        .map(|h| format!("{h}:00"))
        .unwrap_or_default();
    let start = r
        .hourly
        .time
        .iter()
        .position(|t| *t == hour_key)
        .unwrap_or(0);
    let hourly = (start..r.hourly.time.len())
        .take(7)
        .filter_map(|i| {
            let t = r.hourly.time.get(i)?;
            let label = if i == start {
                String::new()
            } else {
                t.get(11..16)?.to_string()
            };
            let degrees = if i == start {
                c.temperature_2m
            } else {
                *r.hourly.temperature_2m.get(i)?
            };
            let code = if i == start {
                c.weather_code
            } else {
                *r.hourly.weather_code.get(i)?
            };
            Some((label, temp(degrees), kind_of(code)))
        })
        .collect();

    let d = &r.daily;
    let days = (1..d.time.len())
        .take(4)
        .filter_map(|i| {
            let date = NaiveDate::parse_from_str(d.time.get(i)?, "%Y-%m-%d").ok()?;
            let day = if i == 1 {
                -1
            } else {
                date.weekday().num_days_from_monday() as i32
            };
            Some((
                day,
                signed(*d.temperature_2m_max.get(i)?),
                signed(*d.temperature_2m_min.get(i)?),
                kind_of(*d.weather_code.get(i)?),
            ))
        })
        .collect();

    let range = match (d.temperature_2m_max.first(), d.temperature_2m_min.first()) {
        (Some(hi), Some(lo)) => format!("{}/{}", signed(*hi), signed(*lo)),
        _ => String::new(),
    };

    Ok(Forecast {
        kind: kind_of(c.weather_code),
        temp: temp(c.temperature_2m),
        feels_like: temp(c.apparent_temperature),
        range,
        wind_ms: c.wind_speed_10m.round() as i32,
        humidity_pct: c.relative_humidity_2m.round() as i32,
        hourly,
        days,
    })
}

fn coords() -> (f64, f64) {
    let get = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f64>().ok());
    match (get("BLINK_WEATHER_LAT"), get("BLINK_WEATHER_LON")) {
        (Some(lat), Some(lon)) => (lat, lon),
        _ => LVIV,
    }
}

async fn fetch(http: &reqwest::Client, (lat, lon): (f64, f64)) -> Result<Forecast, String> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code\
         &hourly=temperature_2m,weather_code\
         &daily=weather_code,temperature_2m_max,temperature_2m_min\
         &timezone=auto&forecast_days=6&wind_speed_unit=ms"
    );
    let body = http
        .get(url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?
        .text()
        .await
        .map_err(|e| e.to_string())?;
    parse(&body)
}

fn publish(ui: &AppWindow, f: Forecast) {
    let wd = ui.global::<WeatherData<'_>>();
    wd.set_kind(f.kind);
    wd.set_feels_like(f.feels_like.into());
    wd.set_wind_ms(f.wind_ms);
    wd.set_humidity_pct(f.humidity_pct);
    let hourly: Vec<WeatherHour> = f
        .hourly
        .into_iter()
        .map(|(time, temp, kind)| WeatherHour {
            time: time.into(),
            temp: temp.into(),
            kind,
        })
        .collect();
    wd.set_hourly(ModelRc::new(VecModel::from(hourly)));
    let days: Vec<WeatherDay> = f
        .days
        .into_iter()
        .map(|(day, high, low, kind)| WeatherDay {
            day,
            high: high.into(),
            low: low.into(),
            kind,
        })
        .collect();
    wd.set_days(ModelRc::new(VecModel::from(days)));
    wd.set_live(true);

    let home = ui.global::<HomeData<'_>>();
    home.set_weather_temp(SharedString::from(f.temp));
    home.set_weather_range(SharedString::from(f.range));
}

/// Starts the refresh thread unless `BLINK_WEATHER=off`.
pub fn wire(ui: &AppWindow) {
    if std::env::var("BLINK_WEATHER").is_ok_and(|v| v == "off") {
        return;
    }
    let weak = ui.as_weak();
    let _ = std::thread::Builder::new()
        .name("weather".into())
        .spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let http = match reqwest::Client::builder()
                    .timeout(Duration::from_secs(15))
                    .build()
                {
                    Ok(c) => c,
                    Err(_) => return,
                };
                let at = coords();
                loop {
                    let wait = match fetch(&http, at).await {
                        Ok(f) => {
                            let gone = weak
                                .upgrade_in_event_loop(move |ui| publish(&ui, f))
                                .is_err();
                            if gone {
                                return;
                            }
                            REFRESH
                        }
                        Err(e) => {
                            eprintln!("weather: fetch failed: {e}");
                            RETRY
                        }
                    };
                    tokio::time::sleep(wait).await;
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "current": {"time": "2026-12-10T14:15", "temperature_2m": 2.6, "apparent_temperature": -1.4,
                  "relative_humidity_2m": 85.6, "wind_speed_10m": 4.2, "weather_code": 3},
      "hourly": {"time": ["2026-12-10T13:00","2026-12-10T14:00","2026-12-10T15:00","2026-12-10T16:00",
                          "2026-12-10T17:00","2026-12-10T18:00","2026-12-10T19:00","2026-12-10T20:00","2026-12-10T21:00"],
                 "temperature_2m": [3.0, 2.9, 2.4, 1.6, 0.8, 0.2, -0.4, -1.1, -1.6],
                 "weather_code": [3, 3, 2, 3, 61, 61, 71, 71, 0]},
      "daily": {"time": ["2026-12-10","2026-12-11","2026-12-12","2026-12-13","2026-12-14","2026-12-15"],
                "weather_code": [3, 71, 2, 0, 61, 3],
                "temperature_2m_max": [3.8, 2.2, 0.6, 3.1, 4.4, 1.0],
                "temperature_2m_min": [-0.6, -3.2, -4.1, -2.0, 0.2, -1.0]}
    }"#;

    #[test]
    fn parses_open_meteo_into_the_screen_model() {
        let f = parse(SAMPLE).expect("sample parses");
        assert_eq!(f.kind, 1);
        assert_eq!(f.temp, "3°");
        assert_eq!(f.feels_like, "\u{2212}1°");
        assert_eq!(f.range, "+4°/\u{2212}1°");
        assert_eq!((f.wind_ms, f.humidity_pct), (4, 86));
        assert_eq!(f.hourly.len(), 7);
        assert_eq!(f.hourly[0], (String::new(), "3°".into(), 1));
        assert_eq!(f.hourly[1], ("15:00".into(), "2°".into(), 4));
        assert_eq!(f.hourly[3].2, 2);
        assert_eq!(f.days.len(), 4);
        // 2026-12-11 is tomorrow; 2026-12-12 is a Saturday (5).
        assert_eq!(f.days[0], (-1, "+2°".into(), "\u{2212}3°".into(), 3));
        assert_eq!(f.days[1].0, 5);
        assert_eq!(f.days[3], (0, "+4°".into(), "0°".into(), 2));
    }

    #[test]
    fn formats_temperatures_like_the_design() {
        assert_eq!(temp(-0.4), "0°");
        assert_eq!(signed(0.0), "0°");
        assert_eq!(signed(0.6), "+1°");
        assert_eq!(signed(-2.5), "\u{2212}3°");
        assert_eq!(kind_of(95), 2);
        assert_eq!(kind_of(45), 1);
    }
}
