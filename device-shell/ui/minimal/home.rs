use super::motion::{STEP, Spring};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    Timer,
    Alarm,
    Clock,
    Weather,
    Music,
    YouTube,
    Calendar,
    Shopping,
    Calculator,
    Converter,
    Translate,
    Focus,
    Radio,
    Recorder,
    Sleep,
    Store,
    Settings,
}
const APPS: [App; 17] = [
    App::Timer,
    App::Alarm,
    App::Clock,
    App::Weather,
    App::Music,
    App::YouTube,
    App::Calendar,
    App::Shopping,
    App::Calculator,
    App::Converter,
    App::Translate,
    App::Focus,
    App::Radio,
    App::Recorder,
    App::Sleep,
    App::Store,
    App::Settings,
];
const LIFT: usize = 0;
const PAGE: usize = 1;
const ZOOM: usize = 2;
const NONE: i32 = -1;
const APPS_KEY: i32 = 17;
const HOME: i32 = 18;
const PREV: i32 = 19;
const NEXT: i32 = 20;
const FLIP: i32 = 21;
const BACK: i32 = 22;
fn part(x: f64) -> f64 {
    x.clamp(0., 1.)
}
fn mix(a: f64, b: f64, q: f64) -> f64 {
    a + (b - a) * q
}
fn grid(id: i32) -> (f64, f64, f64) {
    let (i, n) = if id < 8 { (id, 4) } else { (id - 8, 5) };
    (
        (i % n) as f64 + 0.5 - n as f64 / 2.,
        (i / n) as f64,
        n as f64,
    )
}
#[derive(Clone, Debug, PartialEq)]
pub struct HomeIcon {
    pub id: i32,
    pub x: f64,
    pub y: f64,
    pub scale: f64,
    pub alpha: f64,
    pub dot: f64,
    pub radius: f64,
    pub label: f64,
    pub offset: f64,
    pub title: f64,
    pub push: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct HomeDigit {
    pub x: f64,
    pub old: String,
    pub new: String,
    pub roll: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct HomeFrame {
    pub cue: i32,
    pub timer: String,
    pub alarm: String,
    pub rain: i32,
    pub song: String,
    pub day: String,
    pub temp: i32,
    pub fraction: f64,
    pub hour: f64,
    pub minute: f64,
    pub beat: f64,
    pub playing: bool,
    pub clock_y: f64,
    pub clock_scale: f64,
    pub clock_alpha: f64,
    pub line_y: f64,
    pub line_scale: f64,
    pub line_alpha: f64,
    pub menu: f64,
    pub page: f64,
    pub fade: f64,
    pub back: f64,
    pub held: i32,
    pub press: f64,
    pub long_name: bool,
    pub icons: Vec<HomeIcon>,
    pub digits: Vec<HomeDigit>,
}
struct Hand {
    x: f64,
    y: f64,
    id: i32,
    menu: bool,
    lock: Option<usize>,
    axis: Option<usize>,
    start: f64,
    v: f64,
    last: f64,
    at: f64,
}
pub struct Home {
    calm: bool,
    time: f64,
    seconds: f64,
    day: u32,
    left: f64,
    total: f64,
    rain: f64,
    song: String,
    alarm: String,
    temp: i32,
    long_name: bool,
    current: [u8; 4],
    previous: [u8; 4],
    shown: i32,
    rest: Spring,
    roll: Spring,
    notice: Spring,
    motion: [Spring; 3],
    target: [f64; 3],
    press: Spring,
    flex: Spring,
    bend: f64,
    hand: Option<Hand>,
    held: i32,
    active: i32,
    origin_menu: bool,
}
fn digits(s: f64) -> [u8; 4] {
    let m = ((s + 1e-7) / 60.).floor() as u32 % 1440;
    [
        (m / 600) as u8,
        (m / 60 % 10) as u8,
        (m % 60 / 10) as u8,
        (m % 10) as u8,
    ]
}
impl Home {
    pub fn new(calm: bool) -> Self {
        let seconds = 19. * 3600. + 8. * 60.;
        Self {
            calm,
            time: 0.,
            seconds,
            day: 18,
            left: 754.,
            total: 1200.,
            rain: 0.,
            song: String::new(),
            alarm: "07:00".into(),
            temp: 8,
            long_name: false,
            current: digits(seconds),
            previous: digits(seconds),
            shown: 0,
            rest: Spring::new(0., 165., 0.84),
            roll: Spring::new(1., 190., 0.87),
            notice: Spring::new(1., 210., 0.85),
            motion: [
                Spring::new(0., 164., 0.81),
                Spring::new(0., 155., 0.79),
                Spring::new(0., 156., 0.84),
            ],
            target: [0.; 3],
            press: Spring::new(0., 850., 0.76),
            flex: Spring::new(0., 310., 0.65),
            bend: 0.,
            hand: None,
            held: NONE,
            active: NONE,
            origin_menu: false,
        }
    }
    pub fn set_time(&mut self, seconds: f64, day: u32) {
        self.seconds = seconds.rem_euclid(86400.);
        self.day = day.clamp(1, 31);
        self.update_clock()
    }
    pub fn set_timer(&mut self, left: f64, total: f64) {
        self.left = left.max(0.);
        self.total = total.max(1.)
    }
    pub fn set_alarm(&mut self, s: &str) {
        if self.alarm != s {
            self.alarm = s.into()
        }
    }
    pub fn set_rain(&mut self, seconds: f64) {
        self.rain = seconds.max(0.)
    }
    pub fn set_temperature(&mut self, t: i32) {
        self.temp = t
    }
    pub fn set_song(&mut self, s: &str) {
        if self.song != s {
            self.song = s.into()
        }
    }
    pub fn set_long_name(&mut self, v: bool) {
        self.long_name = v
    }
    pub fn clock(&self) -> String {
        let [a, b, c, d] = self.current;
        format!("{a}{b}:{c}{d}")
    }
    pub fn opened(&self) -> Option<(App, f64)> {
        (self.active >= 0 && self.target[ZOOM] == 1.)
            .then(|| (APPS[self.active as usize], self.motion[ZOOM].x))
    }
    pub fn close(&mut self) {
        self.target[ZOOM] = 0.
    }
    fn cue(&self) -> i32 {
        if self.left > 0. {
            0
        } else if self.rain > 0. {
            3
        } else if !self.song.is_empty() {
            4
        } else if !self.alarm.is_empty() {
            1
        } else {
            NONE
        }
    }
    fn update_clock(&mut self) {
        let next = digits(self.seconds);
        if next != self.current {
            self.previous = self.current;
            self.current = next;
            self.roll.jump(0.)
        }
    }
    pub fn step(&mut self) {
        self.time += STEP;
        self.seconds += STEP;
        if self.seconds >= 86400. - 1e-7 {
            self.seconds = (self.seconds - 86400.).max(0.);
            self.day = self.day % 31 + 1
        }
        for v in [&mut self.left, &mut self.rain] {
            *v = if *v <= STEP + 1e-7 { 0. } else { *v - STEP }
        }
        self.update_clock();
        if self.shown != self.cue() {
            self.shown = self.cue();
            self.notice.jump(0.)
        }
        self.roll.step(1., self.calm);
        self.notice.step(1., self.calm);
        self.rest.step(f64::from(self.shown < 0), self.calm);
        let lock = self.hand.as_ref().and_then(|d| d.lock);
        for (i, s) in self.motion.iter_mut().enumerate() {
            if lock != Some(i) {
                s.step(self.target[i], self.calm)
            }
        }
        let pressing = self
            .hand
            .as_ref()
            .is_some_and(|h| h.axis.is_none() && h.id >= 0);
        self.press.step(f64::from(pressing), self.calm);
        self.flex.step(self.bend, self.calm);
        if !pressing && self.press.x < 0.001 {
            self.held = NONE
        }
        if self.motion[ZOOM].x <= 0.001 && self.target[ZOOM] == 0. && lock != Some(ZOOM) {
            self.active = NONE;
            self.origin_menu = false
        }
    }
    fn center(&self, id: i32) -> (f64, f64) {
        let (col, row, n) = grid(id);
        (
            640. + col * 1160. / n + (f64::from(id >= 8) - self.motion[PAGE].x) * 1280.,
            137. + 250. * row,
        )
    }
    fn choose(&self, x: f64, y: f64) -> i32 {
        if self.active >= 0 {
            return if y >= 565. && x < 315. { BACK } else { NONE };
        }
        let o = self.motion[LIFT].x;
        if o > 0.14 && o < 0.85 {
            return NONE;
        }
        if o < 0.5 {
            if y >= 565. && (x - 640.).abs() < 190. {
                return APPS_KEY;
            }
            if self.cue() >= 0 && y >= 422. && y < 565. && (x - 640.).abs() < 400. {
                return self.cue();
            }
            if y >= 56.
                && y < if self.cue() >= 0 { 422. } else { 565. }
                && (56.0..=1224.).contains(&x)
            {
                return 2;
            }
            return NONE;
        }
        if y >= 565. {
            return if x <= 290. {
                HOME
            } else if (415.0..563.).contains(&x) {
                PREV
            } else if (717.0..=865.).contains(&x) {
                NEXT
            } else if (563.0..717.).contains(&x) {
                FLIP
            } else {
                NONE
            };
        }
        (0..17)
            .find(|&i| {
                let (cx, cy) = self.center(i);
                (x - cx).abs() < 580. / grid(i).2 - 4. && y >= cy - 98. && y < cy + 151.
            })
            .unwrap_or(NONE)
    }
    pub fn down(&mut self, x: f64, y: f64) {
        if self.hand.is_some() || y < 34. || (y > 676. && (440.0..=840.).contains(&x)) {
            return;
        }
        let id = self.choose(x, y);
        let menu = self.motion[LIFT].x >= 0.5;
        let lock = if self.active >= 0 {
            Some(ZOOM)
        } else if (self.motion[LIFT].x - self.target[LIFT]).abs() > 0.005 {
            Some(LIFT)
        } else {
            menu.then_some(PAGE)
        };
        self.hand = Some(Hand {
            x,
            y,
            id,
            menu,
            lock,
            axis: None,
            start: 0.,
            v: 0.,
            last: self.time,
            at: 0.,
        });
        self.held = id;
        self.press.jump(0.);
        if id != NONE && !self.calm {
            self.press.kick(9.)
        }
    }
    pub fn drag(&mut self, x: f64, y: f64) {
        let Some(d) = self.hand.as_mut() else { return };
        let dx = x - d.x;
        let dy = y - d.y;
        if d.axis.is_none() {
            if dx.hypot(dy) < 12. {
                return;
            }
            let axis = if self.active >= 0 {
                ZOOM
            } else if d.menu && dx.abs() > dy.abs() {
                PAGE
            } else {
                LIFT
            };
            d.axis = Some(axis);
            d.lock = d.axis;
            d.start = self.motion[axis].x;
        }
        let axis = d.axis.unwrap();
        let delta = if axis == PAGE {
            -dx / 1280.
        } else {
            -dy / 530.
        };
        let dt = self.time - d.last;
        if dt > 0.001 {
            d.v = mix(d.v, ((delta - d.at) / dt).clamp(-4., 4.), 0.62);
            d.last = self.time;
            d.at = delta
        }
        let raw = d.start + delta;
        self.motion[axis].jump(part(raw) + 0.065 * ((raw - part(raw)) * 5.).tanh());
        if axis == PAGE && !self.calm {
            self.bend = (-d.v * 5.).clamp(-12., 12.)
        }
    }
    pub fn up(&mut self) {
        let Some(d) = self.hand.take() else { return };
        self.bend = 0.;
        if let Some(i) = d.axis {
            let v = if self.time - d.last > 0.095 { 0. } else { d.v };
            self.target[i] = f64::from(self.motion[i].x + v * 0.14 >= 0.5);
            self.motion[i].kick(v);
            return;
        }
        if self.active >= 0 {
            self.target[ZOOM] = f64::from(d.id != BACK);
            return;
        }
        match d.id {
            APPS_KEY | HOME => self.target[LIFT] = f64::from(d.id == APPS_KEY),
            NONE if d.lock == Some(LIFT)
                && self.motion[LIFT].x > 0.14
                && self.motion[LIFT].x < 0.85 =>
            {
                self.target[LIFT] = 1. - self.target[LIFT]
            }
            PREV | NEXT | FLIP => {
                self.target[PAGE] = if d.id == FLIP {
                    1. - self.target[PAGE]
                } else {
                    f64::from(d.id == NEXT)
                }
            }
            0..=16 => {
                self.origin_menu = d.menu;
                self.active = d.id;
                self.target[ZOOM] = 1.;
                self.target[LIFT] = f64::from(d.menu);
                if d.menu {
                    self.target[PAGE] = f64::from(d.id >= 8)
                }
            }
            _ => {}
        }
    }
    fn push(&self, id: i32) -> f64 {
        if self.held == id { self.press.x } else { 0. }
    }
    pub fn frame(&self) -> HomeFrame {
        let lift = self.motion[LIFT].x;
        let o = part(lift);
        let page = self.motion[PAGE].x;
        let z = self.motion[ZOOM].x;
        let t = part(z);
        let fade = 1. - part(z * 2.7);
        let split = part(o / 0.74);
        let mut icons = Vec::with_capacity(18);
        for id in 0..17 {
            if id == self.active && self.origin_menu {
                continue;
            }
            let (tx, ty) = self.center(id);
            let (col, row, _) = grid(id);
            let weight = if (id >= 8) == (page >= 0.5) {
                1.
            } else {
                part((o - 0.77) / 0.2)
            };
            let x = mix(570. + col * 18., tx, split);
            if !(-165.0..=1445.).contains(&x) || weight * fade < 0.002 {
                continue;
            }
            let a = fade * weight;
            let p = self.push(id);
            icons.push(HomeIcon {
                id,
                x,
                y: mix(631. + (row - 0.5) * 18., ty, lift) + self.flex.x * col,
                scale: (1. - 0.14 * p) * part((o - 0.28) / 0.56),
                alpha: a * part((o - 0.38) / 0.32),
                dot: a * part((0.49 - o) / 0.18),
                radius: (6. + 25. * o + 1.8 * self.push(APPS_KEY)) * (1. - 0.14 * p),
                label: a * part((o - 0.7) / 0.3),
                offset: 126.,
                title: 0.,
                push: p,
            })
        }
        if self.active >= 0 {
            let id = self.active;
            let m = self.origin_menu;
            let p = self.push(id);
            let u = t * t * (3. - 2. * t);
            let (x, y) = if m {
                self.center(id)
            } else {
                (
                    640.,
                    if id == 2 {
                        250. + 60. * self.rest.x
                    } else {
                        487.
                    },
                )
            };
            icons.push(HomeIcon {
                id,
                x: mix(x, 640., u),
                y: mix(y, 285., u),
                scale: mix(if m { 1. - 0.14 * p } else { 0.68 }, 2.65, z),
                alpha: if m { 1. } else { part((t - 0.18) * 4.8) },
                dot: 0.,
                radius: 0.,
                label: if m { part(1. - 2. * t) } else { 0. },
                offset: mix(126., 235., u),
                title: part((t - 0.55) / 0.42) * if m { 1. } else { t },
                push: p,
            })
        }
        let cue = self.cue();
        let leave = |i| {
            if self.active == i && !self.origin_menu {
                part(z / 0.18)
            } else {
                0.
            }
        };
        let s = if self.calm {
            (self.seconds / 60.).floor() * 60.
        } else {
            self.seconds
        };
        let left = (self.left - 1e-7).ceil() as u32;
        HomeFrame {
            cue,
            timer: format!("{:02}:{:02}", left / 60, left % 60),
            alarm: self.alarm.clone(),
            rain: (self.rain / 60.).ceil() as i32,
            song: self.song.clone(),
            day: format!("{:02}", self.day),
            temp: self.temp,
            fraction: part(self.left / self.total),
            hour: s / 120.,
            minute: s / 10.,
            beat: if self.calm { -1. } else { self.time },
            playing: !self.song.is_empty(),
            clock_y: 250. - 535. * o + 60. * self.rest.x,
            clock_scale: (1. - 0.22 * o) * (1. - 0.038 * self.push(2) - 0.14 * leave(2)),
            clock_alpha: fade * (1. - leave(2)) * part(1. - o / 0.55),
            line_y: 487. - 535. * o + 20. * (1. - self.notice.x),
            line_scale: 1. - 0.09 * self.push(cue) - 0.18 * leave(cue),
            line_alpha: part(fade * (1. - leave(cue)) * self.notice.x * part((0.72 - o) / 0.49)),
            menu: o,
            page: part(page),
            fade,
            back: if self.active >= 0 {
                part((t - 0.58) / 0.4)
            } else {
                0.
            },
            held: self.held,
            press: self.press.x,
            long_name: self.long_name,
            icons,
            digits: [199., 445., 835., 1081.]
                .into_iter()
                .enumerate()
                .map(|(i, x)| HomeDigit {
                    x,
                    old: self.previous[i].to_string(),
                    new: self.current[i].to_string(),
                    roll: if self.current[i] == self.previous[i] {
                        1.
                    } else {
                        part(self.roll.x)
                    },
                })
                .collect(),
        }
    }
    pub fn quiet(&self) -> bool {
        self.hand.is_none()
            && self.shown == self.cue()
            && self.roll.x == 1.
            && self.notice.x == 1.
            && self.rest.x == f64::from(self.cue() < 0)
            && self.flex.x == 0.
            && self.press.x == 0.
            && self.motion.iter().zip(self.target).all(|(s, t)| s.x == t)
            && (self.calm
                || ((self.cue() != 4 || self.active >= 0)
                    && !(self.target[LIFT] > 0. && self.target[PAGE] == 0. && self.active < 0)
                    && self.active != 2
                    && !(self.active == 4 && !self.song.is_empty())))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn tap(h: &mut Home, x: f64, y: f64) {
        h.down(x, y);
        h.up();
        h.step()
    }
    #[test]
    fn all_launchers_and_footer() {
        let mut h = Home::new(true);
        tap(&mut h, 640., 640.);
        for (i, app) in APPS.into_iter().enumerate() {
            if i == 8 {
                tap(&mut h, 790., 630.)
            }
            let (x, y) = h.center(i as i32);
            tap(&mut h, x, y);
            assert_eq!(h.opened(), Some((app, 1.)));
            h.close();
            h.step();
            assert!(h.opened().is_none())
        }
        tap(&mut h, 486., 631.);
        assert_eq!(h.frame().page, 0.);
        tap(&mut h, 640., 631.);
        assert_eq!(h.frame().page, 1.);
        tap(&mut h, 150., 630.);
        assert_eq!(h.frame().menu, 0.);
        assert!(h.quiet())
    }
    #[test]
    fn cues_and_midnight() {
        let mut h = Home::new(true);
        h.set_song("Copper Coast");
        h.set_rain(60.);
        h.set_timer(1., 1200.);
        h.set_time(86399., 31);
        for _ in 0..240 {
            h.step()
        }
        assert_eq!(h.clock(), "00:00");
        assert_eq!(h.frame().day, "01");
        for (id, a) in [(3, App::Weather), (4, App::Music), (1, App::Alarm)] {
            assert_eq!(h.frame().cue, id);
            tap(&mut h, 640., 487.);
            assert_eq!(h.opened(), Some((a, 1.)));
            tap(&mut h, 148., 631.);
            if id == 3 {
                h.set_rain(0.)
            } else if id == 4 {
                h.set_song("")
            }
        }
        h.set_alarm("");
        h.step();
        assert_eq!(h.frame().clock_y, 310.);
        tap(&mut h, 640., 300.);
        assert_eq!(h.opened(), Some((App::Clock, 1.)))
    }
    #[test]
    fn drag_and_interrupt() {
        let mut h = Home::new(false);
        tap(&mut h, 640., 631.);
        for _ in 0..24 {
            h.step()
        }
        let y = h.frame().menu;
        h.down(600., 300.);
        h.step();
        assert_eq!(h.frame().menu, y);
        h.drag(600., -400.);
        h.up();
        for _ in 0..500 {
            h.step()
        }
        h.down(1000., 200.);
        h.drag(100., 200.);
        h.up();
        for _ in 0..500 {
            h.step()
        }
        assert_eq!(h.frame().page, 1.);
        tap(&mut h, 176., 137.);
        for _ in 0..45 {
            h.step()
        }
        let x = h.motion[ZOOM].x;
        h.close();
        assert_eq!(h.motion[ZOOM].x, x);
        for _ in 0..500 {
            h.step()
        }
        assert!(h.quiet())
    }
}
