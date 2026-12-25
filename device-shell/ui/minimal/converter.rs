#[derive(Clone, Debug, PartialEq)]
pub struct ConverterDigit {
    pub glyph: String,
    pub x: f64,
    pub y: f64,
    pub size: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConverterUnit {
    pub x: f64,
    pub baseline: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConverterTick {
    pub x: f64,
    pub extent: f64,
    pub alpha: f64,
    pub lower: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConverterFrame {
    pub pair: i32,
    pub tug: f64,
    pub tabs: Vec<f64>,
    pub pads: Vec<f64>,
    pub numbers: Vec<ConverterDigit>,
    pub units: Vec<ConverterUnit>,
    pub ticks: Vec<ConverterTick>,
}

use super::motion::{STEP, Spring};

const RATIOS: [f64; 4] = [1. / 0.45359237, 1. / 2.54, 1.8, 1. / 1.609344];

enum Hold {
    Pad {
        key: usize,
        delay: f64,
    },
    Ruler {
        row: usize,
        origin: f64,
        start: f64,
        dragged: bool,
    },
}

pub struct Converter {
    calm: bool,
    pair: usize,
    values: [f64; 4],
    value: Spring,
    tug: Spring,
    tabs: [Spring; 4],
    pads: [Spring; 4],
    hold: Option<Hold>,
    settled: bool,
}

impl Converter {
    pub fn new(calm: bool) -> Self {
        Self {
            calm,
            pair: 0,
            values: [5., 30.48, 20., 10.],
            value: Spring::new(5., 390., 0.81),
            tug: Spring::new(0., 290., 0.62),
            tabs: std::array::from_fn(|i| Spring::new(f64::from(i == 0), 380., 0.83)),
            pads: [Spring::new(0., 570., 0.66); 4],
            hold: None,
            settled: true,
        }
    }
    fn min(&self) -> f64 {
        if self.pair == 2 { -273.15 } else { 0. }
    }
    fn offset(&self) -> f64 {
        if self.pair == 2 { 32. } else { 0. }
    }
    fn display(&self, x: f64, row: usize) -> f64 {
        if row == 0 {
            x
        } else {
            x * RATIOS[self.pair] + self.offset()
        }
    }
    fn base(&self, x: f64, row: usize) -> f64 {
        let n = if row == 0 {
            x
        } else {
            (x - self.offset()) / RATIOS[self.pair]
        };
        n.clamp(self.min(), 999.)
    }
    fn impulse(&mut self, v: f64) {
        self.tug.jump(self.tug.x);
        self.tug.kick(v);
        self.settled = false;
    }
    fn fine(&mut self, key: usize) {
        let row = key / 2;
        let d = if key % 2 == 0 { -1. } else { 1. };
        let n = self.display(self.values[self.pair], row);
        self.values[self.pair] = self.base(n + d / 10., row);
        self.impulse(160. * d);
    }
    pub fn down(&mut self, x: f64, y: f64) {
        if y < 34. || (y >= 676. && (440.0..=840.).contains(&x)) {
            return;
        }
        self.settled = false;
        if y < 140. {
            self.pair = ((x - 56.) / 292.).floor().clamp(0., 3.) as usize;
            self.value.jump(self.values[self.pair]);
            self.impulse(320.);
            return;
        }
        let row = usize::from(y >= 392.);
        if (y - [224., 568.][row]).abs() < 86. && (x < 230. || x > 1050.) {
            let key = row * 2 + usize::from(x > 1050.);
            self.hold = Some(Hold::Pad { key, delay: 0.48 });
            self.fine(key);
        } else {
            self.hold = Some(Hold::Ruler {
                row,
                origin: x,
                start: self.display(self.value.x, row),
                dragged: false,
            });
            self.value.jump(self.value.x);
            self.values[self.pair] = self.value.x;
        }
    }
    pub fn drag(&mut self, x: f64, _y: f64) {
        if let Some(Hold::Ruler {
            row,
            origin,
            start,
            dragged,
        }) = &mut self.hold
        {
            *dragged |= (x - *origin).abs() > 5.;
            if *dragged {
                let raw = *start + (*origin - x) / 26.;
                let row = *row;
                let v = self.base(raw, row);
                self.value.jump(v);
                self.values[self.pair] = v;
            }
        }
    }
    pub fn up(&mut self) {
        if let Some(Hold::Ruler {
            row, dragged: true, ..
        }) = self.hold.take()
        {
            if self.value.x != self.min() && self.value.x != 999. {
                // Math.round breaks negative ties toward positive infinity.
                self.values[self.pair] =
                    self.base((self.display(self.value.x, row) + 0.5).floor(), row);
            }
        }
        self.settled = false;
    }
    pub fn step(&mut self) {
        if let Some(Hold::Pad { key, delay }) = &mut self.hold {
            *delay -= STEP;
            if *delay <= 0. {
                *delay = 0.098;
                let k = *key;
                self.fine(k);
            }
        }
        let tug = match self.hold {
            Some(Hold::Ruler { row: 0, .. }) => -10.,
            Some(Hold::Ruler { .. }) => 10.,
            _ => 0.,
        };
        let goal = self.values[self.pair];
        self.value.step(goal, self.calm);
        self.tug.step(tug, self.calm);
        self.settled = self.value.x == goal && self.tug.x == tug;
        for i in 0..4 {
            let tab = f64::from(i == self.pair);
            let pad = f64::from(matches!(self.hold,Some(Hold::Pad{key,..}) if key==i));
            self.tabs[i].step(tab, self.calm);
            self.pads[i].step(pad, self.calm);
            self.settled &= self.tabs[i].x == tab && self.pads[i].x == pad;
        }
    }
    pub fn quiet(&self) -> bool {
        self.settled && !matches!(self.hold, Some(Hold::Pad { .. }))
    }
    pub fn frame(&self) -> ConverterFrame {
        let moving = matches!(self.hold, Some(Hold::Ruler { dragged: true, .. }))
            || (self.value.x - self.values[self.pair]).abs() > 0.0001;
        let mut numbers = Vec::new();
        let mut units = Vec::new();
        let mut ticks = Vec::with_capacity(90);
        for row in 0..2 {
            let d = if row == 0 { -1. } else { 1. };
            let y = [224., 568.][row];
            let n = self.display(self.value.x.clamp(self.min(), 999.), row);
            let rounded = format!("{n:.3}");
            let raw = if rounded == "-0.000" {
                "0.000"
            } else {
                &rounded
            };
            let s = if moving {
                raw
            } else {
                raw.trim_end_matches('0').trim_end_matches('.')
            };
            let span = |c| if c == '.' { 0.27 } else { 0.66 };
            let spaces = s.chars().map(span).sum::<f64>();
            let size = (642. / spaces).min(146.);
            // Unit advances measured in Onest Semibold at 56 px.
            let wide = [
                [65.184, 47.992],
                [78.4, 47.04],
                [61., 61.],
                [77.672, 60.536],
            ][self.pair][row];
            let mut x = 640. - (spaces * size + wide + 22.) / 2.;
            for c in s.replace('-', "−").chars() {
                let w = span(c) * size;
                numbers.push(ConverterDigit {
                    glyph: c.to_string(),
                    x: x + w / 2.,
                    y,
                    size,
                });
                x += w;
            }
            units.push(ConverterUnit {
                x: x + 22.,
                baseline: y + size * 0.32,
            });
            let strength = (1. + d * self.tug.x * 0.022).clamp(0.72, 1.28);
            for j in -23..=23 {
                let tick = n.floor() + j as f64;
                let x = 640. + (tick - n) * 26.;
                if !(60.0..=1220.).contains(&x)
                    || tick < self.display(self.min(), row) - 1e-7
                    || tick > self.display(999., row) + 1e-7
                {
                    continue;
                }
                let major = tick % 5. == 0.;
                ticks.push(ConverterTick {
                    x,
                    extent: strength * if major { 47. } else { 17. },
                    alpha: ((584. - (640. - x).abs()) / 120.).clamp(0., 1.)
                        * if major { 1. } else { 0.52 },
                    lower: row == 1,
                });
            }
        }
        ConverterFrame {
            pair: self.pair as i32,
            tug: self.tug.x,
            numbers,
            units,
            ticks,
            tabs: self.tabs.iter().map(|s| s.x.clamp(0., 1.)).collect(),
            pads: self.pads.iter().map(|s| s.x).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn advance(c: &mut Converter, n: u32) {
        for _ in 0..n {
            c.step()
        }
    }
    #[test]
    fn drag_either_ruler_snap_and_remember() {
        let mut c = Converter::new(true);
        c.down(494., 80.);
        c.up();
        c.step();
        assert_eq!(c.frame().tabs[1], 1.);
        c.down(640., 568.);
        c.drag(636., 568.);
        assert_eq!(c.value.x, 30.48);
        c.drag(609., 568.);
        c.step();
        assert_eq!(c.frame().tug, 10.);
        assert_eq!(
            c.frame().numbers.iter().filter(|n| n.glyph == ".").count(),
            2
        );
        c.up();
        c.step();
        assert_eq!(c.value.x, 13. * 2.54);
        c.down(640., 224.);
        c.drag(666., 224.);
        c.up();
        c.step();
        assert_eq!(c.value.x, 32.);
        c.down(1078., 80.);
        assert_eq!(c.value.x, 10.);
        c.down(494., 80.);
        assert_eq!(c.value.x, 32.);
    }
    #[test]
    fn temperature_limits_and_both_fine_controls() {
        let mut c = Converter::new(true);
        c.down(786., 80.);
        c.down(640., 568.);
        c.drag(50000., 568.);
        c.up();
        c.step();
        assert_eq!(c.value.x, -273.15);
        c.down(640., 224.);
        c.drag(-50000., 224.);
        c.up();
        c.step();
        assert_eq!(c.value.x, 999.);
        c.down(139., 224.);
        advance(&mut c, 140);
        assert!(!c.quiet());
        c.up();
        c.step();
        assert!((c.value.x - 998.7).abs() < 1e-8);
        let before = c.display(c.value.x, 1);
        c.down(1141., 568.);
        c.up();
        c.step();
        assert!((c.display(c.value.x, 1) - before - 0.1).abs() < 1e-8);
    }
    #[test]
    fn interrupt_fine_motion() {
        let mut c = Converter::new(false);
        c.down(1141., 224.);
        c.up();
        advance(&mut c, 10);
        let x = c.value.x;
        assert!(x > 5. && x < 5.1);
        c.down(640., 224.);
        advance(&mut c, 10);
        assert_eq!(c.value.x, x);
        c.up();
        advance(&mut c, 720);
        assert!(c.quiet());
    }
}
