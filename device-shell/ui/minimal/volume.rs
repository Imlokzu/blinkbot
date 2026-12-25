use super::motion::{STEP, Spring};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct VolumeBar {
    pub x: f64,
    pub width: f64,
    pub height: f64,
    pub red: i32,
    pub green: i32,
    pub blue: i32,
    pub thread: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct VolumeDigit {
    pub x: f64,
    pub y: f64,
    pub glyph: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct VolumeFrame {
    pub level: f64,
    pub wall: f64,
    pub face: f64,
    pub mute: f64,
    pub bars: Vec<VolumeBar>,
    pub digits: Vec<VolumeDigit>,
}

// The wall changes frequency during a hold. Carry velocity across frequency changes.
#[derive(Default)]
struct Axis {
    x: f64,
    v: f64,
}
impl Axis {
    fn step(&mut self, t: f64, w: f64, z: f64, calm: bool) {
        let mut s = Spring::new(self.x, w * w, z);
        s.kick(self.v);
        s.step(t, calm);
        self.v = if calm { 0. } else { (s.x - self.x) / STEP };
        self.x = s.x;
    }
}
#[derive(Default)]
struct Place {
    seq: BTreeMap<i32, i32>,
    at: i32,
    pos: Axis,
    width: Axis,
}
fn advance(d: i32) -> f64 {
    if d < 0 {
        return 0.;
    }
    [
        0.663, 0.417, 0.596, 0.601, 0.637, 0.591, 0.617, 0.565, 0.619, 0.617,
    ][d as usize]
        * 430.
        - 14.
}
impl Place {
    fn turn(&mut self, d: i32, up: bool, snap: bool) {
        if snap {
            *self = Self::default();
            self.width.x = advance(d)
        } else {
            if self.seq.get(&self.at) == Some(&d) {
                return;
            }
            let dir = if up { 1 } else { -1 };
            let n = self.at + dir;
            self.at = if self.seq.get(&n).is_some_and(|v| *v != d)
                && (self.pos.x - n as f64).abs() < 1.
            {
                self.at - dir
            } else {
                n
            };
        }
        self.seq.insert(self.at, d);
        if self.seq.len() > 40 {
            self.seq
                .retain(|i, _| (*i as f64 - self.pos.x).abs() <= 30. || *i == self.at)
        }
    }
    fn step(&mut self, w: f64, calm: bool) {
        let d = (self.at as f64 - self.pos.x).abs();
        let w = w * (1. + 0.9 * (d - 0.7).clamp(0., 1.));
        self.pos.step(self.at as f64, w, 1., calm);
        self.width.step(advance(self.seq[&self.at]), w, 1., calm);
        if (self.pos.x - self.at as f64).abs() < 0.0008 && self.pos.v.abs() < 0.01 {
            self.pos = Axis {
                x: self.at as f64,
                v: 0.,
            }
        }
    }
}
fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
pub struct Volume {
    calm: bool,
    goal: f64,
    vol: i32,
    places: [Place; 3],
    age: f64,
    time: f64,
    edge: Axis,
    open: Axis,
    held: f64,
    drag: Option<(f64, f64)>,
    pulse: f64,
    px: f64,
    hit: f64,
    mute: f64,
}
impl Volume {
    pub fn new(calm: bool) -> Self {
        let mut s = Self {
            calm,
            goal: 64.,
            vol: 64,
            places: Default::default(),
            age: 9.,
            time: 0.,
            edge: Axis::default(),
            open: Axis::default(),
            held: 0.,
            drag: None,
            pulse: -1.,
            px: 0.,
            hit: 0.,
            mute: 0.,
        };
        s.turn(64, true);
        s
    }
    fn turn(&mut self, n: i32, snap: bool) {
        let digits = [
            if n == 100 { 1 } else { -1 },
            if n >= 10 { n / 10 % 10 } else { -1 },
            if n > 0 { n % 10 } else { -1 },
        ];
        for (p, d) in self.places.iter_mut().zip(digits) {
            p.turn(d, n > self.vol, snap)
        }
        self.vol = n
    }
    pub fn level(&self) -> f64 {
        self.goal
    }
    pub fn shown(&self) -> f64 {
        (self.open.x * 2.4).clamp(0., 1.)
    }
    pub fn live(&self) -> bool {
        self.open.x > 0.02 || self.age < 1.8 || self.drag.is_some() || self.held != 0.
    }
    pub fn sync(&mut self, v: f64) {
        let n = v.round().clamp(0., 100.);
        if self.goal.round() != n {
            self.goal = n;
            self.turn(n as i32, true)
        }
    }
    fn set(&mut self, v: f64, soft: bool) {
        self.age = 0.;
        let fresh = self.open.x < 0.02;
        if fresh {
            self.edge = Axis::default();
            self.px = (self.goal * 12.8).max(51.2)
        }
        let g = v.clamp(0., 100.);
        let same = g == self.goal;
        self.goal = g;
        if fresh || g.round() as i32 != self.vol {
            self.turn(g.round() as i32, fresh || self.calm)
        }
        if !soft && !self.calm {
            if same && (g == 0. || g == 100.) {
                self.hit = 1.;
                self.edge.v += if g > 0. { 300. } else { -300. }
            }
            if !same && self.pulse < 0. {
                self.pulse = 0.;
                self.px = (g * 12.8).max(51.2)
            }
            if g == 100. {
                self.hit = 1.
            }
        }
    }
    pub fn press(&mut self, s: i32) {
        if s != 0 {
            self.set(
                if s > 0 {
                    (self.goal / 4. + 1e-6).floor() * 4. + 4.
                } else {
                    (self.goal / 4. - 1e-6).ceil() * 4. - 4.
                },
                false,
            )
        }
    }
    pub fn hold(&mut self, s: i32) {
        self.held = s.signum() as f64;
        if s == 0 {
            self.set(self.goal.round(), true)
        }
    }
    pub fn down(&mut self, x: f64, y: f64) {
        if y >= 34. && !(y > 676. && (440.0..=840.).contains(&x)) {
            self.drag = Some((x, self.goal));
            self.set(self.goal, true)
        }
    }
    pub fn drag(&mut self, x: f64, _: f64) {
        if let Some((a, v)) = self.drag {
            self.set(v + (x - a) / 12.8, true)
        }
    }
    pub fn up(&mut self) {
        if self.drag.take().is_some() {
            self.set(self.goal.round(), true)
        }
    }
    pub fn quiet(&self) -> bool {
        !self.live() && self.open.x <= 0.001
    }
    pub fn step(&mut self) {
        self.time += STEP;
        self.age += STEP;
        if self.held != 0. {
            self.set(self.goal + self.held * 34. * STEP, true)
        }
        if self.quiet() {
            self.open = Axis::default();
            return;
        }
        let moving = self.drag.is_some() || self.held != 0.;
        let on = moving || self.age < 1.7;
        self.open
            .step(f64::from(on), if on { 15. } else { 8. }, 1., self.calm);
        self.edge.step(
            self.goal * 12.8,
            if moving { 34. } else { 17. },
            if moving { 1. } else { 0.9 },
            self.calm,
        );
        for p in &mut self.places {
            p.step(if moving { 24. } else { 15. }, self.calm)
        }
        let mute = f64::from(self.vol == 0);
        self.mute = if self.calm {
            mute
        } else {
            mix(
                self.mute,
                mute,
                1. - (-STEP * if self.vol == 0 { 9. } else { 20. }).exp(),
            )
        };
        self.hit *= (-4. * STEP).exp();
        if self.pulse >= 0. {
            self.pulse += STEP;
            if self.pulse > 1.1 {
                self.pulse = -1.
            }
        }
    }
    // Sample the shader's light field once per flute. Slint supplies the vertical envelope.
    fn bar(&self, i: usize) -> VolumeBar {
        let x = (i as f64 + 0.5) * 51.2;
        let edge = self.edge.x;
        let lv = (edge / 1280.).clamp(0., 1.);
        let soft = (edge * 0.75 + 20.).min(330.);
        let e = edge + 400. * smooth(0.7, 1., lv);
        let l = (1. - smooth(e - soft, e + soft * 0.85, x)) * smooth(0., 24., edge);
        let d = (x - self.px).abs();
        let p = self.pulse.max(0.);
        let wave = (-((d - p * 1500.) / 150.).powi(2) - p * 3.2).exp() * smooth(0., 0.12, p) * 0.55;
        let grad = mix(
            0.13,
            1.,
            (x / edge.max(1.)).min(1.).powf(mix(1.05, 1.9, lv)),
        ) * smooth(-40., 150., x + 60.);
        let b = grad * mix(1., 0.8, smooth(0.45, 1., lv)) * (1. + 0.3 * wave + 0.1 * self.hit);
        let o = smooth(0., 1., self.open.x * 1.6 - 0.6 * d / 1280.);
        let channel = |a, b1, c, n, dim: f64| {
            let amber = mix(mix(a, b1, smooth(0., 0.72, b)), c, smooth(0.55, 1.12, b));
            (255.
                * o
                * (amber * smooth(0., 0.3, b) * l.powf(n) + dim * (1. - l) * (1. + 3. * wave)))
                .round() as i32
        };
        let r = (((i + 3) as f64 * 127.1).sin() * 43758.5453).rem_euclid(1.);
        VolumeBar {
            x,
            width: 51.2 * o,
            height: 330. + 36. * wave + 16. * self.hit,
            red: channel(0.2, 0.76, 1., 1.15, 0.04),
            green: channel(0.085, 0.49, 0.83, 1.5, 0.034),
            blue: channel(0.02, 0.24, 0.58, 1.9, 0.028),
            thread: if r >= 0.42 {
                (1. - o) * (0.45 + 0.5 * r) * (0.9 + 0.1 * (self.time * 0.7 + i as f64).sin())
            } else {
                0.
            },
        }
    }
    pub fn frame(&self) -> VolumeFrame {
        let mut x = 640. - self.places.iter().map(|p| p.width.x).sum::<f64>() / 2.;
        let mut digits = vec![];
        for p in &self.places {
            let n = p.pos.x.floor() as i32;
            for k in n..=n + 1 {
                if let Some(d) = p.seq.get(&k).filter(|d| **d >= 0) {
                    digits.push(VolumeDigit {
                        x: x + p.width.x / 2.,
                        y: (k as f64 - p.pos.x) * 360.,
                        glyph: d.to_string(),
                    })
                }
            }
            x += p.width.x;
        }
        VolumeFrame {
            level: self.goal,
            wall: self.shown(),
            face: smooth(
                0.45,
                0.85,
                smooth(
                    0.,
                    1.,
                    self.open.x * 1.6 - 0.6 * (640. - self.px).abs() / 1280.,
                ),
            ),
            mute: self.mute,
            bars: (0..25).map(|i| self.bar(i)).collect(),
            digits,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn run(v: &mut Volume, n: usize) {
        for _ in 0..n {
            v.step()
        }
    }
    #[test]
    fn steps_hold_sync_and_timeout() {
        let mut v = Volume::new(true);
        v.sync(55.);
        assert!(v.quiet());
        v.press(1);
        v.press(1);
        v.step();
        assert_eq!(v.level(), 60.);
        assert_eq!(v.shown(), 1.);
        v.hold(1);
        run(&mut v, 480);
        v.hold(0);
        assert_eq!(v.level(), 100.);
        v.press(-1);
        assert_eq!(v.level(), 96.);
        run(&mut v, 500);
        assert!(v.quiet());
    }
    #[test]
    fn drag_to_mute_and_back() {
        let mut v = Volume::new(true);
        v.down(1100., 400.);
        v.drag(0., 400.);
        v.up();
        v.step();
        assert_eq!(v.frame().mute, 1.);
        assert!(v.frame().digits.is_empty());
        v.press(1);
        v.step();
        assert_eq!(v.frame().digits[0].glyph, "4")
    }
    #[test]
    fn rolls_survive_retargeting() {
        let mut v = Volume::new(false);
        v.press(1);
        run(&mut v, 120);
        v.press(1);
        run(&mut v, 20);
        let before = v.frame();
        v.press(-1);
        assert_eq!(v.frame().digits, before.digits);
        run(&mut v, 900);
        assert!(v.quiet());
        assert_eq!(v.frame().bars.len(), 25)
    }
}
