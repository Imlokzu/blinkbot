#[derive(Clone, Debug, PartialEq)]
pub struct StorePage {
    pub index: i32,
    pub percent: i32,
    pub undo: bool,
    pub progress: f64,
    pub offset: f64,
    pub loose: f64,
    pub scale: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct StoreFrame {
    pub count: i32,
    pub moon: i32,
    pub inside: bool,
    pub back_pressed: bool,
    pub remove_pressed: bool,
    pub next_pressed: bool,
    pub less_pressed: bool,
    pub more_pressed: bool,
    pub waning: bool,
    pub focus: f64,
    pub spin: f64,
    pub petals: f64,
    pub action_scale: f64,
    pub play_scale: f64,
    pub shadow: String,
    pub pages: Vec<StorePage>,
    pub digits: Vec<String>,
}

use super::motion::{HZ, STEP, Spring};
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Slide,
    Next,
    Get,
    Open,
    Remove,
    Undo,
    Back,
    Toy,
    Play,
    Less,
    More,
}

struct Hand {
    id: Hit,
    x: f64,
    y: f64,
    dx: f64,
    from: f64,
    target: f64,
    angle: f64,
    turn: f64,
}

#[derive(Clone, Copy)]
struct App {
    progress: f64,
    undo: u32,
    bloom: Spring,
}

pub struct Store {
    apps: [App; 3],
    hand: Option<Hand>,
    inside: bool,
    calm: bool,
    track: Spring,
    target: f64,
    focus: Spring,
    press: Spring,
    spin: Spring,
    angle: f64,
    count: i32,
    petals: Spring,
    moon: i32,
    phase: Spring,
}

impl Store {
    pub fn new(calm: bool) -> Self {
        Self {
            apps: [App {
                progress: 0.,
                undo: 0,
                bloom: Spring::new(0., 150., 0.66),
            }; 3],
            hand: None,
            inside: false,
            calm,
            track: Spring::new(0., 178., 0.85),
            target: 0.,
            focus: Spring::new(0., 149., 0.86),
            press: Spring::new(0., 560., 0.74),
            spin: Spring::new(0.26, 21., 0.95),
            angle: 0.26,
            count: 8,
            petals: Spring::new(8., 145., 0.5),
            moon: 5,
            phase: Spring::new(5., 135., 0.8),
        }
    }

    fn selected(&self) -> usize {
        (self.target + 0.5).floor().rem_euclid(3.) as usize
    }

    pub fn down(&mut self, x: f64, y: f64) {
        use Hit::*;
        if y < 34. || (y >= 676. && (440. ..=840.).contains(&x)) {
            return;
        }
        let i = self.selected();
        let a = self.apps[i];
        let id = if self.inside {
            if x < 340. && y <= 165. {
                Back
            } else if x >= 600. {
                Toy
            } else if y >= 476. {
                if i == 0 {
                    Play
                } else if x < 250. {
                    Less
                } else {
                    More
                }
            } else {
                return;
            }
        } else if (self.track.x - self.target).abs() > 0.12 {
            Slide
        } else if (465. ..607.).contains(&y) && x < 355. {
            if a.undo > 0 {
                Undo
            } else if a.progress == 1. {
                Open
            } else if a.progress > 0. {
                return;
            } else {
                Get
            }
        } else if (465. ..607.).contains(&y) && x < 628. && a.progress == 1. {
            Remove
        } else if y >= 542. && x >= 945. {
            Next
        } else {
            Slide
        };
        self.hand = Some(Hand {
            id,
            x,
            y,
            dx: 0.,
            from: self.track.x,
            target: self.target,
            angle: (y - 343.).atan2(x - 881.),
            turn: 0.,
        });
        if id == Slide {
            self.target = self.track.x;
            self.track.jump(self.target);
        }
    }

    pub fn drag(&mut self, x: f64, y: f64) {
        let i = self.selected();
        let Some(d) = &mut self.hand else { return };
        d.dx = x - d.x;
        if !self.inside && d.dx.abs() > 54. {
            d.id = Hit::Slide;
        }
        if d.id == Hit::Slide {
            self.target = d.from - (d.dx / 1280.).clamp(-1., 1.);
            self.track.jump(self.target);
        } else if d.id == Hit::Toy && i == 0 {
            let angle = (y - 343.).atan2(x - 881.);
            let delta = angle - d.angle;
            d.turn = delta.sin().atan2(delta.cos());
            self.angle = self.spin.x + d.turn;
            self.spin.jump(self.angle);
            d.angle = angle;
        } else if d.dx.hypot(y - d.y) > 70. {
            self.hand = None;
        }
    }

