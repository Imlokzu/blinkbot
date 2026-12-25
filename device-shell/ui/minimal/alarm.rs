#[derive(Clone, Debug, PartialEq)]
pub struct AlarmRow {
    pub days: i32,
    pub enabled: bool,
    pub picked: bool,
    pub switching: bool,
    pub deleting: bool,
    pub h1: String,
    pub h2: String,
    pub m1: String,
    pub m2: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct AlarmFrame {
    pub count: i32,
    pub days: i32,
    pub wait_days: i32,
    pub hours: i32,
    pub minutes: i32,
    pub pressed: i32,
    pub enabled: bool,
    pub ringing: bool,
    pub snoozed: bool,
    pub listing: bool,
    pub previous: bool,
    pub next: bool,
    pub rise: f64,
    pub swell: f64,
    pub light: f64,
    pub push: f64,
    pub mask: String,
    pub wave: String,
    pub digits: Vec<String>,
    pub rays: Vec<f64>,
    pub rows: Vec<AlarmRow>,
}

use super::motion::{HZ, STEP, Spring};
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Edit,
    List,
    Ring,
    Nap,
}

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    List,
    Add,
    Toggle,
    Hour,
    Minute,
    Minus,
    Plus,
    Sun,
    Day(usize),
    Once,
    Back,
    Prev,
    Next,
    Pick(usize),
    Switch(usize),
    Delete(usize),
    Stop,
    Snooze,
}

struct Touch {
    id: Hit,
    x: f64,
    y: f64,
    start: f64,
    minute: i64,
    moved: bool,
    held: u32,
}

struct Entry {
    minute: i64,
    days: i32,
    on: bool,
    nap: Option<i64>,
}

impl Entry {
    fn matches(&self, day: i64) -> bool {
        self.days == 0 || self.days & (1 << ((day + 3) % 7)) != 0
    }

    fn next(&self, now: i64) -> i64 {
        if let Some(nap) = self.nap {
            return nap;
        }
        let day = now / 1440;
        for d in day..=day + 7 {
            let t = d * 1440 + self.minute;
            if t > now && self.matches(d) {
                return t;
            }
        }
        unreachable!()
    }
}

pub struct Alarm {
    list: Vec<Entry>,
    selected: usize,
    page: usize,
    mode: Mode,
    touch: Option<Touch>,
    now: i64,
    tick: u32,
    age: f64,
    calm: bool,
    target: f64,
    rise: Spring,
    swell: Spring,
    light: Spring,
    push: Spring,
    rays: [Spring; 15],
    swell_velocity: f64,
}

fn digits(t: i64) -> Vec<String> {
    let m = t.rem_euclid(1440);
    format!("{:02}:{:02}", m / 60, m % 60)
        .chars()
        .map(|c| c.to_string())
        .collect()
}

fn wave(y: f64, k: f64) -> String {
    format!(
        "M659 {y} C815 {} 890 {} 1039 {} Q1128 {} 1211 {}",
        y + 54. * k,
        y - 76. * k,
        y - 20. * k,
        y + 14. * k,
        y - 18. * k
    )
}

impl Alarm {
    pub fn new(calm: bool) -> Self {
        Self {
            list: vec![Entry {
                minute: 420,
                days: 31,
                on: true,
                nap: None,
            }],
            selected: 0,
            page: 0,
            mode: Mode::Edit,
            touch: None,
            now: 1148,
            tick: 0,
            age: 0.,
            calm,
            target: 0.,
            rise: Spring::new(0., 430., 0.71),
            swell: Spring::new(0., 240., 0.54),
            light: Spring::new(1., 225., 1.),
            push: Spring::new(0., 630., 0.68),
            rays: [Spring::new(0., 490., 0.54); 15],
            swell_velocity: 0.,
        }
    }

