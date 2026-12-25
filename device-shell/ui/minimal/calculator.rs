#[derive(Clone, Debug, PartialEq)]
pub struct CalcButton {
    pub key: String,
    pub x: f64,
    pub y: f64,
    pub press: f64,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CalcSlot {
    pub glyph: String,
    pub x: f64,
    pub lift: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CalculatorFrame {
    pub expression: String,
    pub message: i32,
    pub error: bool,
    pub size: f64,
    pub buttons: Vec<CalcButton>,
    pub slots: Vec<CalcSlot>,
}

use super::motion::{HZ, Spring};
use std::cmp::Ordering;

const KEYS: [&str; 19] = [
    "7", "8", "9", "/", "4", "5", "6", "*", "1", "2", "3", "-", "0", ".", "=", "+", "AC", "sign",
    "back",
];

// Little-endian decimal digits. Twenty operands can exceed any primitive integer.
#[derive(Clone)]
struct Nat(Vec<u32>);

impl Nat {
    fn new(mut digits: Vec<u32>) -> Self {
        while digits.last() == Some(&0) {
            digits.pop();
        }
        Self(digits)
    }
    fn cmp(&self, other: &Self) -> Ordering {
        self.0
            .len()
            .cmp(&other.0.len())
            .then_with(|| self.0.iter().rev().cmp(other.0.iter().rev()))
    }
    fn mul(&self, other: &Self) -> Self {
        let mut out = vec![0; self.0.len() + other.0.len()];
        for (i, a) in self.0.iter().enumerate() {
            for (j, b) in other.0.iter().enumerate() {
                out[i + j] += a * b;
            }
        }
        let mut carry = 0;
        for d in &mut out {
            *d += carry;
            carry = *d / 10;
            *d %= 10;
        }
        Self::new(out)
    }
    // Subtraction is only called with the larger magnitude first.
    fn combine(&self, other: &Self, subtract: bool) -> Self {
        let mut carry = 0i32;
        let mut out = Vec::new();
        for i in 0..=self.0.len().max(other.0.len()) {
            let a = self.0.get(i).copied().unwrap_or(0) as i32;
            let b = other.0.get(i).copied().unwrap_or(0) as i32;
            let v = a + carry + if subtract { -b } else { b };
            out.push(v.rem_euclid(10) as u32);
            carry = v.div_euclid(10);
        }
        Self::new(out)
    }
    fn next_digit(&mut self, digit: u32, den: &Self) -> u8 {
        if digit != 0 || !self.0.is_empty() {
            self.0.insert(0, digit);
        }
        let mut n = 0;
        while self.cmp(den) != Ordering::Less {
            *self = self.combine(den, true);
            n += 1;
        }
        n
    }
}

struct Fraction {
    n: Nat,
    d: Nat,
    negative: bool,
}

impl Fraction {
    fn parse(s: &str) -> Self {
        let n = Nat::new(s.chars().rev().filter_map(|c| c.to_digit(10)).collect());
        let mut d = vec![0; s.split_once('.').map_or(0, |(_, f)| f.len())];
        d.push(1);
        Self {
            n,
            d: Nat(d),
            negative: s.starts_with('-'),
        }
    }
    fn add(self, other: Self) -> Self {
        let a = self.n.mul(&other.d);
        let b = other.n.mul(&self.d);
        let sub = self.negative != other.negative;
        let (n, negative) = if a.cmp(&b) == Ordering::Less {
            (b.combine(&a, sub), other.negative)
        } else {
            (a.combine(&b, sub), self.negative)
        };
        Self {
            n,
            negative,
            d: self.d.mul(&other.d),
        }
    }
    fn render(self) -> Result<String, i32> {
        if self.n.0.is_empty() {
            return Ok("0".into());
        }
        let mut rem = Nat(vec![]);
        let mut digits = Vec::new();
        for d in self.n.0.into_iter().rev() {
            let q = rem.next_digit(d, &self.d);
            if q != 0 || !digits.is_empty() {
                digits.push(q)
            }
        }
        if digits.len() > 18 {
            return Err(2);
        }
        let below_one = digits.is_empty();
        if below_one {
            digits.push(0)
        }
        let len = digits.len();
        for _ in 0..18 {
            digits.push(rem.next_digit(0, &self.d))
        }
        let places = if below_one {
            if digits[1] == 0 { 17 } else { 16 }
        } else {
            16usize.saturating_sub(len)
        };
        let round = digits[len + places] >= 5;
        digits.truncate(len + places);
        if round {
            let mut i = digits.len();
            while i > 0 && digits[i - 1] == 9 {
                digits[i - 1] = 0;
                i -= 1;
            }
            if i == 0 {
                digits.insert(0, 1)
            } else {
                digits[i - 1] += 1
            }
        }
        if digits.iter().all(|d| *d == 0) {
            return Err(3);
        }
        let mut s: String = digits.into_iter().map(|d| char::from(b'0' + d)).collect();
        if places > 0 {
            s.insert(s.len() - places, '.');
            s.truncate(s.trim_end_matches('0').trim_end_matches('.').len());
        }
        if self.negative {
            s.insert(0, '-')
        }
        Ok(s)
    }
}

fn evaluate(terms: &[String]) -> Result<String, i32> {
    let mut sum = Fraction::parse("0");
    let mut term = Fraction::parse(&terms[0]);
    for pair in terms[1..].chunks_exact(2) {
        let mut rhs = Fraction::parse(&pair[1]);
        match pair[0].as_str() {
            "*" | "/" => {
                if pair[0] == "/" {
                    if rhs.n.0.is_empty() {
                        return Err(1);
                    }
                    std::mem::swap(&mut rhs.n, &mut rhs.d);
                }
                term.n = term.n.mul(&rhs.n);
                term.d = term.d.mul(&rhs.d);
                term.negative ^= rhs.negative;
            }
            _ => {
                sum = sum.add(term);
                rhs.negative ^= pair[0] == "-";
                term = rhs;
            }
        }
    }
    sum.add(term).render()
}

fn center(i: usize) -> (f64, f64) {
    if i < 16 {
        (672. + (i % 4) as f64 * 164., 117. + (i / 4) as f64 * 162.)
    } else {
        (116. + (i - 16) as f64 * 180., 603.)
    }
}

pub struct Calculator {
    calm: bool,
    keys: [Spring; 19],
    slots: [Spring; 28],
    velocity: [f64; 28],
    terms: Vec<String>,
    solved: Option<String>,
    problem: i32,
    warning: i32,
    timeout: u32,
    pressed: Option<usize>,
    settled: bool,
}

impl Calculator {
    pub fn new(calm: bool) -> Self {
        Self {
            calm,
            velocity: [0.; 28],
            keys: [Spring::new(0., 675., 0.66); 19],
            slots: [Spring::new(0., 440., 0.64); 28],
            terms: vec!["0".into()],
            solved: None,
            problem: 0,
            warning: 0,
            timeout: 0,
            pressed: None,
            settled: true,
        }
    }
    fn read(&self) -> String {
        self.solved
            .as_ref()
            .or_else(|| self.terms.iter().rev().step_by(2).find(|s| !s.is_empty()))
            .map_or_else(|| "0".into(), |s| s.replace('-', "−"))
    }
    fn warn(&mut self, code: i32) {
        self.warning = code;
        self.timeout = HZ * 135 / 100;
    }
    fn input(&mut self, k: &str) {
        self.warning = 0;
        let last = self.terms.len() - 1;
        match k {
            "AC" => {
                self.terms = vec!["0".into()];
                self.problem = 0;
                self.solved = None;
                return;
            }
            "back" => {
                if self.solved.take().is_some() {
                    return;
                }
                self.problem = 0;
                if last > 0 && self.terms[last].is_empty() {
                    self.terms.truncate(last - 1)
                } else {
                    self.terms[last].pop();
                    if last == 0 && self.terms[0].is_empty() {
                        self.terms[0].push('0')
                    }
                }
                return;
            }
            "=" => {
                if matches!(self.terms[last].as_str(), "" | "-") {
                    self.warn(4);
                    return;
                }
                match evaluate(&self.terms) {
                    Ok(s) => {
                        self.problem = 0;
                        self.solved = Some(s);
                    }
                    Err(code) => self.problem = code,
                }
                return;
            }
            _ => {}
        }
        let op = "+-*/".contains(k);
        if self.problem != 0 {
            if !op && k != "sign" {
                self.terms[last].clear()
            }
            self.problem = 0;
        }
        if let Some(s) = self.solved.take() {
            self.terms = vec![if op || k == "sign" { s } else { "0".into() }];
        }
        let last = self.terms.len() - 1;
        let e = &mut self.terms[last];
        if op {
            if e.is_empty() || e == "-" {
                if last > 0 {
                    e.clear();
                    self.terms[last - 1] = k.into();
                } else {
                    *e = "0".into()
                }
            } else if last < 38 {
                self.terms.extend([k.into(), String::new()])
            } else {
                self.warn(5)
            }
        } else if k == "sign" {
            if e.starts_with('-') {
                e.remove(0);
                if e.is_empty() {
                    e.push('0')
                }
            } else {
                e.insert(0, '-')
            }
        } else if k == "." {
            if !e.contains('.') {
                if e.is_empty() || e == "-" {
                    e.push('0')
                }
                e.push('.');
            }
        } else if e.bytes().filter(u8::is_ascii_digit).count() >= 16 {
            self.warn(6)
        } else {
            if e == "0" || e == "-0" {
                e.pop();
            }
            e.push_str(k);
        }
    }
    pub fn down(&mut self, x: f64, y: f64) {
        if y < 34. || (y >= 676. && (440.0..=840.).contains(&x)) {
            return;
        }
        let Some(i) = (0..19).find(|&i| {
            let (cx, cy) = center(i);
            (x - cx).abs() < 77. && (y - cy).abs() < 75.
        }) else {
            return;
        };
        self.pressed = Some(i);
        self.settled = false;
        let old = self.read();
        self.input(KEYS[i]);
        let mut before = old.chars().rev();
        let next = self.read();
        for (i, c) in next.chars().rev().enumerate() {
            if before.next() != Some(c) {
                let v = &mut self.velocity[i];
                let target = (*v - 720.).clamp(-960., 0.);
                self.slots[i].kick(target - *v);
                *v = target;
            }
        }
    }
    pub fn drag(&mut self, _x: f64, _y: f64) {}
    pub fn up(&mut self) {
        self.pressed = None;
        self.settled = false;
    }
    pub fn step(&mut self) {
        self.timeout = self.timeout.saturating_sub(1);
        if self.timeout == 0 {
            self.warning = 0
        }
        self.settled = true;
        for (i, s) in self.keys.iter_mut().enumerate() {
            let target = f64::from(self.pressed == Some(i));
            s.step(target, self.calm);
            self.settled &= s.x == target;
        }
        // Spring integrates position from the new velocity each tick.
        for (s, v) in self.slots.iter_mut().zip(&mut self.velocity) {
            let old = s.x;
            s.step(0., self.calm);
            *v = if s.x == 0. {
                0.
            } else {
                (s.x - old) * HZ as f64
            };
            self.settled &= s.x == 0.;
        }
    }
    pub fn quiet(&self) -> bool {
        self.settled && self.warning == 0
    }
    fn expression(&self) -> String {
        let end = self.terms.len() - usize::from(self.solved.is_none() && self.problem == 0);
        let expr = self.terms[..end]
            .join(" ")
            .replace('-', "−")
            .replace('*', "×")
            .replace('/', "÷");
        let mut width = 0;
        for (i, c) in expr.char_indices().rev() {
            // Onest Medium advances in thousandths of an em.
            width += match c {
                ' ' => 274,
                '.' => 263,
                '0'..='9' => [663, 372, 564, 604, 634, 616, 623, 507, 623, 620][c as usize - 48],
                _ => 564,
            };
            if width * 34 > 420000 {
                return format!("...{}", &expr[i + c.len_utf8()..]);
            }
        }
        expr
    }
    pub fn frame(&self) -> CalculatorFrame {
        let text = self.read();
        let span = |c| match c {
            '.' => 0.27,
            '−' => 0.62,
            _ => 0.655,
        };
        let size = (462. / text.chars().map(span).sum::<f64>()).min(208.);
        let mut x = 527.;
        let slots = text
            .chars()
            .rev()
            .zip(&self.slots)
            .map(|(c, s)| {
                let width = span(c) * size;
                x -= width;
                CalcSlot {
                    glyph: c.to_string(),
                    x: x + width / 2.,
                    lift: s.x,
                }
            })
            .collect();
        let buttons = KEYS
            .iter()
            .enumerate()
            .map(|(i, &k)| {
                let (x, y) = center(i);
                let active = self.terms.last().unwrap().is_empty()
                    && self.terms.iter().rev().nth(1).is_some_and(|v| v == k);
                CalcButton {
                    key: k.into(),
                    x,
                    y,
                    press: self.keys[i].x,
                    active,
                }
            })
            .collect();
        CalculatorFrame {
            expression: self.expression(),
            message: if self.problem != 0 {
                self.problem
            } else {
                self.warning
            },
            error: self.problem != 0,
            size,
            buttons,
            slots,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tap(c: &mut Calculator, k: &str) {
        let (x, y) = center(KEYS.iter().position(|&v| v == k).unwrap());
        c.down(x, y);
        c.step();
        c.up();
    }
    fn enter(c: &mut Calculator, s: &str) {
        for k in s.chars() {
            tap(c, &k.to_string())
        }
    }
    #[test]
    fn exact_precedence_rounding_and_editing() {
        let mut c = Calculator::new(true);
        enter(&mut c, "0.1+0.2*3=");
        assert_eq!(c.read(), "0.7");
        tap(&mut c, "back");
        assert_eq!(c.read(), "3");
        enter(&mut c, "-/3=");
        assert_eq!(c.read(), "0.3");
        tap(&mut c, "sign");
        enter(&mut c, "+1=");
        assert_eq!(c.read(), "0.7");
        enter(&mut c, "2/3=");
        assert_eq!(c.read(), "0.6666666666666667");
        enter(
            &mut c,
            "9999999999999999*9999999999999999/9999999999999999=",
        );
        assert_eq!(c.read(), "9999999999999999");
        c.step();
        assert!(c.quiet());
    }
    #[test]
    fn errors_limits_and_recovery() {
        let mut c = Calculator::new(true);
        enter(&mut c, "5/=");
        assert_eq!(c.frame().message, 4);
        enter(&mut c, "0=");
        assert_eq!(c.frame().message, 1);
        enter(&mut c, "2=");
        assert_eq!(c.read(), "2.5");
        enter(&mut c, "12345678901234567");
        assert_eq!(c.frame().message, 6);
        for _ in 0..324 {
            c.step()
        }
        assert!(c.quiet());
        enter(&mut c, "*1000=");
        assert_eq!(c.problem, 2);
        tap(&mut c, "AC");
        enter(&mut c, "1/1000000000/1000000000=");
        assert_eq!(c.problem, 3);
        tap(&mut c, "AC");
        enter(&mut c, &"1+".repeat(20));
        assert_eq!(c.frame().message, 5);
        assert_eq!(c.terms.len(), 39);
    }
    #[test]
    fn interrupt_press_and_ignore_gaps() {
        let mut c = Calculator::new(false);
        c.down(754., 117.);
        assert_eq!(c.read(), "0");
        c.down(672., 117.);
        for _ in 0..8 {
            c.step()
        }
        let f = c.frame();
        assert!(f.buttons[0].press > 0. && f.slots[0].lift < 0.);
        c.up();
        c.down(836., 117.);
        assert_eq!(c.frame().slots[0].lift, f.slots[0].lift);
        c.up();
        for _ in 0..720 {
            c.step()
        }
        assert!(c.quiet());
        tap(&mut c, "+");
        assert!(c.frame().buttons[15].active);
        tap(&mut c, "back");
        assert_eq!(c.read(), "78");
    }
}
