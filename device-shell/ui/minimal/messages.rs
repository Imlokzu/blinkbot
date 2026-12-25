use super::motion::{STEP, Spring};
#[derive(Clone, Debug, PartialEq)]
pub struct MessagesFrame {
    pub open: f64,
    pub badge: f64,
    pub alpha: f64,
    pub dy: f64,
    pub pull: f64,
    pub lean: f64,
    pub travel: f64,
    pub reveal: f64,
    pub offset: f64,
    pub cy: f64,
    pub size: f64,
    pub waiting: f64,
    pub hint: f64,
    pub button: f64,
    pub item: i32,
    pub second: i32,
    pub third: i32,
    pub stage: i32,
    pub pressed: i32,
    pub running: bool,
    pub tail: String,
    pub digits: Vec<String>,
    pub extra: Vec<String>,
}

fn unit(v: f64) -> f64 {
    v.clamp(0., 1.)
}

use std::collections::VecDeque;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Item {
    Lea,
    Timer,
    Doorbell,
    Alexandra,
    Minute,
}
use Item::*;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Notice,
    Reply,
    Call,
    Sent,
    Added,
    Ended,
}
use Stage::*;
#[derive(Clone, Copy, PartialEq)]
enum Key {
    Pull,
    Left,
    Right,
    Run,
    Reset,
    End,
}
use Key::*;
struct Press {
    key: Key,
    x: f64,
    y: f64,
    base: f64,
    dx: f64,
    dy: f64,
    travel: f64,
    off: bool,
}
pub struct Messages {
    calm: bool,
    night: bool,
    visible: bool,
    choices: bool,
    delayed: bool,
    running: bool,
    rest: bool,
    queue: VecDeque<Item>,
    stage: Stage,
    press: Option<Press>,
    age: f64,
    watch: f64,
    extra: f64,
    exit: f64,
    initial: f64,
    hint: f64,
    target: f64,
    open: Spring,
    badge: Spring,
    land: Spring,
    tug: Spring,
    squeeze: Spring,
    button: Spring,
    words: Spring,
    waiting: Spring,
}
fn work(x: f64, y: f64) -> Option<Key> {
    ((y - 598.).abs() <= 65. && (x - 640.).abs() <= 300.).then_some(if x < 640. {
        Run
    } else {
        Reset
    })
}
fn side(x: f64, y: f64) -> Key {
    if (y - 454.).abs() > 85. || (x - 640.).abs() <= 265. {
        Pull
    } else if x < 640. {
        Left
    } else {
        Right
    }
}
fn end(x: f64, y: f64) -> bool {
    (x - 640.).abs() < 185. && (y - 454.).abs() < 85.
}

