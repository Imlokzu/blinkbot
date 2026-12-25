//! Countdown and gesture state. Coordinates use the 1280 × 720 design canvas.
use super::motion::{HZ, Ribs, STEP, Spring};
use std::f64::consts::PI;

const N: usize = 61;
const END: f64 = (N - 1) as f64;
const MINUTE: u32 = 60 * HZ;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Pulling,
    Running,
    Paused,
    Finished,
}

pub struct Timer {
    pub phase: Phase,
    pub touched: bool,
    pub ribs: Ribs<N>,
    pub lit: Spring,
    pub face: Spring,
    pub dim: Spring,
    pub controls: Spring,
    pub grip: Spring,
    span: Spring,
    scale: f64,
    point: f64,
    selected: f64,
    remaining: u32,
    hint: u32,
    calm: bool,
}

fn fraction(x: f64, y: f64) -> f64 {
    let angle = (664.0 - y).atan2(x - 640.0);
    if angle < -PI / 2.0 {
        0.0
    } else {
        (1.0 - angle / PI).min(1.0)
    }
}

fn snap(minutes: f64) -> u32 {
    let unit = if minutes > 60.5 { 5.0 } else { 1.0 };
    ((minutes / unit).round() * unit).clamp(0.0, 180.0) as u32
}

impl Timer {
    pub fn new(calm: bool) -> Self {
        Self {
            phase: Phase::Idle,
            touched: false,
            ribs: Ribs::new(),
            lit: Spring::new(0.0, 520.0, 1.0),
            face: Spring::new(0.0, 130.0, 0.62),
            dim: Spring::new(0.0, 160.0, 1.0),
            controls: Spring::new(0.0, 220.0, 0.8),
            grip: Spring::new(0.0, 500.0, 0.7),
            span: Spring::new(60.0, 90.0, 1.0),
            scale: 60.0,
            point: 0.0,
            selected: 0.0,
            remaining: 0,
            hint: 0,
            calm,
        }
    }

    pub fn seconds(&self) -> u32 {
        if self.phase == Phase::Pulling {
            snap(self.selected) * 60
        } else {
            self.remaining.div_ceil(HZ)
        }
    }

    /// Starts the "pull me" hint from its beginning when the screen opens.
    pub fn wake(&mut self) {
        self.hint = 0;
    }

    pub fn down(&mut self, x: f64, y: f64) {
        self.touched = true;
        let radius = (x - 640.0).hypot(y - 664.0);
        if self.phase == Phase::Finished || radius <= 350.0 || radius >= 640.0 {
            return;
        }
        self.phase = Phase::Pulling;
        self.point = fraction(x, y) * END;
        self.ribs.head.jump(self.point);
        self.selected = (self.point / END * self.span.x).round();
        if self.at_end() {
            self.selected = self.span.x;
        }
    }

    fn at_end(&self) -> bool {
        self.point > 0.985 * END
    }

    pub fn drag(&mut self, x: f64, y: f64) {
        if self.phase != Phase::Pulling {
            return;
        }
        self.point = fraction(x, y) * END;
        if self.at_end() {
            self.selected = self.selected.max(self.span.x);
            return;
        }
        let minutes = (self.point / END * self.span.x).round();
        if minutes != self.selected && !self.calm {
            self.ribs.pluck(
                self.selected / self.span.x * END,
                minutes / self.span.x * END,
            );
        }
        self.selected = minutes;
    }

    pub fn up(&mut self) {
        if self.phase != Phase::Pulling {
            return;
        }
        let minutes = snap(self.selected);
        self.remaining = minutes * MINUTE;
        self.scale = minutes.div_ceil(30).max(2) as f64 * 30.0;
        self.phase = if minutes == 0 {
            Phase::Idle
        } else {
            Phase::Running
        };
        if minutes > 0 && !self.calm {
            self.ribs.release();
        }
    }

    pub fn toggle(&mut self) {
        self.phase = match self.phase {
            Phase::Running => Phase::Paused,
            Phase::Paused => Phase::Running,
            other => other,
        };
    }

    pub fn cancel(&mut self) {
        self.remaining = 0;
        self.phase = Phase::Idle;
        self.scale = 60.0;
    }

    pub fn another_minute(&mut self) {
        if self.phase == Phase::Finished {
            self.cancel();
            self.remaining = MINUTE;
            self.phase = Phase::Running;
        }
    }

    fn extend(&mut self) {
        let before = self.selected.round();
        self.selected = (self.selected.max(self.span.x) + STEP * 38.0).min(180.0);
        if !self.calm && self.selected.round() != before {
            self.ribs.lift[N - 1].kick(60.0);
        }
        self.scale = self.selected;
        self.span.jump(self.scale);
    }

    pub fn advance(&mut self, ticks: u64) {
        // A suspended desktop may wake hours later. Account for elapsed time
        // without replaying hours of invisible motion.
        let simulated = ticks.min(4 * HZ as u64);
        let skipped = ticks - simulated;
        if skipped > 0 && self.phase == Phase::Running {
            self.remaining = (self.remaining as u64).saturating_sub(skipped) as u32;
        }
        for _ in 0..simulated {
            self.step();
        }
    }

