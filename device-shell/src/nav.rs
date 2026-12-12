//! Navigation physics: the Home <-> Face pager, the pushed-screen sheet and
//! the screen -> screen swap (a push over a pushed screen, with a back stack
//! kept by `app.rs`).
//!
//! Gestures in, positions out. While a finger is down the position follows
//! it 1:1 (rubber-banded past the ends); on release a `Spring1D` takes over
//! with the finger's velocity. A press on a moving spring catches it where
//! it is. Pure: no Slint, no clock; `app.rs` feeds events and `tick`s it.

use crate::gesture::{Axis, Ev, Out, Recognizer};
use crate::spring::{PAGER, Spring1D};

pub const PAGE_W: f32 = 800.0;
pub const PAGE_H: f32 = 480.0;
pub const PAGES: i32 = 2; // 0 Home, 1 Face
/// Back swipe must start this close to the left edge (MOTION §3).
pub const EDGE_BACK: f32 = 28.0;
/// Swipe up from the bottom edge: Home from anywhere (the top edge's quick
/// menu is a separate branch, so a top-edge drag stays swallowed here).
pub const EDGE_BOTTOM: f32 = 28.0;
/// A vertical edge swipe commits after this far, or this fast.
pub const EDGE_SWIPE_DIST: f32 = 40.0;
/// Rubber band asymptote for horizontal pages (MOTION §3: 48 px).
pub const BAND_LIMIT: f32 = 48.0;
/// Commit if travelled more than this share of a page...
pub const COMMIT_SHARE: f32 = 0.35;
/// ...or more than this far while moving towards the target this fast.
pub const FLING_MIN_DIST: f32 = 24.0;
pub const FLING_MIN_VEL: f32 = 450.0;

/// Hyperbolic rubber band (MOTION §3): never passes `limit`.
pub fn band(raw: f32, min: f32, max: f32) -> f32 {
    let over = |d: f32| (d * 0.55 * BAND_LIMIT) / (BAND_LIMIT + 0.55 * d);
    if raw > max {
        max + over(raw - max)
    } else if raw < min {
        min - over(min - raw)
    } else {
        raw
    }
}

/// Should a release that moved `travelled` px (signed, + = towards the
/// target) at `vel` px/s (same sign convention) commit?
fn commits(travelled: f32, vel: f32, width: f32) -> bool {
    travelled > COMMIT_SHARE * width || (travelled > FLING_MIN_DIST && vel > FLING_MIN_VEL)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    Pager {
        origin: f32,
        start_page: i32,
    },
    Back {
        origin: f32,
    },
    /// Edge swipe over a screen that has a previous one: drags the top
    /// screen off and reveals the previous one underneath.
    Pop {
        origin: f32,
    },
    /// A vertical edge swipe from the bottom edge: commit sends Home.
    EdgeHome {
        y0: f32,
    },
    /// A screen-owned slider, wheel or list drag.
    Content {
        x0: f32,
        y0: f32,
    },
    OverlayBack,
    Swallow,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    None,
    Tap {
        x: f32,
        y: f32,
    },
    /// A 600 ms press without movement: Home opens the launcher's edit mode.
    LongPress {
        x: f32,
        y: f32,
    },
    /// The pager is now heading for (or resting on) this page.
    Page(i32),
    /// Swipe up from the bottom edge: go Home from anywhere.
    HomeSwipe,
    /// Back closes a screen-owned modal before navigating away.
    DismissOverlay,
    /// The pushed screen has fully left; clear the route.
    RouteClosed,
    /// An edge swipe started popping the top screen: show the previous
    /// screen underneath (`app.rs` knows which one).
    PopStarted,
    /// A swap settled. `popped`: the top screen left (back); otherwise the
    /// top screen is in (forward push, or a cancelled pop).
    SwapDone {
        popped: bool,
    },
    /// A content drag to hand to the visible screen. phase: 0 start,
    /// 1 move, 2 end, 3 cancel; `(x0, y0)` is the press point.
    Drag {
        phase: i32,
        x0: f32,
        y0: f32,
        x: f32,
        y: f32,
    },
}

