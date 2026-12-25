//! Motion shared by the minimal screens. One tick always represents 1/240 s.
pub const HZ: u32 = 240;
pub const STEP: f64 = 1.0 / HZ as f64;

#[derive(Clone, Copy)]
pub struct Spring {
    pub x: f64,
    velocity: f64,
    stiffness: f64,
    drag: f64,
}

impl Spring {
    pub fn new(x: f64, stiffness: f64, damping_ratio: f64) -> Self {
        Self {
            x,
            velocity: 0.0,
            stiffness,
            drag: 2.0 * stiffness.sqrt() * damping_ratio,
        }
    }

    pub fn jump(&mut self, x: f64) {
        self.x = x;
        self.velocity = 0.0;
    }

    pub fn kick(&mut self, velocity: f64) {
        self.velocity += velocity;
    }

    pub fn step(&mut self, target: f64, calm: bool) {
        if calm || ((target - self.x).abs() < 1e-6 && self.velocity.abs() < 1e-5) {
            self.jump(target);
            return;
        }
        self.velocity += ((target - self.x) * self.stiffness - self.velocity * self.drag) * STEP;
        self.x += self.velocity * STEP;
    }
}

pub struct Ribs<const N: usize> {
    pub lift: [Spring; N],
    pub head: Spring,
    wave_age: f64,
}

impl<const N: usize> Ribs<N> {
    pub fn new() -> Self {
        Self {
            lift: [Spring::new(0.0, 900.0, 0.38); N],
            head: Spring::new(0.0, 1600.0, 1.0),
            wave_age: f64::INFINITY,
        }
    }

    pub fn pluck(&mut self, from: f64, to: f64) {
        let first = from.min(to).round() as usize;
        let last = from.max(to).round() as usize;
        for rib in &mut self.lift[first.min(N - 1)..=last.min(N - 1)] {
            rib.kick(150.0);
        }
    }

    pub fn release(&mut self) {
        self.wave_age = 0.0;
    }

    pub fn step(&mut self, point: Option<f64>, lit: f64, calm: bool) {
        let head = self.head.x;
        if let Some(target) = point {
            self.head.step(target, calm);
        }
        self.wave_age += STEP;
        for (i, rib) in self.lift.iter_mut().enumerate() {
            let i = i as f64;
            let mut target = 0.0;
            if point.is_some() {
                let d = (i - if calm { self.head.x } else { head }) / 2.1;
                target = 46.0 * (-d * d).exp();
            }
            if !calm && self.wave_age < 1.2 && i <= lit {
                let d = (lit - self.wave_age * 95.0 - i) / 2.0;
                target += 16.0 * (-d * d).exp();
            }
            rib.step(target, calm);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retargeting_preserves_momentum_but_calm_clears_it() {
        let mut s = Spring::new(0., 90., 1.);
        for _ in 0..8 {
            s.step(1., false);
        }
        let moving = s.x;
        s.step(0., false);
        assert!(s.x > moving);
        s.step(0., true);
        s.step(0., false);
        assert_eq!(s.x, 0.);
    }

    #[test]
    fn crossing_kicks_the_ribs_and_release_travels_back() {
        let mut ribs = Ribs::<61>::new();
        ribs.pluck(15., 10.);
        ribs.step(None, 30., false);
        assert!(ribs.lift[12].x > 0.);
        assert_eq!(ribs.lift[9].x, 0.);
        ribs.release();
        for _ in 0..12 {
            ribs.step(None, 30., false);
        }
        assert!(ribs.lift[28].x > ribs.lift[19].x);
        for _ in 0..24 {
            ribs.step(None, 30., false);
        }
        assert!(ribs.lift[19].x > ribs.lift[28].x);
    }
}
