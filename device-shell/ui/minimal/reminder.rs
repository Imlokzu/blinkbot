#[derive(Clone, Debug, PartialEq)]
pub struct ReminderFrame {
    pub title: i32,
    pub pending: i32,
    pub time: String,
    pub receipt: bool,
    pub preview: bool,
    pub delay: i32,
    pub tomorrow: bool,
    pub alpha: f64,
    pub pop: f64,
    pub confirm: f64,
    pub strike: f64,
    pub grip: f64,
    pub head: f64,
    pub ring: f64,
    pub clapper: f64,
    pub undo: bool,
    pub next: bool,
    pub stops: Vec<ReminderStop>,
    pub digits: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReminderStop {
    pub cx: f64,
    pub cy: f64,
    pub angle: f64,
    pub span: f64,
    pub filled: f64,
    pub radius: f64,
    pub delay: i32,
    pub lit: bool,
    pub selected: bool,
}
use super::motion::{HZ, Spring};

const DELAYS: [i32; 6] = [0, 5, 10, 15, 30, 60];
fn stop(i: usize) -> f64 {
    344. + 158. * i as f64
}

#[derive(Clone, Copy, PartialEq)]
enum Hold {
    Push(f64),
    Done,
    Undo,
    Next,
}

#[derive(Clone, Copy)]
struct Receipt {
    title: i32,
    at: i32,
}

pub struct Reminder {
    calm: bool,
    queue: Vec<i32>,
    later: Vec<Receipt>,
    index: usize,
    now: i32,
    age: u32,
    hold: Option<Hold>,
    valid: bool,
    receipt: Option<Receipt>,
    target: f64,
    head: Spring,
    ring: Spring,
    clapper: Spring,
    grip: Spring,
    confirm: Spring,
    pop: Spring,
    strike: Spring,
}

impl Reminder {
    pub fn new(calm: bool) -> Self {
        let mut s = Self {
            calm,
            queue: vec![0],
            later: vec![],
            index: 0,
            now: 1182,
            age: 0,
            hold: None,
            valid: false,
            receipt: None,
            target: stop(0),
            head: Spring::new(stop(0), 430., 0.82),
            ring: Spring::new(0., 150., 0.31),
            clapper: Spring::new(0., 198., 0.38),
            grip: Spring::new(0., 350., 0.71),
            confirm: Spring::new(0., 210., 0.83),
            pop: Spring::new(0., 173., 0.61),
            strike: Spring::new(0., 530., 0.7),
        };
        s.arrive();
        s
    }

    pub fn reset(&mut self, count: i32, now: i32) {
        *self = Self::new(self.calm);
        self.queue = (0..count.clamp(1, 3)).collect();
        self.now = now;
    }

    fn arrive(&mut self) {
        self.receipt = None;
        self.index = 0;
        self.age = 0;
        self.target = stop(0);
        self.pop.jump(0.);
        if !self.calm {
            // Arrival replaces angular velocity without resetting either angle.
            self.ring.jump(self.ring.x);
            self.clapper.jump(self.clapper.x);
            self.ring.kick(6.);
            self.clapper.kick(-8.);
        }
    }

    pub fn advance(&mut self) {
        if self.hold.is_some() {
            return;
        }
        let Some(at) = self.later.iter().map(|r| r.at).min() else {
            return;
        };
        self.now = at;
        self.queue
            .extend(self.later.iter().filter(|r| r.at == at).map(|r| r.title));
        self.later.retain(|r| r.at > at);
        self.arrive();
    }

    fn choose(&mut self, x: f64) {
        self.target = x.clamp(stop(0), stop(5));
        let i = ((self.target - stop(0)) / 158.).round() as usize;
        if i != self.index && !self.calm {
            let direction = if i > self.index { 1. } else { -1. };
            self.clapper.kick(direction * 3.);
            self.ring.kick(direction * 1.3);
        }
        self.index = i;
    }

    pub fn down(&mut self, x: f64, y: f64) {
        if self.hold.is_some() || y < 34. || (y > 676. && (440.0..=840.).contains(&x)) {
            return;
        }
        let hold = if self.receipt.is_some() {
            if y > 540. && x < 340. {
                Hold::Undo
            } else if y > 540. && x > 880. && !self.queue.is_empty() {
                Hold::Next
            } else {
                return;
            }
        } else if !(367.0..=696.).contains(&y) || x < 44. || self.queue.is_empty() {
            return;
        } else if x < 218. {
            Hold::Done
        } else {
            Hold::Push(if (x - self.head.x).abs() < 79. {
                self.head.x - x
            } else {
                0.
            })
        };
        self.hold = Some(hold);
        self.drag(x, y);
    }

    pub fn drag(&mut self, x: f64, y: f64) {
        self.valid = match self.hold {
            Some(Hold::Push(offset)) => {
                self.choose(x + offset);
                false
            }
            Some(Hold::Done) => x < 218. && y >= 367.,
            Some(Hold::Undo) => x < 340. && y > 540.,
            Some(Hold::Next) => x > 880. && y > 540.,
            None => false,
        };
    }

