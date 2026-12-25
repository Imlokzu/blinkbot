#[derive(Clone, Debug, PartialEq)]
pub struct RecorderBar {
    pub extent: f64,
    pub shade: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RecorderFrame {
    pub label: i32,
    pub empty: bool,
    pub recording: bool,
    pub playing: bool,
    pub undo: bool,
    pub add: bool,
    pub pulse: f64,
    pub total: String,
    pub head: f64,
    pub grip: f64,
    pub button: f64,
    pub ink: f64,
    pub digits: Vec<String>,
    pub bars: Vec<RecorderBar>,
}

use super::motion::{HZ, STEP, Spring};

const LIMIT: f64 = 3600.;
const N: usize = 81;

#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Ready,
    Record,
    Take,
    Play,
}

pub struct Recorder {
    calm: bool,
    mode: Mode,
    length: f64,
    pos: f64,
    undo: Option<(f64, f64)>,
    seeking: bool,
    resume: bool,
    pressed: bool,
    clock: f64,
    head: Spring,
    grip: Spring,
    button: Spring,
    ink: Spring,
    spread: Spring,
    ripple: [Spring; N],
    settled: bool,
}

fn sample(t: f64) -> f64 {
    let p = t % 3.8;
    let envelope = (p.min(3.45 - p) * 6.).clamp(0., 1.);
    let word = (0.5 + 0.5 * (5. * t + 1.6 * (2.3 * t).sin()).sin()).powf(0.7);
    let syllable = 0.54 + 0.46 * (14. * t + (8. * t).sin()).sin().powi(2);
    envelope * (0.16 + word * 0.84) * syllable
}

fn stamp(s: f64, end: bool) -> String {
    let n = if end {
        (s - 0.00001).ceil()
    } else {
        (s + 0.00001).floor()
    } as u32;
    format!("{:02}:{:02}", n / 60, n % 60)
}

impl Recorder {
    pub fn new(calm: bool) -> Self {
        Self {
            calm,
            mode: Mode::Ready,
            length: 0.,
            pos: 0.,
            undo: None,
            seeking: false,
            resume: false,
            pressed: false,
            clock: 0.,
            head: Spring::new(0., 340., 0.84),
            grip: Spring::new(0., 480., 0.65),
            button: Spring::new(1., 520., 0.6),
            ink: Spring::new(0., 200., 1.),
            spread: Spring::new(1., 145., 0.8),
            ripple: [Spring::new(0., 510., 0.47); N],
            settled: true,
        }
    }

    fn record(&mut self) {
        self.undo = None;
        self.pos = self.length;
        self.mode = Mode::Record;
        self.head.jump(self.length / self.length.max(8.));
    }

    fn stop(&mut self) {
        self.mode = Mode::Take;
        self.pos = 0.;
    }

    pub fn down(&mut self, x: f64, y: f64) {
        if y < 34. || (y >= 676. && (440.0..=840.).contains(&x)) {
            return;
        }
        self.settled = false;
        if (226.0..511.).contains(&y) && self.length > 0. && self.mode != Mode::Record {
            self.resume = self.mode == Mode::Play;
            self.seeking = true;
            self.mode = Mode::Take;
            self.drag(x, y);
            return;
        }
        if y < 511. {
            return;
        }
        if (x - 640.).abs() < 114. {
            self.pressed = true;
            match self.mode {
                Mode::Ready => self.record(),
                Mode::Record => self.stop(),
                Mode::Play => self.mode = Mode::Take,
                Mode::Take => {
                    if self.pos >= self.length {
                        self.pos = 0.
                    }
                    self.mode = Mode::Play;
                }
            }
        } else if x > 853. {
            if let Some((len, pos)) = self.undo.take() {
                self.length = len;
                self.pos = pos;
                self.mode = Mode::Take;
            } else if self.length > 0. && self.mode != Mode::Record {
                self.undo = Some((self.length, self.pos));
                self.mode = Mode::Ready;
                self.length = 0.;
                self.pos = 0.;
            }
        } else if x < 427. && self.length > 0. && self.mode != Mode::Record && self.length < LIMIT {
            self.record();
        }
    }

    pub fn drag(&mut self, x: f64, _y: f64) {
        if !self.seeking {
            return;
        }
        self.settled = false;
        let old = self.pos / self.length;
        let next = ((x - 84.) / 1112.).clamp(0., 1.);
        self.pos = next * self.length;
        if !self.calm {
            for (i, r) in self.ripple.iter_mut().enumerate() {
                let q = i as f64 / 80.;
                if (q - old) * (q - next) <= 0. {
                    r.jump(r.x);
                    r.kick(330.);
                }
            }
        }
        self.head.jump(next);
    }

    pub fn up(&mut self) {
        if self.seeking && self.resume && self.pos < self.length {
            self.mode = Mode::Play
        }
        self.seeking = false;
        self.pressed = false;
        self.settled = false;
    }

    fn span(&self) -> f64 {
        if self.mode == Mode::Record {
            self.length.max(8.)
        } else if self.length > 0. {
            self.length
        } else {
            1.
        }
    }