    fn hit(&self, x: f64, y: f64) -> Option<Hit> {
        use Hit::*;
        if y < 34. || (y >= 676. && (440. ..=840.).contains(&x)) {
            return None;
        }
        if self.mode == Mode::Ring || self.mode == Mode::Nap {
            return match () {
                _ if self.mode == Mode::Nap && y < 166. && x > 820. => Some(List),
                _ if x < 640. && (355. ..530.).contains(&y) => Some(Stop),
                _ if x < 640. && (530. ..686.).contains(&y) && self.mode == Mode::Ring => {
                    Some(Snooze)
                }
                _ => None,
            };
        }
        if self.list.is_empty() {
            return (x < 660. && y > 345. && y < 565.).then_some(Add);
        }
        if self.mode == Mode::List {
            if y < 166. {
                return if x < 340. {
                    Some(Back)
                } else if x > 1030. {
                    Some(Add)
                } else {
                    None
                };
            }
            if y >= 570. {
                return if x < 385. && self.page > 0 {
                    Some(Prev)
                } else if x > 880. && (self.page + 1) * 3 < self.list.len() {
                    Some(Next)
                } else {
                    None
                };
            }
            let i = self.page * 3 + ((y - 166.) / 134.) as usize;
            return (i < self.list.len()).then_some(if x < 905. {
                Pick(i)
            } else if x < 1082. {
                Switch(i)
            } else {
                Delete(i)
            });
        }
        if y < 160. && x < 645. {
            return Some(if x < 324. {
                List
            } else if x < 461. {
                Add
            } else {
                Toggle
            });
        }
        if y >= 545. {
            return Some(if x >= 980. {
                Once
            } else {
                Day((((x - 45.) / 131.) as usize).min(6))
            });
        }
        if x >= 645. {
            return Some(Sun);
        }
        if y >= 369. {
            return if x >= 526. {
                Some(Plus)
            } else if x >= 404. {
                Some(Minus)
            } else {
                None
            };
        }
        Some(if x < 317. { Hour } else { Minute })
    }

    fn adjust(&mut self, m: i64) {
        let a = &mut self.list[self.selected];
        let previous = a.minute;
        a.minute = m.rem_euclid(1440);
        a.on = true;
        if previous != a.minute && !self.calm {
            let ray = &mut self.rays[(a.minute / 5 % 15) as usize];
            ray.jump(ray.x);
            ray.kick(280.);
            let v = (self.swell_velocity + 50.).clamp(-175., 175.);
            self.swell.kick(v - self.swell_velocity);
            self.swell_velocity = v;
        }
    }

    pub fn down(&mut self, x: f64, y: f64) {
        let Some(id) = self.hit(x, y) else { return };
        let minute = self.list.get(self.selected).map_or(0, |a| a.minute);
        self.touch = Some(Touch {
            id,
            x,
            y,
            start: self.rise.x,
            minute,
            moved: false,
            held: 0,
        });
        if matches!(id, Hit::Plus | Hit::Minus) {
            self.adjust(minute + if id == Hit::Plus { 1 } else { -1 });
        }
    }

    pub fn drag(&mut self, x: f64, y: f64) {
        let Some(d) = &mut self.touch else { return };
        let (dx, dy) = (x - d.x, d.y - y);
        d.moved |= dx.abs() + dy.abs() > 10.;
        if !d.moved {
            return;
        }
        let (id, m) = (d.id, d.minute);
        let round = |v: f64| (v + 0.5).floor() as i64;
        match id {
            Hit::Sun => {
                self.target = (d.start + dy * 0.62).clamp(-78., 78.);
                self.adjust(m + 5 * round(dy / 5.) + round(dx / 9.));
            }
            Hit::Hour => self.adjust(m + 60 * round(dy / 28.)),
            Hit::Minute => self.adjust(m + round(dy / 10.)),
            _ if self.hit(x, y) != Some(id) => self.touch = None,
            _ => {}
        }
    }

    fn edit(&mut self, i: usize) {
        self.selected = i;
        self.mode = if self.list[i].nap.is_some() {
            Mode::Nap
        } else {
            Mode::Edit
        };
    }

    fn toggle(&mut self, i: usize) {
        let a = &mut self.list[i];
        a.on = !a.on;
        a.nap = None;
    }