    pub fn up(&mut self) {
        let Some(hold) = self.hold.take() else { return };
        let valid = std::mem::take(&mut self.valid);
        match hold {
            Hold::Push(_) if self.index == 0 => {
                self.target = stop(0);
                if !self.calm {
                    self.ring.kick(5.);
                    self.clapper.kick(-6.);
                }
                return;
            }
            Hold::Push(_) => {}
            _ if !valid => return,
            Hold::Undo => {
                if self.index != 0 {
                    self.later.pop();
                }
                self.queue.insert(0, self.receipt.unwrap().title);
                self.arrive();
                return;
            }
            Hold::Next => {
                self.arrive();
                return;
            }
            Hold::Done => self.index = 0,
        }
        let r = Receipt {
            title: self.queue.remove(0),
            at: self.now + DELAYS[self.index],
        };
        self.receipt = Some(r);
        self.age = 0;
        if self.index != 0 {
            self.later.push(r);
        }
        self.target = stop(self.index);
        if !self.calm {
            self.ring.kick(if self.index == 0 { -3. } else { 5. });
            self.clapper.kick(-7.);
        }
    }

    fn pushed(&self) -> bool {
        matches!(self.hold, Some(Hold::Push(_)))
    }

    pub fn step(&mut self) {
        if self.receipt.is_some() && self.hold.is_none() && !self.queue.is_empty() {
            self.age += 1;
            if self.age > HZ * 5 / 2 {
                self.arrive();
            }
        }
        let tilt = if self.pushed() {
            ((self.target - self.head.x) / 340.).clamp(-0.35, 0.35)
        } else {
            0.
        };
        self.head.step(self.target, self.calm);
        self.ring.step(tilt, self.calm);
        self.clapper.step(-tilt, self.calm);
        self.grip.step(f64::from(self.pushed()), self.calm);
        self.confirm
            .step(f64::from(self.receipt.is_some()), self.calm);
        self.pop.step(1., self.calm);
        self.strike.step(f64::from(self.valid), self.calm);
    }

    pub fn quiet(&self) -> bool {
        self.hold.is_none()
            && (self.receipt.is_none() || self.queue.is_empty())
            && self.head.x == self.target
            && self.ring.x == 0.
            && self.clapper.x == 0.
            && self.grip.x == 0.
            && self.confirm.x == f64::from(self.receipt.is_some())
            && self.pop.x == 1.
            && self.strike.x == 0.
    }

    pub fn frame(&self) -> ReminderFrame {
        let receipt = self.receipt.is_some();
        let delay = DELAYS[self.index];
        let at = self.receipt.map_or(self.now + delay, |r| r.at);
        let time = format!("{:02}:{:02}", at / 60 % 24, at % 60);
        let grip = self.grip.x.clamp(0., 1.);
        let y = |j: usize| 485. + 38. * (j as f64 * std::f64::consts::PI / 5.).sin() * (1. - grip);
        ReminderFrame {
            title: self.receipt.map_or_else(|| self.queue[0], |r| r.title),
            pending: self.queue.len() as i32 - i32::from(!receipt),
            digits: time.chars().map(|c| c.to_string()).collect(),
            time,
            receipt,
            preview: self.pushed() && delay > 0,
            delay,
            tomorrow: at / 1440 > self.now / 1440,
            alpha: if receipt || self.pushed() {
                1.
            } else {
                self.pop.x.clamp(0., 1.)
            },
            pop: self.pop.x,
            confirm: self.confirm.x.clamp(0., 1.),
            strike: self.strike.x.clamp(0., 1.),
            grip,
            head: self.head.x,
            ring: self.ring.x,
            clapper: self.clapper.x,
            undo: self.hold == Some(Hold::Undo),
            next: self.hold == Some(Hold::Next),
            stops: DELAYS
                .iter()
                .enumerate()
                .map(|(i, &delay)| {
                    let dy = y(i + 1) - y(i);
                    let span = if i == 5 { 0. } else { dy.hypot(158.) };
                    ReminderStop {
                        cx: stop(i),
                        cy: y(i),
                        angle: dy.atan2(158.),
                        span,
                        filled: span * ((self.head.x - stop(i)) / 158.).clamp(0., 1.),
                        radius: 12. + 10. * (1. - (stop(i) - self.head.x).abs() / 92.).max(0.),
                        delay,
                        lit: i <= self.index,
                        selected: i == self.index,
                    }
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midnight_clamps_and_undo_removes_snooze() {
        let mut s = Reminder::new(true);
        s.reset(1, 1435);
        s.down(344., 485.);
        s.drag(2000., 485.);
        s.step();
        assert!(s.frame().tomorrow && s.frame().preview);
        assert_eq!(s.frame().time, "00:55");
        s.up();
        s.step();
        assert!(s.quiet() && s.frame().receipt);
        s.down(180., 620.);
        s.up();
        s.step();
        assert!(s.later.is_empty() && s.quiet());
        s.down(344., 485.);
        s.drag(-80., 480.);
        s.up();
        s.step();
        assert!(!s.frame().receipt);
    }

    #[test]
    fn cancelled_done_next_timeout_and_equal_due_order() {
        let mut s = Reminder::new(false);
        s.reset(3, 1182);
        s.down(128., 485.);
        s.drag(300., 485.);
        s.up();
        assert!(!s.frame().receipt);
        s.down(818., 485.);
        for _ in 0..20 {
            s.step();
        }
        let moving = s.frame().head;
        s.up();
        assert_eq!(s.frame().head, moving);
        s.down(1150., 610.);
        s.up();
        for _ in 0..400 {
            s.step();
        }
        assert_eq!(s.frame().title, 1);
        s.down(818., 485.);
        s.up();
        for _ in 0..601 {
            s.step();
        }
        assert_eq!(s.frame().title, 2);
        s.down(128., 485.);
        s.up();
        s.step();
        assert_eq!(s.frame().delay, 0);
        s.advance();
        assert_eq!(s.queue, vec![0, 1]);
        for _ in 0..1200 {
            s.step();
        }
        assert!(s.quiet());
    }
}
