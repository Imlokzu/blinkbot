use super::motion::{STEP, Spring};
#[derive(Clone, Debug, PartialEq)]
pub struct StatusFrame {
    pub page: i32,
    pub alpha: f64,
    pub scale: f64,
    pub push: f64,
    pub day: f64,
    pub fill: f64,
    pub angle: f64,
    pub heat: String,
    pub rays: Vec<f64>,
    pub digits: Vec<String>,
}

fn unit(v: f64) -> f64 {
    v.clamp(0., 1.)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Boot,
    Update,
    Offline,
    Service,
    Hot,
    Night,
    Morning,
    Check,
    Ready,
    Done,
    Cool,
}
use Mode::*;
impl Mode {
    fn sky(self) -> bool {
        matches!(self, Night | Morning)
    }
}
enum Hold {
    Retry,
    Sky { base: f64, y: f64, delta: f64 },
}
pub struct Status {
    calm: bool,
    mode: Mode,
    paint: Mode,
    age: f64,
    time: f64,
    finish: f64,
    progress: f64,
    held: Option<Hold>,
    enter: Spring,
    day: Spring,
    pct: Spring,
    push: Spring,
    rays: [Spring; 15],
    rest: bool,
}

// Invert the circular segment area, so half of the update fills half of the disc.
fn waterline(p: f64) -> f64 {
    let (mut lo, mut hi) = (-1., 1.);
    for _ in 0..14 {
        let u: f64 = (lo + hi) / 2.;
        if (u.acos() - u * (1. - u * u).sqrt()) / std::f64::consts::PI > p {
            lo = u;
        } else {
            hi = u;
        }
    }
    231. * (lo + hi) / 2.
}

