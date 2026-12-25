use super::motion::{STEP, Spring};

const BAND: [(i32, &str); 11] = [
    (877, "Duneberry"),
    (898, "Mossline"),
    (919, "Little Comet"),
    (936, "Duskloom"),
    (954, "Kitegarden"),
    (973, "Apricot Bay"),
    (992, "Velvet Observatory"),
    (1013, "Tangerine Field"),
    (1037, "Loamlight"),
    (1056, "Flintfin"),
    (1079, "Paper Orbit"),
];
fn nearest(x: f64) -> (i32, &'static str) {
    BAND.into_iter()
        .min_by(|a, b| (a.0 as f64 - x).abs().total_cmp(&(b.0 as f64 - x).abs()))
        .unwrap()
}
fn freq(f: i32) -> String {
    format!("{}.{:01}", f / 10, f % 10)
}

#[derive(Clone, Debug, PartialEq)]
pub struct RadioBar {
    pub pos: f64,
    pub rise: f64,
    pub peak: f64,
    pub heat: f64,
    pub label: String,
    pub selected: bool,
    pub marked: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct RadioPreset {
    pub label: String,
    pub selected: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct RadioFrame {
    pub name: String,
    pub lock: f64,
    pub grip: f64,
    pub pulse: f64,
    pub push: f64,
    pub playing: bool,
    pub saved: bool,
    pub scroll: f64,
    pub digits: Vec<String>,
    pub bars: Vec<RadioBar>,
    pub presets: Vec<RadioPreset>,
}
struct Drag {
    band: bool,
    x: f64,
    at: f64,
    moved: bool,
}
pub struct Radio {
    dial: Spring,
    grip: Spring,
    pulse: Spring,
    level: Spring,
    scroll: Spring,
    push: Spring,
    tuning: f64,
    offset: f64,
    playing: bool,
    star: bool,
    button: bool,
    drag: Option<Drag>,
    calm: bool,
    presets: Vec<i32>,
    time: f64,
}
impl Radio {
    pub fn new(calm: bool) -> Self {
        Self {
            dial: Spring::new(954., 220., 0.74),
            grip: Spring::new(0., 410., 0.65),
            pulse: Spring::new(1., 380., 0.45),
            level: Spring::new(1., 140., 1.),
            scroll: Spring::new(0., 260., 0.85),
            push: Spring::new(1., 520., 0.65),
            tuning: 954.,
            offset: 0.,
            playing: true,
            star: false,
            button: false,
            drag: None,
            calm,
            presets: vec![898, 954, 1013],
            time: 0.,
        }
    }
    fn max_scroll(&self) -> f64 {
        self.presets.len().saturating_sub(5) as f64 * 178.
    }
    pub fn down(&mut self, x: f64, y: f64) {
        if y < 34. || (y > 676. && (440. ..=840.).contains(&x)) {
            return;
        }
        if y < 226. && x > 1020. {
            let f = nearest(self.dial.x).0;
            let index = match self.presets.binary_search(&f) {
                Ok(i) => {
                    self.presets.remove(i);
                    0
                }
                Err(i) => {
                    self.presets.insert(i, f);
                    i
                }
            };
            self.star = true;
            self.offset = (index.saturating_sub(2) as f64 * 178.).min(self.max_scroll());
        } else if y >= 538. {
            if x > 1030. {
                self.playing = !self.playing;
                self.button = true;
            } else if (56. ..946.).contains(&x) {
                self.drag = Some(Drag {
                    band: false,
                    x,
                    at: self.scroll.x,
                    moved: false,
                });
            }
        } else if y >= 226. {
            self.tuning = self.dial.x;
            self.dial.jump(self.tuning);
            self.drag = Some(Drag {
                band: true,
                x,
                at: self.tuning,
                moved: false,
            });
        }
    }
    pub fn drag(&mut self, x: f64, _: f64) {
        let max = self.max_scroll();
        let Some(d) = &mut self.drag else { return };
        let dx = d.x - x;
        d.moved |= dx.abs() > 6.;
        if !d.moved {
            return;
        }
        if d.band {
            self.tuning = (d.at + dx / 16.).clamp(877., 1079.);
            self.dial.jump(self.tuning);
        } else {
            self.offset = (d.at + dx).clamp(0., max);
            self.scroll.jump(self.offset);
        }
    }
    pub fn up(&mut self) {
        self.star = false;
        self.button = false;
        let Some(d) = self.drag.take() else { return };
        if d.band {
            let aim = if d.moved {
                self.dial.x
            } else {
                d.at + (d.x - 640.) / 16.
            };
            self.tuning = nearest(aim.clamp(877., 1079.)).0 as f64;
        } else {
            let index = ((d.x - 56. + self.scroll.x) / 178.).floor();
            if !d.moved && index >= 0. {
                if let Some(&f) = self.presets.get(index as usize) {
                    self.tuning = f as f64;
                    self.playing = true;
                }
            }
            self.offset = ((self.scroll.x / 178.).round() * 178.).clamp(0., self.max_scroll());
        }
    }
    pub fn step(&mut self) {
        if !self.calm && self.playing {
            self.time += STEP;
        }
        let band = self.drag.as_ref().map(|d| d.band);
        if band != Some(true) {
            self.dial.step(self.tuning, self.calm);
        }
        if band != Some(false) {
            self.scroll.step(self.offset, self.calm);
        }
        self.level.step(f64::from(self.playing), self.calm);
        self.grip.step(f64::from(band == Some(true)), self.calm);
        self.pulse
            .step(if self.star { 0.78 } else { 1. }, self.calm);
        self.push
            .step(if self.button { 0.82 } else { 1. }, self.calm);
    }
    pub fn quiet(&self) -> bool {
        (self.calm || !self.playing)
            && self.drag.is_none()
            && !self.star
            && !self.button
            && self.dial.x == self.tuning
            && self.scroll.x == self.offset
            && self.level.x == f64::from(self.playing)
            && self.grip.x == 0.
            && self.pulse.x == 1.
            && self.push.x == 1.
    }
    pub fn frame(&self) -> RadioFrame {
        let dial = self.dial.x;
        let (station, name) = nearest(dial);
        let lock = (-(station as f64 - dial).powi(2) / 13.).exp();
        let mut bars = Vec::with_capacity(73);
        for i in dial.floor() as i32 - 37..=dial.ceil() as i32 + 37 {
            let pos = 640. + (i as f64 - dial) * 16.;
            if !(64. ..=1216.).contains(&pos) {
                continue;
            }
            let f = nearest(i as f64).0;
            let peak = (-((i - f) as f64 / 4.25).powi(2)).exp();
            let focus = (-((f as f64 - dial) / 8.).powi(2)).exp();
            let beat =
                0.5 + 0.5 * (self.time * (5 + f % 3) as f64 + f as f64 + 0.49 * i as f64).sin();
            let noise = (i as f64 * 34.13 + (self.time * 18.).floor() * 3.47)
                .sin()
                .abs();
            let rise = 10.
                + ((76 + f % 41) as f64 + focus * (49. + beat * 39. * self.level.x)) * peak
                + (1. - peak) * noise * (10. + 60. * (1. - lock) * self.level.x);
            let carrier = i == f && (106. ..=1174.).contains(&pos);
            bars.push(RadioBar {
                pos,
                rise,
                peak,
                heat: focus * (0.48 + 0.52 * self.level.x),
                label: if carrier { freq(i) } else { String::new() },
                selected: focus > 0.65,
                marked: carrier && self.presets.contains(&f) && (pos - 640.).abs() > 18.,
            });
        }
        RadioFrame {
            name: name.into(),
            lock,
            grip: self.grip.x,
            pulse: self.pulse.x,
            push: self.push.x,
            playing: self.playing,
            saved: self.presets.contains(&station),
            scroll: self.scroll.x,
            digits: freq(dial.round() as i32)
                .chars()
                .map(|c| c.to_string())
                .collect(),
            bars,
            presets: self
                .presets
                .iter()
                .map(|&f| RadioPreset {
                    label: freq(f),
                    selected: f == station,
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tuning_and_presets() {
        let mut r = Radio::new(true);
        assert_eq!(r.frame().bars.len(), 73);
        r.down(1153., 128.);
        r.step();
        assert_eq!(r.pulse.x, 0.78);
        r.up();
        assert!(!r.frame().saved);
        r.down(944., 360.);
        r.up();
        r.step();
        assert_eq!(r.dial.x, 973.);
        r.down(1153., 605.);
        r.up();
        r.step();
        assert!(!r.playing && r.quiet());
        r.down(90., 610.);
        r.up();
        r.step();
        assert!(r.playing && r.dial.x == 898.);
        r.down(640., 400.);
        r.drag(9000., 400.);
        assert_eq!(r.dial.x, 877.);
        r.drag(-9000., 400.);
        r.up();
        r.step();
        assert_eq!(r.dial.x, 1079.);
        r.presets = BAND.map(|p| p.0).to_vec();
        r.down(800., 610.);
        r.drag(-800., 610.);
        r.up();
        r.step();
        assert_eq!(r.scroll.x, 1068.);
        r.down(100., 610.);
        r.drag(355., 610.);
        r.up();
        r.step();
        assert_eq!(r.scroll.x, 890.);
    }
    #[test]
    fn catch_snap_and_stop() {
        let mut r = Radio::new(false);
        r.down(944., 320.);
        r.up();
        r.step();
        let at = r.dial.x;
        assert!(at > 954. && at < 973.);
        r.down(640., 320.);
        r.step();
        assert_eq!(r.dial.x, at);
        r.up();
        r.down(1153., 605.);
        r.up();
        for _ in 0..1000 {
            r.step();
        }
        assert!(r.quiet());
    }
}