    pub fn up(&mut self) {
        use Hit::*;
        let Some(d) = self.touch.take() else { return };
        let s = self.selected;
        match d.id {
            Stop => {
                self.list[s].nap = None;
                self.list[s].on = self.list[s].days != 0;
                self.edit(s);
            }
            Snooze => {
                self.list[s].nap = Some(self.now + 9);
                self.mode = Mode::Nap;
            }
            List => {
                self.mode = Mode::List;
                self.page = s / 3;
            }
            Back => self.edit(s),
            Add => {
                let mut m = 420;
                for _ in 0..48 {
                    if !self.list.iter().any(|a| a.minute == m) {
                        break;
                    }
                    m = (m + 30) % 1440;
                }
                self.list.push(Entry {
                    minute: m,
                    days: 0,
                    on: true,
                    nap: None,
                });
                self.edit(self.list.len() - 1);
            }
            Next => self.page += 1,
            Prev => self.page -= 1,
            Toggle => self.toggle(s),
            Day(i) => self.list[s].days ^= 1 << i,
            Once => self.list[s].days = 0,
            Pick(i) => self.edit(i),
            Switch(i) => self.toggle(i),
            Delete(i) => {
                self.list.remove(i);
                self.selected = (s - usize::from(i < s)).min(self.list.len().saturating_sub(1));
                self.page = self.page.min(self.list.len().saturating_sub(1) / 3);
                if self.list.is_empty() {
                    self.mode = Mode::Edit;
                }
            }
            Hour | Minute if !d.moved => self.adjust(d.minute + if d.id == Hour { 60 } else { 1 }),
            Sun if !d.moved => {
                if self.list[s].on {
                    self.adjust(d.minute + 5)
                } else {
                    self.toggle(s)
                }
            }
            _ => {}
        }
    }

    fn ring(&mut self, i: usize) {
        self.touch = None;
        self.selected = i;
        self.mode = Mode::Ring;
        self.list[i].nap = None;
        self.age = 0.;
    }

    pub fn skip(&mut self) {
        if let Some((time, i)) = self
            .list
            .iter()
            .enumerate()
            .filter(|(_, a)| a.on)
            .map(|(i, a)| (a.next(self.now), i))
            .min()
        {
            self.now = time;
            self.tick = 0;
            self.ring(i);
        }
    }

    pub fn ringing(&self) -> bool {
        self.mode == Mode::Ring
    }

    /// The next enabled alarm within a day as HH:MM, for the home screen.
    pub fn upcoming(&self) -> Option<String> {
        let next = self.list.iter().filter(|a| a.on);
        let next = next.map(|a| a.next(self.now)).min()?;
        (next - self.now < 1440).then(|| digits(next).concat())
    }

    /// Local time, with `weekday` counted from Monday as 0.
    pub fn set_time(&mut self, seconds: f64, weekday: u32) {
        let day = i64::from((weekday + 4) % 7);
        let now = day * 1440 + (seconds / 60.0).floor() as i64;
        for entry in &mut self.list {
            entry.nap = entry.nap.map(|nap| nap - self.now + now);
        }
        self.now = now;
        self.tick = (seconds.rem_euclid(60.0) * f64::from(HZ)) as u32;
    }

    fn altitude(&self) -> f64 {
        match self.mode {
            Mode::Ring => 72.,
            Mode::Nap => -68.,
            _ => self
                .list
                .get(self.selected)
                .filter(|a| a.on)
                .map_or(-77., |a| -60. * (a.minute as f64 * PI / 720.).cos()),
        }
    }

