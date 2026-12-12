//! Hand-written critically/under-damped spring (MOTION.md §3).
//!
//! Slint has no spring primitive and `animate` cannot start with the finger's
//! release velocity or be caught mid-flight, so every finger-released motion
//! (the pager, the pushed-screen back swipe) is integrated here and the
//! result is written to a Slint property once per frame.

/// Semi-implicit Euler spring. Units are whatever `pos` is in (here: px).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring1D {
    pub pos: f32,
    pub vel: f32,
    pub target: f32,
    /// Natural frequency, rad/s: 26 for drawers and the pager.
    pub omega: f32,
    /// Damping ratio: 1.0 critical (no overshoot), < 1 bounces.
    pub zeta: f32,
}

/// The pager / drawer spring from MOTION.md: omega 26, critically damped.
pub const PAGER: (f32, f32) = (26.0, 1.0);

impl Spring1D {
    pub fn new(pos: f32, (omega, zeta): (f32, f32)) -> Self {
        Self {
            pos,
            vel: 0.0,
            target: pos,
            omega,
            zeta,
        }
    }

    /// Retarget from wherever the spring is now, injecting a velocity (the
    /// finger's release speed). Mid-flight retargeting needs nothing else.
    pub fn launch(&mut self, pos: f32, vel: f32, target: f32) {
        self.pos = pos;
        self.vel = vel;
        self.target = target;
    }

    /// Advance by `dt_s` seconds (clamped to 33 ms so a stalled frame cannot
    /// explode the integration). Substeps at <= 4 ms keep stiff settings
    /// stable at 30 Hz too. Returns true while still moving.
    pub fn step(&mut self, dt_s: f32) -> bool {
        let mut left = dt_s.clamp(0.0, 0.033);
        while left > 0.0 {
            let dt = left.min(0.004);
            left -= dt;
            let disp = self.pos - self.target;
            let acc = -self.omega * self.omega * disp - 2.0 * self.zeta * self.omega * self.vel;
            self.vel += acc * dt;
            self.pos += self.vel * dt;
        }
        if (self.pos - self.target).abs() < 0.5 && self.vel.abs() < 10.0 {
            self.pos = self.target;
            self.vel = 0.0;
            return false;
        }
        true
    }

    pub fn is_settled(&self) -> bool {
        self.pos == self.target && self.vel == 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut Spring1D) -> (f32, f32, f32) {
        // Returns (seconds to settle, min pos, max pos).
        let (mut t, mut lo, mut hi) = (0.0, s.pos, s.pos);
        while s.step(1.0 / 60.0) {
            t += 1.0 / 60.0;
            lo = lo.min(s.pos);
            hi = hi.max(s.pos);
            assert!(t < 5.0, "spring never settled");
        }
        (t, lo, hi)
    }

    #[test]
    fn settles_exactly_on_target() {
        let mut s = Spring1D::new(0.0, PAGER);
        s.launch(0.0, 0.0, -800.0);
        run(&mut s);
        assert_eq!(s.pos, -800.0);
        assert!(s.is_settled());
    }

    #[test]
    fn critical_damping_does_not_overshoot() {
        let mut s = Spring1D::new(0.0, PAGER);
        s.launch(-300.0, 0.0, -800.0);
        let (_, lo, _) = run(&mut s);
        assert!(lo >= -800.5, "overshot to {lo}");
    }

    #[test]
    fn page_settle_time_matches_the_spec_feel() {
        // A 500 px settle should take a few hundred ms: comparable to the
        // 240-340 ms tokens, not a sluggish second.
        let mut s = Spring1D::new(0.0, PAGER);
        s.launch(-300.0, 0.0, -800.0);
        let (t, _, _) = run(&mut s);
        assert!((0.25..0.6).contains(&t), "settle took {t}s");
    }

    #[test]
    fn release_velocity_carries_through() {
        // A fling towards the target arrives sooner than a dead release.
        let mut a = Spring1D::new(0.0, PAGER);
        a.launch(-300.0, 0.0, -800.0);
        let mut b = a;
        b.vel = -2500.0;
        a.step(0.05);
        b.step(0.05);
        assert!(b.pos < a.pos);
    }

    #[test]
    fn underdamped_bounces() {
        let mut s = Spring1D::new(0.0, (28.0, 0.78));
        s.launch(0.0, 0.0, 100.0);
        let (_, _, hi) = run(&mut s);
        assert!(hi > 100.5);
    }

    #[test]
    fn huge_dt_is_clamped() {
        let mut s = Spring1D::new(0.0, PAGER);
        s.launch(0.0, 0.0, -800.0);
        s.step(10.0);
        assert!(s.pos.is_finite() && s.pos > -900.0);
    }
}
