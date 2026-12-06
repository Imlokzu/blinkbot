//! Scheduling, live countdowns, alarms, and sunrise ramp for `Device`.
//!
//! Pure state and time math live in `ClockJobs` so unit tests can verify
//! countdowns, alarm matching, snooze wrap-around, plain-language confirmations,
//! and the 20-minute sunrise brightness ramp without touching a window or the
//! system clock. `wire()` connects `ClockJobs` to the Slint `Device` global and
//! updates `HomeData.timer-remaining` / `timer-progress` at 1 Hz.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use chrono::{Datelike, Local, Timelike};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};

use crate::clock::Lang;
use crate::{AlarmItem, AppWindow, Device, HomeData, Hud, HudKind, TimerItem};

/// Sunrise brightness ramp starts this many seconds before a sunrise alarm (20 min).
pub const SUNRISE_WINDOW_SECS: i32 = 20 * 60;
/// Snooze adds this many minutes from the current local minute.
pub const SNOOZE_MINUTES: i32 = 10;

/// Format seconds as `"00:00"`, `"12:40"`, or `"1:02:03"`.
pub fn format_countdown(secs: i32) -> String {
    let s = secs.max(0);
    if s == 0 {
        return "00:00".to_owned();
    }
    let hours = s / 3600;
    let mins = (s % 3600) / 60;
    let rem = s % 60;
    if hours > 0 {
        format!("{hours}:{mins:02}:{rem:02}")
    } else {
        format!("{mins:02}:{rem:02}")
    }
}

/// Format 24-hour `HH:MM`.
pub fn format_hhmm(hour: i32, minute: i32) -> String {
    format!("{:02}:{:02}", hour.rem_euclid(24), minute.rem_euclid(60))
}

/// Seconds until the next occurrence of `(target_hour, target_minute)` from
/// `(now_hour, now_minute, now_second)`. Returns `0..86400`.
pub fn seconds_until_alarm(
    now_hour: i32,
    now_minute: i32,
    now_second: i32,
    target_hour: i32,
    target_minute: i32,
) -> i32 {
    let now_total =
        now_hour.rem_euclid(24) * 3600 + now_minute.rem_euclid(60) * 60 + now_second.clamp(0, 59);
    let target_total = target_hour.rem_euclid(24) * 3600 + target_minute.rem_euclid(60) * 60;
    (target_total - now_total).rem_euclid(86_400)
}

