use super::motion::{STEP, Spring};
#[derive(Clone, Debug, PartialEq)]
pub struct VoiceFrame {
    pub cx: f64,
    pub cy: f64,
    pub span: f64,
    pub wide: f64,
    pub left: f64,
    pub right: f64,
    pub scale: f64,
    pub alpha: f64,
    pub offset: f64,
    pub thinking: f64,
    pub press: f64,
    pub red: i32,
    pub green: i32,
    pub blue: i32,
    pub sheet: i32,
    pub highlight: i32,
    pub waves: Vec<f64>,
}

fn unit(v: f64) -> f64 {
    v.clamp(0., 1.)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Idle,
    Name,
    Listen,
    Think,
    Speak,
    Answer,
    Interrupt,
    Miss,
    Mute,
}
use Mode::*;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AnswerKind {
    Mars,
    Sunset,
    Number,
    Shopping,
}
use AnswerKind::*;
const KINDS: [AnswerKind; 4] = [Mars, Sunset, Number, Shopping];

struct Hold {
    x: f64,
    y: f64,
    u: f64,
    v: f64,
    base: f64,
}

pub struct Voice {
    calm: bool,
    mode: Mode,
    kind: AnswerKind,
    sheet: i32,
    age: f64,
    time: f64,
    blink: f64,
    blinks: usize,
    wait: f64,
    hold: Option<Hold>,
    lift: Spring,
    fade: Spring,
    drag: Spring,
    gaze: Spring,
    tilt: Spring,
    span: Spring,
    width: Spring,
    height: [Spring; 2],
    lid: Spring,
    volume: Spring,
    press: Spring,
    hue: [Spring; 3],
    waves: [Spring; 10],
    settled: bool,
}

fn sound(t: f64) -> f64 {
    if t < 0. {
        return 0.;
    }
    let p = t % 2.35;
    (0.58 + 0.42 * (18. * t + 0.8 * (9. * t).sin()).sin())
        * unit(10. * p)
        * unit(6. * (2. - p))
        * if p > 0.83 && p < 1.1 { 0.12 } else { 1. }
}