    pub fn step(&mut self) {
        self.age += STEP;
        self.tick += 1;
        if self.tick >= 60 * HZ {
            self.tick = 0;
            self.now += 1;
            if self.mode != Mode::Ring
                && let Some(i) = self.list.iter().position(|a| {
                    a.on && a.nap.map_or_else(
                        || a.minute == self.now % 1440 && a.matches(self.now / 1440),
                        |t| t <= self.now,
                    )
                })
            {
                self.ring(i);
            }
        }
        if let Some(d) = &mut self.touch
            && matches!(d.id, Hit::Plus | Hit::Minus)
        {
            d.held += 1;
            if d.held >= 108 && (d.held - 108) % 24 == 0 {
                let delta = if d.id == Hit::Plus { 1 } else { -1 };
                self.adjust(self.list[self.selected].minute + delta);
            }
        }
        let sun = self.touch.as_ref().filter(|d| d.id == Hit::Sun);
        if let Some(d) = sun {
            if !d.moved {
                self.target = (d.start + 18.).min(78.);
            }
        } else {
            self.target = self.altitude();
        }
        self.rise.step(self.target, self.calm);
        let before = self.swell.x;
        self.swell
            .step(if sun.is_some() { 11. } else { 0. }, self.calm);
        self.swell_velocity = (self.swell.x - before) / STEP;
        self.light.step(
            f64::from(self.list.get(self.selected).is_some_and(|a| a.on)),
            self.calm,
        );
        self.push.step(f64::from(self.touch.is_some()), self.calm);
        for ray in &mut self.rays {
            ray.step(0., self.calm);
        }
    }

    pub fn quiet(&self) -> bool {
        self.touch.is_none()
            && (self.mode != Mode::Ring || self.calm)
            && self.rise.x == self.altitude()
            && self.swell.x == 0.
            && self.push.x == 0.
            && self.light.x == f64::from(self.list.get(self.selected).is_some_and(|a| a.on))
            && self.rays.iter().all(|r| r.x == 0.)
    }