    fn play(&mut self, dir: i32) {
        match self.selected() {
            0 => self.angle += dir as f64 * PI * 2.5,
            1 => self.count = (self.count + dir).clamp(0, 12),
            _ => self.moon += dir,
        }
    }

    pub fn up(&mut self) {
        use Hit::*;
        let Some(d) = self.hand.take() else { return };
        let i = self.selected();
        match d.id {
            Slide => {
                self.target = if d.dx.abs() > 103. {
                    (d.from + 0.5).floor() - d.dx.signum()
                } else {
                    d.target
                };
                if d.dx.abs() < 14. && d.x > 622. {
                    match self.selected() {
                        0 => self.angle += PI / 2.,
                        1 => {
                            self.petals.jump(self.petals.x);
                            if !self.calm {
                                self.petals.kick(18.);
                            }
                        }
                        _ => self.play(1),
                    }
                }
            }
            Next => self.target += 1.,
            Get => self.apps[i].progress = 0.001,
            Open => self.inside = true,
            Back => self.inside = false,
            Remove => {
                self.apps[i].progress = 0.;
                self.apps[i].undo = 7 * HZ;
            }
            Undo => {
                self.apps[i].undo = 0;
                self.apps[i].progress = 1.;
            }
            Toy => self.play(if d.turn < 0. { -1 } else { 1 }),
            More | Play => self.play(1),
            Less => self.play(-1),
        }
    }

    pub fn step(&mut self) {
        let selected = self.selected();
        for (i, a) in self.apps.iter_mut().enumerate() {
            if a.progress > 0. && a.progress < 1. {
                a.progress = (a.progress + STEP / 2.2).min(1.);
                if a.progress == 1. && !self.calm {
                    a.bloom.jump(a.bloom.x);
                    a.bloom.kick(5.);
                }
            }
            if a.undo > 0
                && !(i == selected && self.hand.as_ref().is_some_and(|h| h.id == Hit::Undo))
            {
                a.undo -= 1;
            }
            a.bloom.step(0., self.calm);
        }
        self.focus.step(f64::from(self.inside), self.calm);
        self.press.step(f64::from(self.hand.is_some()), self.calm);
        self.track.step(self.target, self.calm);
        self.spin.step(self.angle, self.calm);
        self.petals.step(self.count as f64, self.calm);
        self.phase.step(self.moon as f64, self.calm);
    }

    pub fn quiet(&self) -> bool {
        self.hand.is_none()
            && self.track.x == self.target
            && self.focus.x == f64::from(self.inside)
            && self.press.x == 0.
            && self.spin.x == self.angle
            && self.petals.x == self.count as f64
            && self.phase.x == self.moon as f64
            && self
                .apps
                .iter()
                .all(|a| a.undo == 0 && (a.progress == 0. || a.progress == 1.) && a.bloom.x == 0.)
    }