    pub fn step(&mut self) {
        if !self.calm {
            self.clock += STEP
        }
        if self.mode == Mode::Record {
            self.length = (self.length + STEP).min(LIMIT);
            self.pos = self.length;
            if self.length >= LIMIT - 1e-7 {
                self.length = LIMIT;
                self.stop()
            }
        } else if self.mode == Mode::Play {
            self.pos = (self.pos + STEP).min(self.length);
            if self.pos >= self.length {
                self.mode = Mode::Take
            }
        }
        let f = self.pos / self.span();
        if matches!(self.mode, Mode::Play | Mode::Record) {
            self.head.jump(f)
        }
        self.settled = true;
        for (s, target) in [
            (&mut self.head, f),
            (&mut self.grip, f64::from(self.seeking)),
            (&mut self.button, if self.pressed { 0.83 } else { 1. }),
            (&mut self.ink, f64::from(self.mode == Mode::Record)),
            (&mut self.spread, f64::from(self.undo.is_none())),
        ]
        .into_iter()
        .chain(self.ripple.iter_mut().map(|r| (r, 0.)))
        {
            s.step(target, self.calm);
            self.settled &= s.x == target;
        }
    }

    pub fn quiet(&self) -> bool {
        self.settled
            && !matches!(self.mode, Mode::Record | Mode::Play)
            && (self.mode != Mode::Ready || self.undo.is_some() || self.calm)
    }

    pub fn frame(&self) -> RecorderFrame {
        let empty = self.mode == Mode::Ready;
        let recording = self.mode == Mode::Record;
        let playing = self.mode == Mode::Play;
        let undo = self.undo.is_some();
        let end = self.pos >= self.length;
        let label = if recording {
            0
        } else if empty {
            if undo { 2 } else { 1 }
        } else if self.seeking {
            3
        } else if playing {
            4
        } else if end {
            5
        } else {
            6
        };
        let f = self.head.x.clamp(0., 1.);
        let bars = self
            .ripple
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let q = i as f64 / 80.;
                let t = q * self.span();
                let live = empty || t <= self.length + 0.00001;
                let amp = if empty && !undo {
                    0.25 * sample(self.clock + q * 6.)
                } else if !empty && live {
                    sample(t)
                } else {
                    0.
                };
                let lift = self.grip.x * 27. * (-((q - f) * 12.).powi(2)).exp() + r.x;
                RecorderBar {
                    extent: (102. * amp + 1. + lift).clamp(1., 120.) * self.spread.x.clamp(0., 1.),
                    shade: if empty {
                        0
                    } else if !live {
                        1
                    } else if recording || q <= f {
                        2
                    } else {
                        3
                    },
                }
            })
            .collect();
        RecorderFrame {
            label,
            empty,
            recording,
            playing,
            undo,
            add: self.length < LIMIT,
            pulse: 10. + 1.7 * (self.clock * 5.).sin(),
            total: stamp(self.length, true),
            head: 84. + 1112. * f,
            grip: self.grip.x,
            button: self.button.x,
            ink: self.ink.x.clamp(0., 1.),
            digits: stamp(self.pos, end && !recording)
                .chars()
                .map(|c| c.to_string())
                .collect(),
            bars,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tap(r: &mut Recorder, x: f64) {
        r.down(x, 594.);
        r.up();
    }
    fn advance(r: &mut Recorder, n: u32) {
        for _ in 0..n {
            r.step()
        }
    }
    #[test]
    fn seek_and_resume_then_restore_the_same_take() {
        let mut r = Recorder::new(false);
        tap(&mut r, 640.);
        advance(&mut r, HZ * 2);
        tap(&mut r, 640.);
        advance(&mut r, 480);
        assert!(r.quiet());
        let original = r.frame().bars;
        tap(&mut r, 640.);
        advance(&mut r, 60);
        tap(&mut r, 640.);
        assert!(!r.frame().playing);
        tap(&mut r, 640.);
        r.down(-50., 370.);
        assert_eq!(r.pos, 0.);
        r.drag(640., 370.);
        r.up();
        assert!(r.frame().playing);
        r.down(1300., 370.);
        r.up();
        assert_eq!(r.frame().label, 5);
        tap(&mut r, 1030.);
        advance(&mut r, 16);
        let spread = r.spread.x;
        assert!(spread < 1.);
        tap(&mut r, 1030.);
        assert_eq!(r.spread.x, spread);
        advance(&mut r, 480);
        assert_eq!(r.pos, r.length);
        assert_eq!(original[30].extent, r.frame().bars[30].extent);
        tap(&mut r, 640.);
        assert_eq!(r.pos, 0.);
        advance(&mut r, 500);
        assert_eq!(r.frame().label, 5);
        tap(&mut r, 194.);
        assert!(r.frame().recording);
        advance(&mut r, HZ);
        assert_eq!(r.frame().total, "00:03");
    }
    #[test]
    fn calm_and_limit() {
        let mut r = Recorder::new(true);
        assert!(r.quiet());
        r.down(640., 690.);
        assert!(r.frame().empty);
        tap(&mut r, 640.);
        r.step();
        assert_eq!(r.ink.x, 1.);
        r.length = LIMIT - STEP;
        r.step();
        assert!(!r.frame().add);
        assert_eq!(r.frame().total, "60:00");
        assert!(r.quiet());
        tap(&mut r, 194.);
        assert!(!r.frame().recording);
        tap(&mut r, 1030.);
        r.step();
        assert_eq!(r.spread.x, 0.);
        tap(&mut r, 640.);
        r.step();
        assert!(!r.frame().undo);
    }
}
