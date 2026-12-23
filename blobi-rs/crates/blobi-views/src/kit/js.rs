//! Numbers written the way JavaScript writes them, so the same reading gives the same text.

/// `Math.round`: halves go up, also below zero.
pub fn round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 {
        f + 1.0
    } else {
        f
    }
}

/// `x.toFixed(digits)`: an exact half goes away from zero.
pub fn fixed(x: f64, digits: usize) -> String {
    if !x.is_finite() || x.abs() >= 1e21 {
        return num(x);
    }
    // Rust rounds an exact half to even. The exact value of a double has at most 1074 decimals;
    // a tie shows within 60 for anything of a size this app meets.
    let exact = format!("{:.*}", digits + 60, x.abs());
    let (head, tail) = exact.split_at(exact.len() - 60);
    let tie = tail.starts_with('5') && tail[1..].bytes().all(|b| b == b'0');
    let mut out = if tie { bump(head.trim_end_matches('.')) } else { format!("{:.*}", digits, x.abs()) };
    // JavaScript keeps the sign of what it rounded: (-0.4).toFixed(0) is "-0".
    if x < 0.0 {
        out.insert(0, '-');
    }
    out
}

/// `Number(x.toPrecision(digits))`: an exact half goes away from zero.
pub fn precise(x: f64, digits: usize) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    // As in `fixed`, the digits after the last one tell a tie.
    let exact = format!("{:.*e}", digits + 59, x.abs());
    let (figures, power) = exact.split_once('e').unwrap_or((&exact, "0"));
    let (head, tail) = figures.split_at(digits + 1);
    let head = if tail.as_bytes().first().is_some_and(|b| *b >= b'5') { bump(head) } else { head.to_string() };
    format!("{head}e{power}").parse::<f64>().unwrap_or(x.abs()).copysign(x)
}

/// One more in the last place of a plain decimal.
fn bump(s: &str) -> String {
    let mut b = s.as_bytes().to_vec();
    for i in (0..b.len()).rev() {
        match b[i] {
            b'.' => {}
            b'9' => b[i] = b'0',
            _ => {
                b[i] += 1;
                return String::from_utf8(b).unwrap_or_default();
            }
        }
    }
    b.insert(0, b'1');
    String::from_utf8(b).unwrap_or_default()
}

/// `String(x)` for a number.
pub fn num(x: f64) -> String {
    if x.is_nan() {
        "NaN".into()
    } else if x.is_infinite() {
        if x > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        }
    } else if x == 0.0 {
        "0".into()
    } else if x.abs() >= 1e21 || x.abs() < 1e-6 {
        let s = format!("{x:e}");
        if s.contains("e-") {
            s
        } else {
            s.replace('e', "e+")
        }
    } else {
        format!("{x}")
    }
}

/// `String(n).padStart(2, '0')`
pub fn pad2(n: impl std::fmt::Display) -> String {
    format!("{n:0>2}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_like_javascript() {
        assert_eq!([round(2.5), round(-2.5), round(-2.6), round(0.49999999999999994)], [3.0, -2.0, -3.0, 0.0]);
        assert_eq!(fixed(2.5, 0), "3");
        assert_eq!(fixed(1.005, 2), "1.00"); // the double is just under
        assert_eq!(fixed(0.125, 2), "0.13");
        assert_eq!(fixed(9.5, 0), "10");
        assert_eq!(fixed(-1.5, 0), "-2");
        assert_eq!(fixed(1234.5678, 1), "1234.6");
    }

    #[test]
    fn keeps_so_many_figures() {
        assert_eq!([precise(0.621371, 6), precise(1.609344498, 6), precise(100000.5, 6), precise(999999.7, 6)], [0.621371, 1.60934, 100001.0, 1e6]);
        assert_eq!([precise(-40.0, 6), precise(0.000012345678, 6), precise(0.0, 6)], [-40.0, 0.0000123457, 0.0]);
    }

    #[test]
    fn writes_numbers_like_javascript() {
        assert_eq!(num(0.1 + 0.2), "0.30000000000000004");
        assert_eq!(num(100.0), "100");
        assert_eq!(num(1e21), "1e+21");
        assert_eq!(num(1.5e-7), "1.5e-7");
        assert_eq!(pad2(7), "07");
        assert_eq!(pad2(123), "123");
    }
}
