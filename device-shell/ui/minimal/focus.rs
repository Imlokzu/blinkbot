use super::motion::{HZ, Spring};
use std::f64::consts::TAU;

#[derive(Clone, Debug, PartialEq)]
pub struct FocusPetal {
    pub angle: f64,
    pub extent: f64,
    pub live: f64,
    pub tone: f64,
    pub wide: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct FocusFrame {
    pub running: bool,
    pub ready: bool,
    pub finished: bool,
    pub rest: bool,
    pub action: f64,
    pub scale: f64,
    pub seal: f64,
    pub digits: Vec<String>,
    pub petals: Vec<FocusPetal>,
}
#[derive(PartialEq)]
enum Mode {
    Ready,
    Running,
    Paused,
    Finished,
}

pub struct Focus {
    mode: Mode,
    rest: bool,
    left: u32,
    calm: bool,
    button: bool,
    drag: Option<(f64, f64)>,
    turn: Spring,
    press: Spring,
    change: Spring,
    done: Spring,
    action: Spring,
}
impl Focus {
    pub fn new(calm: bool) -> Self {
        Self {
            mode: Mode::Ready,
            rest: false,
            left: 1500 * HZ,
            calm,
            button: false,
            drag: None,
            turn: Spring::new(0., 115., 0.57),
            press: Spring::new(0., 360., 0.64),
            change: Spring::new(0., 54., 0.87),
            done: Spring::new(0., 85., 0.74),
            action: Spring::new(1., 390., 0.7),
        }
    }
    fn reset(&mut self) {
        self.mode = Mode::Ready;
        self.rest = false;
        self.left = 1500 * HZ;
    }
    fn toggle(&mut self) {
        if self.mode == Mode::Finished {
            self.reset();
        }
        self.mode = if self.mode == Mode::Running {
            Mode::Paused
        } else {
            Mode::Running
        };
    }
    pub fn down(&mut self, x: f64, y: f64) {
        if (x - 333.).hypot(y - 359.) < 292. {
            self.drag = Some(((y - 359.).atan2(x - 333.), self.turn.x));
        } else if y > 474. && y < 650. && (625. ..1225.).contains(&x) {
            if x >= 1038. && matches!(self.mode, Mode::Running | Mode::Paused) {
                self.reset();
            } else {
                self.button = true;
                self.toggle();
            }
        }
    }
    pub fn drag(&mut self, x: f64, y: f64) {
        if let Some((angle, base)) = self.drag {
            let d = (y - 359.).atan2(x - 333.) - angle;
            self.turn
                .jump(base + d.sin().atan2(d.cos()).clamp(-1.3, 1.3));
        }
    }
    pub fn up(&mut self) {
        if let Some((_, base)) = self.drag.take() {
            if (self.turn.x - base).abs() < 0.1 {
                self.toggle();
            }
        }
        self.button = false;
    }
    pub fn step(&mut self) {
        if self.mode == Mode::Running {
            self.left -= 1;
            if self.left == 0 {
                if self.rest {
                    self.mode = Mode::Finished;
                } else {
                    self.rest = true;
                    self.left = 300 * HZ;
                }
            }
        }
        self.change.step(f64::from(self.rest), self.calm);
        self.done
            .step(f64::from(self.mode == Mode::Finished), self.calm);
        self.turn.step(
            if self.drag.is_some() { self.turn.x } else { 0. },
            self.calm,
        );
        self.press.step(f64::from(self.drag.is_some()), self.calm);
        self.action
            .step(if self.button { 0.86 } else { 1. }, self.calm);
    }
    pub fn quiet(&self) -> bool {
        self.mode != Mode::Running
            && self.drag.is_none()
            && !self.button
            && self.turn.x == 0.
            && self.press.x == 0.
            && self.action.x == 1.
            && self.change.x == f64::from(self.rest)
            && self.done.x == f64::from(self.mode == Mode::Finished)
    }
    pub fn frame(&self) -> FocusFrame {
        let b = self.change.x.clamp(0., 1.);
        let scale = (1. - 0.085 * self.press.x) * (1. - 0.085 * b);
        let mut petals = Vec::with_capacity(30);
        for (wide, count, open) in [(false, 25, 1. - b), (true, 5, b)] {
            let extent = open * (1. - self.done.x.clamp(0., 1.));
            if extent < 0.001 {
                continue;
            }
            let remaining = if wide == self.rest {
                self.left as f64 / (60 * HZ) as f64
            } else if wide {
                5.
            } else {
                0.
            };
            for i in 0..count {
                let u = i as f64 / count as f64;
                let f = (remaining - i as f64).clamp(0., 1.);
                petals.push(FocusPetal {
                    angle: (self.turn.x + (b * 0.2 - u) * TAU - if wide { 0.28 } else { 0.047 })
                        .to_degrees(),
                    extent: extent * scale,
                    live: if f == 0. { 0. } else { 0.11 + 0.89 * f },
                    tone: if wide {
                        u + 0.2
                    } else {
                        0.5 + 0.5 * (TAU * u).cos()
                    },
                    wide,
                });
            }
        }
        let sec = self.left.div_ceil(HZ);
        FocusFrame {
            running: self.mode == Mode::Running,
            ready: self.mode == Mode::Ready,
            finished: self.mode == Mode::Finished,
            rest: self.rest,
            action: self.action.x,
            seal: self.done.x.max(0.) * scale,
            petals,
            scale,
            digits: format!("{:02}:{:02}", sec / 60, sec % 60)
                .chars()
                .map(|c| c.to_string())
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tap_pause_resume_reset_and_finish() {
        let mut f = Focus::new(true);
        assert!(f.quiet());
        f.down(333., 200.);
        f.up();
        f.step();
        assert!(f.frame().running);
        f.down(840., 545.);
        f.step();
        assert_eq!(f.action.x, 0.86);
        f.up();
        f.step();
        assert!(f.quiet());
        f.down(840., 545.);
        f.up();
        for _ in 0..60 * HZ - 1 {
            f.step();
        }
        assert_eq!(f.frame().petals[24].live, 0.);
        f.left = 1;
        f.step();
        assert_eq!(f.frame().petals.len(), 5);
        f.left = 1;
        f.step();
        assert!(f.quiet() && f.frame().finished);
        f.down(921., 545.);
        f.up();
        f.step();
        assert!(!f.rest);
        f.down(1106., 545.);
        f.up();
        f.step();
        assert!(f.frame().ready && f.quiet());
    }
    #[test]
    fn turning_is_absolute_and_can_interrupt_recoil() {
        let mut f = Focus::new(false);
        f.down(333., 100.);
        f.drag(550., 359.);
        f.drag(550., 359.);
        assert_eq!(f.turn.x, 1.3);
        f.up();
        f.step();
        let at = f.turn.x;
        f.down(530., 359.);
        f.drag(530., 359.);
        assert_eq!(f.turn.x, at);
        f.drag(333., 100.);
        f.up();
        for _ in 0..1200 {
            f.step();
        }
        assert!(f.quiet());
    }
}
