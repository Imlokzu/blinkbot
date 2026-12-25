#[derive(Clone, Debug, PartialEq)]
pub struct ClockSlot {
    pub current: i32,
    pub old: i32,
    pub turn: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ClockCity {
    pub day: i32,
    pub sun: bool,
    pub h1: String,
    pub h2: String,
    pub m1: String,
    pub m2: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ClockFrame {
    pub hour: i32,
    pub minute: i32,
    pub strip: f64,
    pub scale: f64,
    pub fade: f64,
    pub world_scale: f64,
    pub watch_scale: f64,
    pub run_scale: f64,
    pub hour_angle: f64,
    pub minute_angle: f64,
    pub second_angle: f64,
    pub pendulum: f64,
    pub marker: f64,
    pub watch_size: f64,
    pub world: bool,
    pub watch: bool,
    pub running: bool,
    pub elapsed: bool,
    pub back_pressed: bool,
    pub world_pressed: bool,
    pub watch_pressed: bool,
    pub reset_pressed: bool,
    pub calm: bool,
    pub tens: String,
    pub ones: String,
    pub slots: Vec<ClockSlot>,
    pub cities: Vec<ClockCity>,
    pub digits: Vec<String>,
}

use super::motion::{HZ, Spring};
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Face,
    World,
    Watch,
}
#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Strip,
    World,
    Watch,
    Back,
    Run,
    Reset,
}
struct Finger {
    id: Hit,
    x: f64,
    y: f64,
    start: f64,
    target: f64,
    dx: f64,
}

struct Slot {
    current: i32,
    old: i32,
    turn: Spring,
}

fn numbers(seconds: i64) -> [i32; 4] {
    let m = seconds.rem_euclid(86400) as i32 / 60;
    [m / 600, m / 60 % 10, m % 60 / 10, m % 10]
}

pub struct Clock {
    time: u64,
    elapsed: u64,
    idle: u32,
    running: bool,
    calm: bool,
    mode: Mode,
    finger: Option<Finger>,
    target: f64,
    strip: Spring,
    press: Spring,
    fade: Spring,
    second: Spring,
    slots: [Slot; 4],
}

impl Clock {
    pub fn new(calm: bool) -> Self {
        let start = 19 * 3600 + 8 * 60 + 34;
        Self {
            time: start as u64 * HZ as u64,
            elapsed: 0,
            idle: 0,
            running: false,
            calm,
            mode: Mode::Face,
            finger: None,
            target: 0.,
            strip: Spring::new(0., 185., 0.86),
            press: Spring::new(0., 510., 0.74),
            fade: Spring::new(1., 57., 1.),
            second: Spring::new(34., 360., 0.66),
            slots: numbers(start).map(|current| Slot {
                current,
                old: current,
                turn: Spring::new(1., 195., 0.89),
            }),
        }
    }

    /// Host-supplied local seconds since midnight, including any fractional second.
    pub fn set_time(&mut self, seconds: f64) {
        if !seconds.is_finite() {
            return;
        }
        self.time = ((seconds.rem_euclid(86400.) * HZ as f64).round() as u64) % (86400 * HZ as u64);
        self.update_slots();
        let second = self.seconds() % 60;
        if (self.second.x - second as f64).abs() > 2. && !(second == 0 && self.second.x > 58.) {
            self.second.jump(second as f64);
        }
    }

    fn seconds(&self) -> i64 {
        (self.time / HZ as u64) as i64
    }

    fn update_slots(&mut self) {
        let digits = numbers(self.seconds());
        for (slot, digit) in self.slots.iter_mut().zip(digits) {
            if digit != slot.current {
                slot.old = slot.current;
                slot.current = digit;
                slot.turn.jump(f64::from(self.calm));
            }
        }
    }

    pub fn down(&mut self, x: f64, y: f64) {
        if y < 34. || (y >= 676. && (440. ..=840.).contains(&x)) {
            return;
        }
        self.idle = 0;
        let id = if self.mode == Mode::Face {
            if y >= 534. && x < 260. {
                Hit::World
            } else if y >= 534. && x > 1020. {
                Hit::Watch
            } else {
                Hit::Strip
            }
        } else if x <= 328. && y <= 172. {
            Hit::Back
        } else if self.mode == Mode::Watch && y > 500. && x >= 325. {
            if x < 950. {
                Hit::Run
            } else if !self.running && self.elapsed != 0 {
                Hit::Reset
            } else {
                return;
            }
        } else {
            return;
        };
        self.finger = Some(Finger {
            id,
            x,
            y,
            start: self.strip.x,
            target: self.target,
            dx: 0.,
        });
        if id == Hit::Strip {
            self.target = self.strip.x;
            self.strip.jump(self.target);
        }
    }