pub struct Nav {
    width: f32,
    rec: Recognizer,
    drag: Option<Drag>,
    pub pager: Spring1D,
    pub page: i32,
    /// 0 = pushed screen fully in, PAGE_W = fully out.
    pub push: Spring1D,
    pub route_open: bool,
    closing: bool,
    /// Screen -> screen: x of the top screen, 0 = fully in, PAGE_W = gone.
    pub swap: Spring1D,
    swapping: bool,
    /// Where the current swap is heading: 0 (top screen in) or PAGE_W.
    swap_goal: f32,
    /// Set by `app.rs`: there is a previous screen to pop back to, so an
    /// edge swipe pops instead of closing the whole sheet.
    pub has_history: bool,
    pub overlay_open: bool,
    /// Home's clock claims horizontal drags before the pager does.
    pub home_clock_drag: bool,
    /// Home's widget row claims vertical drags to open the app drawer.
    pub home_widget_drag: bool,
}

impl Default for Nav {
    fn default() -> Self {
        Self::new()
    }
}

impl Nav {
    pub fn new() -> Self {
        Self {
            width: PAGE_W,
            rec: Recognizer::new(),
            drag: None,
            pager: Spring1D::new(0.0, PAGER),
            page: 0,
            push: Spring1D::new(PAGE_W, PAGER),
            route_open: false,
            closing: false,
            swap: Spring1D::new(0.0, PAGER),
            swapping: false,
            swap_goal: 0.0,
            has_history: false,
            overlay_open: false,
            home_clock_drag: false,
            home_widget_drag: false,
        }
    }

    /// Resize in logical canvas coordinates, preserving in-flight progress.
    pub fn set_width(&mut self, width: f32) {
        if !width.is_finite() || width <= 0.0 {
            return;
        }
        let ratio = width / self.width;
        for spring in [&mut self.pager, &mut self.push, &mut self.swap] {
            spring.pos *= ratio;
            spring.target *= ratio;
            spring.vel *= ratio;
        }
        self.swap_goal *= ratio;
        self.width = width;
    }

    pub fn page_x(&self) -> f32 {
        self.pager.pos
    }

    pub fn push_x(&self) -> f32 {
        self.push.pos
    }

    pub fn swap_x(&self) -> f32 {
        self.swap.pos
    }

    pub fn swapping(&self) -> bool {
        self.swapping
    }

    pub fn dragging(&self) -> bool {
        matches!(
            self.drag,
            Some(Drag::Pager { .. } | Drag::Back { .. } | Drag::Pop { .. } | Drag::Content { .. })
        )
    }

    /// True while a spring still has to be stepped.
    pub fn animating(&self) -> bool {
        !self.dragging() && (!self.pager.is_settled() || !self.push.is_settled() || self.swapping)
    }

    /// The sheet is on its way out (back to Home).
    pub fn closing(&self) -> bool {
        self.closing
    }

    /// True if the running swap ends with the top screen gone (a pop).
    pub fn swap_pops(&self) -> bool {
        self.swapping && self.swap_goal >= self.width
    }

    /// A new screen pushes in from the right over the current one.
    pub fn swap_forward(&mut self) {
        self.swapping = true;
        self.swap_goal = 0.0;
        self.swap.launch(self.width, 0.0, 0.0);
    }

    /// The top screen leaves to the right, uncovering the previous one.
    pub fn swap_back(&mut self) {
        self.swapping = true;
        self.swap_goal = self.width;
        self.swap.target = self.width;
    }

    /// Ends any swap at once (a new navigation arrived mid-flight).
    pub fn finish_swap(&mut self) {
        self.swapping = false;
        self.swap = Spring1D::new(0.0, PAGER);
        if matches!(self.drag, Some(Drag::Pop { .. })) {
            self.drag = None;
            self.rec.swallow();
        }
    }

    fn page_target(&self, p: i32) -> f32 {
        -(p as f32) * self.width
    }

    pub fn go_to_page(&mut self, p: i32) -> Effect {
        self.page = p.clamp(0, PAGES - 1);
        self.pager.target = self.page_target(self.page);
        Effect::Page(self.page)
    }

