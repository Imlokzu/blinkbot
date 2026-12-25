use super::motion::{HZ, STEP, Spring};
use std::f64::consts::PI;
use std::fmt::Write;

const NIGHT: u32 = 7200 * HZ;
const FADE: u32 = 60 * HZ;
#[derive(Clone, Debug, PartialEq)]
pub struct SleepSound {
    pub value: f64,
    pub lift: f64,
    pub held: bool,
    pub percent: i32,
    pub main: String,
    pub detail: String,
    pub phase: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct SleepFrame {
    pub moon: f64,
    pub light: f64,
    pub ended: bool,
    pub unlimited: bool,
    pub minutes: i32,
    pub digits: Vec<String>,
    pub sounds: Vec<SleepSound>,
}
enum Hold {
    Moon {
        x: f64,
        moved: bool,
    },
    Sound {
        i: usize,
        y: f64,
        start: f64,
        relative: bool,
        moved: bool,
    },
}
pub struct Sleep {
    values: [f64; 4],
    memory: [f64; 4],
    fade: [u32; 4],
    heights: [Spring; 4],
    lifts: [Spring; 4],
    moon: Spring,
    bright: Spring,
    left: u32,
    duration: u32,
    ended: bool,
    hold: Option<Hold>,
    calm: bool,
    phase: f64,
}
impl Sleep {
    pub fn new(calm: bool) -> Self {
        let values = [0.7, 0.25, 0.45, 0.];
        Self {
            values,
            memory: [0.7, 0.25, 0.45, 0.5],
            fade: [FADE; 4],
            heights: values.map(|v| Spring::new(v, 258., 0.74)),
            lifts: [Spring::new(0., 375., 0.65); 4],
            moon: Spring::new(0.25, 300., 0.78),
            bright: Spring::new(0., 290., 1.),
            left: 1800 * HZ,
            duration: 1800 * HZ,
            ended: false,
            hold: None,
            calm,
            phase: 0.,
        }
    }
    fn set_time(&mut self, x: f64) {
        self.duration = 300 * HZ * (24. * ((x - 104.) / 750.).clamp(0., 1.)).round() as u32;
        self.left = self.duration;
        self.moon.jump(self.left as f64 / NIGHT as f64);
        self.ended = false;
    }
    pub fn down(&mut self, x: f64, y: f64) {
        if y < 34. || (y > 676. && (440. ..=840.).contains(&x)) {
            return;
        }
        if y < 174. {
            if x > 940. {
                if !self.ended {
                    self.duration = if self.duration > 0 { 0 } else { 1800 * HZ };
                }
                self.left = self.duration;
                self.ended = false;
            } else {
                self.hold = Some(Hold::Moon { x, moved: false });
                if x <= 104. || (x - 104. - 750. * self.moon.x).abs() > 15. {
                    self.set_time(x);
                }
            }
            return;
        }
        let i = ((x - 56.) / 292.).floor().clamp(0., 3.) as usize;
        if self.ended {
            self.ended = false;
            self.left = self.duration;
        }
        let start = self.heights[i].x;
        let relative = (y - (482. - 212. * start)).abs() < 87. || y > 552.;
        self.hold = Some(Hold::Sound {
            i,
            y,
            start,
            relative,
            moved: false,
        });
        if !relative {
            self.drag(x, y);
        }
    }
    pub fn drag(&mut self, x: f64, y: f64) {
        match &mut self.hold {
            Some(Hold::Moon { x: origin, moved }) => {
                if *moved || (x - *origin).abs() > 4. {
                    *moved = true;
                    self.set_time(x);
                }
            }
            Some(Hold::Sound {
                i,
                y: origin,
                start,
                relative,
                moved,
            }) => {
                if *relative && (y - *origin).abs() < 5. && !*moved {
                    return;
                }
                *moved = true;
                let v = if *relative {
                    *start + (*origin - y) / 212.
                } else {
                    (482. - y) / 212.
                };
                self.values[*i] = (v.clamp(0., 1.) * 100.).round() / 100.;
                self.heights[*i].jump(self.values[*i]);
            }
            None => {}
        }
    }
    pub fn up(&mut self) {
        if let Some(Hold::Sound { i, moved, .. }) = self.hold.take() {
            if !moved {
                self.values[i] = if self.values[i] > 0. {
                    0.
                } else {
                    self.memory[i]
                };
            }
            if self.values[i] > 0. {
                self.memory[i] = self.values[i];
            }
            self.fade[i] = if self.left > 0 {
                self.left.min(FADE)
            } else {
                FADE
            };
        }
    }
    fn held(&self, index: usize) -> bool {
        matches!(self.hold,Some(Hold::Sound{i,..}) if i==index)
    }
    fn gain(&self, index: usize) -> f64 {
        if self.ended {
            return 0.;
        }
        if self.duration == 0 || matches!(self.hold,Some(Hold::Sound{i,moved:true,..}) if i==index)
        {
            return 1.;
        }
        let t = (self.left as f64 / self.fade[index] as f64).min(1.);
        t * t * (3. - 2. * t)
    }
    pub fn step(&mut self) {
        if !self.calm {
            self.phase += STEP;
        }
        let moon = matches!(self.hold, Some(Hold::Moon { .. }));
        if !moon && self.left > 0 {
            self.left -= 1;
            self.ended = self.left == 0;
        }
        if self.duration == 0 || self.left >= FADE {
            self.fade.fill(FADE);
        }
        self.moon.step(self.left as f64 / NIGHT as f64, self.calm);
        self.bright.step(f64::from(moon), self.calm);
        for i in 0..4 {
            let target = self.values[i] * self.gain(i);
            let lift = f64::from(self.held(i));
            self.heights[i].step(target, self.calm);
            self.lifts[i].step(lift, self.calm);
        }
    }
    pub fn quiet(&self) -> bool {
        self.hold.is_none()
            && self.left == 0
            && self.moon.x == 0.
            && self.bright.x == 0.
            && (0..4).all(|i| {
                self.lifts[i].x == 0.
                    && self.heights[i].x == self.values[i] * self.gain(i)
                    && (self.calm || self.heights[i].x <= 0.005)
            })
    }
    pub fn frame(&self) -> SleepFrame {
        let sec = self.left.div_ceil(HZ);
        let digits = if sec > 0 && sec <= 60 {
            format!("{}:{:02}", sec / 60, sec % 60)
                .chars()
                .map(|c| c.to_string())
                .collect()
        } else {
            Vec::new()
        };
        let sounds = (0..4)
            .map(|i| {
                let value = self.heights[i].x.clamp(0., 1.);
                let phase = if value > 0.005 { self.phase } else { 0. };
                let (main, detail) = mark(i, value, phase);
                SleepSound {
                    value,
                    lift: self.lifts[i].x.clamp(0., 1.),
                    held: self.held(i),
                    percent: (self.values[i] * 100.).round() as i32,
                    main,
                    detail,
                    phase: (phase * 0.89).fract(),
                }
            })
            .collect();
        SleepFrame {
            moon: self.moon.x.clamp(0., 1.),
            light: self.bright.x.clamp(0., 1.),
            ended: self.ended,
            unlimited: self.duration == 0,
            minutes: sec.div_ceil(60) as i32,
            digits,
            sounds,
        }
    }
}

// Paths share a 240-unit square centred on the moving sound level.
fn mark(i: usize, v: f64, t: f64) -> (String, String) {
    let mut main = String::new();
    let mut detail = String::new();
    match i {
        1 => {
            for j in 0..3 {
                let x = 120. + [-4., 56., 20.][j] + (t * 1.35 + j as f64).sin() * 7. * v;
                let y = 84. + 36. * j as f64;
                let k = if j == 2 { 1. } else { -1. };
                let start = 40. + (t + j as f64).cos() * 10. * v + if j == 1 { 0. } else { 21. };
                let s = if j == 1 { &mut main } else { &mut detail };
                write!(s,"M{start:0.3} {y} H{x:0.3} C{:0.3} {y} {:0.3} {} {:0.3} {} Q{:0.3} {} {:0.3} {} ",
                x+35.,x+27.,y+43.*k,x+3.,y+43.*k,x-12.,y+43.*k,x-15.,y+30.*k).unwrap();
            }
        }
        2 => {
            for j in 0..3 {
                let s = if j == 0 { &mut main } else { &mut detail };
                for n in 0..=24 {
                    let x = 35. + n as f64 * 170. / 24.;
                    let y = 80. + j as f64 * 40. + (n as f64 * PI / 6. - t * 1.2).sin() * 14.;
                    write!(s, "{}{x:0.3} {y:0.3} ", if n == 0 { "M" } else { "L" }).unwrap();
                }
            }
        }
        3 => {
            let a = (t * 2.6).sin() * v * 12.;
            main = format!(
                "M{:0.3} 27 C{:0.3} 52 160 83 154 108 Q171 98 169 76 C214 128 182 200 120 200 C62 200 32 143 76 91 Q75 113 87 120 Q116 81 {:0.3} 27 Z",
                110. + a,
                144. + a,
                110. + a
            );
            detail = format!(
                "M{:0.3} 106 C114 133 63 167 116 200 C158 198 156 140 {:0.3} 106 Z",
                125. - a / 2.,
                125. - a / 2.
            );
        }
        _ => {}
    }
    (main, detail)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moon_limits_hold_replay_and_unlimited() {
        let mut s = Sleep::new(true);
        s.down(291., 99.);
        s.drag(293., 99.);
        s.step();
        assert_eq!(s.left, 1800 * HZ);
        assert_eq!(s.bright.x, 1.);
        s.drag(1500., 99.);
        assert_eq!(s.left, NIGHT);
        s.drag(135., 99.);
        assert_eq!(s.left, 300 * HZ);
        s.up();
        s.left = FADE + 1;
        s.step();
        assert_eq!(s.frame().digits, ["1", ":", "0", "0"]);
        for _ in 0..FADE {
            s.step();
        }
        assert!(s.ended && s.quiet());
        s.down(1150., 100.);
        s.up();
        assert_eq!(s.left, 300 * HZ);
        s.down(1150., 100.);
        s.up();
        s.step();
        assert!(s.quiet() && s.frame().unlimited);
        s.down(1150., 100.);
        assert_eq!(s.left, 1800 * HZ);
        s.down(100., 90.);
        s.up();
        assert_eq!(s.duration, 0);
    }
    #[test]
    fn drag_tap_memory_and_fade() {
        let mut s = Sleep::new(true);
        s.down(1078., 610.);
        s.up();
        s.step();
        assert_eq!(s.heights[3].x, 0.5);
        s.down(1078., 380.);
        s.drag(1078., 0.);
        assert_eq!(s.values[3], 1.);
        s.drag(1078., 700.);
        s.up();
        assert_eq!(s.values[3], 0.);
        s.down(202., 482.);
        s.up();
        assert_eq!(s.values[0], 0.);
        s.left = 30 * HZ;
        s.step();
        s.down(202., 610.);
        s.up();
        s.step();
        assert!(s.heights[0].x > 0.69 && s.heights[1].x < 0.125);
        assert_eq!(s.fade[1], FADE);
    }
    #[test]
    fn grab_during_spring_and_settle() {
        let mut s = Sleep::new(false);
        s.down(202., 600.);
        s.up();
        s.step();
        let before = s.heights[0].x;
        assert!(before < 0.7 && before > 0.);
        s.down(202., 330.);
        s.drag(202., 351.2);
        s.up();
        assert_eq!(s.values[0], 0.6);
        s.left = 1;
        for _ in 0..1200 {
            s.step();
        }
        assert!(s.quiet());
    }
}