impl Status {
    pub fn new(calm: bool) -> Self {
        let s = Spring::new;
        Self {
            calm,
            mode: Boot,
            paint: Boot,
            age: 0.,
            time: 0.,
            finish: 0.,
            progress: 0.,
            held: None,
            enter: s(0., 140., 0.76),
            day: s(0.5, 132., 0.69),
            pct: s(0., 230., 1.),
            push: s(0., 520., 0.65),
            rays: [s(0., 180., 0.6); 15],
            rest: false,
        }
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    pub fn show(&mut self, m: Mode) {
        self.held = None;
        self.age = 0.;
        self.mode = m;
        self.finish = 0.;
        self.progress = 0.;
        self.rest = false;
        if m.sky() && self.paint.sky() {
            self.paint = m;
        }
        if m == Update && self.paint != Update {
            self.pct.jump(0.);
        }
    }
    pub fn update(&mut self, percent: f64) {
        self.show(Update);
        self.progress = percent.clamp(0., 100.);
        if self.paint != Update {
            self.pct.jump(self.progress);
        }
    }
    pub fn down(&mut self, x: f64, y: f64) {
        if self.paint != self.mode || y < 34. || (y > 676. && (440.0..=840.).contains(&x)) {
            return;
        }
        let hit = (x - 959.).hypot(y - 360.) < 308.;
        if self.mode.sky() && hit {
            self.held = Some(Hold::Sky {
                base: self.day.x,
                y,
                delta: 0.,
            });
            self.day.jump(self.day.x);
        } else if matches!(self.mode, Offline | Service)
            && (hit || x < 605. && y > 470. && y < 640.)
        {
            self.held = Some(Hold::Retry);
        }
        if self.held.is_some() {
            self.rest = false;
        }
    }
    pub fn drag(&mut self, _x: f64, y: f64) {
        if let Some(Hold::Sky {
            base,
            y: start,
            delta,
        }) = &mut self.held
        {
            *delta = *start - y;
            self.day.jump(unit(*base + *delta / 330.));
        }
    }
    pub fn up(&mut self) {
        let Some(p) = self.held.take() else { return };
        self.show(match p {
            Hold::Retry => Check,
            Hold::Sky { delta, .. } if delta.abs() < 14. => {
                if self.mode == Night {
                    Morning
                } else {
                    Night
                }
            }
            _ => {
                if self.day.x >= 0.5 {
                    Morning
                } else {
                    Night
                }
            }
        });
    }
    pub fn step(&mut self) {
        self.age += STEP;
        self.time += STEP;
        match self.mode {
            Boot if self.age > 3.25 => self.show(Ready),
            Check if self.age > 1.7 => self.show(Ready),
            Hot if self.age > 16. => self.show(Cool),
            Update => {
                if self.age > 1.1 {
                    self.progress = (self.progress + STEP * 2.8).min(100.);
                }
                if self.progress == 100. && self.pct.x > 99.975 && self.age > 1. {
                    self.finish += STEP;
                    if self.finish > 1.2 {
                        self.show(Done);
                    }
                } else {
                    self.finish = 0.;
                }
            }
            _ => (),
        }
        if self.paint != self.mode && (self.enter.x < 0.012 || self.calm) {
            self.paint = self.mode;
            if self.mode.sky() {
                self.day.jump(f64::from(self.mode == Morning));
            }
        }
        let target = f64::from(self.paint == self.mode);
        self.enter.step(target, self.calm);
        let day = if self.mode.sky() && self.held.is_none() {
            f64::from(self.mode == Morning)
        } else {
            self.day.x
        };
        if self.mode.sky() {
            self.day.step(day, self.calm);
        }
        if self.mode == Update {
            self.pct.step(self.progress, self.calm);
        }
        self.push.step(f64::from(self.held.is_some()), self.calm);
        self.rest = target == 1. && self.enter.x == 1. && self.push.x == 0. && self.day.x == day;
        for (i, s) in self.rays.iter_mut().enumerate() {
            let v = match self.mode {
                Boot => unit((self.age * 6. - i as f64) * 1.8),
                Morning => unit((self.day.x - 0.52) * 2.4),
                _ => 0.,
            };
            s.step(v, self.calm);
            self.rest &= s.x == v;
        }
    }
    pub fn quiet(&self) -> bool {
        self.rest && self.held.is_none() && !matches!(self.mode, Boot | Update | Check | Hot)
    }
    pub fn frame(&self) -> StatusFrame {
        use std::fmt::Write;
        let mut heat = String::new();
        if self.paint == Hot {
            for i in 0..5 {
                let u = if self.calm {
                    0.
                } else {
                    (self.time * 1.7 + i as f64 * 0.42).sin() * 28.
                };
                let y = 6 + i * 60;
                write!(heat, "M-270 {y}").unwrap();
                for x in [-270, -90, 90] {
                    write!(
                        heat,
                        " C{} {:0.2} {} {:0.2} {} {y}",
                        x + 65,
                        (y - 76) as f64 + u,
                        x + 115,
                        (y + 76) as f64 - u,
                        x + 180
                    )
                    .unwrap();
                }
            }
        }
        let day = unit(self.day.x);
        StatusFrame {
            page: self.paint as i32,
            day,
            heat,
            alpha: unit(self.enter.x)
                * if self.paint == Night {
                    0.64 + 0.36 * day
                } else {
                    1.
                },
            scale: (0.88 + 0.12 * self.enter.x) * (1. - 0.06 * self.push.x),
            push: self.push.x,
            fill: if self.paint == Boot {
                148. - 296. * unit(self.age / 2.6)
            } else {
                waterline(unit(self.pct.x / 100.))
            },
            angle: if self.paint == Check && !self.calm {
                (self.time * 3.).to_degrees()
            } else {
                (-0.32_f64).to_degrees()
            },
            digits: (self.pct.x.round().clamp(0., 100.) as u32)
                .to_string()
                .chars()
                .map(|c| c.to_string())
                .collect(),
            rays: self.rays.iter().map(|r| r.x).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(s: &mut Status, n: usize) {
        for _ in 0..n {
            s.step();
        }
    }
    #[test]
    fn horizon() {
        let mut s = Status::new(false);
        s.show(Night);
        run(&mut s, 600);
        assert!(s.quiet());
        s.down(960., 400.);
        s.drag(960., 230.);
        s.up();
        assert_eq!(s.mode(), Morning);
        let before = s.frame().day;
        s.down(960., 300.);
        assert_eq!(s.frame().day, before);
        s.drag(960., 1000.);
        assert_eq!(s.frame().day, 0.);
        s.up();
        assert_eq!(s.mode(), Night);
        s.down(960., 360.);
        s.up();
        run(&mut s, 800);
        assert!(s.quiet());
        assert_eq!(s.frame().day, 1.);
    }
    #[test]
    fn automatic_and_retry() {
        let mut s = Status::new(true);
        run(&mut s, 800);
        assert_eq!(s.mode(), Ready);
        for (mode, x, y) in [(Offline, 100., 550.), (Service, 960., 360.)] {
            s.show(mode);
            s.step();
            assert!(s.quiet());
            s.down(x, y);
            s.up();
            assert_eq!(s.mode(), Check);
            run(&mut s, 410);
            assert_eq!(s.mode(), Ready);
        }
        s.update(-1.);
        s.step();
        assert!(s.frame().fill > 230.);
        s.update(50.);
        s.step();
        assert!(s.frame().fill.abs() < 0.02);
        s.update(200.);
        s.step();
        assert!(s.frame().fill < -230.);
        run(&mut s, 540);
        assert_eq!(s.mode(), Done);
        s.show(Hot);
        run(&mut s, 3900);
        assert_eq!(s.mode(), Cool);
    }
}
