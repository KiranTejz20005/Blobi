//! The Calculator widget's sums: the four-function kind.
use super::js::num;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Subtract,
    Multiply,
    Divide,
}
impl Op {
    pub const fn sign(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Subtract => "−",
            Op::Multiply => "×",
            Op::Divide => "÷",
        }
    }
    fn of(self, a: f64, b: f64) -> f64 {
        match self {
            Op::Add => a + b,
            Op::Subtract => a - b,
            Op::Multiply => a * b,
            Op::Divide => a / b,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Calc {
    pub display: String,
    /// The left side of a sum in progress.
    pub stored: Option<f64>,
    pub op: Option<Op>,
    /// The next digit starts a new number rather than extending this one.
    pub fresh: bool,
}
impl Default for Calc {
    fn default() -> Calc {
        Calc { display: "0".into(), stored: None, op: None, fresh: true }
    }
}

const DIGITS: usize = 10;

/// Ten significant digits, which hides 0.1 + 0.2 and keeps it on the display.
fn format(v: f64) -> String {
    if !v.is_finite() {
        return "Error".into();
    }
    let text = num(format!("{v:.*e}", DIGITS - 1).parse().unwrap_or(v));
    if text.chars().count() <= DIGITS + 2 {
        return text;
    }
    // `toExponential(4)`
    let e = format!("{v:.4e}");
    match e.split_once('e') {
        Some((m, x)) if !x.starts_with('-') => format!("{m}e+{x}"),
        _ => e,
    }
}

impl Calc {
    fn value(&self) -> f64 {
        self.display.parse().unwrap_or(f64::NAN)
    }
    fn error(&self) -> bool {
        self.display == "Error"
    }
    pub fn digit(mut self, d: char) -> Calc {
        if self.fresh || self.error() {
            self.display = if d == '.' { "0.".into() } else { d.into() };
            self.fresh = false;
            return self;
        }
        let full = self.display.chars().filter(char::is_ascii_digit).count() >= DIGITS;
        if (d == '.' && self.display.contains('.')) || full {
            return self;
        }
        if self.display == "0" && d != '.' {
            self.display.clear();
        }
        self.display.push(d);
        self
    }
    pub fn op(self, op: Op) -> Calc {
        if self.error() {
            return Calc::default();
        }
        // A second operator straight after the first only changes its mind.
        if let (Some(o), Some(left), false) = (self.op, self.stored, self.fresh) {
            let display = format(o.of(left, self.value()));
            let ok = display != "Error";
            return Calc { stored: ok.then(|| display.parse().unwrap_or(0.0)), op: ok.then_some(op), fresh: true, display };
        }
        Calc { stored: Some(self.value()), op: Some(op), fresh: true, ..self }
    }
    pub fn equals(self) -> Calc {
        match (self.op, self.stored) {
            (Some(o), Some(left)) => Calc { display: format(o.of(left, self.value())), ..Calc::default() },
            _ => Calc { fresh: true, ..self },
        }
    }
    pub fn percent(self) -> Calc {
        if self.error() {
            Calc::default()
        } else {
            Calc { display: format(self.value() / 100.0), fresh: true, ..self }
        }
    }
    pub fn negate(mut self) -> Calc {
        if !self.error() && self.display != "0" {
            self.display = self.display.strip_prefix('-').map_or_else(|| format!("-{}", self.display), String::from);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(s: &str) -> Calc {
        s.chars().fold(Calc::default(), |c, k| match k {
            '+' => c.op(Op::Add),
            '-' => c.op(Op::Subtract),
            '*' => c.op(Op::Multiply),
            '/' => c.op(Op::Divide),
            '=' => c.equals(),
            '%' => c.percent(),
            'n' => c.negate(),
            d => c.digit(d),
        })
    }

    #[test]
    fn sums() {
        for (typed, shown) in [
            ("0.1+0.2=", "0.3"),
            ("12+3*2=", "30"),
            ("5+*3=", "15"),
            ("1/0=", "Error"),
            ("1/0=7", "7"),
            ("50%", "0.5"),
            ("7n", "-7"),
            ("0n", "0"),
            ("1..5", "1.5"),
            ("12345678901", "1234567890"),
            ("9999999999*9999999999=", "1.0000e+20"),
            ("1/3=", "0.3333333333"),
        ] {
            assert_eq!(keys(typed).display, shown, "{typed}");
        }
    }
}