    pub fn open_route(&mut self) {
        self.route_open = true;
        self.closing = false;
        self.push.target = 0.0;
    }

    pub fn close_route(&mut self) {
        self.closing = true;
        self.push.target = self.width;
    }

    /// Advance the springs by dt seconds. Returns effects that completed.
    pub fn tick(&mut self, dt: f32) -> Effect {
        if self.dragging() {
            return Effect::None;
        }
        self.pager.step(dt);
        self.push.step(dt);
        if self.swapping {
            self.swap.step(dt);
            if self.swap.is_settled() {
                self.swapping = false;
                let popped = self.swap.pos >= self.width;
                self.swap = Spring1D::new(0.0, PAGER);
                return Effect::SwapDone { popped };
            }
        }
        if self.closing && self.push.is_settled() && self.push.pos >= self.width {
            self.closing = false;
            self.route_open = false;
            return Effect::RouteClosed;
        }
        Effect::None
    }

    pub fn pointer(&mut self, ev: Ev) -> Effect {
        if let Ev::Down(..) = ev
            && !self.rec.is_active()
        {
            // Catch: freeze both springs where they are, so the finger
            // grabs the moving page with zero jump.
            for s in [&mut self.pager, &mut self.push, &mut self.swap] {
                s.vel = 0.0;
                s.target = s.pos;
            }
        }
        match self.rec.feed(ev) {
            Out::None => Effect::None,
            Out::Tap { x, y } => {
                self.resettle();
                Effect::Tap { x, y }
            }
            // A 600 ms press: Home opens the launcher's edit mode. It is
            // never also a tap (gesture.rs picks one of the two).
            Out::LongPress { x, y } => {
                self.resettle();
                Effect::LongPress { x, y }
            }
            Out::Start { axis, x, y } => {
                self.drag = Some(match axis {
                    Axis::Horizontal if self.route_open && x < EDGE_BACK && self.overlay_open => {
                        Drag::OverlayBack
                    }
                    Axis::Horizontal if self.route_open => {
                        if x < EDGE_BACK && (self.has_history || self.swapping) && !self.closing {
                            Drag::Pop {
                                origin: self.swap.pos,
                            }
                        } else if x < EDGE_BACK {
                            Drag::Back {
                                origin: self.push.pos,
                            }
                        } else {
                            // A horizontal drag away from the edge belongs to
                            // the screen (sliders), not to navigation.
                            Drag::Content { x0: x, y0: y }
                        }
                    }
                    Axis::Horizontal if self.page == 0 && self.home_clock_drag => {
                        Drag::Content { x0: x, y0: y }
                    }
                    Axis::Horizontal => Drag::Pager {
                        origin: self.pager.pos,
                        start_page: self.page,
                    },
                    // The system vertical edge: up from the bottom goes
                    // Home from anywhere. Every other vertical drag
                    // swallows (the top edge belongs to another branch).
                    Axis::Vertical
                        if !self.route_open && self.page == 0 && self.home_widget_drag =>
                    {
                        Drag::Content { x0: x, y0: y }
                    }
                    Axis::Vertical if y >= PAGE_H - EDGE_BOTTOM => Drag::EdgeHome { y0: y },
                    // Vertical drags over a pushed screen are the screen's
                    // (alarm wheels, lists, scrolling). On the pager they
                    // still do nothing.
                    Axis::Vertical if self.route_open => Drag::Content { x0: x, y0: y },
                    Axis::Vertical => Drag::Swallow,
                });
                if self.drag == Some(Drag::Swallow) {
                    self.rec.swallow();
                }
                if let Some(Drag::Pop { .. }) = self.drag
                    && !self.swapping
                {
                    self.swapping = true;
                    self.swap_goal = 0.0;
                    return Effect::PopStarted;
                }
                if let Some(Drag::Content { x0, y0 }) = self.drag {
                    return Effect::Drag {
                        phase: 0,
                        x0,
                        y0,
                        x: x0,
                        y: y0,
                    };
                }
                Effect::None
            }
            Out::Drag { dx, dy, .. } => {
                match self.drag {
                    Some(Drag::Pager { origin, .. }) => {
                        self.pager.pos = band(origin + dx, self.page_target(PAGES - 1), 0.0);
                        self.pager.target = self.pager.pos;
                    }
                    Some(Drag::Back { origin }) => {
                        self.push.pos = band(origin + dx, 0.0, self.width);
                        self.push.target = self.push.pos;
                    }
                    Some(Drag::Pop { origin }) => {
                        self.swap.pos = band(origin + dx, 0.0, self.width);
                        self.swap.target = self.swap.pos;
                    }
                    Some(Drag::Content { x0, y0 }) => {
                        return Effect::Drag {
                            phase: 1,
                            x0,
                            y0,
                            x: x0 + dx,
                            y: y0 + dy,
                        };
                    }
                    _ => {}
                }
                Effect::None
            }
            Out::Release { vx, vy, dx, dy, .. } => match self.drag.take() {
                Some(Drag::Pager { start_page, .. }) => {
                    let start = self.page_target(start_page);
                    let moved = self.pager.pos - start; // < 0 = towards the next page
                    let dir = if moved < 0.0 { 1 } else { -1 };
                    let target_page = (start_page + dir).clamp(0, PAGES - 1);
                    let page = if target_page != start_page
                        && commits(moved.abs(), -vx * dir as f32, self.width)
                    {
                        target_page
                    } else {
                        start_page
                    };
                    self.pager.vel = vx;
                    self.go_to_page(page)
                }
                Some(Drag::Back { .. }) => {
                    let travelled = self.push.pos; // from 0 towards self.width
                    self.push.vel = vx;
                    if commits(travelled, vx, self.width) {
                        self.close_route();
                    } else {
                        self.open_route();
                    }
                    Effect::None
                }
                Some(Drag::Pop { .. }) => {
                    self.swap.vel = vx;
                    self.swap_goal = if commits(self.swap.pos, vx, self.width) {
                        self.width
                    } else {
                        0.0
                    };
                    self.swap.target = self.swap_goal;
                    Effect::None
                }
                Some(Drag::OverlayBack) => {
                    self.resettle();
                    if commits(dx, vx, self.width) {
                        Effect::DismissOverlay
                    } else {
                        Effect::None
                    }
                }
                Some(Drag::EdgeHome { .. }) => {
                    if -dy >= EDGE_SWIPE_DIST || -vy >= FLING_MIN_VEL {
                        Effect::HomeSwipe
                    } else {
                        Effect::None
                    }
                }
                Some(Drag::Content { x0, y0 }) => {
                    self.resettle();
                    Effect::Drag {
                        phase: 2,
                        x0,
                        y0,
                        x: x0 + dx,
                        y: y0 + dy,
                    }
                }
                _ => {
                    self.resettle();
                    Effect::None
                }
            },
            Out::Cancel { .. } => {
                let canceled = self.drag.take();
                self.resettle();
                self.go_to_page(self.page);
                match canceled {
                    Some(Drag::Content { x0, y0 }) => Effect::Drag {
                        phase: 3,
                        x0,
                        y0,
                        x: x0,
                        y: y0,
                    },
                    _ => Effect::Page(self.page),
                }
            }
        }
    }

