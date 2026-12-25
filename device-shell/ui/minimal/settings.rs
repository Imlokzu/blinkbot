use super::motion::{STEP, Spring};

#[derive(Clone, Copy)]
struct Axis {
    spring: Spring,
    target: f64,
}
impl Axis {
    fn new(x: f64, k: f64, z: f64) -> Self {
        Self {
            spring: Spring::new(x, k, z),
            target: x,
        }
    }
    fn x(&self) -> f64 {
        self.spring.x
    }
    fn jump(&mut self, x: f64) {
        self.spring.jump(x);
        self.target = x;
    }
    fn step(&mut self, calm: bool) {
        self.spring.step(self.target, calm)
    }
    fn still(&self) -> bool {
        self.x() == self.target
    }
    fn index(&self, n: usize) -> usize {
        self.x().round().clamp(0., (n - 1) as f64) as usize
    }
}
fn unit(x: f64) -> f64 {
    x.clamp(0., 1.)
}
fn ease(x: f64) -> f64 {
    let t = unit(x);
    t * t * (3. - 2. * t)
}
fn row(d: f64) -> f64 {
    MID + (d * 0.46).clamp(-1.5, 1.5).sin() * 132. / 0.46
}

#[derive(Clone, Copy)]
struct Spin {
    id: usize,
    n: usize,
    from: f64,
    y: f64,
    last: f64,
    age: f64,
    v: f64,
    moved: f64,
}
impl Spin {
    fn new(id: usize, n: usize, s: &mut Axis, y: f64) -> Self {
        s.jump(s.x());
        Self {
            id,
            n,
            from: s.x(),
            y,
            last: y,
            age: 0.,
            v: 0.,
            moved: 0.,
        }
    }
    fn drag(&mut self, s: &mut Axis, y: f64) {
        self.moved = self.moved.max((y - self.y).abs());
        if self.moved < 9. {
            return;
        }
        let raw = self.from - (y - self.y) / 132.;
        let c = raw.clamp(0., (self.n - 1) as f64);
        if self.age > 0.002 {
            self.v = (self.v - (y - self.last) / 132. / self.age) * 0.5;
            self.age = 0.;
            self.last = y;
        }
        s.jump(c + 0.45 * ((raw - c) * 0.9).tanh());
    }
    fn release(self, s: &mut Axis) {
        let mut best = s.index(self.n);
        if self.moved < 9. {
            let mut distance = TAP;
            for i in 0..self.n {
                let d = i as f64 - s.x();
                let error = (row(d) - self.y).abs();
                if d.abs() < LIMIT && error < distance {
                    best = i;
                    distance = error;
                }
            }
        } else {
            let v = if self.age > 0.09 {
                0.
            } else {
                self.v.clamp(-14., 14.)
            };
            best = (s.x() + v * 0.13).round().clamp(0., (self.n - 1) as f64) as usize;
            s.spring.kick(v * 0.6);
        }
        s.target = best as f64;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsFrame {
    pub page: f64,
    pub press: f64,
    pub loud: f64,
    pub night: f64,
    pub light: f64,
    pub mic: f64,
    pub camera: f64,
    pub water: f64,
    pub focus: i32,
    pub volume: i32,
    pub night_volume: i32,
    pub brightness: i32,
    pub held: i32,
    pub wifi: i32,
    pub online: i32,
    pub count: i32,
    pub language: i32,
    pub account: bool,
    pub free: bool,
    pub empty: bool,
    pub muted: bool,
    pub closed: bool,
    pub ssid: String,
    pub studio: String,
    pub arc: String,
    pub storage: String,
    pub rows: Vec<SettingsRow>,
    pub ticks: Vec<SettingsTick>,
    pub main: Vec<String>,
    pub low: Vec<String>,
    pub bright: Vec<String>,
    pub start: Vec<String>,
    pub end: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsRow {
    pub y: f64,
    pub size: f64,
    pub alpha: f64,
    pub secondary: f64,
    pub category: i32,
    pub option: i32,
    pub right: bool,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsTick {
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub major: bool,
    pub handle: bool,
}

use std::f64::consts::PI;
const MID: f64 = 387.;
const LIMIT: f64 = 2.3;
const TAP: f64 = 65.;
const LIST: i32 = 0;
const PHONE: i32 = 1;
const CONNECTING: i32 = 2;
const ERROR: i32 = 3;
const CONNECTED: i32 = 4;
fn phase(x: f64, y: f64) -> f64 {
    (((y - 360.).atan2(x - 913.) - PI / 2.) * 48. / PI).rem_euclid(96.)
}
fn point(n: i32) -> (f64, f64) {
    let a = PI / 2. + n as f64 * PI / 48.;
    (913. + 262. * a.cos(), 360. + 262. * a.sin())
}
fn digits(s: String) -> Vec<String> {
    s.chars().map(|c| c.to_string()).collect()
}
fn time(n: i32) -> Vec<String> {
    digits(format!("{:02}:{:02}", n.rem_euclid(96) / 4, n % 4 * 15))
}
enum Hand {
    Home(f64, f64, bool),
    Level(usize, f64, f64),
    Cover(usize, f64, f64, f64, bool),
    Drum(Spin),
    Ring {
        edge: i32,
        start: i32,
        len: i32,
        last: f64,
        travel: f64,
    },
}
pub struct Settings {
    calm: bool,
    page: Axis,
    press: Axis,
    levels: [Axis; 3],
    covers: [Axis; 2],
    storage: Axis,
    drums: [Axis; 8],
    hand: Option<Hand>,
    focus: i32,
    account: bool,
    free: bool,
    online: i32,
    selected: i32,
    saved: [bool; 4],
    wifi: i32,
    elapsed: f64,
    bad: bool,
    empty: bool,
    studio: String,
    start: i32,
    len: i32,
}
impl Settings {
    pub fn new(calm: bool) -> Self {
        Self {
            calm,
            page: Axis::new(0., 245., 0.94),
            press: Axis::new(0., 490., 0.64),
            levels: [60., 25., 80.].map(|x| Axis::new(x, 600., 0.78)),
            covers: [Axis::new(0., 305., 0.83); 2],
            storage: Axis::new(38., 185., 0.8),
            drums: [0., 0., 0., 1., 0., 0., 0., 1.].map(|x| Axis::new(x, 190., 0.8)),
            hand: None,
            focus: -1,
            account: false,
            free: false,
            online: 0,
            selected: 0,
            saved: [true, false, false, false],
            wifi: LIST,
            elapsed: 0.,
            bad: false,
            empty: false,
            studio: "Studio".into(),
            start: 88,
            len: 36,
        }
    }
    pub fn volume(&self) -> f64 {
        self.levels[0].target
    }
    pub fn brightness(&self) -> f64 {
        self.levels[2].target
    }
    pub fn set_volume(&mut self, v: f64) {
        self.levels[0].target = v.round().clamp(0., 100.)
    }
    pub fn set_brightness(&mut self, v: f64) {
        self.levels[2].target = v.round().clamp(0., 100.)
    }
    pub fn set_storage(&mut self, used: f64) {
        self.storage.target = used.round().clamp(0., 64.);
        self.free = false;
    }
    pub fn set_scan(&mut self, empty: bool, studio: String) {
        self.empty = empty;
        self.studio = studio;
        self.wifi = LIST;
        if empty {
            self.online = -1;
        }
    }
    fn name(&self, i: i32) -> String {
        match i {
            0 => "Blink-House",
            1 => &self.studio,
            2 => "Guest",
            3 => "Garden",
            _ => "",
        }
        .into()
    }
    fn connect(&mut self) {
        self.wifi = CONNECTING;
        self.elapsed = 0.;
    }
    fn network(&mut self, x: f64, y: f64) {
        if x < 606. {
            return;
        }
        if self.empty {
            self.empty = false;
            return;
        }
        match self.wifi {
            LIST => {
                let i = ((y - 202.) / 127.).round() as i32;
                if !(0..4).contains(&i) || (y - 202. - 127. * i as f64).abs() > 62. {
                    return;
                }
                self.selected = i;
                self.bad = false;
                if i == self.online {
                    self.wifi = CONNECTED
                } else if self.saved[i as usize] {
                    self.connect()
                } else {
                    self.wifi = PHONE;
                    self.bad = i == 1
                }
            }
            PHONE if y > 448. && y < 615. => self.connect(),
            CONNECTED if y > 407. && y < 572. => {
                self.online = -1;
                self.wifi = LIST
            }
            CONNECTED if y > 235. && y <= 407. => self.wifi = LIST,
            ERROR if y > 280. && y < 496. => self.wifi = PHONE,
            CONNECTING if y > 280. && y < 496. => self.wifi = LIST,
            _ => {}
        }
    }
    pub fn down(&mut self, x: f64, y: f64) {
        if y < 34. || (y > 676. && (440. ..=840.).contains(&x)) {
            return;
        }
        if self.page.target == 0. {
            let i = ((y - 51.) / 206.).floor().clamp(0., 2.) as i32 * 2 + i32::from(x >= 640.);
            if self.page.x() > 0.02 && self.focus != i {
                self.page.jump(0.)
            }
            self.focus = i;
            self.press.target = 1.;
            self.hand = Some(Hand::Home(x, y, false));
            return;
        }
        if x < 154. && y < 148. {
            if self.account {
                self.account = false
            } else if self.focus == 0 && self.wifi != LIST {
                self.wifi = LIST
            } else {
                self.page.target = 0.
            }
            return;
        }
        if self.account || self.focus == 3 {
            if y > 116. {
                let base = if self.account { 4 } else { 0 };
                let id = if x < 610. {
                    base
                } else {
                    base + 1 + self.drums[base].index(3)
                };
                self.hand = Some(Hand::Drum(Spin::new(
                    id,
                    if id > 4 { 2 } else { 3 },
                    &mut self.drums[id],
                    y,
                )));
            }
            return;
        }
        match self.focus {
            0 => self.network(x, y),
            5 => {
                if x > 640. && y > 87. {
                    self.free = !self.free
                } else if x < 555. && y > 512. && y < 675. {
                    self.account = true
                }
            }
            4 if y > 148. => {
                let i = usize::from(x >= 640.);
                self.hand = Some(Hand::Cover(
                    i,
                    if i == 0 { y } else { x },
                    self.covers[i].x(),
                    self.covers[i].target,
                    false,
                ));
            }
            1 | 2 => {
                let i = if self.focus == 2 {
                    let r = (x - 913.).hypot(y - 360.);
                    if (194. ..=337.).contains(&r) {
                        let last = phase(x, y);
                        let near =
                            |n: i32| ((last - n as f64 + 48.).rem_euclid(96.) - 48.).abs() < 3.1;
                        let edge = if near(self.start) {
                            -1
                        } else if near(self.start + self.len) {
                            1
                        } else {
                            0
                        };
                        self.hand = Some(Hand::Ring {
                            edge,
                            start: self.start,
                            len: self.len,
                            last,
                            travel: 0.,
                        });
                        return;
                    }
                    if r > 190. && !(x < 600. && y > 150. && y < 405.) {
                        return;
                    }
                    2
                } else {
                    if y < 142. {
                        return;
                    }
                    usize::from(x >= 640.)
                };
                self.hand = Some(Hand::Level(i, y, self.levels[i].target));
            }
            _ => {}
        }
    }
    pub fn drag(&mut self, x: f64, y: f64) {
        match &mut self.hand {
            Some(Hand::Home(a, b, c)) => {
                *c = (x - *a).hypot(y - *b) > 56.;
                self.press.target = f64::from(!*c)
            }
            Some(Hand::Level(i, a, v)) => {
                self.levels[*i].target = (*v + (*a - y) / 2.).round().clamp(0., 100.)
            }
            Some(Hand::Drum(m)) => m.drag(&mut self.drums[m.id], y),
            Some(Hand::Cover(i, a, v, _, moved)) => {
                let d = *a - if *i == 0 { y } else { x };
                *moved |= d.abs() > 6.;
                if *moved {
                    self.covers[*i].target = unit(*v + d / if *i == 0 { 240. } else { 340. });
                }
            }
            Some(Hand::Ring {
                edge,
                start,
                len,
                last,
                travel,
            }) => {
                let p = phase(x, y);
                *travel += (p - *last + 48.).rem_euclid(96.) - 48.;
                *last = p;
                let d = travel.round() as i32;
                match *edge {
                    -1 => {
                        self.len = (*len - d).clamp(12, 84);
                        self.start = (*start + *len - self.len).rem_euclid(96)
                    }
                    1 => self.len = (*len + d).clamp(12, 84),
                    _ => self.start = (*start + d).rem_euclid(96),
                }
            }
            _ => {}
        }
    }
    pub fn up(&mut self) {
        match self.hand.take() {
            Some(Hand::Home(_, _, cancel)) => {
                self.press.target = 0.;
                if !cancel {
                    self.page.target = 1.
                }
            }
            Some(Hand::Drum(m)) => m.release(&mut self.drums[m.id]),
            Some(Hand::Cover(i, _, _, was, moved)) => {
                self.covers[i].target = if moved {
                    f64::from(self.covers[i].target >= 0.5)
                } else {
                    1. - was
                };
            }
            _ => {}
        }
    }
    pub fn step(&mut self) {
        for a in [&mut self.page, &mut self.press, &mut self.storage]
            .into_iter()
            .chain(&mut self.levels)
            .chain(&mut self.covers)
        {
            a.step(self.calm)
        }
        if let Some(Hand::Drum(m)) = &mut self.hand {
            m.age += STEP;
        }
        for (i, a) in self.drums.iter_mut().enumerate() {
            if !matches!(self.hand,Some(Hand::Drum(m)) if m.id==i) {
                a.step(self.calm)
            }
        }
        if self.wifi == CONNECTING {
            self.elapsed += STEP;
            if self.elapsed > 1.65 {
                if self.bad {
                    self.bad = false;
                    self.wifi = ERROR
                } else {
                    self.online = self.selected;
                    self.saved[self.online as usize] = true;
                    self.wifi = CONNECTED
                }
            }
        }
    }
    pub fn quiet(&self) -> bool {
        self.hand.is_none()
            && self.wifi != CONNECTING
            && [self.page, self.press, self.storage]
                .iter()
                .chain(&self.levels)
                .chain(&self.covers)
                .chain(&self.drums)
                .all(Axis::still)
    }
    fn rows(&self) -> Vec<SettingsRow> {
        let mut rows = Vec::new();
        if self.focus != 3 && !self.account {
            return rows;
        }
        let base = if self.account { 4 } else { 0 };
        let n = if self.account { 2 } else { 3 };
        for j in 0..4 {
            let right = j > 0;
            let offset = if right {
                j as f64 - 1. - self.drums[base].x().clamp(0., 2.)
            } else {
                0.
            };
            let a = unit(1. - offset.abs() * 2.);
            if a <= 0.01 {
                continue;
            }
            for i in 0..if right { n } else { 3 } {
                let d = i as f64 - self.drums[base + j].x();
                if d.abs() > LIMIT {
                    continue;
                }
                let y = row(d) + offset * 70.;
                let on = unit(1. - d.abs());
                let fade =
                    a * unit(1.2 - d.abs() * 0.3) * unit((y - 134.) / 62.) * unit((684. - y) / 44.);
                if fade < 0.01 {
                    continue;
                }
                let alpha = fade * (0.64 + 0.36 * on);
                rows.push(SettingsRow {
                    right,
                    active: on > 0.5,
                    category: if right { j - 1 } else { i } as i32,
                    option: if right {
                        i
                    } else {
                        self.drums[base + i + 1].index(n)
                    } as i32,
                    y,
                    size: if right { 88. } else { 76. } * (0.62 + 0.38 * ease(on)),
                    alpha,
                    secondary: if on < 0.45 { alpha * (1. - on) } else { 0. },
                });
            }
        }
        rows
    }
    pub fn frame(&self) -> SettingsFrame {
        let mut ticks = Vec::new();
        let mut arc = String::new();
        if self.focus == 2 {
            for i in 0..96 {
                let d = (i - self.start).rem_euclid(96);
                if d > 0 && d < self.len {
                    continue;
                }
                let (x, y) = point(i);
                ticks.push(SettingsTick {
                    x,
                    y,
                    angle: 90. + 3.75 * i as f64,
                    major: i % 4 == 0,
                    handle: d == 0 || d == self.len,
                });
            }
            let (x, y) = point(self.start);
            let (a, b) = point(self.start + self.len);
            arc = format!(
                "M {x} {y} A 262 262 0 {} 1 {a} {b}",
                i32::from(self.len > 48)
            );
        }
        let (mut lo, mut hi) = (-1_f64, 1_f64);
        for _ in 0..13 {
            let a = (lo + hi) / 2.;
            if (a.acos() - a * (1. - a * a).sqrt()) / PI > unit(self.storage.x() / 64.) {
                lo = a
            } else {
                hi = a
            }
        }
        let volume = self.volume() as i32;
        let night_volume = self.levels[1].target as i32;
        let brightness = self.brightness() as i32;
        SettingsFrame {
            page: unit(self.page.x()),
            press: self.press.x(),
            focus: self.focus,
            volume,
            night_volume,
            brightness,
            loud: unit(self.levels[0].x() / 100.),
            night: unit(self.levels[1].x() / 100.),
            light: unit(self.levels[2].x() / 100.),
            mic: unit(self.covers[0].x()),
            camera: unit(self.covers[1].x()),
            muted: self.covers[0].target > 0.,
            closed: self.covers[1].target > 0.,
            water: 350. + (lo + hi) * 112.,
            account: self.account,
            free: self.free,
            empty: self.empty,
            wifi: self.wifi,
            online: self.online,
            held: if let Some(Hand::Level(i, _, _)) = self.hand {
                i as i32
            } else {
                -1
            },
            count: if self.wifi == CONNECTING && !self.calm {
                (self.elapsed * 3.) as i32 % 4
            } else {
                3
            },
            ssid: self.name(if self.wifi == LIST {
                self.online
            } else {
                self.selected
            }),
            studio: self.studio.clone(),
            language: self.drums[1].index(3) as i32,
            storage: (if self.free {
                64. - self.storage.target
            } else {
                self.storage.target
            } as i32)
                .to_string(),
            rows: self.rows(),
            ticks,
            arc,
            main: digits(volume.to_string()),
            low: digits(night_volume.to_string()),
            bright: digits(brightness.to_string()),
            start: time(self.start),
            end: time(self.start + self.len),
        }
    }
}
