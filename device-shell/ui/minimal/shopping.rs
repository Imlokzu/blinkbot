#[derive(Clone, Debug, PartialEq)]
pub struct ShoppingFrame {
    pub bounce: f64,
    pub finish: f64,
    pub level: f64,
    pub page: i32,
    pub pages: i32,
    pub left: i32,
    pub undo: bool,
    pub rows: Vec<ShoppingRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShoppingRow {
    pub item: i32,
    pub cy: f64,
    pub ink: f64,
    pub lift: f64,
    pub radius: f64,
}

use super::motion::{STEP, Spring};

const PAGE: f64 = 612.;

struct Item {
    id: i32,
    bought: bool,
    ink: Spring,
    lift: Spring,
    target: f64,
}

impl Item {
    fn new(id: i32) -> Self {
        Self {
            id,
            bought: false,
            target: 0.,
            ink: Spring::new(0., 480., 0.75),
            lift: Spring::new(0., 355., 0.68),
        }
    }
}

#[derive(PartialEq)]
enum Axis {
    Tap,
    Horizontal,
    Vertical,
}

struct Press {
    row: usize,
    x: f64,
    y: f64,
    base: f64,
    axis: Axis,
    delta: f64,
}

pub struct Shopping {
    calm: bool,
    rows: Vec<Item>,
    history: Vec<usize>,
    press: Option<Press>,
    page: usize,
    voice: i32,
    scroll: Spring,
    basket: Spring,
    velocity: f64,
    finish: Spring,
}

impl Shopping {
    pub fn new(calm: bool) -> Self {
        let mut screen = Self {
            calm,
            rows: vec![],
            history: vec![],
            press: None,
            page: 0,
            voice: 0,
            scroll: Spring::new(0., 240., 0.88),
            basket: Spring::new(0., 245., 0.45),
            velocity: 0.,
            finish: Spring::new(0., 190., 0.72),
        };
        screen.reset(6);
        screen
    }

    pub fn reset(&mut self, count: i32) {
        self.rows = (0..count.clamp(1, 15)).map(Item::new).collect();
        self.history.clear();
        self.press = None;
        self.page = 0;
        self.voice = 0;
        self.velocity = 0.;
        self.scroll.jump(0.);
        self.basket.jump(0.);
        self.finish.jump(0.);
    }

    fn last(&self) -> usize {
        (self.rows.len() - 1) / 6
    }

    pub fn add(&mut self) {
        self.up();
        let mut row = Item::new(15 + self.voice);
        self.voice = (self.voice + 1) % 3;
        row.lift.jump(1.);
        self.rows.push(row);
        self.page = self.last();
    }

    fn change(&mut self, i: usize) {
        let row = &mut self.rows[i];
        row.bought = !row.bought;
        row.target = f64::from(row.bought);
        if !self.calm {
            let new = (self.velocity + if row.bought { 360. } else { -190. }).clamp(-340., 420.);
            self.basket.kick(new - self.velocity);
            self.velocity = new;
        }
    }

    pub fn buy_all(&mut self) {
        self.up();
        for i in 0..self.rows.len() {
            if !self.rows[i].bought {
                self.history.push(i);
                self.change(i);
            }
        }
    }

    pub fn down(&mut self, x: f64, y: f64) {
        if self.press.is_some() || y < 34. {
            return;
        }
        if x < 433. {
            if y >= 553. {
                if let Some(i) = self.history.pop() {
                    self.change(i);
                    self.page = i / 6;
                }
            } else if (433.0..545.).contains(&y) {
                if x < 185. {
                    self.page = self.page.saturating_sub(1);
                }
                if x >= 275. {
                    self.page = (self.page + 1).min(self.last());
                }
            }
        } else if (54.0..=666.).contains(&y) {
            let row = ((y - 54. + self.scroll.x) / 102.).floor() as isize as usize;
            self.press = Some(Press {
                row,
                x,
                y,
                base: self.scroll.x,
                axis: Axis::Tap,
                delta: 0.,
            });
        }
    }

    pub fn drag(&mut self, x: f64, y: f64) {
        let max = self.last() as f64 * PAGE;
        let Some(p) = &mut self.press else { return };
        let (dx, dy) = (x - p.x, y - p.y);
        if p.axis == Axis::Tap && dx.hypot(dy) > 12. {
            p.axis = if dy.abs() > dx.abs() {
                Axis::Vertical
            } else {
                Axis::Horizontal
            };
        }
        match p.axis {
            Axis::Vertical => {
                p.delta = dy;
                self.scroll.jump((p.base - dy).clamp(0., max));
            }
            Axis::Horizontal => {
                if let Some(row) = self.rows.get_mut(p.row) {
                    p.delta = dx.abs();
                    let k = (p.delta / 280.).min(1.);
                    row.target = if row.bought { 1. - k } else { k };
                }
            }
            Axis::Tap => {}
        }
    }

