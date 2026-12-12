//! Pointer recogniser: tap vs. drag, axis lock, release velocity.
//!
//! Pure and clock-free (timestamps come in with the events) so it is unit
//! tested here and behaves the same on the Mac (winit mouse) and the Pi
//! (libinput touch). What a drag *means* is decided by `nav.rs`.

/// Movement before a press stops being a tap.
pub const TAP_SLOP: f32 = 8.0;
/// A press held longer than this is not a tap...
pub const TAP_MAX_S: f64 = 0.6;
/// ...and one held at least this long that never moved is a long press
/// (the launcher's edit mode, `ui/screens/home.slint`). The same 600 ms, so
/// a press is one of three things and never two at once.
pub const LONG_PRESS_S: f64 = 0.6;
/// |dx| > AXIS_LOCK * |dy| locks horizontal (and vice versa for vertical).
pub const AXIS_LOCK: f32 = 1.30;
/// Velocity: the last N samples, none older than the window (MOTION §3).
pub const VEL_SAMPLES: usize = 5;
pub const VEL_WINDOW_S: f64 = 0.080;
/// Release speeds below this are hand tremor, not a fling.
pub const VEL_NOISE: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev {
    Down(f32, f32, f64),
    Move(f32, f32, f64),
    Up(f32, f32, f64),
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Out {
    None,
    /// A press released without moving: (x, y) of the press.
    Tap {
        x: f32,
        y: f32,
    },
    /// A press held `LONG_PRESS_S` without moving, then released: (x, y) of
    /// the press. Never also a tap.
    LongPress {
        x: f32,
        y: f32,
    },
    /// The press just became a drag along `axis`; (x, y) is where it began.
    Start {
        axis: Axis,
        x: f32,
        y: f32,
    },
    /// Live displacement from the press point.
    Drag {
        axis: Axis,
        dx: f32,
        dy: f32,
    },
    /// Finger lifted after a drag; velocity in px/s along each axis.
    Release {
        axis: Axis,
        dx: f32,
        dy: f32,
        vx: f32,
        vy: f32,
    },
    /// The system took the pointer away mid-drag: revert.
    Cancel {
        axis: Axis,
    },
}

#[derive(Default)]
pub struct Recognizer {
    down: Option<(f32, f32, f64)>,
    axis: Option<Axis>,
    swallowed: bool,
    samples: [(f32, f32, f64); VEL_SAMPLES],
    n: usize,
}

impl Recognizer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_active(&self) -> bool {
        self.down.is_some()
    }

    fn push(&mut self, s: (f32, f32, f64)) {
        if self.n < VEL_SAMPLES {
            self.samples[self.n] = s;
            self.n += 1;
        } else {
            self.samples.rotate_left(1);
            self.samples[VEL_SAMPLES - 1] = s;
        }
    }

    /// Velocity over the recent samples (px/s), noise clamped to zero.
    fn velocity(&self) -> (f32, f32) {
        if self.n < 2 {
            return (0.0, 0.0);
        }
        let last = self.samples[self.n - 1];
        let first = self.samples[..self.n]
            .iter()
            .find(|s| last.2 - s.2 <= VEL_WINDOW_S)
            .copied()
            .unwrap_or(last);
        let dt = (last.2 - first.2) as f32;
        if dt <= 0.0 {
            return (0.0, 0.0);
        }
        let clamp = |v: f32| if v.abs() < VEL_NOISE { 0.0 } else { v };
        (
            clamp((last.0 - first.0) / dt),
            clamp((last.1 - first.1) / dt),
        )
    }

    pub fn feed(&mut self, ev: Ev) -> Out {
        match ev {
            Ev::Down(x, y, t) => {
                if self.down.is_some() {
                    return Out::None; // second finger: the first one owns the gesture
                }
                *self = Self::default();
                self.down = Some((x, y, t));
                self.push((x, y, t));
                Out::None
            }
            Ev::Move(x, y, t) => {
                let Some((x0, y0, _)) = self.down else {
                    return Out::None;
                };
                self.push((x, y, t));
                let (dx, dy) = (x - x0, y - y0);
                match self.axis {
                    Some(axis) if !self.swallowed => Out::Drag { axis, dx, dy },
                    Some(_) => Out::None,
                    None => {
                        if dx.hypot(dy) <= TAP_SLOP {
                            return Out::None;
                        }
                        let axis = if dx.abs() > AXIS_LOCK * dy.abs() {
                            Axis::Horizontal
                        } else {
                            Axis::Vertical
                        };
                        self.axis = Some(axis);
                        Out::Start { axis, x: x0, y: y0 }
                    }
                }
            }
            Ev::Up(x, y, t) => {
                let Some((x0, y0, t0)) = self.down.take() else {
                    return Out::None;
                };
                self.push((x, y, t));
                let out = match self.axis {
                    None if t - t0 < TAP_MAX_S => Out::Tap { x: x0, y: y0 },
                    None if t - t0 >= LONG_PRESS_S => Out::LongPress { x: x0, y: y0 },
                    None => Out::None,
                    Some(axis) => {
                        let (vx, vy) = self.velocity();
                        Out::Release {
                            axis,
                            dx: x - x0,
                            dy: y - y0,
                            vx,
                            vy,
                        }
                    }
                };
                self.axis = None;
                out
            }
            Ev::Cancel => {
                let out = match (self.down.take(), self.axis) {
                    (Some(_), Some(axis)) => Out::Cancel { axis },
                    _ => Out::None,
                };
                self.axis = None;
                out
            }
        }
    }

    /// Nav uses this to ignore the rest of a drag it does not want (e.g. a
    /// vertical drag in step 4) without the recogniser forgetting the press.
    pub fn swallow(&mut self) {
        self.swallowed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Ev::*;

    fn feed_all(r: &mut Recognizer, evs: &[Ev]) -> Vec<Out> {
        evs.iter()
            .map(|e| r.feed(*e))
            .filter(|o| *o != Out::None)
            .collect()
    }

    #[test]
    fn tap() {
        let mut r = Recognizer::new();
        let out = feed_all(
            &mut r,
            &[
                Down(100., 100., 0.0),
                Move(103., 101., 0.05),
                Up(103., 101., 0.1),
            ],
        );
        assert_eq!(out, vec![Out::Tap { x: 100., y: 100. }]);
    }

    #[test]
    fn long_press_is_not_a_tap() {
        let mut r = Recognizer::new();
        assert_eq!(
            feed_all(&mut r, &[Down(1., 1., 0.0), Up(1., 1., 0.9)]),
            vec![Out::LongPress { x: 1., y: 1. }]
        );
    }

    #[test]
    fn long_press_is_a_long_press() {
        let mut r = Recognizer::new();
        assert_eq!(
            feed_all(&mut r, &[Down(200., 300., 0.0), Up(200., 300., 0.6)]),
            vec![Out::LongPress { x: 200., y: 300. }]
        );
    }

    #[test]
    fn long_press_that_moved_is_a_drag_not_a_long_press() {
        let mut r = Recognizer::new();
        let out = feed_all(
            &mut r,
            &[
                Down(200., 300., 0.0),
                Move(200., 330., 0.05),
                Up(200., 330., 0.9),
            ],
        );
        assert!(matches!(out[0], Out::Start { .. }));
        assert!(matches!(out.last(), Some(Out::Release { .. })));
    }

    #[test]
    fn wobble_past_slop_becomes_a_drag() {
        let mut r = Recognizer::new();
        let out = feed_all(
            &mut r,
            &[
                Down(100., 100., 0.0),
                Move(109., 100., 0.05),
                Up(109., 100., 0.1),
            ],
        );
        assert!(matches!(
            out[0],
            Out::Start {
                axis: Axis::Horizontal,
                ..
            }
        ));
        assert!(matches!(out.last(), Some(Out::Release { .. })));
    }

    #[test]
    fn diagonal_45_locks_vertical() {
        let mut r = Recognizer::new();
        let out = feed_all(&mut r, &[Down(0., 0., 0.0), Move(20., 20., 0.05)]);
        assert_eq!(
            out,
            vec![Out::Start {
                axis: Axis::Vertical,
                x: 0.,
                y: 0.
            }]
        );
    }

    #[test]
    fn second_finger_is_ignored() {
        let mut r = Recognizer::new();
        r.feed(Down(100., 100., 0.0));
        assert_eq!(r.feed(Down(500., 300., 0.01)), Out::None);
        assert_eq!(r.feed(Up(100., 100., 0.1)), Out::Tap { x: 100., y: 100. });
    }

    #[test]
    fn up_without_down_does_not_panic() {
        let mut r = Recognizer::new();
        assert_eq!(r.feed(Up(1., 1., 1.0)), Out::None);
        assert_eq!(r.feed(Move(1., 1., 1.0)), Out::None);
        assert_eq!(r.feed(Cancel), Out::None);
    }

    #[test]
    fn cancel_mid_drag_reports_cancel() {
        let mut r = Recognizer::new();
        r.feed(Down(0., 0., 0.0));
        r.feed(Move(-50., 0., 0.05));
        assert_eq!(
            r.feed(Cancel),
            Out::Cancel {
                axis: Axis::Horizontal
            }
        );
        assert!(!r.is_active());
    }

    #[test]
    fn velocity_uses_only_the_last_80ms() {
        let mut r = Recognizer::new();
        // Slow for 400 ms, then a fast 60 ms flick to the left.
        r.feed(Down(400., 0., 0.0));
        r.feed(Move(390., 0., 0.2));
        r.feed(Move(380., 0., 0.4));
        r.feed(Move(350., 0., 0.42));
        r.feed(Move(320., 0., 0.44));
        let Out::Release { vx, .. } = r.feed(Up(290., 0., 0.46)) else {
            panic!()
        };
        // (290 - 380) / 0.06 = -1500 px/s
        assert!((vx + 1500.).abs() < 1.0, "vx = {vx}");
    }

    #[test]
    fn tremor_velocity_is_zero() {
        let mut r = Recognizer::new();
        r.feed(Down(0., 0., 0.0));
        r.feed(Move(-20., 0., 0.5));
        r.feed(Move(-21., 0., 0.55));
        let Out::Release { vx, .. } = r.feed(Up(-22., 0., 0.6)) else {
            panic!()
        };
        assert_eq!(vx, 0.0);
    }

    #[test]
    fn swallowed_drag_emits_nothing_more() {
        let mut r = Recognizer::new();
        r.feed(Down(0., 0., 0.0));
        r.feed(Move(0., 30., 0.05));
        r.swallow();
        assert_eq!(r.feed(Move(0., 60., 0.1)), Out::None);
    }
}