    pub fn frame(&self) -> AlarmFrame {
        use Hit::*;
        let a = self.list.get(self.selected);
        let ringing = self.mode == Mode::Ring;
        let snoozed = self.mode == Mode::Nap;
        let minute = if ringing {
            self.now
        } else {
            a.map_or(0, |a| a.nap.unwrap_or(a.minute))
        };
        let wait = a.map_or(0, |a| (a.next(self.now) - self.now).max(0)) as i32;
        let pressed = self.touch.as_ref().map(|d| d.id);
        let beat = if ringing && !self.calm {
            (self.age * 11.).sin() * 11.
        } else {
            0.
        };
        let bend = 0.66 + self.swell.x * 0.025;
        AlarmFrame {
            count: self.list.len() as i32,
            days: a.map_or(0, |a| a.days),
            wait_days: wait / 1440,
            hours: wait / 60 % 24,
            minutes: wait % 60,
            enabled: a.is_some_and(|a| a.on),
            ringing,
            snoozed,
            listing: self.mode == Mode::List,
            previous: self.page > 0,
            next: (self.page + 1) * 3 < self.list.len(),
            pressed: match pressed {
                Some(Day(i)) => 20 + i as i32,
                Some(Once) => 27,
                _ => [
                    List, Add, Toggle, Hour, Minute, Minus, Plus, Sun, Back, Prev, Next, Stop,
                    Snooze,
                ]
                .iter()
                .position(|&id| Some(id) == pressed)
                .map_or(-1, |i| i as i32),
            },
            rise: self.rise.x,
            swell: self.swell.x,
            light: self.light.x,
            push: self.push.x,
            mask: wave(409., bend) + " L1235 720 H635 Z",
            wave: wave(436., bend),
            digits: digits(minute),
            rays: self
                .rays
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let len = ((if i % 2 == 0 { 39. } else { 19. }) + r.x + beat).clamp(6., 63.);
                    len.min(
                        (309. - self.rise.x) / (PI * i as f64 / 14.).sin().max(0.001)
                            - 207.
                            - self.swell.x,
                    )
                    .max(0.)
                })
                .collect(),
            rows: self
                .list
                .iter()
                .enumerate()
                .skip(self.page * 3)
                .take(3)
                .map(|(i, b)| {
                    let [h1, h2, _, m1, m2]: [String; 5] = digits(b.minute).try_into().unwrap();
                    AlarmRow {
                        h1,
                        h2,
                        m1,
                        m2,
                        days: b.days,
                        enabled: b.on,
                        picked: pressed == Some(Pick(i)),
                        switching: pressed == Some(Switch(i)),
                        deleting: pressed == Some(Delete(i)),
                    }
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tap(a: &mut Alarm, x: f64, y: f64) {
        a.down(x, y);
        a.up();
    }
    fn ticks(a: &mut Alarm, n: u32) {
        for _ in 0..n {
            a.step();
        }
    }

    #[test]
    fn adjustments_wrap_repeat_cancel_and_retarget() {
        let mut a = Alarm::new(false);
        ticks(&mut a, 1200);
        assert!(a.quiet());
        a.down(935., 330.);
        a.drag(953., 180.);
        ticks(&mut a, 20);
        assert_eq!(a.list[0].minute, 572);
        let rise = a.rise.x;
        a.up();
        a.down(935., 330.);
        assert_eq!(a.rise.x, rise);
        a.up();
        assert_eq!(a.list[0].minute, 577);
        a.down(150., 290.);
        a.drag(150., 262.);
        a.up();
        a.down(410., 300.);
        a.drag(410., 320.);
        a.up();
        assert_eq!(a.list[0].minute, 635);
        tap(&mut a, 150., 250.);
        tap(&mut a, 410., 250.);
        assert_eq!(a.list[0].minute, 696);
        a.adjust(1439);
        a.down(580., 434.);
        ticks(&mut a, 132);
        assert_eq!(a.list[0].minute, 2);
        a.drag(100., 250.);
        ticks(&mut a, 100);
        a.up();
        assert_eq!(a.list[0].minute, 2);
        for _ in 0..3 {
            tap(&mut a, 464., 434.);
        }
        assert_eq!(a.list[0].minute, 1439);
        ticks(&mut a, 1200);
        assert!(a.quiet());
    }

    #[test]
    fn repeat_snooze_and_one_shot() {
        let mut a = Alarm::new(true);
        assert_eq!((a.frame().hours, a.frame().minutes), (11, 52));
        tap(&mut a, 1110., 615.);
        tap(&mut a, 111., 615.);
        assert_eq!(a.list[0].next(a.now), 4 * 1440 + 420);
        a.skip();
        a.step();
        assert!(a.frame().ringing);
        assert_eq!(a.rise.x, 72.);
        tap(&mut a, 322., 622.);
        a.step();
        assert_eq!(a.frame().minutes, 9);
        assert_eq!(a.rise.x, -68.);
        tap(&mut a, 1110., 104.);
        tap(&mut a, 110., 106.);
        assert!(a.frame().snoozed);
        ticks(&mut a, 9 * 60 * HZ);
        assert!(a.frame().ringing);
        tap(&mut a, 320., 442.);
        assert!(a.frame().enabled);
        tap(&mut a, 1110., 615.);
        a.skip();
        tap(&mut a, 320., 442.);
        a.step();
        assert!(!a.frame().enabled && a.quiet());
        tap(&mut a, 935., 330.);
        assert!(a.frame().enabled);
        tap(&mut a, 548., 95.);
        assert!(!a.frame().enabled);
    }

    #[test]
    fn paging_selection_switches_and_empty_recovery() {
        let mut a = Alarm::new(true);
        for _ in 0..3 {
            tap(&mut a, 390., 88.);
        }
        tap(&mut a, 130., 100.);
        assert!(a.frame().previous);
        tap(&mut a, 130., 638.);
        assert!(a.frame().next);
        tap(&mut a, 991., 233.);
        assert!(!a.frame().rows[0].enabled);
        tap(&mut a, 1100., 638.);
        tap(&mut a, 200., 233.);
        assert_eq!(a.list[a.selected].minute, 510);
        tap(&mut a, 130., 100.);
        for _ in 0..4 {
            tap(&mut a, 1151., 233.);
        }
        assert_eq!(a.frame().count, 0);
        tap(&mut a, 220., 450.);
        assert_eq!(a.frame().count, 1);
    }
}