    pub fn step(&mut self) {
        let held = self.phase == Phase::Pulling;
        if held && self.at_end() {
            self.extend();
        }
        if self.phase == Phase::Running {
            self.remaining = self.remaining.saturating_sub(1);
            if self.remaining == 0 {
                self.phase = Phase::Finished;
            }
        }
        let minutes = if held {
            self.selected
        } else {
            self.remaining as f64 / MINUTE as f64
        };
        let mut target = minutes / self.span.x * END;
        if !self.touched && !self.calm {
            self.hint = (self.hint + 1) % (HZ * 9 / 2);
            if self.hint > HZ * 8 / 10 && self.hint < HZ * 17 / 10 {
                target = 7.0;
            }
        }
        if held && !self.calm {
            self.lit
                .jump(target + (self.lit.x - target) * (-STEP * 45.0).exp());
        } else {
            self.lit.step(target, self.calm);
        }
        self.span.step(self.scale, self.calm);
        self.grip.step(f64::from(held), self.calm);
        self.face
            .step(f64::from(self.phase == Phase::Finished), self.calm);
        self.dim
            .step(f64::from(self.phase == Phase::Paused), self.calm);
        self.controls
            .step(f64::from(!held && self.phase != Phase::Idle), self.calm);
        self.ribs
            .step(held.then_some(self.point), self.lit.x, self.calm);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn running() -> Timer {
        let mut timer = Timer::new(false);
        timer.down(640.0, 232.0);
        timer.up();
        timer
    }

    #[test]
    fn angle_selects_minutes_and_clamps_below_the_dial() {
        let mut t = Timer::new(false);
        t.down(640.0, 664.0);
        assert_eq!(t.phase, Phase::Idle);
        t.down(208.0, 664.0);
        for (x, y, minutes) in [
            (208., 700., 0),
            (334., 358., 15),
            (640., 232., 30),
            (946., 358., 45),
            (1072., 700., 60),
        ] {
            t.drag(x, y);
            assert_eq!(t.seconds(), minutes * 60);
        }
        t.drag(208., 664.);
        t.up();
        assert_eq!(t.phase, Phase::Idle);
    }

    #[test]
    fn release_and_display_share_the_same_snap() {
        assert_eq!(snap(12.49), 12);
        assert_eq!(snap(12.5), 13);
        assert_eq!(snap(62.49), 60);
        assert_eq!(snap(62.5), 65);
        assert_eq!(snap(179.), 180);
        let mut t = Timer::new(false);
        t.down(1072., 664.);
        t.advance(120);
        assert_eq!(t.seconds(), 80 * 60);
        t.up();
        assert_eq!((t.seconds(), t.scale), (80 * 60, 90.));
    }

    #[test]
    fn edge_extends_to_three_hours_and_stops_on_release() {
        let mut t = Timer::new(false);
        t.down(1072., 664.);
        t.advance(240);
        assert_eq!(t.seconds(), 100 * 60);
        t.advance(1200);
        assert_eq!(t.seconds(), 10800);
        t.up();
        t.advance(240);
        assert_eq!(t.seconds(), 10799);
    }

    #[test]
    fn pausing_preserves_fractional_seconds_and_cancel_resets() {
        let mut t = running();
        t.advance(130);
        t.toggle();
        t.advance(1000);
        assert_eq!(t.seconds(), 1800);
        t.toggle();
        t.advance(110);
        assert_eq!(t.seconds(), 1799);
        t.cancel();
        assert_eq!((t.phase, t.seconds()), (Phase::Idle, 0));
    }

    #[test]
    fn another_pull_replaces_the_running_timer() {
        let mut t = running();
        t.advance(240);
        t.down(208., 664.);
        t.drag(520., 250.);
        t.advance(240);
        assert_eq!(t.phase, Phase::Pulling);
        t.up();
        assert_eq!((t.phase, t.seconds()), (Phase::Running, 25 * 60));
    }

    #[test]
    fn finish_once_then_restart_or_dismiss() {
        let mut t = running();
        t.advance(1800 * 240 - 1);
        assert_eq!((t.phase, t.seconds()), (Phase::Running, 1));
        t.advance(1);
        assert_eq!((t.phase, t.seconds()), (Phase::Finished, 0));
        t.advance(240);
        assert!((t.face.x - 1.).abs() < 0.005);
        t.another_minute();
        assert_eq!((t.phase, t.seconds()), (Phase::Running, 60));
        t.advance(60 * 240);
        t.cancel();
        assert_eq!(t.phase, Phase::Idle);
    }

    #[test]
    fn reduced_motion_keeps_direct_manipulation_without_the_wave_or_hint() {
        let mut t = Timer::new(true);
        t.advance(240);
        assert_eq!(t.lit.x, 0.);
        t.down(640., 232.);
        t.advance(1);
        assert_eq!(t.ribs.lift[30].x, 46.);
        t.up();
        t.advance(1);
        assert!(t.ribs.lift.iter().all(|rib| rib.x == 0.));
    }
}