    pub fn up(&mut self) {
        let Some(p) = self.press.take() else { return };
        if p.axis == Axis::Vertical {
            let bias = if p.delta == 0. {
                0.
            } else {
                p.delta.signum() * 225.
            };
            self.page = (((p.base - p.delta - bias) / PAGE).round() as usize).min(self.last());
        } else if p.row < self.rows.len() {
            if p.axis == Axis::Tap || p.delta >= 104. {
                self.history.push(p.row);
                self.change(p.row);
            } else {
                self.rows[p.row].target = f64::from(self.rows[p.row].bought);
            }
        }
    }

    fn left(&self) -> i32 {
        self.rows.iter().filter(|r| !r.bought).count() as i32
    }

    pub fn step(&mut self) {
        if !self
            .press
            .as_ref()
            .is_some_and(|p| p.axis == Axis::Vertical)
        {
            self.scroll.step(self.page as f64 * PAGE, self.calm);
        }
        let before = self.basket.x;
        self.basket.step(0., self.calm);
        self.velocity = (self.basket.x - before) / STEP;
        self.finish.step(f64::from(self.left() == 0), self.calm);
        for (i, row) in self.rows.iter_mut().enumerate() {
            let held = self
                .press
                .as_ref()
                .is_some_and(|p| p.row == i && p.axis != Axis::Vertical);
            row.ink.step(row.target, self.calm);
            row.lift.step(f64::from(held), self.calm);
        }
    }

    pub fn quiet(&self) -> bool {
        self.press.is_none()
            && self.velocity == 0.
            && self.basket.x == 0.
            && self.scroll.x == self.page as f64 * PAGE
            && self.finish.x == f64::from(self.left() == 0)
            && self
                .rows
                .iter()
                .all(|r| r.ink.x == r.target && r.lift.x == 0.)
    }

    pub fn frame(&self) -> ShoppingFrame {
        let left = self.left();
        ShoppingFrame {
            bounce: self.basket.x,
            finish: self.finish.x.clamp(0., 1.),
            level: 1. - left as f64 / self.rows.len() as f64,
            page: self.page as i32 + 1,
            pages: self.last() as i32 + 1,
            left,
            undo: !self.history.is_empty(),
            rows: self
                .rows
                .iter()
                .enumerate()
                .filter_map(|(i, r)| {
                    let cy = 105. + 102. * i as f64 - self.scroll.x;
                    let ink = r.ink.x.clamp(0., 1.);
                    (4.0..=716.).contains(&cy).then_some(ShoppingRow {
                        item: r.id,
                        cy,
                        ink,
                        lift: r.lift.x,
                        radius: 24. + 5. * r.lift.x + 3. * (ink * std::f64::consts::PI).sin(),
                    })
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tap_swipe_cancel_and_undo() {
        let mut s = Shopping::new(false);
        s.down(600., 105.);
        s.up();
        s.down(700., 207.);
        s.drag(597., 207.);
        for _ in 0..20 {
            s.step();
        }
        let ink = s.frame().rows[1].ink;
        assert!(ink > 0.);
        s.up();
        assert_eq!(s.frame().rows[1].ink, ink);
        assert_eq!(s.left(), 5);
        s.down(700., 207.);
        s.drag(804., 207.);
        s.up();
        assert_eq!(s.left(), 4);
        s.down(200., 600.);
        assert_eq!(s.left(), 5);
        s.down(800., 105.);
        s.drag(400., 105.);
        s.up();
        for _ in 0..900 {
            s.step();
        }
        assert!(s.quiet());
        assert_eq!(s.left(), 6);
    }

    #[test]
    fn pages_voice_and_finish() {
        let mut s = Shopping::new(true);
        s.reset(15);
        s.down(600., 400.);
        s.drag(600., 300.);
        s.up();
        s.step();
        assert_eq!(s.frame().rows[0].item, 6);
        s.down(340., 490.);
        s.down(340., 490.);
        s.step();
        assert_eq!(s.page, 2);
        s.down(100., 490.);
        s.step();
        assert_eq!(s.page, 1);
        s.add();
        s.step();
        assert_eq!(s.frame().rows.last().unwrap().item, 15);
        s.buy_all();
        s.step();
        assert_eq!(s.frame().finish, 1.);
        assert!(s.quiet());
        s.down(600., 200.);
        s.drag(600., 3000.);
        s.up();
        s.step();
        assert_eq!(s.page, 0);
        s.down(150., 600.);
        s.step();
        assert_eq!((s.page, s.left()), (2, 1));
    }
}
