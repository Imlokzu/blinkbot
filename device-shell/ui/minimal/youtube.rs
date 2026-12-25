use super::motion::{STEP, Spring};

#[derive(Clone, Copy)]
struct Axis {
    spring: Spring,
    target: f64,
}
impl Axis {
    fn new(x: f64, k: f64, z: f64) -> Self {
        Self {
            spring: Spring::new(x, k, z),
            target: x,
        }
    }
    fn x(&self) -> f64 {
        self.spring.x
    }
    fn jump(&mut self, x: f64) {
        self.spring.jump(x);
        self.target = x;
    }
    fn step(&mut self, calm: bool) {
        self.spring.step(self.target, calm)
    }
    fn still(&self) -> bool {
        self.x() == self.target
    }
    fn index(&self, n: usize) -> usize {
        self.x().round().clamp(0., (n - 1) as f64) as usize
    }
}
fn unit(x: f64) -> f64 {
    x.clamp(0., 1.)
}
fn ease(x: f64) -> f64 {
    let t = unit(x);
    t * t * (3. - 2. * t)
}
fn row(d: f64) -> f64 {
    MID + (d * 0.46).clamp(-1.5, 1.5).sin() * 132. / 0.46
}

#[derive(Clone, Copy)]
struct Spin {
    id: usize,
    n: usize,
    from: f64,
    y: f64,
    last: f64,
    age: f64,
    v: f64,
    moved: f64,
}
impl Spin {
    fn new(id: usize, n: usize, s: &mut Axis, y: f64) -> Self {
        s.jump(s.x());
        Self {
            id,
            n,
            from: s.x(),
            y,
            last: y,
            age: 0.,
            v: 0.,
            moved: 0.,
        }
    }
    fn drag(&mut self, s: &mut Axis, y: f64) {
        self.moved = self.moved.max((y - self.y).abs());
        if self.moved < 9. {
            return;
        }
        let raw = self.from - (y - self.y) / 132.;
        let c = raw.clamp(0., (self.n - 1) as f64);
        if self.age > 0.002 {
            self.v = (self.v - (y - self.last) / 132. / self.age) * 0.5;
            self.age = 0.;
            self.last = y;
        }
        s.jump(c + 0.45 * ((raw - c) * 0.9).tanh());
    }
    fn release(self, s: &mut Axis) {
        let mut best = s.index(self.n);
        if self.moved < 9. {
            let mut distance = TAP;
            for i in 0..self.n {
                let d = i as f64 - s.x();
                let error = (row(d) - self.y).abs();
                if d.abs() < LIMIT && error < distance {
                    best = i;
                    distance = error;
                }
            }
        } else {
            let v = if self.age > 0.09 {
                0.
            } else {
                self.v.clamp(-14., 14.)
            };
            best = (s.x() + v * 0.13).round().clamp(0., (self.n - 1) as f64) as usize;
            s.spring.kick(v * 0.6);
        }
        s.target = best as f64;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct YoutubeFrame {
    pub grow: f64,
    pub page: f64,
    pub bar: f64,
    pub held: f64,
    pub knock: f64,
    pub press: f64,
    pub dark: f64,
    pub pan: f64,
    pub position: f64,
    pub progress: f64,
    pub film: i32,
    pub pick: i32,
    pub shot: i32,
    pub preview: i32,
    pub subtitle: i32,
    pub playing: bool,
    pub title: String,
    pub caption: String,
    pub films: Vec<YoutubeFilm>,
    pub rows: Vec<YoutubeRow>,
    pub elapsed: Vec<String>,
    pub duration: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct YoutubeFilm {
    pub title: String,
    pub by: String,
    pub duration: String,
    pub progress: f64,
    pub picture: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct YoutubeRow {
    pub y: f64,
    pub size: f64,
    pub alpha: f64,
    pub secondary: f64,
    pub category: i32,
    pub option: i32,
    pub right: bool,
    pub active: bool,
}

const MID: f64 = 352.;
const TAP: f64 = 1e9;
const LIMIT: f64 = 2.7;
const COUNTS: [usize; 6] = [5, 5, 7, 4, 3, 5];
const RECTS: [(f64, f64, f64, f64); 3] = [
    (64., 134., 752., 423.),
    (856., 134., 360., 202.5),
    (856., 422., 360., 202.5),
];

#[derive(Clone, Debug)]
pub struct Film {
    pub title: String,
    pub by: String,
    pub length: f64,
    pub at: f64,
    pub pictures: Vec<i32>,
    pub captions: [String; 3],
}
impl Film {
    fn shot(&self, time: f64) -> i32 {
        let i = if time <= self.at + 60. {
            0
        } else {
            (time / self.length * 4.).floor().min(3.) as usize
        };
        self.pictures
            .get(i)
            .or(self.pictures.first())
            .copied()
            .unwrap_or(0)
    }
}
fn time(t: f64) -> String {
    format!("{}:{:02}", t as u64 / 60, t as u64 % 60)
}
fn digits(t: f64) -> Vec<String> {
    time(t).chars().map(|c| c.to_string()).collect()
}

enum Hand {
    Wake,
    Close,
    Tap(f64, f64, i32),
    Rail(f64),
    Drum(Spin),
    Cancel,
}
pub struct Youtube {
    films: [Film; 3],
    cur: usize,
    playing: bool,
    pan: f64,
    idle: f64,
    sleep: f64,
    grow: Axis,
    page: Axis,
    bar: Axis,
    held: Axis,
    knock: Axis,
    press: Axis,
    dark: Axis,
    drums: [Axis; 6],
    last: [usize; 6],
    hand: Option<Hand>,
    calm: bool,
}
impl Youtube {
    pub fn new(calm: bool) -> Self {
        let last = [0, 0, 2, 0, 0, 0];
        Self {
            films: [
                (
                    "Beneath the ice",
                    "Cold Meridian · 2.4M views · Oct 12, 2026",
                    1120.,
                    280.,
                    vec![0, 1, 3, 2],
                ),
                ("Wild encounter", "", 546., 0., vec![4]),
                ("Kyoto after rain", "", 1934., 0., vec![5]),
            ]
            .map(|(title, by, length, at, pictures)| Film {
                title: title.into(),
                by: by.into(),
                length,
                at,
                pictures,
                captions: Default::default(),
            }),
            cur: 0,
            playing: false,
            pan: 0.,
            idle: 0.,
            sleep: 0.,
            hand: None,
            calm,
            last,
            drums: last.map(|i| Axis::new(i as f64, 190., 0.8)),
            grow: Axis::new(0., 120., 0.92),
            page: Axis::new(0., 150., 0.95),
            bar: Axis::new(0., 230., 0.74),
            held: Axis::new(0., 260., 0.62),
            knock: Axis::new(0., 420., 0.42),
            press: Axis::new(0., 500., 0.8),
            dark: Axis::new(0., 30., 1.),
        }
    }
    pub fn films(&self) -> &[Film; 3] {
        &self.films
    }
    pub fn set_films(&mut self, mut films: [Film; 3]) {
        for f in &mut films {
            f.length = f.length.max(1.);
            f.at = f.at.clamp(0., f.length);
        }
        self.hand = None;
        self.held.jump(0.);
        self.press.jump(0.);
        self.films = films;
    }
    pub fn is_playing(&self) -> bool {
        self.playing
    }
    pub fn choices(&self) -> [usize; 5] {
        std::array::from_fn(|i| self.val(i + 1))
    }
    fn val(&self, id: usize) -> usize {
        self.drums[id].index(COUNTS[id])
    }
    fn sleep_now(&mut self) {
        self.playing = false;
        self.bar.target = 0.;
        self.page.target = 0.;
        self.dark.target = 1.;
        self.drums[5].target = 0.;
    }
    pub fn step(&mut self) {
        for s in [
            &mut self.grow,
            &mut self.page,
            &mut self.bar,
            &mut self.held,
            &mut self.knock,
            &mut self.press,
            &mut self.dark,
        ] {
            s.step(self.calm)
        }
        if let Some(Hand::Drum(m)) = &mut self.hand {
            m.age += STEP;
        }
        for i in 0..6 {
            if !matches!(self.hand,Some(Hand::Drum(m)) if m.id==i) {
                self.drums[i].step(self.calm)
            }
            let v = self.val(i);
            if self.last[i] != v {
                if !self.calm && (i == 0 || i == self.val(0) + 1) {
                    self.knock.spring.jump(self.knock.x());
                    self.knock.spring.kick(if i == 0 {
                        9.
                    } else if v > self.last[i] {
                        14.
                    } else {
                        -14.
                    });
                }
                if i == 5 {
                    self.sleep = [0., 900., 1800., 3600., 0.][v];
                }
                self.last[i] = v;
            }
        }
        if self.sleep > 0. && self.playing {
            self.sleep -= STEP;
            if self.sleep <= 0. {
                self.sleep_now()
            }
        }
        if self.playing && !matches!(self.hand, Some(Hand::Rail(_))) {
            let delta = STEP * (0.5 + self.val(2) as f64 * 0.25);
            if !self.calm {
                self.pan += delta;
            }
            let f = &mut self.films[self.cur];
            f.at = (f.at + delta).min(f.length);
            if f.at >= f.length {
                if self.val(5) == 4 {
                    self.sleep_now()
                } else {
                    self.playing = false;
                    self.bar.target = 1.;
                }
            }
        }
        if self.bar.target == 1. && self.page.target == 0. && self.hand.is_none() && self.playing {
            self.idle += STEP;
            if self.idle > 3.4 {
                self.bar.target = 0.;
            }
        } else {
            self.idle = 0.;
        }
    }
    pub fn quiet(&self) -> bool {
        !self.playing
            && self.hand.is_none()
            && self.drums.iter().all(Axis::still)
            && [
                self.grow, self.page, self.bar, self.held, self.knock, self.press, self.dark,
            ]
            .iter()
            .all(Axis::still)
    }
    fn point(&self, x: f64) -> f64 {
        (self.films[self.cur].length * unit((x - 64.) / 1152.)).round()
    }
    pub fn down(&mut self, x: f64, y: f64) {
        if y < 34. || (y > 676. && (440. ..=840.).contains(&x)) {
            return;
        }
        self.press.target = 1.;
        self.hand = Some(if self.dark.target > 0. {
            Hand::Wake
        } else if self.grow.target == 0. {
            let i = RECTS.iter().position(|&(a, b, w, h)| {
                x >= a && x <= a + w && y >= b && y <= b + h + if w > 400. { 139. } else { 64. }
            });
            Hand::Tap(x, y, i.map_or(-1, |i| i as i32))
        } else if self.page.target == 0. {
            if self.bar.target > 0. && y >= 576. {
                self.held.target = 1.;
                Hand::Rail(self.point(x))
            } else {
                Hand::Tap(x, y, -2)
            }
        } else if x > 1080. && y < 170. {
            Hand::Close
        } else {
            let id = if x < 600. { 0 } else { 1 + self.val(0) };
            Hand::Drum(Spin::new(id, COUNTS[id], &mut self.drums[id], y))
        });
    }
    pub fn drag(&mut self, x: f64, y: f64) {
        let point = self.point(x);
        match &mut self.hand {
            Some(Hand::Rail(t)) => *t = point,
            Some(Hand::Tap(a, b, _)) if (x - *a).hypot(y - *b) > 24. => {
                self.hand = Some(Hand::Cancel)
            }
            Some(Hand::Drum(m)) => m.drag(&mut self.drums[m.id], y),
            _ => {}
        }
    }
    pub fn up(&mut self) {
        self.press.target = 0.;
        let f = &mut self.films[self.cur];
        match self.hand.take() {
            Some(Hand::Wake) => {
                self.dark.target = 0.;
                if f.at >= f.length {
                    f.at = 0.
                }
                self.bar.target = 1.;
            }
            Some(Hand::Close) => {
                self.page.target = 0.;
                self.bar.target = 0.;
            }
            Some(Hand::Rail(t)) => {
                f.at = t;
                self.held.target = 0.;
                if t >= f.length {
                    self.playing = false;
                }
            }
            Some(Hand::Drum(m)) => m.release(&mut self.drums[m.id]),
            Some(Hand::Tap(_, _, i)) if i >= 0 => {
                self.cur = i as usize;
                self.playing = true;
                self.grow.target = 1.;
                self.bar.target = 1.;
                self.idle = 0.;
            }
            Some(Hand::Tap(x, y, -2)) => {
                if self.bar.target > 0. && y > 418. && y < 572. {
                    if x < 250. {
                        if f.at >= f.length {
                            f.at = 0.
                        }
                        self.playing = false;
                        self.bar.target = 0.;
                        self.grow.target = 0.;
                        return;
                    }
                    if x > 1030. {
                        if f.at >= f.length {
                            f.at = 0.
                        }
                        self.playing = !self.playing;
                        self.idle = 0.;
                        return;
                    }
                    if x > 925. {
                        self.page.target = 1.;
                        return;
                    }
                }
                self.bar.target = f64::from(self.bar.target == 0. || !self.playing);
            }
            _ => {}
        }
    }
    pub fn frame(&self) -> YoutubeFrame {
        let f = &self.films[self.cur];
        let t = if let Some(Hand::Rail(t)) = self.hand {
            t
        } else {
            f.at
        };
        let mut rows = Vec::new();
        let page = unit(self.page.x());
        let u = ease((page - 0.35) / 0.65);
        if u > 0. {
            for (id, &n) in COUNTS.iter().enumerate() {
                let right = id > 0;
                let offset = if right {
                    id as f64 - 1. - self.drums[0].x().clamp(0., 4.)
                } else {
                    0.
                };
                let a = u * unit(1. - offset.abs() * 2.1);
                if a <= 0.01 {
                    continue;
                }
                for i in 0..n {
                    let d = i as f64 - self.drums[id].x();
                    if d.abs() > LIMIT {
                        continue;
                    }
                    let on = unit(1. - d.abs());
                    let fade = a * unit(1.2 - d.abs() * 0.3);
                    rows.push(YoutubeRow {
                        right,
                        active: on > 0.5,
                        category: if right { id - 1 } else { i } as i32,
                        option: if right { i } else { self.val(i + 1) } as i32,
                        y: row(d) + offset * 90.,
                        size: if right { 100. } else { 84. } * (0.62 + 0.38 * ease(on)),
                        alpha: fade * (0.62 + 0.38 * on),
                        secondary: fade * (1. - on) * 0.9,
                    });
                }
            }
        }
        let sub = self.val(3);
        YoutubeFrame {
            grow: unit(self.grow.x()),
            page,
            bar: self.bar.x(),
            held: self.held.x().clamp(0., 1.15),
            knock: self.knock.x(),
            press: self.press.x(),
            dark: unit(self.dark.x()),
            pan: (self.pan * 0.05).sin(),
            position: t / f.length,
            progress: f.at / f.length,
            film: self.cur as i32,
            pick: if let Some(Hand::Tap(_, _, i)) = self.hand {
                i
            } else {
                -1
            },
            shot: f.shot(f.at),
            preview: f.shot(t),
            subtitle: sub as i32,
            playing: self.playing,
            title: f.title.clone(),
            caption: if sub > 0 {
                f.captions[sub - 1].clone()
            } else {
                String::new()
            },
            films: self
                .films
                .iter()
                .map(|f| YoutubeFilm {
                    title: f.title.clone(),
                    by: f.by.clone(),
                    duration: time(f.length),
                    progress: f.at / f.length,
                    picture: f.shot(f.at),
                })
                .collect(),
            rows,
            elapsed: digits(t),
            duration: digits(f.length),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn advance(y: &mut Youtube, n: usize) {
        for _ in 0..n {
            y.step()
        }
    }
    fn tap(y: &mut Youtube, x: f64, b: f64) {
        y.down(x, b);
        y.up();
        advance(y, 360)
    }
    #[test]
    fn choose_cancel_pause_resume_and_leave() {
        for calm in [false, true] {
            let mut y = Youtube::new(calm);
            assert!(y.quiet());
            y.down(400., 300.);
            y.drag(430., 300.);
            y.up();
            assert!(!y.is_playing());
            for (i, (x, b, _, _)) in RECTS.into_iter().enumerate() {
                tap(&mut y, x + 10., b + 10.);
                assert_eq!(y.cur, i);
                assert!(y.is_playing());
                tap(&mut y, 1140., 495.);
                assert!(!y.is_playing());
                assert!(y.quiet());
                tap(&mut y, 1140., 495.);
                assert!(y.is_playing());
                tap(&mut y, 141., 495.);
                advance(&mut y, 360);
                assert!(y.quiet());
            }
        }
    }
    #[test]
    fn seek_previews_without_committing_and_auto_hide() {
        let mut y = Youtube::new(true);
        tap(&mut y, 400., 300.);
        advance(&mut y, 600);
        assert_eq!(y.bar.target, 0.);
        tap(&mut y, 640., 300.);
        let at = y.films[0].at;
        y.down(400., 640.);
        y.drag(1000., 640.);
        y.step();
        assert_eq!(y.frame().preview, 2);
        assert_eq!(y.films[0].at, at);
        y.drag(700., 640.);
        y.up();
        assert_eq!(y.films[0].at, 618.);
        y.down(0., 624.);
        y.drag(1400., 624.);
        y.up();
        assert!(!y.is_playing());
        tap(&mut y, 1140., 495.);
        assert!(y.films[0].at < 2.);
    }
    #[test]
    fn drums_hold_choices_until_explicit_close() {
        for calm in [true, false] {
            let mut y = Youtube::new(calm);
            tap(&mut y, 400., 300.);
            tap(&mut y, 985., 495.);
            y.down(200., 352.);
            y.drag(200., 235.);
            y.up();
            advance(&mut y, 300);
            tap(&mut y, 850., 590.);
            tap(&mut y, 200., 480.);
            tap(&mut y, 850., 590.);
            assert_eq!(y.choices(), [0, 4, 2, 0, 0]);
            assert_eq!(y.page.target, 1.);
            assert!(
                y.frame()
                    .rows
                    .iter()
                    .any(|r| r.active && r.right && r.size == 100.)
            );
            tap(&mut y, 1184., 84.);
            assert_eq!(y.bar.target, 0.);
            assert_eq!(y.frame().subtitle, 2);
        }
    }
    #[test]
    fn sleep_and_wake_and_retarget() {
        let mut y = Youtube::new(false);
        y.down(400., 300.);
        y.up();
        advance(&mut y, 30);
        let before = y.grow.x();
        assert!(before > 0. && before < 1.);
        y.down(141., 495.);
        y.up();
        assert_eq!(y.grow.x(), before);
        advance(&mut y, 600);
        assert!(y.quiet());
        let mut y = Youtube::new(true);
        tap(&mut y, 400., 300.);
        y.drums[5].target = 4.;
        y.films[0].at = 1120.;
        y.step();
        y.step();
        assert_eq!(y.dark.x(), 1.);
        tap(&mut y, 600., 300.);
        assert_eq!(y.films[0].at, 0.);
        assert!(!y.is_playing());
        tap(&mut y, 1140., 495.);
        y.drums[5].target = 1.;
        y.step();
        assert!(y.sleep > 899.);
        y.sleep = STEP;
        y.step();
        assert!(!y.is_playing());
    }
}
