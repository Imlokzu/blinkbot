#[derive(Clone, Debug, PartialEq)]
pub struct WeatherFrame {
    pub page: f64,
    pub sky: f64,
    pub drift: f64,
    pub fall: f64,
    pub glow: f64,
    pub evening: f64,
    pub dark: f64,
    pub mist: f64,
    pub fog: f64,
    pub storm: f64,
    pub flash: f64,
    pub sun: f64,
    pub warmth: f64,
    pub kind: i32,
    pub offline: bool,
    pub updated: String,
    pub sunset: String,
    pub hourly: i32,
    pub weekly: i32,
    pub detail: i32,
    pub prefix: String,
    pub weekday: i32,
    pub preview: i32,
    pub haze0: f64,
    pub haze1: f64,
    pub haze2: f64,
    pub columns: Vec<WeatherColumn>,
    pub glyphs: Vec<WeatherGlyph>,
    pub particles: Vec<WeatherParticle>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct WeatherColumn {
    pub panel: i32,
    pub slot: i32,
    pub kind: i32,
    pub label: String,
    pub day: i32,
    pub top: String,
    pub bottom: String,
    pub lift: f64,
    pub alpha: f64,
    pub primary: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct WeatherGlyph {
    pub symbol: String,
    pub left: f64,
    pub offset: f64,
    pub alpha: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct WeatherParticle {
    pub kind: i32,
    pub left: f64,
    pub top: f64,
    pub extent: f64,
    pub thickness: f64,
    pub alpha: f64,
}
use super::motion::{STEP, Spring};
use std::f64::consts::TAU;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Kind {
    Rain,
    Sun,
    Snow,
    Wind,
    Storm,
    Fog,
    Moon,
    Cloud,
}
use Kind::*;
#[derive(Clone, Copy)]
pub struct Period {
    pub kind: Kind,
    pub top: i32,
    pub bottom: i32, // low or probability
    pub label: i32,  // hour or weekday, Monday = 1
    pub phrase: i32, // 0..7 condition, 8..13 rain and snow changes
}
#[derive(Clone)]
pub struct Forecast {
    pub kind: Kind,
    pub temperature: i32,
    pub offline: bool,
    pub sunset: String,
    pub hours: [Period; 7],
    pub days: [Period; 7],
    pub hourly: i32,
    pub weekly: i32, // localized summary indices
}
impl Forecast {
    pub fn sample(kind: Kind) -> Self {
        let (temperature, start, hourly, temp, percent, daily, high, low) = match kind {
            Rain => (
                8,
                14,
                b"rrrrrrm",
                [8, 8, 9, 8, 7, 6, 5],
                [80, 75, 65, 55, 45, 30, 0],
                b"rcssrcc",
                [10, 9, 12, 14, 11, 9, 7],
                [4, 3, 2, 5, 6, 4, 1],
            ),
            Sun => (
                24,
                17,
                b"ssssmmm",
                [24, 23, 22, 21, 19, 18, 17],
                [0, 0, 0, 0, 0, 0, 0],
                b"sssscsc",
                [26, 25, 27, 28, 24, 24, 23],
                [15, 14, 16, 18, 15, 14, 13],
            ),
            Snow => (
                -12,
                14,
                b"nnnnncc",
                [-12, -12, -11, -10, -9, -10, -11],
                [90, 90, 85, 70, 30, 5, 5],
                b"nncscnn",
                [-9, -8, -6, -5, -5, -7, -7],
                [-16, -14, -11, -11, -9, -10, -9],
            ),
            Wind => (
                13,
                14,
                b"wwwwwcc",
                [13, 14, 14, 12, 11, 11, 10],
                [5, 10, 10, 15, 10, 5, 5],
                b"wwcscrc",
                [14, 13, 15, 16, 14, 13, 14],
                [8, 6, 7, 8, 6, 7, 9],
            ),
            Storm => (
                16,
                14,
                b"tttrrcc",
                [16, 15, 15, 14, 14, 13, 13],
                [100, 95, 90, 75, 60, 10, 5],
                b"tsscscc",
                [18, 20, 21, 19, 22, 18, 19],
                [11, 12, 12, 13, 14, 12, 11],
            ),
            Fog => (
                0,
                7,
                b"fffcsss",
                [0, 0, 1, 3, 5, 7, 8],
                [5, 5, 5, 0, 0, 0, 0],
                b"fcssccc",
                [9, 8, 10, 11, 12, 9, 8],
                [-1, 0, 1, 3, 3, 2, 0],
            ),
            Moon => (
                -3,
                21,
                b"mmmmccc",
                [-3, -4, -5, -5, -6, -6, -6],
                [0, 0, 0, 0, 5, 5, 5],
                b"sccsncc",
                [2, 0, 1, 2, 3, 1, 2],
                [-5, -7, -6, -5, -4, -3, -4],
            ),
            Cloud => (
                9, 14, b"ccccccc", [9; 7], [0; 7], b"ccccccc", [11; 7], [6; 7],
            ),
        };
        let decode = |c| match c {
            b'r' => Rain,
            b's' => Sun,
            b'n' => Snow,
            b'w' => Wind,
            b't' => Storm,
            b'f' => Fog,
            b'm' => Moon,
            _ => Cloud,
        };
        Self {
            kind,
            temperature,
            offline: false,
            sunset: if kind == Sun {
                "20:41".into()
            } else {
                String::new()
            },
            hourly: kind as i32,
            weekly: kind as i32,
            hours: std::array::from_fn(|i| {
                let k = decode(hourly[i]);
                Period {
                    kind: k,
                    top: temp[i],
                    bottom: percent[i],
                    label: (start + i as i32) % 24,
                    phrase: match kind {
                        Rain => [0, 0, 8, 9, 10, 11, 12][i],
                        Snow if i == 4 => 13,
                        _ => k as i32,
                    },
                }
            }),
            days: std::array::from_fn(|i| {
                let k = decode(daily[i]);
                Period {
                    kind: k,
                    top: high[i],
                    bottom: low[i],
                    label: if i == 0 { 0 } else { (i as i32 + 3) % 7 + 1 },
                    phrase: k as i32,
                }
            }),
        }
    }
}
struct Letter {
    slot: usize,
    c: char,
    x: Spring,
    y: Spring,
    goal: f64,
    exit: f64,
}
struct Drag {
    scrub: bool,
    x: f64,
    origin: f64,
    last: f64,
    v: f64,
}
pub struct Weather {
    forecast: Forecast,
    calm: bool,
    time: f64,
    clock: f64,
    entered: f64,
    page: Spring,
    target: f64,
    speed: f64,
    attention: Spring,
    warmth: Spring,
    lift: [Spring; 7],
    effects: [Spring; 8],
    drag: Option<Drag>,
    preview: usize,
    cursor: f64,
    letters: Vec<Letter>,
    points: [[f64; 5]; 40],
}
fn unit(x: f64) -> f64 {
    x.clamp(0., 1.)
}
fn ease(x: f64) -> f64 {
    let x = unit(x);
    x * x * (3. - 2. * x)
}
fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
impl Weather {
    pub fn new(calm: bool) -> Self {
        let mut seed = 961u64;
        let mut w = Self {
            forecast: Forecast::sample(Rain),
            calm,
            time: 0.,
            clock: 0.,
            entered: 0.,
            page: Spring::new(0., 205., 1.),
            target: 0.,
            speed: 0.,
            attention: Spring::new(0., 420., 1.),
            warmth: Spring::new(0., 110., 1.),
            lift: [Spring::new(0., 540., 0.8); 7],
            effects: std::array::from_fn(|i| Spring::new(f64::from(i == 0), 130., 1.)),
            drag: None,
            preview: 0,
            cursor: 0.,
            letters: vec![],
            points: std::array::from_fn(|_| {
                std::array::from_fn(|_| {
                    seed = seed * 16807 % 2147483647;
                    seed as f64 / 2147483647.
                })
            }),
        };
        w.reading(8, 0.);
        w
    }
    fn reading(&mut self, value: i32, dir: f64) {
        let text = format!(
            "{}{}°",
            if value > 0 {
                "+"
            } else if value < 0 {
                "−"
            } else {
                ""
            },
            value.unsigned_abs()
        );
        let width = |c: char| match c {
            '°' => 157.93,
            '+' | '−' => 220.61,
            _ => [
                261.61, 141.61, 220.61, 236.61, 249.61, 241.61, 244.61, 196.61, 244.61, 243.61,
            ][c.to_digit(10).unwrap() as usize],
        };
        let mut x = 640. - text.chars().map(width).sum::<f64>() / 2.;
        for l in &mut self.letters {
            if l.exit == 0. {
                l.exit = -dir
            }
        }
        for (i, c) in text.chars().enumerate() {
            let slot = if matches!(c, '+' | '−') {
                0
            } else {
                text.chars().count() - i
            };
            if let Some(l) = self.letters.iter_mut().find(|l| l.slot == slot && l.c == c) {
                l.goal = x;
                l.exit = 0.
            } else {
                self.letters.push(Letter {
                    slot,
                    c,
                    x: Spring::new(x, 170., 1.),
                    y: Spring::new(dir, if slot == 2 { 210. } else { 165. }, 1.),
                    goal: x,
                    exit: 0.,
                })
            }
            x += width(c)
        }
    }
    pub fn set_forecast(&mut self, f: Forecast) {
        self.up();
        self.target = 0.;
        self.page.jump(self.page.x);
        self.speed = 0.;
        if f.kind != self.forecast.kind {
            self.entered = self.time
        }
        if f.temperature != self.forecast.temperature {
            self.reading(
                f.temperature,
                if f.temperature > self.forecast.temperature {
                    1.
                } else {
                    -1.
                },
            )
        }
        self.forecast = f;
    }
    pub fn set_offline(&mut self, saved: bool) {
        let mut f = self.forecast.clone();
        f.offline = saved;
        self.set_forecast(f)
    }
    fn scrubbing(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| d.scrub)
    }
    pub fn down(&mut self, x: f64, y: f64) {
        if y < 34. || y >= 676. && (440. ..=840.).contains(&x) {
            return;
        }
        let p = self.page.x.round();
        let scrub = p > 0.
            && (self.page.x - p).abs() < 0.001
            && self.speed.abs() < 0.02
            && (64. ..=1216.).contains(&x)
            && (285. ..648.).contains(&y);
        self.drag = Some(Drag {
            scrub,
            x,
            origin: self.page.x,
            last: self.clock,
            v: 0.,
        });
        self.page.jump(self.page.x);
        self.speed = 0.;
        if scrub {
            self.preview = p as usize;
            self.cursor = ((x - 148.) / 164.).clamp(0., 6.);
            self.attention.x = self.attention.x.max(0.12)
        }
    }
    pub fn drag(&mut self, x: f64, _y: f64) {
        let Some(d) = &mut self.drag else { return };
        if d.scrub {
            self.cursor = ((x - 148.) / 164.).clamp(0., 6.);
            return;
        }
        let q = (d.origin + (d.x - x) / 1280.).clamp(0., 2.);
        let dt = self.clock - d.last;
        if dt > 0. {
            d.v = mix(d.v, (q - self.page.x) / dt, unit(dt * 22.))
        }
        self.page.jump(q);
        d.last = self.clock;
    }
    pub fn up(&mut self) {
        let Some(d) = self.drag.take() else { return };
        if d.scrub {
            return;
        }
        let v = if self.clock - d.last > 0.1 {
            0.
        } else {
            d.v.clamp(-3., 3.)
        };
        let dx = self.page.x - d.origin;
        self.target = if dx.abs() > 0.22 && v.abs() < 0.4 {
            if dx > 0. {
                self.page.x.ceil()
            } else {
                self.page.x.floor()
            }
        } else {
            (self.page.x + v * 0.14).round()
        }
        .clamp(0., 2.);
        let delta = self.target - self.page.x;
        if delta * v > 0. {
            self.speed = v.signum() * v.abs().min(delta.abs() * 9.);
            self.page.kick(self.speed)
        }
    }
    pub fn step(&mut self) {
        self.clock += STEP;
        if !self.calm {
            self.time += STEP
        }
        let scrub = self.scrubbing();
        if self.drag.is_none() || scrub {
            let old = self.page.x;
            self.page.step(self.target, self.calm);
            self.speed = (self.page.x - old) / STEP;
        }
        self.attention.step(f64::from(scrub), self.calm);
        self.warmth
            .step(f64::from(self.forecast.kind == Sun), self.calm);
        for (i, s) in self.effects.iter_mut().enumerate() {
            s.step(f64::from(i == self.forecast.kind as usize), self.calm)
        }
        for (i, s) in self.lift.iter_mut().enumerate() {
            s.step(
                f64::from(scrub && i == self.cursor.round() as usize),
                self.calm,
            )
        }
        for l in &mut self.letters {
            l.x.step(l.goal, self.calm);
            l.y.step(l.exit, self.calm)
        }
        self.letters
            .retain(|l| l.exit == 0. || (l.y.x - l.exit).abs() > 0.002);
    }
    pub fn quiet(&self) -> bool {
        self.calm
            && self.drag.is_none()
            && self.page.x == self.target
            && self.attention.x == 0.
            && self
                .letters
                .iter()
                .all(|l| l.y.x == 0. && l.x.x == l.goal && l.exit == 0.)
            && self.effects[self.forecast.kind as usize].x == 1.
    }
    pub fn frame(&self) -> WeatherFrame {
        let f = &self.forecast;
        let p = ease(self.page.x);
        let a = unit(self.attention.x);
        let rows = if self.preview == 2 { &f.days } else { &f.hours };
        let i = self.cursor.floor() as usize;
        let u = self.cursor - i as f64;
        let selected = self.cursor.round() as usize;
        let blend = |g: fn(Period) -> f64| mix(g(rows[i]), g(rows[(i + 1).min(6)]), u) * a;
        let weight = |k: Kind| {
            unit(
                self.effects[k as usize].x * (1. - p * a)
                    + p * a
                        * mix(
                            f64::from(rows[i].kind == k),
                            f64::from(rows[(i + 1).min(6)].kind == k),
                            u,
                        ),
            )
        };
        let evening = if self.preview == 1 && f.kind == Rain {
            a * ease((self.cursor - 2.) / 4.)
        } else {
            0.
        };
        let dark = weight(Moon)
            .max(evening * 0.78)
            .max(if self.preview == 1 && f.kind == Moon {
                a * p * 0.8
            } else {
                0.
            });
        let t = self.time;
        let age = t - self.entered;
        let wind = weight(Wind);
        let storm = weight(Storm);
        let flash = (age + 0.22) % 7.4;
        let rain = (1. - p) * (0.8 * self.effects[0].x + self.effects[4].x)
            + p * blend(|r| match r.kind {
                Rain | Storm => r.bottom as f64 / 100.,
                _ => 0.,
            });
        let rain = if self.preview == 2 {
            (1. - p) * (0.8 * self.effects[0].x + self.effects[4].x)
                + p * blend(|r| match r.kind {
                    Rain => 0.8,
                    Storm => 1.,
                    _ => 0.,
                })
        } else {
            rain
        };
        let snow = (1. - p) * self.effects[2].x + p * blend(|r| f64::from(r.kind == Snow));
        let mut particles = Vec::new();
        for (j, &[x, y, z, s, phase]) in self.points.iter().enumerate() {
            let j = j as f64;
            let phase = phase * TAU;
            let mut add = |kind, left, top, extent, thickness, alpha| {
                particles.push(WeatherParticle {
                    kind,
                    left,
                    top,
                    extent,
                    thickness,
                    alpha,
                })
            };
            let n = 40. * unit(rain / 0.8);
            if j < n {
                let layer = (z * 3.).floor();
                let l = layer as usize;
                let h = [98., 154., 212.][l];
                let q = (y + t * (0.58 + 0.38 * layer + 0.22 * s)) % 1.;
                let top = (720. + h) * q - h;
                add(
                    0,
                    (x * 1324. + q * 145.) % 1324. - 41.,
                    top,
                    h,
                    [2., 3.6, 5.2][l],
                    unit(n - j) * unit((635. - top) / 265.) * [0.24, 0.3, 0.36][l],
                );
            }
            if j < 32. * snow {
                let q = (y + t * (0.055 + 0.15 * z)) % 1.;
                let r = 1.5 + 4. * z * z;
                add(
                    1,
                    (1280. * x + q * 94. + 34. * (t * 0.96 + phase).sin() + 1280.) % 1280. - r,
                    q * 740. - 10. - r,
                    2. * r,
                    0.,
                    unit(32. * snow - j) * (0.4 + 0.58 * z) * unit(5. * (1. - q)),
                );
            }
            if wind > 0.001 && j < 22. {
                let q = (x + t * (0.36 + 0.5 * z)) % 1.;
                add(
                    2,
                    q * 1620. - 170.,
                    y * 560. + 29. * (6. * q + phase).sin(),
                    100. + z * 64.,
                    1. + 2. * z,
                    wind * (0.12 + 0.21 * z),
                );
            }
            if dark > 0.001
                && j < 38.
                && (1090. - 20. * p - x * 1280.).hypot(111. + 14. * p - y * 310.) >= 68.
            {
                let r = 0.8 + z * 1.5;
                add(
                    3,
                    x * 1280. - r,
                    y * 310. - r,
                    2. * r,
                    0.,
                    dark * (0.24 + 0.53 * z) * (0.9 + 0.1 * (t + phase).sin()),
                );
            }
        }
        let mut columns = vec![];
        for panel in 1..=2 {
            let week = panel == 2;
            let active = if panel == self.preview { a } else { 0. };
            for (j, r) in (if week { &f.days } else { &f.hours }).iter().enumerate() {
                let picked = active > 0.12 && selected == j;
                columns.push(WeatherColumn {
                    panel: panel as i32,
                    slot: j as i32,
                    kind: r.kind as i32,
                    label: format!("{:02}:00", r.label),
                    day: r.label,
                    top: format!("{}°", r.top),
                    bottom: format!("{}{}", r.bottom, if week { "°" } else { "%" }),
                    lift: if panel == self.preview {
                        self.lift[j].x
                    } else {
                        0.
                    },
                    alpha: if picked { 1. } else { 1. - 0.49 * active },
                    primary: if active > 0.12 { picked } else { j == 0 },
                });
            }
        }
        let haze = |i: f64| 630. + 510. * (t * 0.12 + i * 2.14).sin();
        WeatherFrame {
            page: self.page.x,
            sky: p,
            drift: 17. * (t * 0.053).sin() + 53. * wind * (t * 0.275).sin(),
            fall: 22. * ease(age / 100.) * (1. - p),
            glow: weight(Sun) * 0.095 * (1. - (age * 0.75).cos()),
            evening,
            dark,
            mist: unit(weight(Fog) + 0.27 * weight(Snow)),
            fog: weight(Fog),
            storm,
            flash: storm
                * if self.calm {
                    0.46
                } else {
                    (-6. * flash).exp() + 0.43 * (-10. * (flash - 0.32).abs()).exp()
                },
            sun: weight(Sun),
            warmth: self.warmth.x,
            kind: f.kind as i32,
            offline: f.offline,
            updated: format!("{:02}:00", f.hours[0].label),
            sunset: f.sunset.clone(),
            hourly: f.hourly,
            weekly: f.weekly,
            detail: rows[selected].phrase,
            prefix: format!("{:02}:00", rows[selected].label),
            weekday: rows[selected].label,
            preview: if a > 0.45 || self.scrubbing() {
                self.preview as i32
            } else {
                0
            },
            haze0: haze(0.),
            haze1: haze(1.),
            haze2: haze(2.),
            columns,
            particles,
            glyphs: self
                .letters
                .iter()
                .map(|l| WeatherGlyph {
                    symbol: l.c.to_string(),
                    left: l.x.x,
                    offset: l.y.x,
                    alpha: unit(1. - l.y.x.powi(2)),
                })
                .collect(),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn swipe(w: &mut Weather) {
        w.down(1100., 180.);
        w.drag(160., 180.);
        w.up();
        for _ in 0..400 {
            w.step()
        }
    }
    #[test]
    fn pages_and_scrubbing() {
        let mut w = Weather::new(true);
        assert!(w.quiet());
        swipe(&mut w);
        w.down(148., 410.);
        w.drag(1400., 410.);
        w.step();
        let f = w.frame();
        assert_eq!(f.prefix, "20:00");
        assert_eq!(f.dark, 1.);
        assert!(f.columns[6].primary);
        w.up();
        w.step();
        swipe(&mut w);
        swipe(&mut w);
        assert_eq!(w.page.x, 2.);
        w.down(148., 410.);
        w.drag(476., 400.);
        w.step();
        assert_eq!(w.frame().sun, 1.);
        w.up();
        w.step();
        assert!(w.quiet());
    }
    #[test]
    fn catch_throw_and_reverse_reading() {
        let mut w = Weather::new(false);
        w.down(950., 100.);
        w.drag(400., 100.);
        w.up();
        for _ in 0..10 {
            w.step()
        }
        let x = w.page.x;
        w.down(180., 380.);
        w.step();
        assert_eq!(w.page.x, x);
        w.up();
        w.set_forecast(Forecast::sample(Snow));
        for _ in 0..14 {
            w.step()
        }
        let glyphs = w.frame().glyphs;
        w.set_forecast(Forecast::sample(Rain));
        assert_eq!(w.frame().glyphs, glyphs);
        for _ in 0..500 {
            w.step()
        }
        assert_eq!(w.letters.len(), 3);
    }
    #[test]
    fn scenes_and_saved_time() {
        let mut w = Weather::new(true);
        for k in [Sun, Snow, Wind, Storm, Fog, Moon, Rain] {
            w.set_forecast(Forecast::sample(k));
            w.step();
            let f = w.frame();
            assert!(f.particles.len() <= 40);
            w.set_offline(true);
            w.step();
            assert!(w.frame().offline);
            assert_eq!(f.updated, w.frame().updated);
            assert!(w.quiet())
        }
    }
}
