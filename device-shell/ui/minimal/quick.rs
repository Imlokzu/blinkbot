use super::motion::{STEP, Spring};
#[derive(Clone, Debug, PartialEq)]
pub struct QuickFrame {
    pub panel: f64,
    pub volume: f64,
    pub brightness: f64,
    pub grow_v: f64,
    pub grow_b: f64,
    pub wifi: bool,
    pub dnd: bool,
    pub pop_w: f64,
    pub pop_d: f64,
    pub eye_w: f64,
    pub eye_h: f64,
    pub gaze: f64,
    pub clock: String,
}
enum Hand {
    Sheet {
        y: f64,
        start: f64,
        open: f64,
        last: f64,
        v: f64,
        at: f64,
    },
    Toggle(usize, f64),
    Level(usize, f64, f64, f64),
}
pub struct Quick {
    calm: bool,
    panel: Spring,
    open: f64,
    level: [Spring; 2],
    target: [f64; 2],
    grow: [Spring; 2],
    pop: [Spring; 2],
    on: [bool; 2],
    look: Spring,
    gaze: f64,
    shut: Spring,
    time: f64,
    blink: f64,
    clock: String,
    hand: Option<Hand>,
}
impl Quick {
    pub fn new(calm: bool) -> Self {
        Self {
            calm,
            panel: Spring::new(0., 210., 0.96),
            open: 0.,
            level: [64., 42.].map(|v| Spring::new(v, 420., 0.86)),
            target: [64., 42.],
            grow: [Spring::new(0., 480., 0.62); 2],
            pop: [Spring::new(0., 460., 0.5); 2],
            on: [true, false],
            look: Spring::new(0., 120., 0.9),
            gaze: 0.,
            shut: Spring::new(0., 200., 0.8),
            time: 0.,
            blink: 3.,
            clock: "19:42".into(),
            hand: None,
        }
    }
    pub fn volume(&self) -> f64 {
        self.target[0]
    }
    pub fn brightness(&self) -> f64 {
        self.target[1]
    }
    pub fn light(&self) -> f64 {
        self.level[1].x
    }
    pub fn set_volume(&mut self, v: f64) {
        self.target[0] = v.round().clamp(0., 100.)
    }
    pub fn set_brightness(&mut self, v: f64) {
        self.target[1] = v.round().clamp(0., 100.)
    }
    pub fn set_clock(&mut self, s: &str) {
        if self.clock != s {
            self.clock = s.into()
        }
    }
    pub fn toggle(&mut self) {
        self.open = 1. - self.open
    }
    pub fn busy(&self) -> bool {
        self.open > 0. || self.panel.x > 0.001 || self.hand.is_some()
    }
    pub fn down(&mut self, x: f64, y: f64) {
        if self.hand.is_some() {
            return;
        }
        if self.panel.x >= 0.98 && self.open > 0. {
            for (i, cy) in [222., 405.].into_iter().enumerate() {
                if (y - cy).abs() < 81. && x > 40. && x < 1240. {
                    self.hand = Some(Hand::Level(i, x, self.target[i], 0.));
                    self.gaze = ((x - 640.) / 576.).clamp(-1., 1.);
                    return;
                }
            }
            if (515.0..664.).contains(&y) {
                self.hand = Some(Hand::Toggle(usize::from(x >= 640.), y));
                return;
            }
        }
        self.panel.jump(self.panel.x);
        self.hand = Some(Hand::Sheet {
            y,
            start: self.panel.x,
            open: self.open,
            last: y,
            v: 0.,
            at: self.time,
        })
    }
    pub fn drag(&mut self, x: f64, y: f64) {
        match self.hand.as_mut() {
            Some(Hand::Toggle(_, sy)) if *sy - y > 16. => {
                self.hand = Some(Hand::Sheet {
                    y: *sy,
                    start: 1.,
                    open: 1.,
                    last: y,
                    v: 0.,
                    at: self.time,
                })
            }
            Some(Hand::Sheet {
                y: sy,
                start,
                last,
                v,
                at,
                ..
            }) => {
                let dt = self.time - *at;
                if dt > 0.002 {
                    *v = (*v + (y - *last) / dt) * 0.5;
                    *last = y;
                    *at = self.time
                }
                self.panel.jump((*start + (y - *sy) / 720.).clamp(0., 1.))
            }
            Some(Hand::Level(i, sx, from, moved)) => {
                *moved = moved.max((x - *sx).abs());
                self.gaze = ((x - 640.) / 576.).clamp(-1., 1.);
                if *moved > 6. {
                    self.target[*i] = (*from + (x - *sx) / 11.52).round().clamp(0., 100.)
                }
            }
            _ => {}
        }
    }
    pub fn up(&mut self) {
        self.gaze = 0.;
        match self.hand.take() {
            Some(Hand::Toggle(i, _)) => {
                self.on[i] = !self.on[i];
                if !self.calm {
                    self.pop[i].jump(self.pop[i].x);
                    self.pop[i].kick(18.)
                }
            }
            Some(Hand::Sheet {
                start, open, v, at, ..
            }) => {
                let d = self.panel.x - start;
                self.open = if d.abs() < 0.01 {
                    1. - open
                } else if self.time - at <= 0.09 && v.abs() > 450. && d.abs() > 0.033 {
                    f64::from(v > 0.)
                } else if d.abs() > 0.35 {
                    f64::from(d > 0.)
                } else {
                    open
                }
            }
            Some(Hand::Level(i, x, _, m)) if m <= 6. => {
                self.target[i] = ((x - 64.) / 11.52).round().clamp(0., 100.)
            }
            _ => {}
        }
    }
    pub fn step(&mut self) {
        self.time += STEP;
        self.blink -= STEP;
        if self.blink < 0. {
            self.blink = 3.4 + 2. * (self.time * 7.).sin().abs()
        }
        if !matches!(self.hand, Some(Hand::Sheet { .. })) {
            self.panel.step(self.open, self.calm)
        }
        for i in 0..2 {
            self.level[i].step(self.target[i], self.calm);
            self.grow[i].step(
                f64::from(matches!(self.hand,Some(Hand::Level(k,..)) if k==i)),
                self.calm,
            );
            self.pop[i].step(0., self.calm);
        }
        self.look.step(self.gaze, self.calm);
        self.shut.step(f64::from(self.volume() == 0.), self.calm);
    }
    pub fn frame(&self) -> QuickFrame {
        let o = (1. - self.shut.x).clamp(0.12, 1.)
            * if !self.calm && self.blink < 0.09 {
                0.15
            } else {
                1.
            };
        QuickFrame {
            panel: self.panel.x.clamp(0., 1.),
            volume: self.level[0].x.clamp(0., 100.),
            brightness: self.level[1].x.clamp(0., 100.),
            grow_v: self.grow[0].x,
            grow_b: self.grow[1].x,
            wifi: self.on[0],
            dnd: self.on[1],
            pop_w: self.pop[0].x,
            pop_d: self.pop[1].x,
            eye_w: 26. - 7. * (o * 1.6).min(1.),
            eye_h: 41. * o,
            gaze: self.look.x * 7.,
            clock: self.clock.clone(),
        }
    }
    pub fn quiet(&self) -> bool {
        self.hand.is_none()
            && self.panel.x == self.open
            && (self.open == 0. || self.calm)
            && self
                .level
                .iter()
                .enumerate()
                .all(|(i, l)| l.x == self.target[i])
            && self.shut.x == f64::from(self.volume() == 0.)
            && self.look.x == 0.
            && self.grow.iter().chain(&self.pop).all(|s| s.x == 0.)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn tap(q: &mut Quick, x: f64, y: f64) {
        q.down(x, y);
        q.up();
        q.step()
    }
    #[test]
    fn pull_tap_drag_and_mute() {
        let mut q = Quick::new(true);
        q.down(20., 8.);
        q.drag(20., 408.);
        q.up();
        q.step();
        assert_eq!(q.frame().panel, 1.);
        tap(&mut q, 64., 222.);
        assert_eq!(q.volume(), 0.);
        assert!(q.frame().eye_h < 5.);
        q.down(600., 405.);
        q.drag(2000., 405.);
        q.up();
        q.step();
        assert_eq!(q.light(), 100.);
        tap(&mut q, 200., 590.);
        tap(&mut q, 900., 590.);
        assert!(!q.frame().wifi && q.frame().dnd);
        q.down(150., 590.);
        q.drag(150., 550.);
        q.drag(150., 100.);
        q.up();
        q.step();
        assert!(!q.busy() && q.quiet() && !q.frame().wifi);
    }
    #[test]
    fn interrupt_and_settle() {
        let mut q = Quick::new(false);
        q.toggle();
        for _ in 0..22 {
            q.step()
        }
        let p = q.frame().panel;
        q.down(20., 40.);
        q.step();
        assert_eq!(p, q.frame().panel);
        q.up();
        q.set_volume(200.);
        q.set_brightness(-20.);
        for _ in 0..600 {
            q.step()
        }
        assert_eq!(q.light(), 0.);
        assert_eq!(q.volume(), 100.);
        assert!(q.quiet())
    }
}