    pub fn frame(&self) -> StoreFrame {
        use Hit::*;
        let id = self.hand.as_ref().map(|d| d.id);
        let focus = self.focus.x.clamp(0., 1.);
        let q = self.phase.x.rem_euclid(8.);
        let light = (q * PI / 4.).cos();
        // Paint the unlit hemisphere over the craters. The two arcs meet at the poles.
        let side = i32::from(q > 4.);
        let sweep = i32::from((light < 0.) ^ (q > 4.));
        let shadow = format!(
            "M0 -192 A192 192 0 0 {side} 0 192 A{:.5} 192 0 0 {sweep} 0 -192 Z",
            light.abs() * 192.
        );
        let pressed = 1. - 0.065 * self.press.x;
        StoreFrame {
            count: self.count,
            moon: self.moon.rem_euclid(8),
            inside: self.inside,
            back_pressed: id == Some(Back),
            remove_pressed: id == Some(Remove),
            next_pressed: id == Some(Next),
            less_pressed: id == Some(Less),
            more_pressed: id == Some(More),
            waning: q > 4.,
            focus,
            spin: self.spin.x.to_degrees(),
            petals: self.petals.x.clamp(0., 12.),
            action_scale: if matches!(id, Some(Get | Open | Undo)) {
                pressed
            } else {
                1.
            },
            play_scale: if id == Some(Play) { pressed } else { 1. },
            shadow,
            digits: format!("{:02}", self.count)
                .chars()
                .map(|c| c.to_string())
                .collect(),
            pages: self
                .apps
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    let offset = ((i as f64 - self.track.x + 1.5).rem_euclid(3.) - 1.5) * 1280.;
                    let loose = if a.progress > 0. && a.progress < 1. {
                        (a.progress * PI).sin()
                    } else {
                        0.
                    } + (offset.abs() / 480.).min(1.);
                    let held = if matches!(id, Some(Slide | Toy)) {
                        0.044 * self.press.x
                    } else {
                        0.
                    };
                    StorePage {
                        index: i as i32,
                        percent: (a.progress * 100.).floor() as i32,
                        undo: a.undo > 0,
                        progress: a.progress,
                        offset,
                        loose,
                        scale: 0.93 + 0.17 * focus + 0.14 * a.bloom.x - held - 0.065 * loose,
                    }
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tap(s: &mut Store, x: f64, y: f64) {
        s.down(x, y);
        s.up();
        s.step();
    }
    fn ticks(s: &mut Store, n: u32) {
        for _ in 0..n {
            s.step();
        }
    }
    fn install(s: &mut Store) {
        tap(s, 201., 534.);
        ticks(s, 527);
        tap(s, 201., 534.);
        assert!(s.inside);
    }
    fn next(s: &mut Store) {
        tap(s, 1100., 626.);
    }
    #[test]
    fn independent_download_and_undo() {
        let mut s = Store::new(true);
        tap(&mut s, 201., 534.);
        next(&mut s);
        tap(&mut s, 201., 534.);
        ticks(&mut s, 525);
        assert_eq!(s.apps[0].progress, 1.);
        assert!(s.apps[1].progress < 1.);
        ticks(&mut s, 2);
        tap(&mut s, 481., 548.);
        s.down(201., 534.);
        ticks(&mut s, 8 * HZ);
        assert!(s.apps[1].undo > 0);
        s.up();
        assert_eq!(s.apps[1].progress, 1.);
        tap(&mut s, 481., 548.);
        next(&mut s);
        ticks(&mut s, 7 * HZ);
        assert_eq!(s.apps[1].undo, 0);
        assert!(s.quiet());
    }

    #[test]
    fn toys_direction_limits_and_wrap() {
        let mut s = Store::new(true);
        tap(&mut s, 920., 280.);
        assert!(s.spin.x > 1.5);
        install(&mut s);
        assert_eq!(s.focus.x, 1.);
        tap(&mut s, 207., 536.);
        let angle = s.angle;
        s.down(1000., 343.);
        s.drag(881., 200.);
        s.up();
        s.step();
        assert!(s.spin.x < angle);
        tap(&mut s, 80., 100.);
        next(&mut s);
        install(&mut s);
        tap(&mut s, 910., 330.);
        assert_eq!(s.count, 9);
        for _ in 0..17 {
            tap(&mut s, 372., 540.);
        }
        assert_eq!(s.petals.x, 12.);
        for _ in 0..17 {
            tap(&mut s, 138., 540.);
        }
        assert_eq!(s.petals.x, 0.);
        tap(&mut s, 80., 100.);
        next(&mut s);
        tap(&mut s, 940., 350.);
        install(&mut s);
        assert_eq!(s.moon, 6);
        for _ in 0..7 {
            tap(&mut s, 138., 540.);
        }
        assert_eq!(s.frame().moon, 7);
        tap(&mut s, 372., 540.);
        assert_eq!(s.frame().moon, 0);
        tap(&mut s, 80., 100.);
        next(&mut s);
        assert_eq!(s.selected(), 0);
    }

    #[test]
    fn swipe_from_button_regrabs_and_settles() {
        let mut s = Store::new(false);
        s.down(201., 534.);
        s.drag(60., 534.);
        s.up();
        ticks(&mut s, 24);
        let x = s.track.x;
        assert!(x > 0. && x < 1.);
        assert_eq!(s.apps[0].progress, 0.);
        s.down(380., 340.);
        assert_eq!(s.track.x, x);
        s.drag(400., 340.);
        s.up();
        ticks(&mut s, 1200);
        assert_eq!(s.track.x, 1.);
        assert!(s.quiet());
        s.down(201., 534.);
        s.drag(201., 700.);
        s.up();
        assert_eq!(s.apps[1].progress, 0.);
        tap(&mut s, 920., 320.);
        assert!(s.petals.x > 8.);
        ticks(&mut s, 1200);
        assert!(s.quiet());
    }
}