impl Messages {
    pub fn new(calm: bool) -> Self {
        let s = Spring::new;
        Self {
            calm,
            night: false,
            visible: false,
            choices: false,
            delayed: false,
            running: true,
            rest: false,
            queue: VecDeque::new(),
            stage: Notice,
            press: None,
            age: 0.,
            watch: 42.2,
            extra: 0.,
            exit: 0.,
            initial: 1.15,
            hint: 0.,
            target: 0.,
            open: s(0., 200., 0.88),
            badge: s(0., 240., 0.85),
            land: s(1., 255., 0.68),
            tug: s(0., 545., 0.72),
            squeeze: s(0., 650., 0.75),
            button: s(0., 490., 0.72),
            words: s(0., 640., 0.9),
            waiting: s(0., 280., 0.86),
        }
    }
    pub fn stage(&self) -> Stage {
        self.stage
    }
    pub fn expand(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        self.visible = true;
        self.age = 0.;
        self.delayed = false;
        self.rest = false;
        self.hint = if self.calm || self.night { 0. } else { 0.68 };
    }
    pub fn arrive(&mut self, item: Item) {
        self.initial = 0.;
        self.rest = false;
        self.queue.push_back(item);
        if !self.visible && !self.night {
            if self.press.is_some() {
                self.delayed = true;
            } else {
                self.expand();
            }
        }
    }
    pub fn set_night(&mut self, night: bool) {
        self.night = night;
        self.rest = false;
        if night {
            self.initial = 0.;
            self.hint = 0.;
            self.delayed = false;
            if self.stage == Notice && self.press.is_none() && self.exit == 0. {
                self.visible = false;
                self.choices = false;
                self.target = 0.;
            }
        } else if !self.visible {
            self.expand();
        }
    }
    pub fn clear(&mut self) {
        self.queue.clear();
        self.initial = 0.;
        self.extra = 0.;
        self.exit = 0.;
        self.hint = 0.;
        self.visible = false;
        self.choices = false;
        self.delayed = false;
        self.stage = Notice;
        self.press = None;
        self.land.jump(1.);
        self.tug.jump(0.);
        self.target = 0.;
        self.words.jump(0.);
        self.rest = false;
    }
    fn feedback(&self) -> bool {
        matches!(self.stage, Sent | Added | Ended)
    }
    fn finish(&mut self, stage: Stage) {
        self.stage = stage;
        self.age = 0.;
        self.rest = false;
    }
    fn remove(&mut self) {
        self.queue.pop_front();
        self.stage = Notice;
        self.age = 0.;
        self.choices = false;
        self.visible = !self.queue.is_empty() && !self.night;
        if self.visible {
            self.land.jump(0.);
        }
    }
    pub fn resolve(&mut self, accept: bool) {
        if !self.visible || self.exit != 0. || self.feedback() {
            return;
        }
        self.hint = 0.;
        self.rest = false;
        self.press = None;
        if self.stage == Call {
            self.finish(Ended);
            return;
        }
        self.exit = if accept { 1. } else { -1. };
        self.target = 690. * self.exit;
    }
    fn settled(&mut self) {
        let right = self.exit > 0.;
        self.exit = 0.;
        self.target = 0.;
        self.tug.jump(0.);
        self.words.jump(0.);
        if !right {
            self.remove();
            return;
        }
        if self.stage == Reply {
            self.finish(Sent);
            return;
        }
        match self.queue[0] {
            Timer | Minute => {
                self.extra = 60.;
                self.finish(Added);
            }
            item => {
                self.stage = if item == Doorbell { Call } else { Reply };
                self.age = 0.;
                self.land.jump(0.);
            }
        }
    }
    pub fn down(&mut self, x: f64, y: f64) {
        if self.press.is_some() || self.exit != 0. || self.feedback() || y < 34. {
            return;
        }
        let key = if self.visible {
            if self.stage == Call {
                if !end(x, y) {
                    return;
                }
                End
            } else {
                if y > 565. {
                    return;
                }
                self.hint = 0.;
                self.target = self.tug.x;
                self.tug.jump(self.target);
                if self.choices { side(x, y) } else { Pull }
            }
        } else {
            if !self.queue.is_empty() && y <= 163. && (x - 640.).abs() < 190. {
                self.expand();
                return;
            }
            if self.open.x > 0.1 {
                return;
            }
            let Some(key) = work(x, y) else { return };
            key
        };
        self.press = Some(Press {
            key,
            x,
            y,
            base: self.tug.x,
            dx: 0.,
            dy: 0.,
            travel: 0.,
            off: false,
        });
        self.rest = false;
    }
    pub fn drag(&mut self, x: f64, y: f64) {
        let Some(p) = &mut self.press else { return };
        p.dx = x - p.x;
        p.dy = y - p.y;
        p.travel = p.travel.max(p.dx.hypot(p.dy));
        p.off = match p.key {
            End => !end(x, y),
            Run | Reset => work(x, y) != Some(p.key),
            Left | Right => side(x, y) != p.key,
            Pull => {
                let d = p.base + p.dx;
                let k = d.abs() - 134.;
                self.target = if k < 0. {
                    d
                } else {
                    d.signum() * (134. + 66. * (k / 66.).tanh())
                };
                self.tug.jump(self.target);
                false
            }
        };
    }
    pub fn up(&mut self) {
        let Some(p) = self.press.take() else { return };
        self.rest = false;
        match p.key {
            End | Run | Reset => {
                if !p.off {
                    match p.key {
                        End => self.finish(Ended),
                        Run => self.running = !self.running,
                        _ => {
                            self.watch = 0.;
                            self.running = false;
                        }
                    }
                }
                if self.delayed && !self.night {
                    self.expand();
                }
            }
            _ => {
                self.age = 0.;
                self.target = 0.;
                if p.key != Pull {
                    if !p.off {
                        self.resolve(p.key == Right);
                    }
                } else if p.travel < 18. {
                    self.choices = !self.choices;
                } else if p.dx.abs() >= 134. && p.dx.abs() > p.dy.abs() {
                    self.choices = false;
                    self.resolve(p.dx > 0.);
                }
            }
        }
    }
    pub fn step(&mut self) {
        if self.running {
            self.watch = (self.watch + STEP) % 3600.;
        }
        if self.initial > 0. {
            self.initial -= STEP;
            if self.initial <= 0. {
                self.arrive(Lea);
            }
        }
        if self.extra > 0. {
            self.extra -= STEP;
            if self.extra <= 0. {
                self.arrive(Minute);
            }
        }
        if self.visible && self.press.is_none() && self.exit == 0. {
            self.age += STEP;
            if self.feedback() && self.age > 1.15 {
                self.remove();
            } else if self.stage == Notice && self.age > if self.choices { 8. } else { 4.6 } {
                self.visible = false;
                self.choices = false;
            }
        }
        if self.exit != 0. && self.tug.x.abs() > 570. {
            self.settled();
        }
        if self.hint > 0. {
            self.hint = (self.hint - STEP).max(0.);
            self.target = if self.hint > 0.46 {
                0.
            } else if self.hint > 0.31 {
                -50.
            } else if self.hint > 0.15 {
                58.
            } else {
                0.
            };
        }
        let reveal = self.visible
            && self.exit == 0.
            && self.stage != Call
            && !self.feedback()
            && (self.choices || self.press.as_ref().is_some_and(|p| p.dx.abs() > 7.));
        let squeeze = self.press.as_ref().is_some_and(|p| p.key == Pull);
        let button = self.press.as_ref().is_some_and(|p| p.key != Pull && !p.off);
        self.rest = true;
        for (s, v) in [
            (&mut self.open, f64::from(self.visible)),
            (
                &mut self.badge,
                f64::from(!self.queue.is_empty() && !self.visible),
            ),
            (&mut self.land, 1.),
            (&mut self.tug, self.target),
            (&mut self.squeeze, f64::from(squeeze)),
            (&mut self.button, f64::from(button)),
            (&mut self.words, f64::from(reveal)),
            (&mut self.waiting, f64::from(self.queue.len() > 1)),
        ] {
            s.step(v, self.calm);
            self.rest &= s.x == v;
        }
    }
    pub fn quiet(&self) -> bool {
        self.rest
            && !self.running
            && self.initial <= 0.
            && self.extra <= 0.
            && self.exit == 0.
            && self.press.is_none()
            && (!self.visible || matches!(self.stage, Reply | Call))
    }
    pub fn frame(&self) -> MessagesFrame {
        let open = unit(self.open.x);
        let pull = self.tug.x;
        let lean = (pull / 200.).clamp(-1., 1.);
        let travel = unit((545. - pull.abs()) / 200.);
        let alpha = unit((open - 0.88) / 0.12) * travel * unit(self.land.x);
        let reveal = unit(self.words.x);
        let waiting = unit(self.waiting.x)
            * (1. - reveal)
            * unit((self.land.x - 0.65) / 0.35)
            * if self.hint > 0. {
                1.
            } else {
                1. - unit(pull.abs() / 95.)
            };
        let count = self.queue.len().saturating_sub(1).min(2);
        let offset = if self.stage == Call || self.feedback() {
            0.
        } else {
            count as f64 * (28. + 8. * open) * waiting
        };
        let id = |i: usize| self.queue.get(i).map_or(-1, |q| *q as i32);
        let seconds = self.watch as u32;
        let glyphs = |s: String| s.chars().map(|c| c.to_string()).collect();
        MessagesFrame {
            open,
            alpha,
            dy: (self.land.x - 1.) * 32.,
            pull,
            lean,
            travel,
            reveal,
            offset,
            cy: 102. + 352. * open,
            badge: unit(open + unit(self.badge.x) * if self.night { 0.56 } else { 1. }),
            size: (0.45 + 0.68 * open) * (0.42 + 0.58 * self.land.x) * (1. - 0.1 * self.squeeze.x),
            waiting,
            hint: if self.hint > 0. { pull } else { 0. },
            button: self.button.x,
            item: id(0),
            second: id(1),
            third: id(2),
            stage: self.stage as i32,
            pressed: self.press.as_ref().map_or(-1, |p| p.key as i32),
            running: self.running,
            tail: format!(
                "M-46 32 Q-40 57 {} 75 Q{} 70 10 36 Z",
                -55. - 50. * lean,
                -17. - 20. * lean
            ),
            digits: glyphs(format!("{:02}:{:02}", seconds / 60, seconds % 60)),
            extra: if self.extra > 0. {
                glyphs(format!("{:02}", self.extra.ceil() as u32))
            } else {
                vec![]
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(m: &mut Messages, n: usize) {
        for _ in 0..n {
            m.step();
        }
    }
    fn tap(m: &mut Messages, x: f64, y: f64) {
        m.down(x, y);
        m.up();
        run(m, 90);
    }
    fn swipe(m: &mut Messages, x: f64) {
        m.down(640., 454.);
        m.drag(x, 454.);
        m.up();
        run(m, 100);
    }
    #[test]
    fn deferred_and_reply() {
        let mut m = Messages::new(false);
        run(&mut m, 192);
        m.down(485., 598.);
        run(&mut m, 156);
        assert!(!m.visible);
        m.drag(300., 400.);
        m.up();
        run(&mut m, 240);
        assert!(m.visible && m.running);
        swipe(&mut m, 760.);
        assert_eq!(m.stage(), Notice);
        tap(&mut m, 640., 454.);
        tap(&mut m, 196., 454.);
        assert!(m.queue.is_empty());
        m.arrive(Alexandra);
        run(&mut m, 240);
        swipe(&mut m, 870.);
        assert_eq!(m.stage(), Reply);
        tap(&mut m, 640., 454.);
        tap(&mut m, 1084., 454.);
        assert_eq!(m.stage(), Sent);
        run(&mut m, 310);
        assert!(m.queue.is_empty());
    }
    #[test]
    fn timer_and_call() {
        let mut m = Messages::new(true);
        m.arrive(Timer);
        m.arrive(Doorbell);
        m.step();
        assert_eq!(m.frame().open, 1.);
        tap(&mut m, 640., 454.);
        tap(&mut m, 1084., 454.);
        assert_eq!(m.stage(), Added);
        run(&mut m, 300);
        swipe(&mut m, 950.);
        assert_eq!(m.stage(), Call);
        tap(&mut m, 640., 454.);
        assert_eq!(m.stage(), Ended);
        run(&mut m, 14400);
        assert_eq!(m.queue.front(), Some(&Minute));
    }
    #[test]
    fn night_queue_and_stopwatch() {
        let mut m = Messages::new(true);
        m.set_night(true);
        for item in [Lea, Timer, Doorbell] {
            m.arrive(item);
        }
        m.step();
        assert_eq!(m.frame().badge, 0.56);
        assert!(!m.visible);
        tap(&mut m, 640., 102.);
        swipe(&mut m, 320.);
        assert!(!m.visible);
        assert_eq!(m.queue.len(), 2);
        m.set_night(false);
        assert!(m.visible);
        m.clear();
        m.step();
        tap(&mut m, 485., 598.);
        assert!(m.quiet());
        tap(&mut m, 485., 598.);
        assert!(m.running);
        tap(&mut m, 795., 598.);
        assert!(m.quiet());
        assert_eq!(m.watch, 0.);
    }
    #[test]
    fn pull_interrupt_and_timeout() {
        let mut m = Messages::new(false);
        m.arrive(Lea);
        run(&mut m, 240);
        m.down(640., 454.);
        m.drag(1250., 454.);
        assert!(m.tug.x <= 200.);
        m.drag(740., 454.);
        m.up();
        run(&mut m, 4);
        let before = m.tug.x;
        m.down(640., 454.);
        m.drag(640., 454.);
        assert_eq!(m.tug.x, before);
        m.up();
        run(&mut m, 2000);
        assert!(!m.visible);
        assert_eq!(m.queue.len(), 1);
    }
}