/// Plain-language confirmation for an alarm, e.g. `"Завтра 07:00"` or `"Today 21:30"`.
pub fn plain_when(
    now_hour: i32,
    now_minute: i32,
    target_hour: i32,
    target_minute: i32,
    on: bool,
    snoozed_until: Option<(i32, i32)>,
    lang: Lang,
) -> String {
    if !on {
        return match lang {
            Lang::Uk => "Вимкнено".to_owned(),
            Lang::En => "Off".to_owned(),
        };
    }
    if let Some((sh, sm)) = snoozed_until {
        let hhmm = format_hhmm(sh, sm);
        return match lang {
            Lang::Uk => format!("Ще до {hhmm}"),
            Lang::En => format!("Snoozed to {hhmm}"),
        };
    }
    let now_mins = now_hour.rem_euclid(24) * 60 + now_minute.rem_euclid(60);
    let target_mins = target_hour.rem_euclid(24) * 60 + target_minute.rem_euclid(60);
    let hhmm = format_hhmm(target_hour, target_minute);
    if target_mins > now_mins {
        match lang {
            Lang::Uk => format!("Сьогодні {hhmm}"),
            Lang::En => format!("Today {hhmm}"),
        }
    } else {
        match lang {
            Lang::Uk => format!("Завтра {hhmm}"),
            Lang::En => format!("Tomorrow {hhmm}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimerJob {
    pub id: i32,
    pub label: String,
    pub left_secs: i32,
    pub total_secs: i32,
    pub running: bool,
    pub ringing: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlarmJob {
    pub id: i32,
    pub hour: i32,
    pub minute: i32,
    pub on: bool,
    pub sunrise: bool,
    pub snoozed_until: Option<(i32, i32)>,
    pub last_triggered: Option<(i32, i32, i32)>,
}

/// Pure state container for active timers and scheduled alarms.
#[derive(Clone, Debug)]
pub struct ClockJobs {
    pub timers: Vec<TimerJob>,
    pub alarms: Vec<AlarmJob>,
    next_timer_id: i32,
    next_alarm_id: i32,
    pub ringing_alarm_id: Option<i32>,
    pub ringing_time: String,
    pub snooze_until: String,
    pub sunrise_progress: f32,
    pre_sunrise_brightness: Option<f32>,
}

impl ClockJobs {
    pub fn with_defaults(lang: Lang) -> Self {
        let (pasta, washer, tea) = match lang {
            Lang::Uk => ("Паста", "Пральна машина", "Чай"),
            Lang::En => ("Pasta", "Washing machine", "Tea"),
        };
        Self {
            timers: vec![
                TimerJob {
                    id: 1,
                    label: pasta.to_owned(),
                    left_secs: 760,
                    total_secs: 1226,
                    running: true,
                    ringing: false,
                },
                TimerJob {
                    id: 2,
                    label: washer.to_owned(),
                    left_secs: 2290,
                    total_secs: 3600,
                    running: true,
                    ringing: false,
                },
                TimerJob {
                    id: 3,
                    label: tea.to_owned(),
                    left_secs: 175,
                    total_secs: 300,
                    running: true,
                    ringing: false,
                },
            ],
            alarms: vec![
                AlarmJob {
                    id: 1,
                    hour: 7,
                    minute: 0,
                    on: true,
                    sunrise: false,
                    snoozed_until: None,
                    last_triggered: None,
                },
                AlarmJob {
                    id: 2,
                    hour: 8,
                    minute: 30,
                    on: false,
                    sunrise: true,
                    snoozed_until: None,
                    last_triggered: None,
                },
            ],
            next_timer_id: 4,
            next_alarm_id: 3,
            ringing_alarm_id: None,
            ringing_time: "07:00".to_owned(),
            snooze_until: String::new(),
            sunrise_progress: 0.0,
            pre_sunrise_brightness: None,
        }
    }

    pub fn add_timer(&mut self, seconds: i32, label: String) -> i32 {
        let secs = seconds.max(1);
        let id = self.next_timer_id;
        self.next_timer_id += 1;
        self.timers.push(TimerJob {
            id,
            label,
            left_secs: secs,
            total_secs: secs,
            running: true,
            ringing: false,
        });
        id
    }

    pub fn toggle_timer(&mut self, id: i32) {
        if let Some(t) = self.timers.iter_mut().find(|t| t.id == id)
            && !t.ringing
        {
            t.running = !t.running;
        }
    }

    pub fn stop_timer(&mut self, id: i32) {
        self.timers.retain(|t| t.id != id);
    }

    /// Extends a specific timer, or all ringing timers when `id < 0`.
    pub fn extend_timer(&mut self, id: i32, seconds: i32) {
        let add = seconds.max(1);
        for t in &mut self.timers {
            let matches = if id < 0 { t.ringing } else { t.id == id };
            if matches {
                if t.ringing {
                    t.ringing = false;
                    t.running = true;
                    t.left_secs = add;
                    t.total_secs = add;
                } else {
                    t.left_secs = (t.left_secs + add).min(99 * 3600);
                    t.total_secs = t.total_secs.max(t.left_secs);
                }
            }
        }
    }

    /// Removes every timer that has finished and is ringing.
    pub fn silence_timers(&mut self) {
        self.timers.retain(|t| !t.ringing);
    }

    /// Advances all running timers by `dt_secs`. Returns true if any timer reached 00:00.
    pub fn tick_timers(&mut self, dt_secs: i32) -> bool {
        if dt_secs <= 0 {
            return false;
        }
        let mut newly_ringing = false;
        for t in &mut self.timers {
            if t.running && !t.ringing {
                t.left_secs = (t.left_secs - dt_secs).max(0);
                if t.left_secs == 0 {
                    t.running = false;
                    t.ringing = true;
                    newly_ringing = true;
                }
            }
        }
        newly_ringing
    }

    /// Index into `timers` of the running timer that ends first, or `-1`.
    pub fn soonest_running_index(&self) -> i32 {
        self.timers
            .iter()
            .enumerate()
            .filter(|(_, t)| t.running && !t.ringing)
            .min_by_key(|(_, t)| t.left_secs)
            .map_or(-1, |(idx, _)| idx as i32)
    }

    /// Index into `timers` of the timer Home's card shows: the soonest
    /// running one, else a paused one; `-1` when there is nothing to show.
    /// A ringing timer never owns the card — the ring overlay does — so a
    /// finished timer leaves Home instead of leaving "Pasta 00:00" with an
    /// empty bar under it.
    pub fn home_timer_index(&self) -> i32 {
        let soonest = self.soonest_running_index();
        if soonest >= 0 {
            return soonest;
        }
        self.timers
            .iter()
            .position(|t| !t.ringing)
            .map_or(-1, |idx| idx as i32)
    }

    pub fn any_timer_ringing(&self) -> bool {
        self.timers.iter().any(|t| t.ringing)
    }

    pub fn ringing_timer_label(&self, lang: Lang) -> String {
        let labels: Vec<&str> = self
            .timers
            .iter()
            .filter(|t| t.ringing)
            .map(|t| {
                if t.label.trim().is_empty() {
                    match lang {
                        Lang::Uk => "Таймер",
                        Lang::En => "Timer",
                    }
                } else {
                    t.label.as_str()
                }
            })
            .collect();
        labels.join(" · ")
    }

    /// Sets an existing alarm (`id >= 0`) or creates a new one (`id < 0`).
    /// Returns the alarm's id.
    pub fn set_alarm(&mut self, id: i32, hour: i32, minute: i32) -> i32 {
        let h = hour.rem_euclid(24);
        let m = minute.rem_euclid(60);
        if id >= 0
            && let Some(a) = self.alarms.iter_mut().find(|a| a.id == id)
        {
            a.hour = h;
            a.minute = m;
            a.on = true;
            a.snoozed_until = None;
            a.last_triggered = None;
            return a.id;
        }
        let new_id = self.next_alarm_id;
        self.next_alarm_id += 1;
        self.alarms.push(AlarmJob {
            id: new_id,
            hour: h,
            minute: m,
            on: true,
            sunrise: false,
            snoozed_until: None,
            last_triggered: None,
        });
        new_id
    }

    pub fn toggle_alarm(&mut self, id: i32) {
        if let Some(a) = self.alarms.iter_mut().find(|a| a.id == id) {
            a.on = !a.on;
            if !a.on {
                a.snoozed_until = None;
                if self.ringing_alarm_id == Some(id) {
                    self.ringing_alarm_id = None;
                    self.snooze_until.clear();
                }
            }
        }
    }

    pub fn toggle_sunrise(&mut self, id: i32) {
        if let Some(a) = self.alarms.iter_mut().find(|a| a.id == id) {
            a.sunrise = !a.sunrise;
        }
    }

    pub fn delete_alarm(&mut self, id: i32) {
        self.alarms.retain(|a| a.id != id);
        if self.ringing_alarm_id == Some(id) {
            self.ringing_alarm_id = None;
            self.snooze_until.clear();
        }
    }

    /// Checks whether any enabled alarm matches `(now_hour, now_minute)` on `day_ordinal`
    /// and updates the 20-minute sunrise progress.
    pub fn update_alarms_for_time(
        &mut self,
        day_ordinal: i32,
        now_hour: i32,
        now_minute: i32,
        now_second: i32,
    ) -> bool {
        let h = now_hour.rem_euclid(24);
        let m = now_minute.rem_euclid(60);
        let s = now_second.clamp(0, 59);
        let mut started_ringing = false;

        if self.ringing_alarm_id.is_none() {
            for a in &mut self.alarms {
                if !a.on {
                    continue;
                }
                let (th, tm) = a.snoozed_until.unwrap_or((a.hour, a.minute));
                if th == h && tm == m && a.last_triggered != Some((day_ordinal, th, tm)) {
                    a.last_triggered = Some((day_ordinal, th, tm));
                    a.snoozed_until = None;
                    self.ringing_alarm_id = Some(a.id);
                    self.ringing_time = format_hhmm(th, tm);
                    self.snooze_until.clear();
                    started_ringing = true;
                    break;
                }
            }
        }

        // Compute sunrise fraction across active sunrise alarms.
        let mut best_sunrise = 0.0f32;
        if let Some(ring_id) = self.ringing_alarm_id
            && self
                .alarms
                .iter()
                .any(|a| a.id == ring_id && a.on && a.sunrise)
        {
            best_sunrise = 1.0;
        }
        for a in &self.alarms {
            if !a.on || !a.sunrise {
                continue;
            }
            let secs = seconds_until_alarm(h, m, s, a.hour, a.minute);
            if (1..=SUNRISE_WINDOW_SECS).contains(&secs) {
                let frac = (SUNRISE_WINDOW_SECS - secs) as f32 / SUNRISE_WINDOW_SECS as f32;
                best_sunrise = best_sunrise.max(frac.clamp(0.0, 1.0));
            }
        }
        self.sunrise_progress = best_sunrise;
        started_ringing
    }

    pub fn snooze_alarm(&mut self, now_hour: i32, now_minute: i32) {
        let total = (now_hour.rem_euclid(24) * 60 + now_minute.rem_euclid(60) + SNOOZE_MINUTES)
            .rem_euclid(24 * 60);
        let sh = total / 60;
        let sm = total % 60;
        if let Some(ring_id) = self.ringing_alarm_id.take()
            && let Some(a) = self.alarms.iter_mut().find(|a| a.id == ring_id)
        {
            a.snoozed_until = Some((sh, sm));
        }
        self.snooze_until = format_hhmm(sh, sm);
    }

    pub fn stop_alarm(&mut self) {
        if let Some(ring_id) = self.ringing_alarm_id.take()
            && let Some(a) = self.alarms.iter_mut().find(|a| a.id == ring_id)
        {
            a.snoozed_until = None;
        }
        self.snooze_until.clear();
    }

    /// Chronologically next enabled alarm (`(HH:MM, plain_when)`), if any.
    pub fn next_alarm_summary(
        &self,
        now_hour: i32,
        now_minute: i32,
        now_second: i32,
        lang: Lang,
    ) -> (String, String) {
        let best = self
            .alarms
            .iter()
            .filter(|a| a.on)
            .min_by_key(|a| {
                let (th, tm) = a.snoozed_until.unwrap_or((a.hour, a.minute));
                seconds_until_alarm(now_hour, now_minute, now_second, th, tm)
            });
        let Some(a) = best else {
            return (String::new(), String::new());
        };
        let (th, tm) = a.snoozed_until.unwrap_or((a.hour, a.minute));
        let time = format_hhmm(th, tm);
        let when = plain_when(
            now_hour,
            now_minute,
            a.hour,
            a.minute,
            a.on,
            a.snoozed_until,
            lang,
        );
        (time, when)
    }
}

/// Keeps the 1 Hz Rust tick alive while `AppWindow` runs.
pub struct ClockJobsHandle {
    _tick: Timer,
}

fn sync_to_ui(ui: &AppWindow, st: &mut ClockJobs, lang: Lang) {
    let now = Local::now();
    let nh = now.hour() as i32;
    let nm = now.minute() as i32;
    let ns = now.second() as i32;

    let dev = ui.global::<Device<'_>>();

    let timer_items: Vec<TimerItem> = st
        .timers
        .iter()
        .map(|t| {
            let total = t.total_secs.max(1);
            let elapsed_share = 1.0 - (t.left_secs as f32 / total as f32);
            TimerItem {
                id: t.id,
                label: SharedString::from(t.label.as_str()),
                left: SharedString::from(format_countdown(t.left_secs)),
                left_secs: t.left_secs,
                total_secs: t.total_secs,
                progress: elapsed_share.clamp(0.0, 1.0),
                running: t.running,
                ringing: t.ringing,
            }
        })
        .collect();
    dev.set_timers(ModelRc::new(VecModel::from(timer_items)));

    let soonest = st.soonest_running_index();
    dev.set_soonest(soonest);
    let timer_ringing = st.any_timer_ringing();
    dev.set_timer_ringing(timer_ringing);
    dev.set_ringing_label(SharedString::from(st.ringing_timer_label(lang)));

    // Keep Home's timer widget live with the soonest running (or a paused)
    // timer, and leave it empty when nothing is left to show: a finished
    // timer must not hold the card at 00:00.
    let home_idx = st.home_timer_index();
    let home = ui.global::<HomeData<'_>>();
    let home_timer = if home_idx >= 0 {
        st.timers.get(home_idx as usize)
    } else {
        None
    };
    if let Some(t) = home_timer {
        let total = t.total_secs.max(1) as f32;
        let label = if t.label.trim().is_empty() {
            match lang {
                Lang::Uk => "Таймер",
                Lang::En => "Timer",
            }
        } else {
            t.label.as_str()
        };
        home.set_timer_label(SharedString::from(label));
        home.set_timer_remaining(SharedString::from(format_countdown(t.left_secs)));
        home.set_timer_progress((t.left_secs as f32 / total).clamp(0.0, 1.0));
    } else {
        home.set_timer_label(SharedString::new());
        home.set_timer_remaining(SharedString::new());
        home.set_timer_progress(0.0);
    }

    let alarm_items: Vec<AlarmItem> = st
        .alarms
        .iter()
        .map(|a| AlarmItem {
            id: a.id,
            hour: a.hour,
            minute: a.minute,
            time: SharedString::from(format_hhmm(a.hour, a.minute)),
            on: a.on,
            sunrise: a.sunrise,
            when: SharedString::from(plain_when(
                nh,
                nm,
                a.hour,
                a.minute,
                a.on,
                a.snoozed_until,
                lang,
            )),
            // Every alarm rings every day: there is no weekday picker yet.
            days: SharedString::from(match lang {
                Lang::Uk => "Щодня",
                Lang::En => "Every day",
            }),
        })
        .collect();
    dev.set_alarms(ModelRc::new(VecModel::from(alarm_items)));

    let (next_time, next_when) = st.next_alarm_summary(nh, nm, ns, lang);
    dev.set_next_alarm(SharedString::from(next_time.as_str()));
    dev.set_next_alarm_when(SharedString::from(next_when.as_str()));
    // Home's quiet line under the timer card: the next alarm time, or "".
    home.set_next_alarm(SharedString::from(next_time.as_str()));
    home.set_alarm_time(SharedString::from(next_time.as_str()));
    home.set_alarm_sub(SharedString::from(next_when.as_str()));
    dev.set_alarm_ringing(st.ringing_alarm_id.is_some());
    dev.set_ringing_time(SharedString::from(st.ringing_time.as_str()));
    dev.set_snooze_until(SharedString::from(st.snooze_until.as_str()));
    dev.set_sunrise(st.sunrise_progress);

    // Apply sunrise brightness ramp over the 20 minutes before a sunrise alarm,
    // restoring the user's pre-sunrise brightness once the sunrise window ends.
    if st.sunrise_progress > 0.0 {
        let base = *st
            .pre_sunrise_brightness
            .get_or_insert_with(|| dev.get_brightness());
        let floor_b = base.max(0.08);
        let ramped = (floor_b + (1.0 - floor_b) * st.sunrise_progress).clamp(0.05, 1.0);
        dev.set_brightness(ramped);
        if st.sunrise_progress > 0.02 {
            dev.set_screen_off(false);
        }
    } else if let Some(prev) = st.pre_sunrise_brightness.take() {
        dev.set_brightness(prev);
    }

    if st.ringing_alarm_id.is_some() || timer_ringing {
        dev.set_screen_off(false);
    }
}

/// Wires the `Device` global callbacks and starts the 1 Hz timer/alarm ticker.
pub fn wire(ui: &AppWindow, lang: Lang) -> ClockJobsHandle {
    let state = Rc::new(RefCell::new(ClockJobs::with_defaults(lang)));
    {
        let mut st = state.borrow_mut();
        let now = Local::now();
        st.update_alarms_for_time(
            now.num_days_from_ce(),
            now.hour() as i32,
            now.minute() as i32,
            now.second() as i32,
        );
        sync_to_ui(ui, &mut st, lang);
    }

    let ui_weak = ui.as_weak();
    let dev = ui.global::<Device<'_>>();

    {
        let st_rc = Rc::clone(&state);
        let uw = ui_weak.clone();
        dev.on_timer_add(move |secs, label| {
            let Some(ui) = uw.upgrade() else { return };
            {
                let mut st = st_rc.borrow_mut();
                st.add_timer(secs, label.to_string());
                sync_to_ui(&ui, &mut st, lang);
            }
            let text = SharedString::from(format_countdown(secs.max(1)));
            ui.global::<Hud<'_>>().invoke_show(HudKind::Timer, 0.0, text);
        });
    }
    {
        let st_rc = Rc::clone(&state);
        let uw = ui_weak.clone();
        dev.on_timer_toggle(move |id| {
            let Some(ui) = uw.upgrade() else { return };
            let mut st = st_rc.borrow_mut();
            st.toggle_timer(id);
            sync_to_ui(&ui, &mut st, lang);
        });
    }
    {
        let st_rc = Rc::clone(&state);
        let uw = ui_weak.clone();
        dev.on_timer_stop(move |id| {
            let Some(ui) = uw.upgrade() else { return };
            let mut st = st_rc.borrow_mut();
            st.stop_timer(id);
            sync_to_ui(&ui, &mut st, lang);
        });
    }
    {
        let st_rc = Rc::clone(&state);
        let uw = ui_weak.clone();
        dev.on_timer_extend(move |id, secs| {
            let Some(ui) = uw.upgrade() else { return };
            let mut st = st_rc.borrow_mut();
            st.extend_timer(id, secs);
            sync_to_ui(&ui, &mut st, lang);
        });
    }
    {
        let st_rc = Rc::clone(&state);
        let uw = ui_weak.clone();
        dev.on_timer_silence(move || {
            let Some(ui) = uw.upgrade() else { return };
            let mut st = st_rc.borrow_mut();
            st.silence_timers();
            sync_to_ui(&ui, &mut st, lang);
        });
    }
    {
        let st_rc = Rc::clone(&state);
        let uw = ui_weak.clone();
        dev.on_alarm_set(move |id, hour, minute| {
            let Some(ui) = uw.upgrade() else { return };
            let hhmm = format_hhmm(hour, minute);
            {
                let mut st = st_rc.borrow_mut();
                st.set_alarm(id, hour, minute);
                let now = Local::now();
                st.update_alarms_for_time(
                    now.num_days_from_ce(),
                    now.hour() as i32,
                    now.minute() as i32,
                    now.second() as i32,
                );
                sync_to_ui(&ui, &mut st, lang);
            }
            ui.global::<Hud<'_>>()
                .invoke_show(HudKind::Alarm, 0.0, SharedString::from(hhmm));
        });
    }
    {
        let st_rc = Rc::clone(&state);
        let uw = ui_weak.clone();
        dev.on_alarm_toggle(move |id| {
            let Some(ui) = uw.upgrade() else { return };
            let mut st = st_rc.borrow_mut();
            st.toggle_alarm(id);
            let now = Local::now();
            st.update_alarms_for_time(
                now.num_days_from_ce(),
                now.hour() as i32,
                now.minute() as i32,
                now.second() as i32,
            );
            sync_to_ui(&ui, &mut st, lang);
        });
    }
    {
        let st_rc = Rc::clone(&state);
        let uw = ui_weak.clone();
        dev.on_alarm_sunrise(move |id| {
            let Some(ui) = uw.upgrade() else { return };
            let mut st = st_rc.borrow_mut();
            st.toggle_sunrise(id);
            let now = Local::now();
            st.update_alarms_for_time(
                now.num_days_from_ce(),
                now.hour() as i32,
                now.minute() as i32,
                now.second() as i32,
            );
            sync_to_ui(&ui, &mut st, lang);
        });
    }
    {
        let st_rc = Rc::clone(&state);
        let uw = ui_weak.clone();
        dev.on_alarm_delete(move |id| {
            let Some(ui) = uw.upgrade() else { return };
            let mut st = st_rc.borrow_mut();
            st.delete_alarm(id);
            let now = Local::now();
            st.update_alarms_for_time(
                now.num_days_from_ce(),
                now.hour() as i32,
                now.minute() as i32,
                now.second() as i32,
            );
            sync_to_ui(&ui, &mut st, lang);
        });
    }
    {
        let st_rc = Rc::clone(&state);
        let uw = ui_weak.clone();
        dev.on_alarm_snooze(move || {
            let Some(ui) = uw.upgrade() else { return };
            let until = {
                let mut st = st_rc.borrow_mut();
                let now = Local::now();
                st.snooze_alarm(now.hour() as i32, now.minute() as i32);
                let until = st.snooze_until.clone();
                st.update_alarms_for_time(
                    now.num_days_from_ce(),
                    now.hour() as i32,
                    now.minute() as i32,
                    now.second() as i32,
                );
                sync_to_ui(&ui, &mut st, lang);
                until
            };
            ui.global::<Hud<'_>>()
                .invoke_show(HudKind::Alarm, 0.0, SharedString::from(until));
        });
    }
    {
        let st_rc = Rc::clone(&state);
        let uw = ui_weak.clone();
        dev.on_alarm_stop(move || {
            let Some(ui) = uw.upgrade() else { return };
            let mut st = st_rc.borrow_mut();
            st.stop_alarm();
            let now = Local::now();
            st.update_alarms_for_time(
                now.num_days_from_ce(),
                now.hour() as i32,
                now.minute() as i32,
                now.second() as i32,
            );
            sync_to_ui(&ui, &mut st, lang);
        });
    }

    let tick = Timer::default();
    let st_tick = Rc::clone(&state);
    let uw_tick = ui_weak;
    tick.start(TimerMode::Repeated, Duration::from_secs(1), move || {
        let Some(ui) = uw_tick.upgrade() else { return };
        let mut st = st_tick.borrow_mut();
        st.tick_timers(1);
        let now = Local::now();
        st.update_alarms_for_time(
            now.num_days_from_ce(),
            now.hour() as i32,
            now.minute() as i32,
            now.second() as i32,
        );
        sync_to_ui(&ui, &mut st, lang);
    });

    ClockJobsHandle { _tick: tick }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_countdown_ranges() {
        assert_eq!(format_countdown(0), "00:00");
        assert_eq!(format_countdown(-5), "00:00");
        assert_eq!(format_countdown(5), "00:05");
        assert_eq!(format_countdown(175), "02:55");
        assert_eq!(format_countdown(760), "12:40");
        assert_eq!(format_countdown(3600), "1:00:00");
        assert_eq!(format_countdown(3723), "1:02:03");
    }

    #[test]
    fn plain_when_formats_today_tomorrow_off_and_snoozed() {
        assert_eq!(
            plain_when(20, 0, 7, 0, true, None, Lang::Uk),
            "Завтра 07:00"
        );
        assert_eq!(
            plain_when(20, 0, 7, 0, true, None, Lang::En),
            "Tomorrow 07:00"
        );
        assert_eq!(
            plain_when(20, 0, 21, 30, true, None, Lang::Uk),
            "Сьогодні 21:30"
        );
        assert_eq!(
            plain_when(20, 0, 21, 30, true, None, Lang::En),
            "Today 21:30"
        );
        assert_eq!(
            plain_when(7, 0, 7, 0, true, None, Lang::Uk),
            "Завтра 07:00"
        );
        assert_eq!(plain_when(20, 0, 7, 0, false, None, Lang::Uk), "Вимкнено");
        assert_eq!(plain_when(20, 0, 7, 0, false, None, Lang::En), "Off");
        assert_eq!(
            plain_when(7, 1, 7, 0, true, Some((7, 11)), Lang::Uk),
            "Ще до 07:11"
        );
    }

    #[test]
    fn seconds_until_alarm_wraps_midnight() {
        assert_eq!(seconds_until_alarm(23, 50, 0, 0, 10), 1200);
        assert_eq!(seconds_until_alarm(7, 0, 0, 7, 0), 0);
        assert_eq!(seconds_until_alarm(7, 0, 1, 7, 0), 86399);
    }

    #[test]
    fn sunrise_ramps_over_twenty_minutes_before_alarm() {
        let mut jobs = ClockJobs::with_defaults(Lang::Uk);
        jobs.alarms = vec![AlarmJob {
            id: 1,
            hour: 7,
            minute: 0,
            on: true,
            sunrise: true,
            snoozed_until: None,
            last_triggered: None,
        }];

        // 25 min before -> 0.0
        jobs.update_alarms_for_time(100, 6, 35, 0);
        assert_eq!(jobs.sunrise_progress, 0.0);

        // 20 min before -> 0.0 (start of ramp)
        jobs.update_alarms_for_time(100, 6, 40, 0);
        assert!((jobs.sunrise_progress - 0.0).abs() < 1e-4);

        // 10 min before -> 0.5
        jobs.update_alarms_for_time(100, 6, 50, 0);
        assert!((jobs.sunrise_progress - 0.5).abs() < 1e-4);

        // 1 min before -> 0.95
        jobs.update_alarms_for_time(100, 6, 59, 0);
        assert!((jobs.sunrise_progress - 0.95).abs() < 1e-4);

        // At 07:00 -> rings and holds 1.0 until stopped
        assert!(jobs.update_alarms_for_time(100, 7, 0, 0));
        assert_eq!(jobs.ringing_alarm_id, Some(1));
        assert!((jobs.sunrise_progress - 1.0).abs() < 1e-4);

        // Disabling sunrise drops progress back to 0
        jobs.stop_alarm();
        jobs.toggle_sunrise(1);
        jobs.update_alarms_for_time(100, 6, 50, 0);
        assert_eq!(jobs.sunrise_progress, 0.0);
    }

    #[test]
    fn alarm_triggers_once_per_minute_and_snoozes_ten_minutes() {
        let mut jobs = ClockJobs::with_defaults(Lang::Uk);
        assert!(jobs.update_alarms_for_time(10, 7, 0, 0));
        assert_eq!(jobs.ringing_alarm_id, Some(1));
        assert_eq!(jobs.ringing_time, "07:00");

        // Snooze at 07:02 -> 07:12
        jobs.snooze_alarm(7, 2);
        assert_eq!(jobs.ringing_alarm_id, None);
        assert_eq!(jobs.snooze_until, "07:12");

        // Does not ring at 07:11
        assert!(!jobs.update_alarms_for_time(10, 7, 11, 59));
        // Rings at 07:12
        assert!(jobs.update_alarms_for_time(10, 7, 12, 0));
        assert_eq!(jobs.ringing_time, "07:12");

        // Stopping does not re-trigger within the same minute
        jobs.stop_alarm();
        assert_eq!(jobs.ringing_alarm_id, None);
        assert!(!jobs.update_alarms_for_time(10, 7, 12, 30));
    }

    #[test]
    fn timers_count_down_concurrently_ring_and_extend() {
        let mut jobs = ClockJobs::with_defaults(Lang::En);
        let id = jobs.add_timer(3, "Eggs".to_owned());
        assert_eq!(jobs.soonest_running_index(), 3);

        assert!(!jobs.tick_timers(2));
        assert_eq!(jobs.timers[3].left_secs, 1);
        assert_eq!(jobs.timers[0].left_secs, 758);

        assert!(jobs.tick_timers(1));
        assert!(jobs.any_timer_ringing());
        assert_eq!(jobs.ringing_timer_label(Lang::En), "Eggs");

        // +1 min while ringing restarts that timer
        jobs.extend_timer(-1, 60);
        assert!(!jobs.any_timer_ringing());
        let eggs = jobs.timers.iter().find(|t| t.id == id).unwrap();
        assert_eq!(eggs.left_secs, 60);
        assert!(eggs.running);

        // Ring again and silence -> removes ringing timer cleanly
        assert!(jobs.tick_timers(60));
        jobs.silence_timers();
        assert!(!jobs.any_timer_ringing());
        assert!(jobs.timers.iter().all(|t| t.id != id));
    }

    #[test]
    fn home_card_leaves_a_finished_timer() {
        let mut jobs = ClockJobs::with_defaults(Lang::Uk);
        // The soonest running timer (Чай, 175 s) owns the card.
        assert_eq!(jobs.home_timer_index(), 2);

        // It finishes: the card moves on to the next running one (Паста).
        assert!(jobs.tick_timers(175));
        assert_eq!(jobs.home_timer_index(), 0);

        // Паста finishes: the card follows to the washing machine.
        assert!(jobs.tick_timers(585));
        assert_eq!(jobs.home_timer_index(), 1);

        // Every timer rings at once: the ring overlay owns the screen and
        // Home draws no card, not a "00:00" with an empty bar.
        assert!(jobs.tick_timers(1530));
        assert!(jobs.any_timer_ringing());
        assert_eq!(jobs.home_timer_index(), -1);

        // Silencing them all leaves Home without a card.
        jobs.silence_timers();
        assert_eq!(jobs.home_timer_index(), -1);

        // A paused timer still shows (at 1:00 of 1:00), and stopping it
        // empties Home again.
        let id = jobs.add_timer(60, String::new());
        jobs.toggle_timer(id);
        assert_eq!(jobs.home_timer_index(), 0);
        jobs.stop_timer(id);
        assert_eq!(jobs.home_timer_index(), -1);
    }

    #[test]
    fn next_alarm_picks_chronologically_soonest_enabled() {
        let mut jobs = ClockJobs::with_defaults(Lang::Uk);
        let id_late = jobs.set_alarm(-1, 22, 15);
        let _ = id_late;
        // At 20:00, 22:15 (Today) is sooner than 07:00 (Tomorrow).
        let (t, when) = jobs.next_alarm_summary(20, 0, 0, Lang::Uk);
        assert_eq!(t, "22:15");
        assert_eq!(when, "Сьогодні 22:15");

        // Toggle off 22:15 -> 07:00 is next.
        jobs.toggle_alarm(id_late);
        let (t, when) = jobs.next_alarm_summary(20, 0, 0, Lang::Uk);
        assert_eq!(t, "07:00");
        assert_eq!(when, "Завтра 07:00");
    }
}