    /// After a catch that turned out not to be a drag, finish the motion
    /// that was interrupted.
    fn resettle(&mut self) {
        self.pager.target = self.page_target(self.page);
        self.push.target = if self.route_open && !self.closing {
            0.0
        } else {
            self.width
        };
        // An interrupted swap finishes the way it was going (a catch froze
        // its target where the finger landed).
        if self.swapping {
            self.swap.target = self.swap_goal;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Ev::*;

    /// Drag horizontally from x0 by `dist` px over `secs`, in 10 ms samples,
    /// then lift. Returns the release effect.
    fn swipe(n: &mut Nav, x0: f32, dist: f32, secs: f64) -> Effect {
        n.pointer(Down(x0, 240., 0.0));
        let steps = (secs / 0.01).round().max(1.0) as i32;
        for i in 1..=steps {
            let f = i as f32 / steps as f32;
            n.pointer(Move(x0 + dist * f, 240., 0.01 * i as f64));
        }
        n.pointer(Up(x0 + dist, 240., 0.01 * steps as f64 + 0.001))
    }

    fn settle(n: &mut Nav) {
        for _ in 0..600 {
            n.tick(1.0 / 60.0);
        }
    }

    #[test]
    fn slow_short_drag_reverts() {
        let mut n = Nav::new();
        assert_eq!(swipe(&mut n, 600., -120., 1.0), Effect::Page(0));
    }

    #[test]
    fn slow_long_drag_commits() {
        // 0.35 * 800 = 280 px.
        let mut n = Nav::new();
        assert_eq!(swipe(&mut n, 700., -300., 1.0), Effect::Page(1));
        settle(&mut n);
        assert_eq!(n.page_x(), -800.0);
    }

    #[test]
    fn slow_drag_just_under_threshold_reverts() {
        let mut n = Nav::new();
        assert_eq!(swipe(&mut n, 700., -270., 1.0), Effect::Page(0));
    }

    #[test]
    fn fast_short_flick_commits() {
        let mut n = Nav::new();
        assert_eq!(swipe(&mut n, 600., -70., 0.08), Effect::Page(1));
    }

    #[test]
    fn tiny_flick_reverts() {
        // Fast, but under the 24 px fling minimum (and past the tap slop).
        let mut n = Nav::new();
        assert_eq!(swipe(&mut n, 600., -20., 0.02), Effect::Page(0));
    }

    #[test]
    fn drag_right_on_home_rubber_bands() {
        let mut n = Nav::new();
        n.pointer(Down(100., 240., 0.0));
        for i in 1..=50 {
            n.pointer(Move(100. + 10. * i as f32, 240., 0.01 * i as f64));
        }
        assert!(
            n.page_x() > 0.0 && n.page_x() < BAND_LIMIT,
            "{}",
            n.page_x()
        );
        assert_eq!(n.pointer(Up(600., 240., 0.6)), Effect::Page(0));
        settle(&mut n);
        assert_eq!(n.page_x(), 0.0);
    }

    #[test]
    fn drag_left_on_last_page_rubber_bands_and_reverts() {
        let mut n = Nav::new();
        n.go_to_page(1);
        settle(&mut n);
        assert_eq!(swipe(&mut n, 600., -400., 1.0), Effect::Page(1));
    }

    #[test]
    fn long_drag_right_from_face_goes_home() {
        let mut n = Nav::new();
        n.go_to_page(1);
        settle(&mut n);
        assert_eq!(swipe(&mut n, 100., 500., 1.0), Effect::Page(0));
    }

    #[test]
    fn page_follows_the_finger_one_to_one() {
        let mut n = Nav::new();
        n.pointer(Down(600., 240., 0.0));
        n.pointer(Move(590., 240., 0.01));
        n.pointer(Move(450., 240., 0.02));
        assert_eq!(n.page_x(), -150.0);
    }

    #[test]
    fn vertical_drag_moves_nothing() {
        let mut n = Nav::new();
        n.pointer(Down(400., 100., 0.0));
        for i in 1..=20 {
            n.pointer(Move(405., 100. + 10. * i as f32, 0.01 * i as f64));
        }
        assert_eq!(n.page_x(), 0.0);
        n.pointer(Up(405., 300., 0.3));
        settle(&mut n);
        assert_eq!(n.page_x(), 0.0);
        assert_eq!(n.page, 0);
    }

    #[test]
    fn cancel_mid_drag_reverts() {
        let mut n = Nav::new();
        n.pointer(Down(600., 240., 0.0));
        n.pointer(Move(300., 240., 0.1));
        assert_eq!(n.pointer(Cancel), Effect::Page(0));
        settle(&mut n);
        assert_eq!(n.page_x(), 0.0);
    }

    #[test]
    fn tap_passes_through() {
        let mut n = Nav::new();
        n.pointer(Down(700., 380., 0.0));
        assert_eq!(
            n.pointer(Up(701., 380., 0.1)),
            Effect::Tap { x: 700., y: 380. }
        );
    }

    #[test]
    fn catching_a_moving_page_does_not_jump() {
        let mut n = Nav::new();
        n.go_to_page(1);
        n.tick(0.05);
        let caught = n.page_x();
        assert!(caught < 0.0 && caught > -800.0);
        n.pointer(Down(400., 240., 1.0));
        n.pointer(Move(380., 240., 1.01));
        n.pointer(Move(370., 240., 1.02));
        assert_eq!(n.page_x(), caught - 30.0);
    }

    #[test]
    fn tap_on_a_moving_page_lets_it_finish() {
        let mut n = Nav::new();
        n.go_to_page(1);
        n.tick(0.05);
        n.pointer(Down(400., 240., 1.0));
        n.pointer(Up(400., 240., 1.05));
        settle(&mut n);
        assert_eq!(n.page_x(), -800.0);
    }

    #[test]
    fn wide_canvas_keeps_navigation_and_content_drags_in_logical_pixels() {
        let mut n = Nav::new();
        n.set_width(1280.0 / 1.5);
        assert!((n.push_x() - 853.3333).abs() < 0.001);
        n.open_route();
        settle(&mut n);
        n.pointer(Ev::Down(400., 240., 0.0));
        assert!(matches!(
            n.pointer(Ev::Move(450., 240., 0.1)),
            Effect::Drag {
                phase: 0,
                x0: 400.,
                ..
            }
        ));
        assert!(matches!(
            n.pointer(Ev::Move(500., 240., 0.2)),
            Effect::Drag {
                phase: 1,
                x: 500.,
                ..
            }
        ));
        n.pointer(Ev::Cancel);
        swipe(&mut n, 4., 600., 0.3);
        settle(&mut n);
        assert!(!n.route_open);
        assert!((n.push_x() - 853.3333).abs() < 0.001);
        n.go_to_page(1);
        settle(&mut n);
        assert!((n.page_x() + 853.3333).abs() < 0.001);
    }

    #[test]
    fn edge_back_dismisses_the_overlay_without_moving_the_route() {
        let mut n = Nav::new();
        n.open_route();
        settle(&mut n);
        n.has_history = true;
        n.overlay_open = true;
        assert_eq!(swipe(&mut n, 4., 500., 0.3), Effect::DismissOverlay);
        assert_eq!(n.push_x(), 0.0);
        assert!(!n.swapping());
        assert!(n.route_open);
        assert_eq!(swipe(&mut n, 4., 10., 0.3), Effect::None);
        n.overlay_open = false;
        swipe(&mut n, 4., 500., 0.3);
        assert!(n.swapping());
    }

    #[test]
    fn back_swipe_needs_the_left_edge() {
        let mut n = Nav::new();
        n.open_route();
        settle(&mut n);
        swipe(&mut n, 300., 400., 0.5);
        settle(&mut n);
        assert!(n.route_open);
        assert_eq!(n.push_x(), 0.0);
        assert_eq!(n.page_x(), 0.0, "pager must not move under a pushed screen");
    }

    #[test]
    fn edge_back_swipe_closes_the_route() {
        let mut n = Nav::new();
        n.open_route();
        settle(&mut n);
        swipe(&mut n, 10., 320., 0.5);
        let mut closed = false;
        for _ in 0..600 {
            closed |= n.tick(1.0 / 60.0) == Effect::RouteClosed;
        }
        assert!(closed && !n.route_open);
        assert_eq!(n.push_x(), PAGE_W);
    }

    fn settle_swap(n: &mut Nav) -> Option<Effect> {
        for _ in 0..600 {
            let e = n.tick(1.0 / 60.0);
            if matches!(e, Effect::SwapDone { .. }) {
                return Some(e);
            }
        }
        None
    }

    #[test]
    fn swap_forward_settles_with_top_in() {
        let mut n = Nav::new();
        n.open_route();
        settle(&mut n);
        n.swap_forward();
        assert_eq!(n.swap_x(), PAGE_W);
        assert!(n.animating());
        assert_eq!(
            settle_swap(&mut n),
            Some(Effect::SwapDone { popped: false })
        );
        assert_eq!(n.swap_x(), 0.0);
        assert!(!n.animating());
    }

    #[test]
    fn swap_back_pops() {
        let mut n = Nav::new();
        n.open_route();
        settle(&mut n);
        n.swap_back();
        assert_eq!(settle_swap(&mut n), Some(Effect::SwapDone { popped: true }));
        assert!(n.route_open, "a pop keeps the sheet open");
        assert_eq!(n.push_x(), 0.0);
    }

    #[test]
    fn edge_swipe_with_history_pops_instead_of_closing() {
        let mut n = Nav::new();
        n.open_route();
        settle(&mut n);
        n.has_history = true;
        n.pointer(Down(10., 240., 0.0));
        let mut started = false;
        for i in 1..=30 {
            started |=
                n.pointer(Move(10. + 12. * i as f32, 240., 0.01 * i as f64)) == Effect::PopStarted;
        }
        assert!(started);
        assert!(
            n.swap_x() > 300.0,
            "top screen follows the finger: {}",
            n.swap_x()
        );
        assert_eq!(n.push_x(), 0.0, "the sheet itself stays");
        n.pointer(Up(370., 240., 0.31));
        assert_eq!(settle_swap(&mut n), Some(Effect::SwapDone { popped: true }));
        assert!(n.route_open);
    }

    #[test]
    fn short_pop_swipe_cancels() {
        let mut n = Nav::new();
        n.open_route();
        settle(&mut n);
        n.has_history = true;
        swipe(&mut n, 10., 100., 1.0);
        assert_eq!(
            settle_swap(&mut n),
            Some(Effect::SwapDone { popped: false })
        );
        assert_eq!(n.swap_x(), 0.0);
    }

    #[test]
    fn tap_during_a_back_swap_lets_it_finish() {
        let mut n = Nav::new();
        n.open_route();
        settle(&mut n);
        n.swap_back();
        n.tick(0.05);
        n.pointer(Down(400., 240., 1.0));
        n.pointer(Up(400., 240., 1.05));
        assert_eq!(settle_swap(&mut n), Some(Effect::SwapDone { popped: true }));
    }

    #[test]
    fn rubber_band_never_exceeds_the_limit() {
        for raw in [1.0, 50.0, 400.0, 10_000.0] {
            let b = band(raw, -800.0, 0.0);
            assert!(b > 0.0 && b < BAND_LIMIT);
            let b = band(-800.0 - raw, -800.0, 0.0);
            assert!(b < -800.0 && b > -800.0 - BAND_LIMIT);
        }
        assert_eq!(band(-400.0, -800.0, 0.0), -400.0);
    }

    /// Drag vertically from (x, y0) by `dist` px over `secs`, then lift.
    fn vswipe(n: &mut Nav, x: f32, y0: f32, dist: f32, secs: f64) -> Effect {
        n.pointer(Down(x, y0, 0.0));
        let steps = (secs / 0.01).round().max(1.0) as i32;
        for i in 1..=steps {
            let f = i as f32 / steps as f32;
            n.pointer(Move(x, y0 + dist * f, 0.01 * i as f64));
        }
        n.pointer(Up(x, y0 + dist, 0.01 * steps as f64 + 0.001))
    }

    #[test]
    fn swipe_up_from_the_bottom_edge_goes_home() {
        let mut n = Nav::new();
        n.open_route();
        settle(&mut n);
        assert_eq!(vswipe(&mut n, 400., 470., -120., 0.4), Effect::HomeSwipe);
        settle(&mut n);
        assert!(n.route_open, "the sheet itself is closed by app.rs");
    }

    #[test]
    fn short_edge_swipe_neither_goes_home_nor_opens_controls() {
        let mut n = Nav::new();
        assert_eq!(vswipe(&mut n, 400., 8., 20., 2.0), Effect::None);
        n.open_route();
        settle(&mut n);
        assert_eq!(vswipe(&mut n, 400., 476., -20., 2.0), Effect::None);
    }

    #[test]
    fn long_press_is_reported_and_never_a_tap() {
        let mut n = Nav::new();
        n.pointer(Down(400., 240., 0.0));
        assert_eq!(
            n.pointer(Up(400., 240., 0.7)),
            Effect::LongPress { x: 400., y: 240. }
        );
    }
}
