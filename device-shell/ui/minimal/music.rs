#[derive(Clone, Debug, PartialEq)]
pub struct MusicFrame {
    pub playing: bool,
    pub look: i32,
    pub big: f64,
    pub controls: f64,
    pub held: f64,
    pub floating: f64,
    pub main: f64,
    pub compact: f64,
    pub wide: f64,
    pub buttons: f64,
    pub picker: f64,
    pub progress: f64,
    pub progress_y: f64,
    pub progress_w: f64,
    pub progress_h: f64,
    pub fill: f64,
    pub elapsed: String,
    pub remaining: String,
    pub duration: String,
    pub title: String,
    pub artist: String,
    pub caption: String,
    pub credit: String,
    pub red: i32,
    pub green: i32,
    pub blue: i32,
    pub arc: String,
    pub digits: Vec<String>,
    pub art: Vec<MusicArt>,
    pub wave: Vec<MusicWave>,
    pub words: Vec<MusicWords>,
    pub keys: Vec<MusicKey>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct MusicArt {
    pub art: i32,
    pub cx: f64,
    pub cy: f64,
    pub size: f64,
    pub roundness: f64,
    pub ball: f64,
    pub angle: f64,
    pub alpha: f64,
    pub record: bool,
    pub sleeve: bool,
    pub label: bool,
    pub shade: bool,
    pub ring: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct MusicWave {
    pub left: f64,
    pub cy: f64,
    pub extent: f64,
    pub alpha: f64,
    pub red: i32,
    pub green: i32,
    pub blue: i32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct MusicWords {
    pub title: String,
    pub first: String,
    pub second: String,
    pub artist: String,
    pub alpha: f64,
    pub dx: f64,
    pub dy: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct MusicKey {
    pub kind: i32,
    pub cx: f64,
    pub cy: f64,
    pub scale: f64,
    pub alpha: f64,
}
use super::motion::{STEP, Spring};
use std::f64::consts::{PI, TAU};
fn unit(x: f64) -> f64 {
    x.clamp(0., 1.)
}
fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn smooth(x: f64) -> f64 {
    let x = unit(x);
    x * x * (3. - 2. * x)
}
fn ease(x: f64) -> f64 {
    if x < 0.5 {
        4. * x.powi(3)
    } else {
        1. - (-2. * x + 2.).powi(3) / 2.
    }
}
fn tm(t: f64) -> String {
    let s = t as u32;
    format!("{}:{:02}", s / 60, s % 60)
}
#[derive(Clone)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub duration: f64,
    pub ink: [i32; 3],
    pub art: usize,
    pub peaks: [f64; 117],
    pub split: usize, // word count before the sleeve title's second line, zero for one line
}
impl Song {
    pub fn samples() -> [Self; 5] {
        std::array::from_fn(|i| {
            let mut seed = 741 + i as u64 * 97;
            let peaks = std::array::from_fn(|j| {
                seed = seed * 16807 % 2147483647;
                let t = j as f64 / 116.;
                let i = i as f64;
                let a = (0.37
                    + 0.29 * (13. * t + i).sin().powi(2)
                    + 0.32 * (6.6 * t + 0.6).sin().powi(2))
                    * (0.46 + 0.43 * (28. * t + i).cos().powi(2) + 0.1 * (88. * t).cos().powi(2))
                    * (0.35 + 0.65 * smooth(t * 14.) * smooth((1. - t) * 12.));
                ((0.66 + 0.6 * seed as f64 / 2147483647.) * a).clamp(0.05, 1.)
            });
            Self {
                title: [
                    "In the End",
                    "Numb",
                    "What I’ve Done",
                    "BURN IT DOWN",
                    "The Emptiness Machine",
                ][i]
                    .into(),
                artist: "LINKIN PARK".into(),
                duration: [216., 187., 205., 230., 190.][i],
                ink: [
                    [214, 210, 203],
                    [226, 150, 92],
                    [226, 226, 226],
                    [232, 128, 84],
                    [240, 130, 176],
                ][i],
                art: i,
                peaks,
                split: [0, 0, 2, 2, 2][i],
            }
        })
    }
}
#[derive(Clone, Copy)]
struct Ball {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    r: Spring,
    enter: Spring,
    delay: f64,
}
#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Empty,
    Bar,
    Record,
    Cover,
    Wave,
    Button(usize),
    Picker,
    Look,
    Ball(usize),
}
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Tap,
    Seek,
    Scratch,
    Pull,
    Throw,
}
#[derive(Clone, Copy)]
struct Drag {
    hit: Hit,
    mode: Mode,
    x: f64,
    y: f64,
    sx: f64,
    sy: f64,
    vx: f64,
    vy: f64,
    t: f64,
    h: f64,
}
#[derive(Clone, Copy)]
struct Change {
    from: usize,
    dir: f64,
    p: f64,
    old: f64,
}
pub struct Music {
    songs: [Song; 5],
    cur: usize,
    pos: f64,
    playing: bool,
    calm: bool,
    now: f64,
    last: f64,
    nudge: f64,
    look: usize,
    vin: Spring,
    big: Spring,
    awake: bool,
    ctl: Spring,
    still: Spring,
    held: Spring,
    head: Spring,
    target: f64,
    speed: f64,
    elastic: bool,
    settle: f64,
    spin: f64,
    last_x: Option<f64>,
    floating: bool,
    float: Spring,
    gone: bool,
    balls: [Ball; 5],
    name: usize,
    caption: Spring,
    px: Spring,
    py: Spring,
    press: [Spring; 3],
    drag: Option<Drag>,
    change: Option<Change>,
}
impl Music {
    pub fn new(calm: bool) -> Self {
        Self {
            songs: Song::samples(),
            cur: 0,
            pos: 74.,
            playing: true,
            calm,
            now: 0.,
            last: -9.,
            nudge: -9.,
            look: 2,
            vin: Spring::new(1., 140., 0.8),
            big: Spring::new(1., 105., 0.86),
            awake: false,
            ctl: Spring::new(0., 150., 1.),
            still: Spring::new(0., 120., 1.),
            held: Spring::new(0., 320., 1.),
            head: Spring::new(74. / 216., 420., 1.),
            target: 74. / 216.,
            speed: 0.,
            elastic: false,
            settle: 0.,
            spin: 0.,
            last_x: None,
            floating: false,
            float: Spring::new(0., 95., 0.82),
            gone: false,
            balls: std::array::from_fn(|i| Ball {
                x: [640., 300., 985., 420., 860.][i],
                y: [350., 250., 240., 560., 545.][i],
                vx: 0.,
                vy: 0.,
                r: Spring::new(if i == 0 { 176. } else { 130. }, 140., 0.7),
                enter: Spring::new(0., 130., 0.72),
                delay: 0.,
            }),
            name: 0,
            caption: Spring::new(1., 300., 1.),
            px: Spring::new(0., 260., 0.62),
            py: Spring::new(0., 260., 0.62),
            press: [Spring::new(1., 500., 0.6); 3],
            drag: None,
            change: None,
        }
    }
    pub fn songs(&self) -> &[Song; 5] {
        &self.songs
    }
    pub fn set_songs(&mut self, mut songs: [Song; 5]) {
        for s in &mut songs {
            s.duration = s.duration.max(1.);
            s.art = s.art.min(4)
        }
        self.songs = songs;
        self.cur = 0;
        self.name = 0;
        self.drag = None;
        self.change = None;
        self.reset_head();
    }
    pub fn playing(&self) -> &str {
        if self.playing {
            &self.songs[self.cur].title
        } else {
            ""
        }
    }
    fn len(&self) -> f64 {
        self.songs[self.cur].duration
    }
    fn wake(&mut self) {
        if !self.awake {
            self.awake = true;
            self.nudge = self.now + 0.28
        }
        self.last = self.now
    }
    pub fn toggle(&mut self) {
        self.playing = !self.playing;
        if !self.playing {
            self.wake()
        }
        self.last = self.now
    }
    fn diameter(&self) -> f64 {
        396. - 80. * self.ctl.x + self.vin.x * (20. - 4. * self.ctl.x)
    }
    fn cy(&self) -> f64 {
        246. - 50. * self.ctl.x
    }
    fn hx(&self, f: f64) -> f64 {
        56. + self.diameter() / 2. + (1168. - self.diameter()) * f
    }
    fn sway(&self, wide: bool) -> f64 {
        let n = self.now - self.nudge;
        if self.calm || n <= 0. || n >= 1.1 {
            0.
        } else if wide {
            (n * 5.2).sin() * 30. * (-n * 3.2).exp()
        } else {
            (n * 11.).sin() * 15. * (-n * 3.6).exp()
        }
    }
    fn cx(&self) -> f64 {
        self.hx(self.head.x.clamp(-0.03, 1.03)) + self.sway(false)
    }
    fn button(&self, i: usize) -> (f64, f64) {
        let b = unit(self.big.x);
        match i {
            3 => (1168. - 649. * b, 602. + 49. * b),
            4 => {
                if b < 0.5 {
                    (112., 602.)
                } else {
                    (143., 657.)
                }
            }
            _ => (452. + 188. * i as f64 - 309. * b, 602. - 57. * b),
        }
    }
    fn mode(&self) -> Mode {
        self.drag.map_or(Mode::Tap, |d| d.mode)
    }
    fn seeking(&self) -> bool {
        matches!(self.mode(), Mode::Seek | Mode::Scratch)
    }
    fn reset_head(&mut self) {
        self.pos = 0.;
        self.target = 0.;
        self.head.jump(0.);
        self.speed = 0.
    }
    fn go(&mut self, dir: f64) {
        if dir < 0. && self.pos > 4. {
            self.pos = 0.;
            self.target = 0.;
            return;
        }
        self.change = Some(Change {
            from: self.cur,
            dir,
            p: 0.,
            old: self.hx(self.head.x),
        });
        self.cur = (self.cur + if dir > 0. { 1 } else { 4 }) % 5;
        self.reset_head();
        self.name = self.cur;
        if !self.playing {
            self.toggle()
        }
    }
    fn open(&mut self, vx: f64, vy: f64) {
        self.change = None;
        let (x, y) = if self.look == 2 {
            (884., 360.)
        } else {
            (self.hx(self.head.x), self.cy())
        };
        self.floating = true;
        self.gone = self.px.x.hypot(self.py.x) > 90.;
        self.name = self.cur;
        self.awake = false;
        for (i, b) in self.balls.iter_mut().enumerate() {
            b.delay = self.now + if self.calm { 0. } else { 0.05 * i as f64 };
            if i == self.cur {
                b.x = (x + self.px.x).clamp(190., 1090.);
                b.y = (y + self.py.x).clamp(190., 470.);
                b.vx = vx;
                b.vy = vy
            } else if b.enter.x < 0.02 {
                let a = i as f64 * 2.1 * 1.3;
                b.vx = a.cos() * 90.;
                b.vy = a.sin() * 90.
            }
        }
    }
    fn close(&mut self, i: usize) {
        if self.cur != i {
            self.cur = i;
            self.reset_head();
            self.playing = true
        }
        self.floating = false;
        self.px.jump(0.);
        self.py.jump(0.);
        self.name = i;
        self.awake = !self.playing
    }
    fn hit(&self, x: f64, y: f64) -> Hit {
        if self.floating {
            return self
                .balls
                .iter()
                .rposition(|b| (x - b.x).hypot(y - b.y) < b.r.x + 6.)
                .map_or(Hit::Empty, Hit::Ball);
        }
        if self.awake && self.ctl.x > 0.5 {
            for i in 0..5 {
                let (a, b) = self.button(i);
                let (w, h) = if i < 3 { (88., 62.) } else { (70., 66.) };
                if (x - a).abs() < w && (y - b).abs() < h {
                    return match i {
                        3 => Hit::Picker,
                        4 => Hit::Look,
                        _ => Hit::Button(i),
                    };
                }
            }
        }
        if self.big.x > 0.5 {
            if self.ctl.x > 0.5 && x > 50. && x < 612. && y > 345. && y < 470. {
                Hit::Bar
            } else if (x - 884.).abs() < 220. && (y - 360.).abs() < 220. {
                Hit::Cover
            } else if x > 640. && (x - 1104.).hypot(y - 360.) < 300. {
                Hit::Record
            } else {
                Hit::Empty
            }
        } else {
            let r = self.diameter() / 2.;
            if (x - self.hx(self.head.x)).abs() < r + 14. && (y - self.cy()).abs() < r + 14. {
                Hit::Cover
            } else if y < self.cy() + r + 34. {
                Hit::Wave
            } else {
                Hit::Empty
            }
        }
    }
    pub fn down(&mut self, x: f64, y: f64) {
        if y < 34. || y >= 676. && (440. ..=840.).contains(&x) {
            return;
        }
        self.last = self.now;
        let hit = self.hit(x, y);
        if let Hit::Ball(i) = hit {
            if self.name != i {
                self.name = i;
                self.caption.x = 0.2
            }
        }
        self.drag = Some(Drag {
            hit,
            mode: Mode::Tap,
            x,
            y,
            sx: x,
            sy: y,
            vx: 0.,
            vy: 0.,
            t: self.now,
            h: self.head.x,
        })
    }
    fn tune(&mut self, elastic: bool) {
        if self.elastic == elastic {
            return;
        }
        self.elastic = elastic;
        self.head = if elastic {
            Spring::new(self.head.x, 230., 0.46)
        } else {
            Spring::new(self.head.x, 420., 1.)
        };
        self.head.kick(self.speed)
    }
    pub fn drag(&mut self, x: f64, y: f64) {
        let Some(mut d) = self.drag else { return };
        let dt = (self.now - d.t).max(0.004);
        d.vx = mix(d.vx, (x - d.x) / dt, 0.45);
        d.vy = mix(d.vy, (y - d.y) / dt, 0.45);
        let old = (d.y - 360.).atan2(d.x - 1104.);
        d.x = x;
        d.y = y;
        d.t = self.now;
        self.last = self.now;
        let dx = x - d.sx;
        let dy = y - d.sy;
        let wide = self.big.x > 0.5;
        if matches!(d.hit, Hit::Ball(_)) {
            if dx.hypot(dy) > 14. {
                d.mode = Mode::Throw
            }
        } else if d.mode == Mode::Tap && dx.hypot(dy) > 12. && self.change.is_none() {
            d.mode = match d.hit {
                Hit::Cover if wide || dy.abs() > dx.abs() * 1.15 => Mode::Pull,
                Hit::Record if wide => Mode::Scratch,
                Hit::Cover | Hit::Wave | Hit::Bar => Mode::Seek,
                _ => Mode::Tap,
            };
            if matches!(d.mode, Mode::Scratch | Mode::Seek) {
                d.sx = x;
                d.sy = y;
                self.tune(true)
            }
        }
        match d.mode {
            Mode::Seek => {
                self.target =
                    unit(d.h + (x - d.sx) / if wide { 528. } else { 1168. - self.diameter() })
            }
            Mode::Scratch if (x - 1104.).hypot(y - 360.) > 40. => {
                let a = (y - 360.).atan2(x - 1104.) - old;
                let a = a.sin().atan2(a.cos());
                self.spin += a;
                self.target = unit(self.target + a / TAU * 40. / self.len())
            }
            Mode::Pull => {
                self.px.jump(dx);
                self.py.jump(if dy > 0. { dy } else { dy * 0.35 })
            }
            _ => {}
        }
        self.drag = Some(d);
    }
    pub fn up(&mut self) {
        let Some(d) = self.drag.take() else { return };
        self.last = self.now;
        if let Hit::Ball(i) = d.hit {
            if d.mode == Mode::Throw {
                self.balls[i].vx = d.vx.clamp(-1500., 1500.) * 0.8;
                self.balls[i].vy = d.vy.clamp(-1500., 1500.) * 0.8;
                self.name = self.cur;
                self.caption.x = 0.2
            } else {
                self.close(i)
            }
            return;
        }
        if self.floating {
            self.close(self.cur);
            return;
        }
        if d.hit == Hit::Bar && d.mode == Mode::Tap {
            self.target = unit((d.x - 67.) / 528.);
            self.tune(true)
        }
        if d.hit == Hit::Bar || matches!(d.mode, Mode::Seek | Mode::Scratch) {
            self.pos = self.target * self.len();
            self.settle = self.now + 1.1;
            return;
        }
        if d.mode == Mode::Pull {
            if self.py.x > 120. || d.vy > 900. {
                self.open(d.vx.clamp(-900., 900.) * 0.5, d.vy.clamp(-900., 900.) * 0.5)
            }
            return;
        }
        match d.hit {
            Hit::Button(0) => self.go(-1.),
            Hit::Button(1) => self.toggle(),
            Hit::Button(_) => self.go(1.),
            Hit::Picker => self.open(0., 0.),
            Hit::Look => self.look = (self.look + 1) % 3,
            Hit::Cover | Hit::Record if !self.playing => self.toggle(),
            _ if self.awake
                && self.playing
                && (matches!(d.hit, Hit::Empty | Hit::Record)
                    || self.big.x > 0.5 && d.hit == Hit::Cover) =>
            {
                self.awake = false
            }
            _ => self.wake(),
        }
    }
    fn physics(&mut self) {
        let grab = self.drag.and_then(|d| {
            if let Hit::Ball(i) = d.hit {
                Some(i)
            } else {
                None
            }
        });
        let h = STEP;
        for (i, b) in self.balls.iter_mut().enumerate() {
            let r = b.r.x + if i == self.cur { 12. } else { 0. };
            let ph = i as f64 * 2.1;
            let t = self.now;
            if Some(i) == grab {
                let d = self.drag.unwrap();
                if self.calm {
                    b.x = d.x;
                    b.y = d.y;
                    b.vx = 0.;
                    b.vy = 0.
                } else {
                    b.vx += ((d.x - b.x) * 320. - b.vx * 26.) * h;
                    b.vy += ((d.y - b.y) * 320. - b.vy * 26.) * h;
                }
            } else if !self.calm {
                b.vx += ((t * 0.41 + ph).sin() * 24.
                    + (t * 0.23 + ph * 3.).sin() * 16.
                    + (640. - b.x) * if i == self.cur { 0.5 } else { 0.05 })
                    * h;
                b.vy += ((t * 0.37 + ph * 1.7).cos() * 22.
                    + (t * 0.19 + ph).sin() * 14.
                    + (330. - b.y) * if i == self.cur { 0.5 } else { 0.14 })
                    * h;
                b.vx *= (-0.75 * h).exp();
                b.vy *= (-0.75 * h).exp();
            }
            if !self.calm {
                b.x += b.vx * h;
                b.y += b.vy * h
            }
            let ex = b.x - 1218.;
            let ey = b.y - 62.;
            let dist = ex.hypot(ey).max(0.001);
            if dist < r + 62. {
                b.x += ex / dist * (r + 62. - dist) * 0.3;
                b.y += ey / dist * (r + 62. - dist) * 0.3;
                b.vx += ex / dist * 500. * h;
                b.vy += ey / dist * 500. * h
            }
            if b.x < r + 14. {
                b.x = r + 14.;
                b.vx = b.vx.abs() * 0.72
            }
            if b.x > 1266. - r {
                b.x = 1266. - r;
                b.vx = -b.vx.abs() * 0.72
            }
            if b.y < r + 14. {
                b.y = r + 14.;
                b.vy = b.vy.abs() * 0.72
            }
            if b.y > 640. - r {
                b.y = 640. - r;
                b.vy = -b.vy.abs() * 0.72
            }
        }
        for i in 0..4 {
            let (left, right) = self.balls.split_at_mut(i + 1);
            let a = &mut left[i];
            for (j, b) in right.iter_mut().enumerate() {
                let j = i + 1 + j;
                let dx = b.x - a.x;
                let dy = b.y - a.y;
                let d = dx.hypot(dy).max(0.001);
                let dx = dx / d;
                let dy = dy / d;
                let m = a.r.x
                    + b.r.x
                    + if i == self.cur || j == self.cur {
                        30.
                    } else {
                        16.
                    };
                if d > m && !self.calm && grab != Some(i) && grab != Some(j) {
                    let f = 260. * (-(d - m) / 150.).exp() * h;
                    a.vx -= dx * f;
                    a.vy -= dy * f;
                    b.vx += dx * f;
                    b.vy += dy * f
                }
                if d < m {
                    let wa = a.r.x.powi(2);
                    let wb = b.r.x.powi(2);
                    let ga = if grab == Some(i) { 0. } else { wb / (wa + wb) };
                    let gb = if grab == Some(j) { 0. } else { wa / (wa + wb) };
                    let o = (m - d) * 0.35;
                    a.x -= dx * o * ga;
                    a.y -= dy * o * ga;
                    b.x += dx * o * gb;
                    b.y += dy * o * gb;
                    let rv = (b.vx - a.vx) * dx + (b.vy - a.vy) * dy;
                    if rv < 0. {
                        let impulse = -1.7 * rv;
                        a.vx -= impulse * dx * ga;
                        a.vy -= impulse * dy * ga;
                        b.vx += impulse * dx * gb;
                        b.vy += impulse * dy * gb
                    }
                }
            }
        }
    }
    fn radius(&self, i: usize) -> f64 {
        if self.cur == i {
            176.
        } else {
            [136., 140., 128., 134., 126.][i]
        }
    }
    pub fn step(&mut self) {
        self.now += STEP;
        let seek = self.seeking();
        if self.playing && !seek {
            self.pos += STEP;
            if self.pos >= self.len() {
                if self.change.is_none() && !self.floating {
                    self.go(1.)
                } else {
                    self.pos = 0.;
                    self.cur = (self.cur + 1) % 5;
                    if !matches!(self.drag.map(|d| d.hit), Some(Hit::Ball(_))) {
                        self.name = self.cur
                    }
                }
            }
        }
        if !seek {
            self.target = self.pos / self.len();
            if self.now > self.settle {
                self.tune(false)
            }
        }
        let old = self.head.x;
        if !self.calm {
            self.spin += STEP
                * 1.15
                * (1. - unit(self.still.x))
                * if self.look == 2 {
                    1. - unit(self.held.x)
                } else {
                    1.
                }
        }
        self.vin.step(f64::from(self.look != 0), self.calm);
        self.big.step(f64::from(self.look == 2), self.calm);
        self.ctl.step(f64::from(self.awake), self.calm);
        self.still.step(f64::from(!self.playing), self.calm);
        self.held.step(f64::from(seek), self.calm);
        self.head.step(self.target, self.calm);
        self.speed = if self.calm {
            0.
        } else {
            (self.head.x - old) / STEP
        };
        let old_float = self.float.x;
        self.float.step(f64::from(self.floating), self.calm);
        self.caption.step(1., self.calm);
        for (i, s) in self.press.iter_mut().enumerate() {
            s.step(
                if self.drag.is_some_and(|d| d.hit == Hit::Button(i)) {
                    0.84
                } else {
                    1.
                },
                self.calm,
            )
        }
        if self.mode() != Mode::Pull {
            self.px.step(0., self.calm);
            self.py.step(0., self.calm)
        }
        if self.look == 2
            && self.change.is_none()
            && self.mode() != Mode::Scratch
            && (seek || self.now < self.settle)
        {
            self.spin += (self.head.x - old) * self.len() / 40. * TAU
        }
        let x = self.cx();
        self.spin +=
            (x - self.last_x.unwrap_or(x)) / (self.diameter() / 2.) * (1. - unit(self.big.x));
        self.last_x = Some(x);
        if let Some(ch) = &mut self.change {
            self.spin = 0.;
            ch.p += if self.calm {
                1.
            } else {
                STEP / if self.look == 2 { 0.72 } else { 0.56 }
            };
            if ch.p >= 1. {
                self.change = None
            }
        }
        for i in 0..5 {
            let radius = self.radius(i);
            let b = &mut self.balls[i];
            b.r.step(radius, self.calm);
            b.enter
                .step(f64::from(self.floating && self.now >= b.delay), self.calm)
        }
        if self.floating || self.float.x > 0.01 {
            if self.calm {
                if self.drag.is_some() || self.float.x != old_float {
                    for _ in 0..32 {
                        self.physics()
                    }
                }
            } else {
                self.physics()
            }
        }
        if self.awake
            && self.playing
            && self.drag.is_none()
            && !self.floating
            && self.now - self.last > 5.
        {
            self.awake = false
        }
    }
    pub fn quiet(&self) -> bool {
        !self.playing
            && self.drag.is_none()
            && self.change.is_none()
            && (!self.floating || self.calm)
            && self.head.x == self.target
            && self.ctl.x == f64::from(self.awake)
            && self.still.x == 1.
            && self.held.x == 0.
            && self.float.x == f64::from(self.floating)
            && self.px.x == 0.
            && self.py.x == 0.
            && self.caption.x == 1.
            && self.vin.x == f64::from(self.look != 0)
            && self.big.x == f64::from(self.look == 2)
            && self.press.iter().all(|p| p.x == 1.)
            && (self.calm || self.now - self.nudge > 1.1)
            && self
                .balls
                .iter()
                .enumerate()
                .all(|(i, b)| b.enter.x == f64::from(self.floating) && b.r.x == self.radius(i))
    }
    pub fn frame(&self) -> MusicFrame {
        let s = &self.songs[self.cur];
        let m = self.float.x.clamp(0., 1.06);
        let mm = unit(m);
        let bg = unit(self.big.x);
        let c = self.ctl.x;
        let h = unit(self.held.x);
        let main = if self.floating && self.gone {
            0.
        } else {
            unit(1. - m * 2.4)
        };
        let compact = main * unit(1. - bg * 2.2);
        let wide =
            main * smooth((bg - 0.45) / 0.55) * (1. - smooth(self.px.x.hypot(self.py.x) / 170.));
        let d = self.diameter();
        let cy = self.cy();
        let cx = self.cx();
        let px = self.px.x;
        let py = self.py.x + if bg > 0.5 { self.sway(true) } else { 0. };
        let pull = unit(px.hypot(py) / 300.);
        let lean = (self.speed * (1168. - d) / 2600.).clamp(-1., 1.);
        let mut wave = Vec::with_capacity(if compact > 0.004 { 117 } else { 0 });
        let mut art = vec![];
        let mut words = vec![];
        let mut keys = vec![];
        let ch = self.change.map_or(1., |q| q.p);
        let p = ease(ch);
        let (x0, x1) = self.change.map_or((cx, cx), |q| {
            if q.dir > 0. {
                (mix(q.old, 1280. + d * 0.7, p), mix(-d * 0.7, cx, p))
            } else {
                (mix(q.old, -d * 0.7, p), mix(1280. + d * 0.7, cx, p))
            }
        });
        if compact > 0.004 {
            for j in 0..117 {
                let x = 56. + j as f64 * 10.;
                let u = j as f64 / 116.;
                let e = (x - cx).abs() - d / 2.;
                let mut pk = s.peaks[j];
                let mut ink = s.ink;
                let mut played = f64::from(x < cx);
                let mut hide = smooth((e - 8.) / 16.);
                if let Some(q) = self.change {
                    let old = &self.songs[q.from];
                    let blend = smooth(ch * 1.7 - if q.dir > 0. { u } else { 1. - u } * 0.7);
                    pk = mix(old.peaks[j], pk, blend) * (1. - 0.72 * (PI * ch).sin());
                    ink = std::array::from_fn(|i| {
                        mix(old.ink[i] as f64, ink[i] as f64, blend).round() as i32
                    });
                    played = mix(f64::from(x < q.old), played, blend);
                    hide = smooth(((x - x0).abs().min((x - x1).abs()) - d / 2. - 8.) / 16.);
                }
                let still = self.still.x;
                let live = if self.calm {
                    0.
                } else {
                    ((self.now * 7.1 + j as f64 * 0.9).sin()
                        + (self.now * 11.3 + j as f64 * 1.7).sin())
                        * 0.17
                        * (-e.max(0.) / 130.).exp()
                        * (1. - still)
                };
                let extent = mix(
                    (pk * (168. - 36. * c) * (1. + live)).max(3.),
                    2.5 + pk * 7.,
                    still,
                );
                let alpha = mix(0.36, 1., played) * (1. - 0.2 * still) * hide * compact;
                wave.push(MusicWave {
                    left: x - 2.,
                    cy,
                    extent,
                    alpha,
                    red: ink[0],
                    green: ink[1],
                    blue: ink[2],
                })
            }
        }
        let tile = |i: usize, cx, cy, size, ball: f64, alpha| MusicArt {
            art: self.songs[i].art as i32,
            cx,
            cy,
            size,
            roundness: ball,
            ball,
            angle: 0.,
            alpha,
            record: false,
            sleeve: false,
            label: false,
            shade: false,
            ring: false,
        };
        for (i, b) in self.balls.iter().enumerate() {
            let q = b.enter.x.clamp(0., 1.15);
            if i != self.cur && q > 0.01 {
                art.push(tile(
                    i,
                    b.x,
                    b.y + (1. - q) * 60.,
                    2. * b.r.x * q,
                    1.,
                    unit(q * 1.6),
                ))
            }
        }
        let disc = |art: &mut Vec<MusicArt>,
                    i,
                    x,
                    y,
                    size: f64,
                    k: f64,
                    v: f64,
                    alpha: f64,
                    turn: f64,
                    tilt: f64,
                    lab: f64| {
            let w = unit(v.clamp(0., 1.05) * (1. - k));
            if w > 0.004 && alpha > 0.004 {
                art.push(MusicArt {
                    record: true,
                    angle: turn.to_degrees(),
                    ..tile(i, x, y, size, 0., alpha * smooth(w * 1.6))
                })
            }
            let la = alpha * (1. - smooth((bg - 0.45) / 0.5));
            if la > 0.004 {
                art.push(MusicArt {
                    label: w > 0.3,
                    roundness: k.max(w),
                    angle: (turn.sin().atan2(turn.cos()) * smooth(w) + tilt * 0.11 * (1. - w))
                        .to_degrees(),
                    ..tile(i, x, y, size * mix(1., lab, w), k, la)
                })
            }
        };
        let b = self.balls[self.cur];
        let lab = 0.5 - 0.09 * bg;
        if let Some(q) = self.change.filter(|_| m < 0.02) {
            if bg > 0.5 {
                let travel = 690. * q.dir;
                for (i, offset, slide, turn) in [
                    (q.from, -p * travel, 0., self.spin + p * 2. * q.dir),
                    (
                        self.cur,
                        (1. - p) * travel,
                        1. - smooth((ch - 0.45) / 0.55),
                        -(1. - p) * 2.4 * q.dir,
                    ),
                ] {
                    disc(
                        &mut art,
                        i,
                        1104. - 150. * slide,
                        360. + offset,
                        600.,
                        0.,
                        1.,
                        1.,
                        turn,
                        0.,
                        lab,
                    );
                    art.push(MusicArt {
                        sleeve: true,
                        ..tile(i, 884., 360. + offset, 440., 0., 1.)
                    })
                }
            } else {
                disc(
                    &mut art,
                    q.from,
                    x0,
                    cy,
                    d,
                    0.,
                    self.vin.x,
                    1.,
                    x0 / (d / 2.),
                    0.,
                    0.5,
                );
                disc(
                    &mut art,
                    self.cur,
                    x1,
                    cy,
                    d,
                    0.,
                    self.vin.x,
                    1.,
                    (x1 - cx) / (d / 2.),
                    0.,
                    0.5,
                );
            }
        } else {
            let dd = mix(mix(d, 600., bg) * (1. - 0.10 * pull), 2. * b.r.x, m);
            let x = mix(mix(cx, 1104., bg) + px, b.x, mm);
            let y = mix(mix(cy, 360., bg) + py, b.y, mm);
            let k = unit(mm * 1.15 + (py / 420.).clamp(0., 0.4) * (1. - mm) * (1. - bg));
            if bg > 0.5 && mm > 0. {
                let e = smooth(mm * 2.2);
                disc(
                    &mut art,
                    self.cur,
                    mix(1104. + px - 150. * e, b.x, mm),
                    y,
                    600. * (1. - 0.35 * e),
                    0.,
                    self.vin.x,
                    1. - smooth(mm * 2.4),
                    self.spin,
                    0.,
                    lab,
                )
            } else {
                disc(
                    &mut art,
                    self.cur,
                    x,
                    y,
                    dd,
                    k,
                    self.vin.x * (1. - unit(mm * 1.5)),
                    1.,
                    self.spin,
                    lean * (1. - bg),
                    lab,
                )
            }
            let jacket = mix(884. + px, b.x, mm);
            if bg > 0.01 {
                if bg * (1. - mm) > 0.004 {
                    art.push(MusicArt {
                        shade: true,
                        ..tile(self.cur, 350., 360., 700., 0., bg * (1. - mm))
                    })
                }
                if bg > 0.55 {
                    art.push(MusicArt {
                        sleeve: true,
                        ..tile(
                            self.cur,
                            jacket,
                            mix(360. + py, b.y, mm),
                            mix(440. * (1. - 0.08 * pull), 2. * b.r.x, mm),
                            unit(mm * 1.15),
                            smooth((bg - 0.55) / 0.45),
                        )
                    })
                }
            }
            if mm > 0.5 {
                art.push(MusicArt {
                    ring: true,
                    ..tile(
                        self.cur,
                        if bg > 0.5 { jacket } else { x },
                        y,
                        2. * (b.r.x + 13.),
                        0.,
                        (mm - 0.5) * 2.,
                    )
                })
            }
        }
        let name = |s: &Song, alpha, dx, dy| {
            let tokens: Vec<_> = s.title.split_whitespace().collect();
            let split = if s.split == 0 {
                tokens.len()
            } else {
                s.split.min(tokens.len())
            };
            MusicWords {
                title: s.title.clone(),
                first: tokens[..split].join(" "),
                second: tokens[split..].join(" "),
                artist: s.artist.clone(),
                alpha,
                dx,
                dy,
            }
        };
        if let Some(q) = self.change {
            words.push(name(
                &self.songs[q.from],
                unit(1. - ch * 2.6),
                q.dir * ch * 90.,
                -q.dir * ch * 80.,
            ));
            words.push(name(
                s,
                smooth((ch - 0.42) / 0.5),
                -q.dir * (1. - p) * 110.,
                q.dir * (1. - p) * 90.,
            ))
        } else {
            words.push(name(s, 1., 0., 0.))
        }
        let buttons = unit(c * 1.4 - 0.4) * main;
        let dy = (1. - c) * 26.;
        let ca = buttons * if bg > 0.5 { wide } else { 1. };
        let picker = unit(m * 2. - 1.);
        for i in 0..5 {
            let (x, y) = self.button(i);
            let alpha = ca
                * if i < 3 {
                    1.
                } else {
                    (1. - h * bg)
                        * if i == 4 {
                            smooth((bg * 2. - 1.).abs() * 1.4 - 0.4)
                        } else {
                            1.
                        }
                };
            let kind = match i {
                0 => 0,
                1 if self.playing => 1,
                1 => 2,
                2 => 3,
                3 => 4,
                _ => 5 + self.look as i32,
            };
            keys.push(MusicKey {
                kind,
                cx: x,
                cy: match i {
                    3 => (y + dy).min(651.),
                    4 => y + dy * (1. - bg),
                    _ => y + dy,
                },
                scale: if i < 3 {
                    self.press[i].x
                } else {
                    0.92 - 0.12 * bg
                },
                alpha,
            });
        }
        keys.push(MusicKey {
            kind: 8,
            cx: 1218.,
            cy: 62.,
            scale: 1.,
            alpha: picker,
        });
        let ce = c.max(h);
        let angle = TAU * unit(self.pos / self.len()).min(0.999999);
        let q = &self.songs[self.name];
        MusicFrame {
            playing: self.playing,
            look: self.look as i32,
            big: bg,
            controls: c,
            held: h,
            floating: picker,
            main: compact * (1. - smooth(px.hypot(py) / 150.)),
            compact,
            wide,
            buttons,
            picker: picker * self.caption.x,
            progress: unit(self.head.x),
            progress_y: mix(if s.split > 0 { 513. } else { 494. }, 402., ce),
            progress_w: 313. + 215. * ce,
            progress_h: mix(5. + 2. * c, 14., h),
            fill: smooth((ch - 0.5) / 0.5),
            digits: tm(self.target * self.len())
                .chars()
                .map(|c| c.to_string())
                .collect(),
            elapsed: tm(self.target * self.len()),
            remaining: format!("−{}", tm(self.len() - self.target * self.len())),
            duration: tm(self.len()),
            title: s.title.clone(),
            artist: s.artist.clone(),
            caption: q.title.clone(),
            credit: q.artist.clone(),
            red: s.ink[0],
            green: s.ink[1],
            blue: s.ink[2],
            arc: if picker > 0. && angle > 0. {
                format!(
                    "M100 0 A100 100 0 {} 1 {:.5} {:.5}",
                    i32::from(angle > PI),
                    100. + 100. * angle.sin(),
                    100. - 100. * angle.cos()
                )
            } else {
                String::new()
            },
            art,
            wave,
            words,
            keys,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn tick(m: &mut Music, n: usize) {
        for _ in 0..n {
            m.step()
        }
    }
    fn tap(m: &mut Music, x: f64, y: f64) {
        m.down(x, y);
        m.up();
        m.step()
    }
    #[test]
    fn controls_and_transport() {
        let mut m = Music::new(true);
        assert_eq!(m.playing(), "In the End");
        tap(&mut m, 500., 690.);
        assert!(!m.awake);
        tap(&mut m, 300., 100.);
        assert!(m.awake);
        tap(&mut m, 143., 545.);
        assert!(m.pos < 0.01);
        tap(&mut m, 143., 545.);
        assert_eq!(m.cur, 4);
        tap(&mut m, 519., 545.);
        assert_eq!(m.cur, 0);
        tap(&mut m, 331., 545.);
        assert_eq!(m.playing(), "");
        assert!(m.quiet());
        tap(&mut m, 900., 300.);
        assert!(m.playing);
        tick(&mut m, 1210);
        assert!(!m.awake);
    }
    #[test]
    fn bar_scratch_and_limits() {
        let mut m = Music::new(true);
        tap(&mut m, 300., 100.);
        tap(&mut m, 331., 402.);
        assert!((m.pos - 108.).abs() < 0.01);
        m.down(331., 400.);
        m.drag(360., 400.);
        m.drag(-300., 400.);
        m.up();
        assert_eq!(m.pos, 0.);
        m.down(1204., 360.);
        m.drag(1104., 460.);
        m.up();
        assert!((m.pos - 10.).abs() < 0.001);
        m.down(1204., 360.);
        m.drag(1104., 260.);
        m.up();
        assert!(m.pos < 0.001);
    }
    #[test]
    fn compact_views_and_picker() {
        let mut m = Music::new(true);
        tap(&mut m, 320., 110.);
        tap(&mut m, 143., 657.);
        assert_eq!(m.look, 0);
        assert_eq!(m.frame().wave.len(), 117);
        m.down(120., 150.);
        m.drag(180., 150.);
        m.drag(1400., 150.);
        assert_eq!(m.target, 1.);
        m.drag(200., 150.);
        m.up();
        tap(&mut m, 112., 602.);
        assert_eq!(m.look, 1);
        assert!(m.frame().art.iter().any(|r| r.record));
        tap(&mut m, 1168., 602.);
        assert!(m.floating);
        let b = m.balls[2];
        tap(&mut m, b.x, b.y);
        assert_eq!(m.cur, 2);
        assert!(!m.floating);
        tap(&mut m, 640., 590.);
        tap(&mut m, 112., 602.);
        assert_eq!(m.look, 2);
    }
    #[test]
    fn pull_throw_close_and_interrupt() {
        let mut m = Music::new(false);
        m.down(884., 360.);
        m.drag(884., 510.);
        m.up();
        tick(&mut m, 240);
        assert!(m.floating);
        let b = m.balls[1];
        m.down(b.x, b.y);
        m.drag(b.x + 200., b.y);
        m.up();
        assert!(m.floating);
        assert_eq!(m.balls[1].vx, 1200.);
        tick(&mut m, 120);
        tap(&mut m, 1218., 62.);
        assert!(!m.floating);
        tick(&mut m, 240);
        tap(&mut m, 240., 200.);
        tick(&mut m, 30);
        let x = m.ctl.x;
        tap(&mut m, 240., 200.);
        assert!((m.ctl.x - x).abs() < 0.05);
        m.toggle();
        tick(&mut m, 800);
        assert!(m.quiet());
    }
    #[test]
    fn replace_queue_and_advance() {
        let mut m = Music::new(false);
        let mut s = m.songs().clone();
        s[0].duration = 1.;
        m.set_songs(s);
        tick(&mut m, 242);
        assert_eq!(m.cur, 1);
        assert!(m.change.is_some());
        assert!(m.frame().art.len() >= 4);
        tick(&mut m, 180);
        assert!(m.change.is_none());
    }
}
#[test]
fn approved_gesture_sequence() {
    fn advance(m: &mut Music, seconds: f64) {
        for _ in 0..(seconds * 240.).round() as usize {
            m.step()
        }
    }
    fn tap(m: &mut Music, x: f64, y: f64) {
        m.down(x, y);
        m.up()
    }
    fn slide(m: &mut Music, x: f64, y: f64, tx: f64, ty: f64) {
        m.down(x, y);
        for i in 1..=20 {
            advance(m, 1. / 60.);
            m.drag(mix(x, tx, i as f64 / 20.), mix(y, ty, i as f64 / 20.))
        }
    }
    let m = &mut Music::new(false);
    advance(m, 1.5);
    tap(m, 300., 650.);
    advance(m, 1.4);
    tap(m, 519., 676.);
    assert!(!m.floating && m.awake);
    slide(m, 245., 402., 420., 405.);
    advance(m, 0.5);
    assert_eq!(m.frame().elapsed, "2:21");
    m.up();
    advance(m, 1.);
    slide(m, 1200., 300., 1210., 480.);
    advance(m, 0.3);
    assert_eq!(m.frame().elapsed, "2:30");
    m.up();
    advance(m, 1.);
    tap(m, 331., 545.);
    advance(m, 1.);
    assert!(!m.playing);
    tap(m, 884., 360.);
    advance(m, 0.6);
    tap(m, 519., 545.);
    advance(m, 0.35);
    assert!(m.change.is_some() && m.cur == 1);
    advance(m, 5.65);
    assert!(!m.awake);
    slide(m, 884., 360., 860., 560.);
    m.up();
    advance(m, 3.2);
    assert!(m.floating);
    tap(m, 554., 514.);
    advance(m, 1.5);
    assert_eq!(m.cur, 4);
    tap(m, 300., 650.);
    advance(m, 0.8);
    tap(m, 143., 657.);
    advance(m, 1.);
    assert_eq!(m.look, 0);
    tap(m, 112., 602.);
    advance(m, 6.);
    assert_eq!(m.look, 1);
    assert!(!m.awake);
    m.toggle();
    advance(m, 1.);
    let pos = m.pos;
    advance(m, 2.);
    assert_eq!(m.pos, pos);
    m.toggle();
    tap(m, 452., 602.);
    advance(m, 0.7);
    assert!(m.pos < 1.);
    tap(m, 452., 602.);
    advance(m, 1.);
    assert_eq!(m.cur, 3);
    tap(m, 1168., 602.);
    advance(m, 1.);
    assert!(m.floating);
    tap(m, 1218., 62.);
    advance(m, 1.);
    assert!(!m.floating);
    slide(m, 550., 220., 0., 220.);
    m.up();
    assert_eq!(m.pos, 0.);
    slide(m, 100., 220., 1240., 220.);
    m.up();
    advance(m, 1.);
    assert_eq!(m.cur, 4);
    tap(m, 300., 650.);
    advance(m, 0.8);
    tap(m, 112., 602.);
    advance(m, 1.);
    assert_eq!(m.look, 2);
    tap(m, 519., 651.);
    advance(m, 0.8);
    assert!(m.floating);
}
