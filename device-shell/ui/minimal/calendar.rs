#[derive(Clone, Debug, PartialEq)]
pub struct CalendarFrame {
    pub day: i32,
    pub date: i32,
    pub weekday: i32,
    pub month: i32,
    pub title: i32,
    pub other: i32,
    pub other_time: String,
    pub start: CalendarTime,
    pub end: CalendarTime,
    pub duration: i32,
    pub progress: f64,
    pub remaining: i32,
    pub hours: i32,
    pub minutes: i32,
    pub days: i32,
    pub ended: bool,
    pub live: bool,
    pub zoom: f64,
    pub offset: f64,
    pub press: f64,
    pub today: bool,
    pub scale: f64,
    pub cord: String,
    pub arc: String,
    pub clash_x: f64,
    pub dates: Vec<CalendarDate>,
    pub ticks: Vec<CalendarTick>,
    pub events: Vec<CalendarEvent>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CalendarDate {
    pub cx: f64,
    pub cy: f64,
    pub angle: f64,
    pub radius: f64,
    pub size: f64,
    pub alpha: f64,
    pub shade: f64,
    pub selected: bool,
    pub today: bool,
    pub muted: bool,
    pub dot: bool,
    pub tens: String,
    pub ones: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CalendarTick {
    pub cx: f64,
    pub cy: f64,
    pub angle: f64,
    pub extent: f64,
    pub major: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CalendarEvent {
    pub cx: f64,
    pub cy: f64,
    pub radius: f64,
    pub backing: f64,
    pub selected: bool,
    pub conflict: bool,
    pub time: CalendarTime,
}

use super::motion::Spring;
use std::fmt::Write;

#[derive(Clone, Copy)]
struct Plan(i32, i32, i32); // start, end, localized title and venue index

fn plans(day: i32) -> &'static [Plan] {
    match day {
        -3 => &[Plan(720, 770, 0)],
        -1 => &[Plan(570, 625, 1), Plan(1035, 1095, 2)],
        0 => &[
            Plan(540, 570, 3),
            Plan(895, 950, 4),
            Plan(1230, 1320, 5),
            Plan(1335, 1355, 6),
        ],
        1 => &[
            Plan(540, 555, 7),
            Plan(750, 810, 8),
            Plan(765, 795, 9),
            Plan(1080, 1140, 10),
        ],
        3 => &[Plan(630, 750, 11), Plan(900, 1080, 12)],
        4 => &[Plan(840, 880, 13)],
        6 => &[Plan(520, 630, 14)],
        _ => &[],
    }
}

fn conflict(a: Plan, b: Plan) -> bool {
    a.2 != b.2 && a.0 < b.1 && a.1 > b.0
}

#[derive(Clone, Debug, PartialEq)]
pub struct CalendarTime {
    pub a: String,
    pub b: String,
    pub c: String,
    pub d: String,
}

fn digits(m: i32) -> CalendarTime {
    CalendarTime {
        a: (m / 600).to_string(),
        b: (m / 60 % 10).to_string(),
        c: (m % 60 / 10).to_string(),
        d: (m % 10).to_string(),
    }
}

fn hm(m: i32) -> String {
    format!("{:02}:{:02}", m / 60, m % 60)
}

// March-based Gregorian years put leap days at the end of each year.
// July 16, 2026 is 137 days after March 1.
fn date(day: i32) -> (i32, i32) {
    let d = (day + 26 * 365 + 6 + 137).rem_euclid(146097);
    let year = (d - d / 1460 + d / 36524 - d / 146096) / 365;
    let ordinal = d - (365 * year + year / 4 - year / 100);
    let m = (5 * ordinal + 2) / 153;
    (ordinal - (153 * m + 2) / 5 + 1, (m + 2) % 12)
}

fn dy(p: f64) -> f64 {
    118. * p + 29. * (p.clamp(-1., 1.) * std::f64::consts::FRAC_PI_2).sin()
}

fn station(n: usize, i: f64) -> f64 {
    let gaps = n as f64 - 1.;
    832. + (i - gaps / 2.) * (632. / gaps.max(1.)).min(226.)
}

// JS rounds half toward positive infinity, including yesterday's half step.
fn nearest(w: f64) -> i32 {
    (w + 0.5).floor() as i32
}

fn tapped(y: f64, w: f64) -> i32 {
    let base = nearest(w);
    let distance = |j: i32| (y - 360. - dy((base + j) as f64 - w)).abs();
    base + (-2..=2).fold(0, |i, j| if distance(j) < distance(i) { j } else { i })
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Wheel,
    Today,
    String,
    Event,
    Close,
}

#[derive(Clone, Copy)]
struct Hold {
    kind: Kind,
    x: f64,
    y: f64,
    wheel: f64,
    bead: f64,
    dragged: bool,
}

pub struct Calendar {
    calm: bool,
    now: i32,
    day: i32,
    chosen: usize,
    detail: bool,
    hold: Option<Hold>,
    wheel: Spring,
    bead: Spring,
    lift: Spring,
    zoom: Spring,
    press: Spring,
    target: f64,
    point: f64,
}

impl Calendar {
    pub fn new(calm: bool) -> Self {
        Self {
            calm,
            now: 1182,
            day: 0,
            chosen: 2,
            detail: false,
            hold: None,
            wheel: Spring::new(0., 205., 0.76),
            bead: Spring::new(2., 260., 0.72),
            lift: Spring::new(0., 480., 0.64),
            zoom: Spring::new(0., 185., 0.84),
            press: Spring::new(0., 460., 0.7),
            target: 0.,
            point: 2.,
        }
    }

    // Demo minutes: 1182 before dinner, 1245 during dinner, 1380 after all plans.
    pub fn clock(&mut self, minutes: i32) {
        *self = Self::new(self.calm);
        self.now = minutes.clamp(0, 1439);
        self.pick();
        self.bead.jump(self.point);
    }

    fn pick(&mut self) {
        let list = plans(self.day);
        self.chosen = if self.day != 0 {
            0
        } else {
            list.iter()
                .position(|p| p.1 > self.now)
                .unwrap_or(list.len() - 1)
        };
        self.point = self.chosen as f64;
    }

    fn choose_day(&mut self, day: i32) {
        if day != self.day {
            self.day = day;
            self.pick();
            self.bead.jump(self.point);
        }
    }

    fn select(&mut self, pos: f64) {
        self.point = pos.clamp(0., plans(self.day).len().saturating_sub(1) as f64);
        self.chosen = self.point.round() as usize;
    }

    fn scrub(&mut self, x: f64) {
        let n = plans(self.day).len();
        let start = station(n, 0.);
        self.select((x - start) / (station(n, 1.) - start));
    }

    fn held(&self, kind: Kind) -> bool {
        self.hold.is_some_and(|h| h.kind == kind)
    }

    pub fn down(&mut self, x: f64, y: f64) {
        if self.hold.is_some() || y < 34. || (y > 676. && (440.0..=840.).contains(&x)) {
            return;
        }
        if x >= 390. && self.wheel.x != self.target {
            self.target = self.day as f64;
            self.wheel.jump(self.wheel.x);
        }
        let kind = if self.detail {
            Kind::Close
        } else if x < 390. {
            Kind::Wheel
        } else if self.day != 0 && x > 981. && y < 168. {
            Kind::Today
        } else if plans(self.day).is_empty() || y < 150. {
            return;
        } else if y >= 480. {
            Kind::String
        } else {
            Kind::Event
        };
        self.hold = Some(Hold {
            kind,
            x,
            y,
            wheel: self.wheel.x,
            bead: self.bead.x,
            dragged: false,
        });
        if kind == Kind::Wheel {
            self.target = self.wheel.x;
            self.wheel.jump(self.target);
        } else if kind == Kind::String {
            self.scrub(x);
        }
    }

    pub fn drag(&mut self, x: f64, y: f64) {
        let Some(h) = self.hold.as_mut() else { return };
        let (dx, delta) = (x - h.x, y - h.y);
        h.dragged |= dx.hypot(delta) > 10.;
        if !h.dragged {
            return;
        }
        let h = *h;
        match h.kind {
            Kind::Wheel => {
                self.target = (h.wheel - delta / 143.).clamp(-99_999_990., 99_999_990.);
                self.wheel.jump(self.target);
                self.choose_day(nearest(self.target));
            }
            Kind::String => self.scrub(x),
            Kind::Event if dx.abs() > 14. => self.select(h.bead - dx / 215.),
            _ => {}
        }
    }

    pub fn up(&mut self) {
        let Some(h) = self.hold.take() else { return };
        match h.kind {
            Kind::Wheel | Kind::Today => {
                let day = if h.dragged {
                    nearest(self.wheel.x)
                } else if h.kind == Kind::Today {
                    0
                } else {
                    tapped(h.y, h.wheel)
                };
                self.target = day as f64;
                if day == self.day && h.kind == Kind::Wheel && !h.dragged {
                    self.pick();
                }
                let delta = self.wheel.x - self.target;
                if delta.abs() > 4. {
                    self.wheel.jump(self.target + delta.signum() * 0.75);
                }
                if self.calm {
                    self.choose_day(day)
                }
            }
            Kind::String | Kind::Event => {
                self.point = self.chosen as f64;
                if h.kind == Kind::Event && !h.dragged {
                    self.detail = true
                }
            }
            Kind::Close => {
                if !h.dragged {
                    self.detail = false
                }
            }
        }
    }

    pub fn step(&mut self) {
        self.wheel.step(self.target, self.calm);
        self.bead.step(self.point, self.calm);
        self.lift.step(f64::from(self.held(Kind::Wheel)), self.calm);
        self.zoom.step(f64::from(self.detail), self.calm);
        self.press.step(f64::from(self.hold.is_some()), self.calm);
        self.choose_day(nearest(self.wheel.x));
    }

    pub fn quiet(&self) -> bool {
        self.hold.is_none()
            && self.wheel.x == self.target
            && self.bead.x == self.point
            && self.lift.x == 0.
            && self.zoom.x == f64::from(self.detail)
            && self.press.x == 0.
    }

    fn dial(&self) -> (Vec<CalendarTick>, Vec<CalendarDate>) {
        let base = nearest(self.wheel.x);
        let ticks = (-28..=28)
            .filter_map(|j| {
                let p = base as f64 - self.wheel.x + j as f64 / 10.;
                let cy = 360. + dy(p);
                let cx = 122. - 14. * p * p;
                if !(78.0..=642.).contains(&cy) || cx < 60. {
                    return None;
                }
                let major = j % 10 == 0;
                Some(CalendarTick {
                    cx,
                    cy,
                    angle: p * 0.38,
                    major,
                    extent: if major {
                        40. - 4. * p * p
                    } else {
                        12. + self.lift.x * 5.
                    },
                })
            })
            .collect();
        let dates = (base - 2..=base + 2)
            .filter_map(|d| {
                let p = d as f64 - self.wheel.x;
                let m = p.abs();
                if m > 2.08 {
                    return None;
                }
                let t = (1. - m).max(0.);
                let q = t * t * (3. - 2. * t);
                let selected = d == base;
                let num = date(d).0;
                Some(CalendarDate {
                    cx: 260. - 27. * p * p,
                    cy: 360. + dy(p),
                    angle: p * 0.32,
                    radius: 52. + 27. * q + if selected { self.lift.x * 5. } else { 0. },
                    size: 52. + 32. * q,
                    alpha: ((2.08 - m) / 0.11).clamp(0., 1.),
                    shade: ((0.92 - m) / 0.42).clamp(0., 1.),
                    selected,
                    today: d == 0,
                    muted: m > 1.5,
                    dot: d == 0 && m > 0.96 && m < 1.7,
                    tens: (num / 10).to_string(),
                    ones: (num % 10).to_string(),
                })
            })
            .collect();
        (ticks, dates)
    }

    pub fn frame(&self) -> CalendarFrame {
        let (ticks, dates) = self.dial();
        let list = plans(self.day);
        let (date, month) = date(self.day);
        let grab = if self.held(Kind::String) {
            self.press.x
        } else {
            0.
        };
        let mut cord = String::new();
        let mut arc = String::new();
        let mut clash_x = 0.;
        let events: Vec<_> = list
            .iter()
            .enumerate()
            .map(|(i, &plan)| {
                let delta = (i as f64 - self.bead.x).powi(2);
                let t = (-4. * delta).exp();
                CalendarEvent {
                    cx: station(list.len(), i as f64),
                    cy: 562. - (45. + grab * 22.) * (-3.6 * delta).exp(),
                    radius: 9. + 15. * t + grab * 5. * t,
                    backing: 14. + 17. * t,
                    selected: i == self.chosen,
                    conflict: list.iter().any(|&p| conflict(plan, p)),
                    time: digits(plan.0),
                }
            })
            .collect();
        for (i, pair) in events.windows(2).enumerate() {
            let (a, b) = (&pair[0], &pair[1]);
            write!(cord, "M{:.3} {:.3} L{:.3} {:.3} ", a.cx, a.cy, b.cx, b.cy).unwrap();
            if conflict(list[i], list[i + 1]) {
                clash_x = (a.cx + b.cx) / 2.;
                write!(
                    arc,
                    "M{:.3} {:.3} Q{clash_x:.3} 421 {:.3} {:.3} ",
                    a.cx, a.cy, b.cx, b.cy
                )
                .unwrap();
            }
        }
        let plan = list.get(self.chosen).copied().unwrap_or(Plan(0, 0, -1));
        let other = list.iter().find(|&&p| conflict(plan, p));
        let Plan(a, b, title) = plan;
        let start = self.day as i64 * 1440 + (a - self.now) as i64;
        let duration = b - a;
        let remaining = (start + duration as i64).clamp(0, duration as i64) as i32;
        let ahead = if (1..1440).contains(&start) {
            start as i32
        } else {
            0
        };
        CalendarFrame {
            day: self.day,
            date,
            weekday: (4 + self.day).rem_euclid(7),
            month,
            title,
            other: other.map_or(-1, |p| p.2),
            other_time: other.map_or_else(String::new, |p| hm(p.0)),
            start: digits(a),
            end: digits(b),
            duration,
            remaining,
            progress: (duration - remaining) as f64 / duration.max(1) as f64,
            hours: ahead / 60,
            minutes: ahead % 60,
            days: if start >= 1440 { self.day } else { 0 },
            ended: remaining == 0,
            live: start <= 0 && remaining > 0,
            zoom: self.zoom.x.clamp(0., 1.),
            offset: ((self.day as f64 - self.wheel.x) * 34.).clamp(-17., 17.),
            press: self.press.x,
            today: self.held(Kind::Today),
            scale: if self.held(Kind::Event) {
                1. - 0.025 * self.press.x
            } else {
                1.
            },
            cord,
            arc,
            clash_x,
            dates,
            ticks,
            events,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap(s: &mut Calendar, x: f64, y: f64) {
        s.down(x, y);
        s.up();
        s.step();
    }

    fn settle(s: &mut Calendar) {
        for _ in 0..1200 {
            if s.quiet() {
                return;
            }
            s.step();
        }
        panic!("calendar did not settle");
    }

    #[test]
    fn demo_clock_resets_detail_and_selects_first_unfinished() {
        let mut s = Calendar::new(true);
        let f = s.frame();
        assert_eq!(
            (f.date, f.weekday, f.month, f.title, f.minutes),
            (16, 4, 6, 5, 48)
        );
        assert_eq!(f.events[2].cy, 517.);
        tap(&mut s, 700., 250.);
        assert_eq!(s.frame().zoom, 1.);
        s.clock(1245);
        let f = s.frame();
        assert!(f.live && f.remaining == 75 && f.zoom == 0.);
        assert_eq!(f.progress, 15. / 90.);
        s.clock(1380);
        assert!(s.frame().ended && s.frame().title == 6);
        s.clock(1320);
        assert_eq!(s.frame().minutes, 15);
        s.clock(1182);
        assert_eq!(s.frame(), Calendar::new(true).frame());
    }

    #[test]
    fn scrub_swipe_open_close_and_recenter() {
        let mut s = Calendar::new(true);
        s.down(516., 560.);
        s.step();
        assert_eq!(s.frame().events[0].cy, 495.);
        s.drag(1800., 530.);
        s.up();
        s.step();
        assert_eq!(s.chosen, 3);
        s.down(800., 230.);
        s.drag(1800., 230.);
        s.up();
        s.step();
        assert!(!s.detail && s.chosen == 0);
        tap(&mut s, 260., 360.);
        assert_eq!(s.chosen, 2);
        tap(&mut s, 700., 250.);
        s.down(1180., 100.);
        s.drag(1140., 101.);
        s.up();
        assert!(s.detail);
        tap(&mut s, 710., 470.);
        assert!(!s.detail && s.quiet());
    }

    #[test]
    fn overlap_is_visible_even_when_neither_event_is_selected() {
        let mut s = Calendar::new(true);
        tap(&mut s, 230., 507.);
        let f = s.frame();
        assert_eq!((f.hours, f.minutes, f.other), (13, 18, -1));
        assert!(!f.arc.is_empty() && f.clash_x == 832.);
        assert_eq!(f.events.iter().filter(|e| e.conflict).count(), 2);
        tap(&mut s, 727., 560.);
        assert_eq!(s.frame().other, 9);
        tap(&mut s, 937., 560.);
        assert_eq!(s.frame().other_time, "12:30");
        tap(&mut s, 800., 240.);
        assert!(s.detail && s.frame().duration == 30);
        assert!(!conflict(Plan(1, 2, 0), Plan(2, 3, 1)));
    }

    #[test]
    fn wheel_drag_empty_days_home_and_reserved_gestures() {
        let mut s = Calendar::new(true);
        tap(&mut s, 220., 213.);
        assert_eq!(s.day, -1);
        s.down(230., 510.);
        s.drag(230., 81.);
        s.up();
        s.step();
        assert!(s.day == 2 && s.frame().events.is_empty());
        tap(&mut s, 700., 250.);
        assert!(!s.detail);
        tap(&mut s, 230., 507.);
        assert_eq!(s.frame().days, 3);
        tap(&mut s, 1140., 105.);
        assert!(s.day == 0 && s.quiet());
        tap(&mut s, 240., 30.);
        tap(&mut s, 520., 690.);
        assert_eq!(s.frame(), Calendar::new(true).frame());
        assert_eq!(date(-137), (1, 2));
        assert_eq!(date(-138), (28, 1));
        assert_eq!(date(-868), (29, 1));
        assert_eq!(date(169), (1, 0));
        assert_eq!(nearest(-0.5), 0);
    }

    #[test]
    fn interrupt_turn_scrub_and_zoom_without_jumps() {
        let mut s = Calendar::new(false);
        tap(&mut s, 150., 625.);
        for _ in 0..12 {
            s.step()
        }
        let w = s.wheel.x;
        assert!(w > 0. && w < 2.);
        s.down(240., 360.);
        s.step();
        assert_eq!(s.wheel.x, w);
        s.drag(240., 360. - 143. * (6. - w));
        s.up();
        settle(&mut s);
        assert_eq!(s.frame().title, 14);
        s.down(1150., 100.);
        s.up();
        assert_eq!(s.wheel.x, 0.75);
        settle(&mut s);
        tap(&mut s, 510., 560.);
        for _ in 0..12 {
            s.step()
        }
        let b = s.bead.x;
        s.down(840., 230.);
        s.drag(620., 230.);
        assert_eq!(s.bead.x, b);
        s.up();
        settle(&mut s);
        tap(&mut s, 730., 230.);
        for _ in 0..24 {
            s.step()
        }
        let z = s.zoom.x;
        s.down(1180., 100.);
        s.up();
        assert!(z > 0. && z < 1. && s.zoom.x == z);
        settle(&mut s);
        assert_eq!(s.zoom.x, 0.);
    }
}