    pub fn drag(&mut self, x: f64, y: f64) {
        let Some(d) = &mut self.finger else { return };
        d.dx = x - d.x;
        if d.id == Hit::Strip {
            self.target = d.start - (d.dx / 1280.).clamp(-1., 1.);
            self.strip.jump(self.target);
        } else if d.dx.hypot(y - d.y) > 68. {
            self.finger = None;
        }
    }

    pub fn up(&mut self) {
        let Some(d) = self.finger.take() else { return };
        match d.id {
            Hit::Strip => {
                self.target = if d.dx.abs() < 90. {
                    d.target
                } else {
                    (d.start + 0.5).floor() - d.dx.signum()
                }
            }
            Hit::World => self.mode = Mode::World,
            Hit::Watch => self.mode = Mode::Watch,
            Hit::Back => self.mode = Mode::Face,
            Hit::Run => self.running = !self.running,
            Hit::Reset => self.elapsed = 0,
        }
        self.idle = 0;
    }

    /// The clock runs while closed, so opening it has to bring the tools back.
    pub fn wake(&mut self) {
        self.idle = 0;
        self.fade.jump(1.);
    }

    fn fade_target(&self) -> f64 {
        if self.idle > 6 * HZ { 0.34 } else { 1. }
    }

    pub fn step(&mut self) {
        self.time = (self.time + 1) % (86400 * HZ as u64);
        self.idle = self.idle.saturating_add(1);
        if self.running {
            self.elapsed += 1;
        }
        if self.time % HZ as u64 == 0 {
            self.update_slots();
        }
        for slot in &mut self.slots {
            slot.turn.step(1., self.calm);
        }
        let second = (self.seconds() % 60) as f64;
        if second == 0. && self.second.x > 58. {
            self.second.x -= 60.;
        }
        self.second.step(second, self.calm);
        self.strip.step(self.target, self.calm);
        self.press.step(f64::from(self.finger.is_some()), self.calm);
        self.fade.step(self.fade_target(), self.calm);
    }

    pub fn quiet(&self) -> bool {
        if self.finger.is_some()
            || self.running
            || self.strip.x != self.target
            || self.press.x != 0.
        {
            return false;
        }
        if self.mode != Mode::Face {
            return true;
        }
        let face = self.target.rem_euclid(3.);
        self.idle > 6 * HZ
            && self.fade.x == self.fade_target()
            && (face == 2.
                || (face == 0. && self.calm && self.slots.iter().all(|s| s.turn.x == 1.)))
    }

