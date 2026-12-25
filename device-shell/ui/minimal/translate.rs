#[derive(Clone, Debug, PartialEq)]
pub struct TranslateFrame {
    pub left: i32,
    pub right: i32,
    pub side: i32,
    pub pick: i32,
    pub sample: i32,
    pub listening: bool,
    pub translating: bool,
    pub flow: f64,
    pub reveal: f64,
    pub mic_left: f64,
    pub mic_right: f64,
    pub bars: Vec<f64>,
}

use super::motion::{HZ, STEP, Spring};

#[derive(PartialEq, Clone, Copy)]
enum Phase {
    Ready,
    Listening,
    Translating,
    Answer,
}

pub struct Translate {
    calm: bool,
    pair: [usize; 2],
    side: usize,
    pick: Option<usize>,
    phase: Phase,
    ticks: u32,
    sample: i32,
    mic: [Spring; 2],
    flow: Spring,
    reveal: Spring,
    bars: [Spring; 37],
    settled: bool,
}

impl Translate {
    pub fn new(calm: bool) -> Self {
        Self {
            calm,
            pair: [0, 1],
            side: 0,
            pick: None,
            phase: Phase::Ready,
            ticks: 0,
            sample: 0,
            mic: [Spring::new(0., 320., 0.65); 2],
            flow: Spring::new(0., 85., 0.86),
            reveal: Spring::new(1., 155., 0.78),
            bars: [Spring::new(0., 460., 0.66); 37],
            settled: true,
        }
    }

    pub fn down(&mut self, x: f64, y: f64) {
        if y < 34. || (y >= 676. && (440.0..=840.).contains(&x)) {
            return;
        }
        let i = usize::from(x > 640.);
        if y > 472. {
            if x < 252. || x > 1028. {
                self.pick = None;
                self.side = i;
                self.sample = self.sample % 3 + 1;
                self.phase = Phase::Listening;
                self.ticks = 0;
                self.settled = false;
            } else if x < 588. || x > 692. {
                self.pick = if self.pick == Some(i) { None } else { Some(i) };
            } else {
                self.pick = None
            }
        } else if let Some(p) = self.pick {
            if (48.0..468.).contains(&y) {
                let lang = ((y - 48.) / 140.) as usize;
                if self.pair[1 - p] == lang {
                    self.pair[1 - p] = self.pair[p]
                }
                self.pair[p] = lang;
                self.pick = None;
            }
        } else if self.live() {
            self.ticks = 2 * HZ
        }
    }
    pub fn drag(&mut self, _x: f64, _y: f64) {}
    pub fn up(&mut self) {}

    fn live(&self) -> bool {
        matches!(self.phase, Phase::Listening | Phase::Translating)
    }

    pub fn step(&mut self) {
        if self.pick.is_none() && self.live() {
            self.ticks += 1
        }
        if self.phase == Phase::Listening && self.ticks > HZ * 7 / 4 {
            self.phase = Phase::Translating;
            self.ticks = 0;
        } else if self.phase == Phase::Translating && self.ticks > HZ * 19 / 20 {
            self.phase = Phase::Answer;
            self.ticks = 0;
        }
        let listening = self.phase == Phase::Listening;
        let flow = match self.phase {
            Phase::Ready => 0,
            Phase::Listening => self.side,
            _ => 1 - self.side,
        } as f64;
        let reveal = f64::from(!self.live());
        self.flow.step(flow, self.calm);
        self.reveal.step(reveal, self.calm);
        self.settled = self.flow.x == flow && self.reveal.x == reveal;
        for (i, s) in self.mic.iter_mut().enumerate() {
            let target = f64::from(listening && self.side == i);
            s.step(target, self.calm);
            self.settled &= s.x == target;
        }
        let t = if self.calm {
            0.
        } else {
            self.ticks as f64 * STEP
        };
        for (j, s) in self.bars.iter_mut().enumerate() {
            let j = j as f64;
            let envelope = (-14. * (j / 36. - (0.18 + 0.64 * self.flow.x)).powi(2)).exp();
            let target = envelope
                * match self.phase {
                    Phase::Listening => {
                        0.51 + 0.29 * (12. * t + j * 1.83).sin() + 0.2 * (18. * t - j * 0.78).cos()
                    }
                    Phase::Translating => 0.45 + 0.1 * (j * 1.7).cos(),
                    _ => 0.,
                };
            s.step(target, self.calm);
            self.settled &= s.x == target;
        }
    }

    pub fn quiet(&self) -> bool {
        self.settled && (self.pick.is_some() || !self.live())
    }

    pub fn frame(&self) -> TranslateFrame {
        TranslateFrame {
            left: self.pair[0] as i32,
            right: self.pair[1] as i32,
            side: self.side as i32,
            pick: self.pick.map_or(-1, |i| i as i32),
            sample: self.sample,
            listening: self.phase == Phase::Listening,
            translating: self.phase == Phase::Translating,
            flow: self.flow.x.clamp(0., 1.),
            reveal: self.reveal.x.clamp(0., 1.),
            mic_left: self.mic[0].x,
            mic_right: self.mic[1].x,
            bars: self.bars.iter().map(|s| (3. + s.x * 123.).abs()).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn advance(t: &mut Translate, n: u32) {
        for _ in 0..n {
            t.step()
        }
    }
    #[test]
    fn swap_choose_and_pause() {
        let mut t = Translate::new(true);
        t.down(400., 571.);
        t.down(640., 230.);
        assert_eq!(t.pair, [1, 0]);
        t.down(910., 571.);
        t.down(640., 400.);
        assert_eq!(t.pair, [1, 2]);
        t.down(1137., 571.);
        t.step();
        assert_eq!(t.frame().mic_right, 1.);
        t.down(400., 571.);
        advance(&mut t, 720);
        assert!(t.quiet() && t.frame().listening);
        t.down(640., 571.);
        advance(&mut t, 420);
        assert!(t.frame().translating);
        assert_eq!(t.frame().flow, 0.);
        advance(&mut t, 229);
        assert!(t.quiet());
        assert_eq!(t.frame().reveal, 1.);
    }
    #[test]
    fn both_mics_interrupt_skip_and_cycle() {
        let mut t = Translate::new(false);
        t.down(1137., 571.);
        advance(&mut t, 24);
        let flow = t.frame().flow;
        assert!(flow > 0.);
        t.down(143., 571.);
        assert_eq!(flow, t.frame().flow);
        for n in [2, 3, 1] {
            assert_eq!(t.sample, n);
            t.down(640., 240.);
            t.step();
            assert!(t.frame().translating);
            t.down(640., 240.);
            t.step();
            advance(&mut t, 720);
            assert!(t.quiet());
            t.down(143., 571.);
        }
    }
}