impl Voice {
    pub fn new(calm: bool) -> Self {
        let s = Spring::new;
        Self {
            calm,
            mode: Idle,
            kind: Mars,
            sheet: -1,
            age: 0.,
            time: 0.,
            blink: 3.2,
            blinks: 0,
            wait: 0.3,
            hold: None,
            lift: s(0., 175., 0.77),
            fade: s(0., 300., 1.),
            drag: s(0., 600., 0.8),
            gaze: s(0., 235., 0.78),
            tilt: s(0., 200., 0.76),
            span: s(156., 220., 0.66),
            width: s(142., 240., 0.78),
            height: [s(238., 245., 0.67), s(238., 225., 0.69)],
            lid: s(1., 1900., 0.83),
            volume: s(0., 485., 0.78),
            press: s(0., 560., 0.76),
            hue: [s(255., 200., 1.); 3],
            waves: [s(0., 520., 0.72); 10],
            settled: true,
        }
    }
    pub fn show(&mut self, mode: Mode) {
        self.mode = mode;
        self.age = 0.;
        self.wait = 0.3;
        self.hold = None;
        self.settled = false;
        if !self.calm && matches!(mode, Name | Interrupt | Miss) {
            self.blink = self.time;
        }
    }
    pub fn think(&mut self, seconds: f64) {
        self.show(Think);
        self.wait = seconds.max(0.);
    }
    pub fn answer(&mut self, kind: AnswerKind) {
        self.kind = kind;
        self.show(Answer);
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    fn dismiss(&mut self) {
        self.kind = KINDS[(self.kind as usize + 1) % 4];
        self.show(Idle);
    }
    pub fn down(&mut self, x: f64, y: f64) {
        if y < 34. || (y > 676. && (440.0..=840.).contains(&x)) {
            return;
        }
        match self.mode {
            Speak | Think | Listen | Name => self.show(Interrupt),
            Miss => self.show(Listen),
            Answer if y < 245. => self.show(Interrupt),
            _ => {
                self.hold = Some(Hold {
                    x,
                    y,
                    u: x,
                    v: y,
                    base: self.drag.x,
                });
                self.settled = false;
            }
        }
    }
    pub fn drag(&mut self, x: f64, y: f64) {
        if let Some(p) = &mut self.hold {
            p.u = x;
            p.v = y;
            if self.mode == Answer {
                self.drag.jump((p.base + y - p.y).clamp(-12., 410.));
            }
        }
    }
    pub fn up(&mut self) {
        if let Some(p) = self.hold.take() {
            self.settled = false;
            let dist = (p.u - p.x).hypot(p.v - p.y);
            if self.mode == Answer && (self.drag.x > 110. || dist < 16.) {
                self.dismiss();
            } else if self.mode == Idle && dist < 20. {
                self.show(Name);
            }
        }
    }
    pub fn step(&mut self) {
        self.time += STEP;
        self.age += STEP;
        match self.mode {
            Name if self.age >= 0.52 => self.show(Listen),
            Listen if self.age >= 3.55 => self.show(Think),
            Think if self.age + 1e-8 >= self.wait => self.show(Speak),
            Speak if self.age >= 1.1 => self.show(Answer),
            Interrupt if self.age >= 0.48 => self.show(Listen),
            Answer
                if self.hold.is_none() && self.age > if self.kind == Sunset { 14. } else { 9. } =>
            {
                self.dismiss()
            }
            _ => (),
        }
        let m = self.mode;
        let talking =
            m == Speak || (m == Answer && self.age < [2.2, 5.4, 1., 3.3][self.kind as usize]);
        if self.time > self.blink + 0.18 {
            self.blink = self.time + [4.8, 3.1, 5.4, 2.9, 0.32][self.blinks % 5];
            self.blinks += 1;
        }
        let next = match m {
            Answer => self.kind as i32,
            Miss => 4,
            Mute => 5,
            _ => -1,
        };
        if next != self.sheet && (self.fade.x < 0.012 || self.calm) {
            self.sheet = next;
        }
        let tracking = self.hold.as_ref().filter(|_| !matches!(m, Answer | Mute));
        let gaze = match tracking {
            Some(p) => (p.u - 640.) * 0.39,
            None => match m {
                Think if self.age < 1.6 || self.calm => 80.,
                Think => {
                    if (self.age * 2.).sin() > 0. {
                        78.
                    } else {
                        -78.
                    }
                }
                Miss => -26.,
                Idle if !self.calm && self.time % 9. > 6. => 32.,
                _ => 0.,
            },
        };
        let tilt = tracking.map_or(
            match m {
                Think => -58.,
                Name => -35.,
                Interrupt => 26.,
                _ => 0.,
            },
            |p| (p.v - 360.) * 0.36,
        );
        let tone = match m {
            Mute => [255., 138., 92.],
            Listen | Name | Interrupt => [169., 212., 255.],
            _ if talking => [255., 190., 104.],
            _ => [255.; 3],
        };
        let level = self.volume.x;
        let calm = self.calm;
        let mut rest = next == self.sheet;
        let mut tick = |s: &mut Spring, target: f64| {
            s.step(target, calm);
            rest &= s.x == target;
        };
        tick(
            &mut self.lift,
            match m {
                Answer => 1.,
                Miss | Mute => 0.68,
                _ => 0.,
            },
        );
        tick(&mut self.fade, f64::from(next >= 0 && next == self.sheet));
        let pull = if self.hold.is_some() && m == Answer {
            self.drag.x
        } else {
            0.
        };
        tick(&mut self.drag, pull);
        tick(&mut self.gaze, gaze);
        tick(&mut self.tilt, tilt);
        tick(
            &mut self.span,
            match m {
                Answer => 84.,
                Mute | Miss => 120.,
                Name => 183.,
                Think => 142.,
                _ => 156.,
            },
        );
        tick(
            &mut self.width,
            match m {
                Answer => 72.,
                Mute | Miss => 106.,
                Think => 132.,
                Interrupt => 166.,
                _ => 142. - 10. * level,
            },
        );
        tick(
            &mut self.lid,
            if !calm && m != Mute && self.time >= self.blink && self.time < self.blink + 0.083 {
                0.025
            } else {
                1.
            },
        );
        tick(
            &mut self.volume,
            if !calm && (m == Listen || talking) {
                sound(self.age)
            } else {
                0.
            },
        );
        tick(&mut self.press, f64::from(self.hold.is_some()));
        for (s, v) in self.hue.iter_mut().zip(tone) {
            tick(s, v);
        }
        for (i, s) in self.height.iter_mut().enumerate() {
            tick(
                s,
                match m {
                    Answer => 110. + level * 35.,
                    Mute => 48.,
                    Miss => [215., 106.][i],
                    Name => 326.,
                    Interrupt => 78.,
                    Think => [194., 148.][i],
                    Listen => 247. + level * 89.,
                    _ if talking => 238. + level * 55.,
                    _ => 238.,
                },
            );
        }
        for (i, s) in self.waves.iter_mut().enumerate() {
            let t = self.age - 0.052 * (if m == Listen { 9 - i } else { i }) as f64;
            tick(
                s,
                if m == Listen || talking {
                    (if calm { 0.55 } else { sound(t) }) * (1. - i as f64 / 9. * 0.66) + 0.08
                } else {
                    0.
                },
            );
        }
        self.settled = rest;
    }
    pub fn quiet(&self) -> bool {
        self.settled
            && self.hold.is_none()
            && (self.mode == Mute || self.calm && matches!(self.mode, Idle | Miss))
    }
    pub fn frame(&self) -> VoiceFrame {
        let f = self.lift.x;
        let o = unit(self.lid.x);
        let scale = 1. - 0.48 * f;
        let press = self.press.x;
        let height = |i: usize| {
            (20. * scale).max(self.height[i].x * (0.11 + 0.89 * o) * (1. - 0.15 * press))
        };
        let [red, green, blue] = self.hue.map(|s| s.x.round().clamp(0., 255.) as i32);
        let ready = if (0..4).contains(&self.sheet) {
            unit((f - 0.84) / 0.15)
        } else {
            unit((f - 0.36) * 4.)
        };
        VoiceFrame {
            cx: 640. + self.gaze.x,
            cy: 360. - 220. * f + self.tilt.x + self.drag.x.max(0.) * 0.28,
            span: self.span.x,
            wide: self.width.x * (1. + 0.25 * (1. - o) + 0.09 * press),
            left: height(0),
            right: height(1),
            scale,
            red,
            green,
            blue,
            press,
            sheet: self.sheet,
            alpha: unit(self.fade.x) * ready * (1. - unit((self.drag.x - 45.) / 100.)),
            offset: self.drag.x + 36. * (1. - self.fade.x),
            thinking: if self.mode == Think {
                unit((self.age - 1.05) * 4.)
            } else {
                0.
            },
            highlight: if self.mode == Answer {
                (self.age / 1.1) as i32
            } else {
                -1
            },
            waves: self.waves.iter().map(|s| s.x).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(v: &mut Voice, n: usize) {
        for _ in 0..n {
            v.step()
        }
    }
    #[test]
    fn conversation() {
        let mut v = Voice::new(false);
        v.down(640., 340.);
        v.up();
        assert_eq!(v.mode(), Name);
        run(&mut v, 130);
        assert_eq!(v.mode(), Listen);
        run(&mut v, 860);
        assert_eq!(v.mode(), Think);
        run(&mut v, 72);
        assert_eq!(v.mode(), Speak);
        run(&mut v, 270);
        assert_eq!(v.mode(), Answer);
        v.down(640., 350.);
        v.drag(640., 390.);
        v.up();
        run(&mut v, 5);
        let before = v.frame();
        v.down(640., 200.);
        assert_eq!(before.offset, v.frame().offset);
        assert_eq!(v.mode(), Interrupt);
        run(&mut v, 120);
        assert_eq!(v.mode(), Listen);
    }
    #[test]
    fn cards_and_mic() {
        let mut v = Voice::new(true);
        for k in KINDS {
            v.answer(k);
            v.step();
            assert_eq!(v.frame().sheet, k as i32);
            v.down(640., 350.);
            v.drag(640., 1200.);
            assert_eq!(v.frame().offset, 410.);
            v.up();
            assert_eq!(v.mode(), Idle);
        }
        v.show(Mute);
        v.step();
        assert!(v.quiet());
        v.down(400., 400.);
        v.up();
        assert_eq!(v.mode(), Mute);
        v.show(Miss);
        v.down(640., 500.);
        assert_eq!(v.mode(), Listen);
        v.think(6.);
        run(&mut v, 400);
        assert_eq!(v.frame().thinking, 1.);
        v.show(Idle);
        v.step();
        assert!(v.quiet());
        v.down(640., 360.);
        v.drag(740., 360.);
        v.step();
        assert_eq!(v.frame().cx, 679.);
        v.up();
        assert_eq!(v.mode(), Idle);
    }
}