    pub fn frame(&self) -> ClockFrame {
        let seconds = self.seconds();
        let time = self.time as f64 / HZ as f64;
        let id = self.finger.as_ref().map(|d| d.id);
        let scale = |hit, amount| {
            if id == Some(hit) {
                1. - self.press.x * amount
            } else {
                1.
            }
        };
        let t = (self.elapsed * 100 + HZ as u64 / 2) / HZ as u64;
        let hours = t / 360000;
        let mut main = format!("{:02}:{:02}", t / 6000 % 60, t / 100 % 60);
        if hours > 0 {
            main = format!("{hours:02}:{main}");
        }
        let size = if hours == 0 {
            255.
        } else {
            (830. / (main.len() as f64 * 0.63 - 0.68)).min(191.)
        };
        ClockFrame {
            hour: ((seconds / 3600 + i64::from(seconds / 60 % 60 > 30)) % 12) as i32,
            minute: (seconds / 60 % 60) as i32,
            strip: self.strip.x.rem_euclid(3.),
            scale: scale(Hit::Strip, 0.022),
            fade: self.fade.x * (1. - ((self.strip.x - self.strip.x.round()).abs() * 6.).min(1.)),
            world_scale: scale(Hit::World, 0.14),
            watch_scale: scale(Hit::Watch, 0.14),
            run_scale: scale(Hit::Run, 0.06),
            hour_angle: time / 120.,
            minute_angle: time / 10.,
            second_angle: self.second.x * 6.,
            pendulum: if self.calm {
                0.
            } else {
                (0.14 * (PI * time).cos()).to_degrees()
            },
            marker: (self.elapsed % (60 * HZ as u64)) as f64 / HZ as f64,
            watch_size: size,
            world: self.mode == Mode::World,
            watch: self.mode == Mode::Watch,
            running: self.running,
            elapsed: self.elapsed > 0,
            back_pressed: id == Some(Hit::Back),
            world_pressed: id == Some(Hit::World),
            watch_pressed: id == Some(Hit::Watch),
            reset_pressed: id == Some(Hit::Reset),
            calm: self.calm,
            tens: (t / 10 % 10).to_string(),
            ones: (t % 10).to_string(),
            slots: self
                .slots
                .iter()
                .map(|s| ClockSlot {
                    current: s.current,
                    old: s.old,
                    turn: s.turn.x.clamp(0., 1.),
                })
                .collect(),
            cities: [-6, 0, 7]
                .into_iter()
                .map(|offset| {
                    let local = seconds + offset * 3600;
                    let [h1, h2, m1, m2] = numbers(local).map(|v| v.to_string());
                    ClockCity {
                        h1,
                        h2,
                        m1,
                        m2,
                        day: local.div_euclid(86400) as i32,
                        sun: (6..18).contains(&(local.rem_euclid(86400) / 3600)),
                    }
                })
                .collect(),
            digits: main.chars().map(|c| c.to_string()).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tap(c: &mut Clock, x: f64, y: f64) {
        c.down(x, y);
        c.up();
    }
    fn ticks(c: &mut Clock, n: u32) {
        for _ in 0..n {
            c.step();
        }
    }
    fn swipe(c: &mut Clock, dx: f64) {
        c.down(640., 340.);
        c.drag(640. + dx, 340.);
        c.up();
    }

    #[test]
    fn turnover_and_local_day_boundaries() {
        let mut c = Clock::new(false);
        c.set_time(86399.5);
        ticks(&mut c, 120);
        let f = c.frame();
        assert_eq!((f.hour, f.minute), (0, 0));
        assert!(f.slots.iter().all(|s| s.current == 0 && s.turn < 0.01));
        assert!(f.second_angle.abs() < 6.);
        assert_eq!(f.cities[0].day, -1);
        c.set_time(19. * 3600. + 31. * 60.);
        assert_eq!(c.frame().hour, 8);
        assert_eq!(c.frame().cities[2].day, 1);
        assert!(c.frame().cities[0].sun);
        c.set_time(-1.);
        assert_eq!(c.seconds(), 86399);
    }

    #[test]
    fn interrupt_resume_and_wrap() {
        let mut c = Clock::new(false);
        swipe(&mut c, -300.);
        ticks(&mut c, 20);
        let x = c.strip.x;
        assert!(x > 0. && x < 1.);
        c.down(640., 340.);
        assert_eq!(c.strip.x, x);
        c.drag(650., 340.);
        c.up();
        ticks(&mut c, 800);
        assert_eq!(c.strip.x, 1.);
        swipe(&mut c, -2000.);
        ticks(&mut c, 2400);
        assert!(c.quiet());
        assert_eq!(c.frame().strip, 2.);
        swipe(&mut c, -90.);
        ticks(&mut c, 800);
        assert_eq!(c.frame().strip, 0.);
        assert!(!c.quiet());
        let mut reduced = Clock::new(true);
        swipe(&mut reduced, 93.);
        reduced.step();
        assert_eq!(reduced.frame().strip, 2.);
        ticks(&mut reduced, 1500);
        assert!(reduced.quiet());
        swipe(&mut reduced, 120.);
        ticks(&mut reduced, 1500);
        assert_eq!(reduced.frame().strip, 1.);
        assert!(!reduced.quiet());
    }

    #[test]
    fn tools_cancel_and_stopwatch_across_pages() {
        let mut c = Clock::new(true);
        c.down(111., 616.);
        c.drag(211., 616.);
        c.up();
        assert!(!c.frame().world);
        tap(&mut c, 111., 616.);
        assert!(c.frame().world);
        tap(&mut c, 100., 100.);
        tap(&mut c, 1169., 616.);
        assert!(c.frame().watch);
        tap(&mut c, 640., 594.);
        ticks(&mut c, 120);
        tap(&mut c, 100., 100.);
        ticks(&mut c, 120);
        tap(&mut c, 1169., 616.);
        tap(&mut c, 640., 594.);
        assert_eq!(c.frame().digits.concat(), "00:01");
        tap(&mut c, 640., 594.);
        c.elapsed = 3600 * HZ as u64;
        ticks(&mut c, 60);
        tap(&mut c, 640., 594.);
        assert_eq!(c.frame().digits.concat(), "01:00:00");
        assert_eq!(c.frame().tens, "2");
        tap(&mut c, 1077., 610.);
        assert!(!c.frame().elapsed);
    }
}
