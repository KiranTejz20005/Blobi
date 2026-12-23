//! CSS values: lengths, colours, gradients, shadows, filters, transforms.
use crate::geom::Color;

/// What relative units resolve against.
#[derive(Clone, Copy, Debug)]
pub struct Env {
    /// The element's own font size.
    pub em: f32,
    /// The viewport.
    pub vw: f32,
    pub vh: f32,
    /// `currentcolor`.
    pub color: Color,
}

impl Default for Env {
    fn default() -> Self {
        Env { em: 16.0, vw: 1920.0, vh: 640.0, color: Color::WHITE }
    }
}

/// `pct` of the container (1 = 100%) plus `px`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Len {
    pub pct: f32,
    pub px: f32,
}

impl Len {
    pub const ZERO: Len = Len { pct: 0.0, px: 0.0 };
    pub const fn px(px: f32) -> Len {
        Len { pct: 0.0, px }
    }
    pub fn at(&self, whole: f32) -> f32 {
        self.pct * whole + self.px
    }
}

/// Splits at `by` outside brackets and quotes.
pub fn split_top(s: &str, by: char) -> impl Iterator<Item = &str> {
    let mut rest = Some(s);
    std::iter::from_fn(move || {
        let s = rest?;
        let (mut depth, mut quote) = (0i32, None);
        for (i, c) in s.char_indices() {
            match (quote, c) {
                (Some(q), c) if c == q => quote = None,
                (Some(_), _) => {}
                (None, '"' | '\'') => quote = Some(c),
                (None, '(' | '[') => depth += 1,
                (None, ')' | ']') => depth -= 1,
                (None, c) if c == by && depth == 0 => {
                    rest = Some(&s[i + c.len_utf8()..]);
                    return Some(s[..i].trim());
                }
                _ => {}
            }
        }
        rest = None;
        Some(s.trim())
    })
}

/// Words separated by spaces outside brackets.
pub fn words(s: &str) -> impl Iterator<Item = &str> {
    split_top(s, ' ').filter(|w| !w.is_empty())
}

/// `name(args)` split into its two parts.
pub fn call(s: &str) -> Option<(&str, &str)> {
    let s = s.trim();
    let open = s.find('(')?;
    let inner = s.strip_suffix(')')?;
    Some((&s[..open], &inner[open + 1..]))
}

/// A sum or product of lengths: numbers, units, `calc`, `min`, `max`, `clamp`.
pub fn length(s: &str, env: &Env) -> Option<Len> {
    let mut p = Expr { s: s.as_bytes(), i: 0, env };
    let v = p.sum()?;
    p.space();
    (p.i == p.s.len()).then_some(v)
}

/// A plain number, or a percentage as a fraction.
pub fn number(s: &str) -> Option<f32> {
    let s = s.trim();
    match s.strip_suffix('%') {
        Some(n) => Some(n.trim().parse::<f32>().ok()? / 100.0),
        None => s.parse().ok().or_else(|| length(s, &Env::default()).filter(|l| l.pct == 0.0).map(|l| l.px)),
    }
}

struct Expr<'a> {
    s: &'a [u8],
    i: usize,
    env: &'a Env,
}

impl Expr<'_> {
    fn space(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        self.space();
        let hit = self.s.get(self.i) == Some(&c);
        self.i += hit as usize;
        hit
    }
    fn sum(&mut self) -> Option<Len> {
        let mut v = self.product()?;
        loop {
            if self.eat(b'+') {
                let r = self.product()?;
                v = Len { pct: v.pct + r.pct, px: v.px + r.px };
            } else if self.eat(b'-') {
                let r = self.product()?;
                v = Len { pct: v.pct - r.pct, px: v.px - r.px };
            } else {
                return Some(v);
            }
        }
    }
    fn product(&mut self) -> Option<Len> {
        let mut v = self.atom()?;
        loop {
            if self.eat(b'*') {
                let r = self.atom()?;
                // One side of a CSS product is always a plain number.
                v = if r.pct == 0.0 { Len { pct: v.pct * r.px, px: v.px * r.px } } else { Len { pct: r.pct * v.px, px: r.px * v.px } };
            } else if self.eat(b'/') {
                let r = self.atom()?;
                v = Len { pct: v.pct / r.px, px: v.px / r.px };
            } else {
                return Some(v);
            }
        }
    }
    fn atom(&mut self) -> Option<Len> {
        self.space();
        if self.eat(b'(') {
            let v = self.sum()?;
            return self.eat(b')').then_some(v);
        }
        let start = self.i;
        if self.s.get(self.i)?.is_ascii_alphabetic() {
            while self.s.get(self.i).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'-') {
                self.i += 1;
            }
            let name = std::str::from_utf8(&self.s[start..self.i]).ok()?;
            if !self.eat(b'(') {
                return None;
            }
            let mut args = vec![self.sum()?];
            while self.eat(b',') {
                args.push(self.sum()?);
            }
            if !self.eat(b')') {
                return None;
            }
            // Comparing a percentage needs the container, so those keep their first argument.
            let less = |a: Len, b: Len| if b.px < a.px { b } else { a };
            let more = |a: Len, b: Len| if b.px > a.px { b } else { a };
            return match name {
                "calc" => Some(args[0]),
                "min" => args.into_iter().reduce(less),
                "max" => args.into_iter().reduce(more),
                "clamp" if args.len() == 3 => Some(more(args[0], less(args[1], args[2]))),
                _ => None,
            };
        }
        while self.s.get(self.i).is_some_and(|c| c.is_ascii_digit() || matches!(c, b'.' | b'-' | b'+') && (self.i == start || *c == b'.')) {
            self.i += 1;
        }
        // An exponent, as JavaScript prints very small numbers.
        if self.s.get(self.i) == Some(&b'e') && self.s.get(self.i + 1).is_some_and(|c| *c == b'-' || c.is_ascii_digit()) {
            self.i += 2;
            while self.s.get(self.i).is_some_and(|c| c.is_ascii_digit()) {
                self.i += 1;
            }
        }
        let n: f32 = std::str::from_utf8(&self.s[start..self.i]).ok()?.parse().ok()?;
        let unit = self.i;
        while self.s.get(self.i).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'%') {
            self.i += 1;
        }
        let px = |v: f32| Some(Len::px(v));
        match &self.s[unit..self.i] {
            b"" | b"px" => px(n),
            b"%" => Some(Len { pct: n / 100.0, px: 0.0 }),
            b"em" => px(n * self.env.em),
            b"rem" => px(n * 16.0),
            b"vw" => px(n / 100.0 * self.env.vw),
            b"vh" => px(n / 100.0 * self.env.vh),
            // Geist's digits are 0.6 em wide with tabular figures.
            b"ch" => px(n * self.env.em * 0.6),
            _ => None,
        }
    }
}

/// Seconds, from `1.2s` or `150ms`.
pub fn seconds(s: &str) -> Option<f32> {
    let s = s.trim();
    if let Some(ms) = s.strip_suffix("ms") {
        return ms.parse::<f32>().ok().map(|v| v / 1000.0);
    }
    s.strip_suffix('s')?.parse().ok()
}

/// Degrees, from `45deg`, `.5turn` or `1rad`.
pub fn degrees(s: &str) -> Option<f32> {
    let s = s.trim();
    if let Some(v) = s.strip_suffix("deg") {
        return v.parse().ok();
    }
    if let Some(v) = s.strip_suffix("turn") {
        return v.parse::<f32>().ok().map(|v| v * 360.0);
    }
    if let Some(v) = s.strip_suffix("rad") {
        return v.parse::<f32>().ok().map(f32::to_degrees);
    }
    (s == "0").then_some(0.0)
}

fn gamma(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}
fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn to_oklab(c: Color) -> [f32; 3] {
    let (r, g, b) = (linear(c.r), linear(c.g), linear(c.b));
    let l = (0.412_221_47 * r + 0.536_332_54 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s]
}

pub fn from_oklab([l, a, b]: [f32; 3], alpha: f32) -> Color {
    let l_ = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    let f = |v: f32| gamma(v.max(0.0)).clamp(0.0, 1.0);
    Color { r: f(4.076_741_7 * l_ - 3.307_711_6 * m + 0.230_969_94 * s), g: f(-1.268_438 * l_ + 2.609_757_4 * m - 0.341_319_38 * s), b: f(-0.004_196_086_3 * l_ - 0.703_418_6 * m + 1.707_614_7 * s), a: alpha }
}

fn from_lab(l: f32, a: f32, b: f32, alpha: f32) -> Color {
    let fy = (l + 16.0) / 116.0;
    let (fx, fz) = (fy + a / 500.0, fy - b / 200.0);
    let inv = |t: f32| if t.powi(3) > 216.0 / 24389.0 { t.powi(3) } else { (116.0 * t - 16.0) * 27.0 / 24389.0 };
    let (x, y, z) = (0.964_295_7 * inv(fx), if l > 8.0 { fy.powi(3) } else { l * 27.0 / 24389.0 }, 0.825_104_6 * inv(fz));
    let f = |v: f32| gamma(v.max(0.0)).clamp(0.0, 1.0);
    // D50 XYZ to linear sRGB.
    Color { r: f(3.134_136 * x - 1.617_386 * y - 0.490_662 * z), g: f(-0.978_795 * x + 1.916_254 * y + 0.033_443 * z), b: f(0.071_955 * x - 0.228_977 * y + 1.405_386 * z), a: alpha }
}

/// Mixes the way `color-mix` does: premultiplied, in oklab or in sRGB.
pub fn mix(a: Color, b: Color, t: f32, oklab: bool) -> Color {
    let alpha = a.a * (1.0 - t) + b.a * t;
    if alpha <= 0.0 {
        return Color::CLEAR;
    }
    let (x, y) = if oklab { (to_oklab(a), to_oklab(b)) } else { ([a.r, a.g, a.b], [b.r, b.g, b.b]) };
    let v: [f32; 3] = std::array::from_fn(|i| (x[i] * a.a * (1.0 - t) + y[i] * b.a * t) / alpha);
    if b.a == 0.0 {
        return a.alpha(alpha);
    }
    if a.a == 0.0 {
        return b.alpha(alpha);
    }
    if oklab {
        from_oklab(v, alpha)
    } else {
        Color { r: v[0], g: v[1], b: v[2], a: alpha }
    }
}

/// Any colour the stylesheet or an inline style writes.
pub fn color(s: &str, env: &Env) -> Option<Color> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix('#') {
        if !hex.is_ascii() {
            return None;
        }
        let v = u32::from_str_radix(hex, 16).ok()?;
        let nib = |shift: u32| (((v >> shift) & 15) * 17) as f32 / 255.0;
        let byte = |shift: u32| ((v >> shift) & 255) as f32 / 255.0;
        return match hex.len() {
            3 => Some(Color { r: nib(8), g: nib(4), b: nib(0), a: 1.0 }),
            4 => Some(Color { r: nib(12), g: nib(8), b: nib(4), a: nib(0) }),
            6 => Some(Color::hex(v)),
            8 => Some(Color { r: byte(24), g: byte(16), b: byte(8), a: byte(0) }),
            _ => None,
        };
    }
    match s {
        "white" => return Some(Color::WHITE),
        "black" => return Some(Color::BLACK),
        "red" => return Some(Color::hex(0xff0000)),
        "transparent" => return Some(Color::CLEAR),
        _ if s.eq_ignore_ascii_case("currentcolor") => return Some(env.color),
        _ => {}
    }
    let (name, args) = call(s)?;
    if name == "color-mix" {
        let mut parts = split_top(args, ',');
        let oklab = parts.next()?.contains("oklab");
        let mut read = || -> Option<(Color, Option<f32>)> {
            let part = parts.next()?;
            let last = words(part).last()?;
            match last.strip_suffix('%').and_then(|n| n.parse::<f32>().ok()) {
                Some(p) if last.len() < part.len() => Some((color(&part[..part.len() - last.len()], env)?, Some(p / 100.0))),
                _ => Some((color(part, env)?, None)),
            }
        };
        let ((a, pa), (b, pb)) = (read()?, read()?);
        let t = match (pa, pb) {
            (Some(p), _) => 1.0 - p,
            (None, Some(p)) => p,
            _ => 0.5,
        };
        return Some(mix(a, b, t, oklab));
    }
    let mut n = [0.0f32; 4];
    n[3] = 1.0;
    let mut count = 0;
    let scale = |i: usize, name: &str, s: &str| -> Option<f32> {
        let pct = s.ends_with('%');
        let v = s.trim_end_matches('%').trim_end_matches("deg").parse::<f32>().ok()?;
        Some(match (name, i) {
            (_, 3) => {
                if pct {
                    v / 100.0
                } else {
                    v
                }
            }
            ("rgb" | "rgba", _) => {
                if pct {
                    v / 100.0
                } else {
                    v / 255.0
                }
            }
            ("oklch" | "oklab", 0) => {
                if pct {
                    v / 100.0
                } else {
                    v
                }
            }
            ("hsl" | "hsla", 1 | 2) => v / 100.0,
            _ => v,
        })
    };
    for part in args.split([',', ' ', '/']).filter(|p| !p.is_empty()) {
        *n.get_mut(count)? = scale(count, name, part)?;
        count += 1;
    }
    if count < 3 {
        return None;
    }
    Some(match name {
        "rgb" | "rgba" => Color { r: n[0], g: n[1], b: n[2], a: n[3] },
        "hsl" | "hsla" => hsl(n[0], n[1], n[2], n[3]),
        "lab" => from_lab(n[0], n[1], n[2], n[3]),
        "oklab" => from_oklab([n[0], n[1], n[2]], n[3]),
        "oklch" => {
            let h = n[2].to_radians();
            from_oklab([n[0], n[1] * h.cos(), n[1] * h.sin()], n[3])
        }
        _ => return None,
    })
}

pub fn hsl(h: f32, s: f32, l: f32, a: f32) -> Color {
    let f = |n: f32| {
        let k = (n + h / 30.0).rem_euclid(12.0);
        l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    Color { r: f(0.0), g: f(8.0), b: f(4.0), a }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    pub color: Color,
    /// Along the gradient line; filled in evenly where the source leaves it out.
    pub at: Option<Len>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Clockwise from up, in degrees.
    Angle(f32),
    /// Towards a corner: (right, down), each -1 or 1. The angle depends on the box.
    Corner(f32, f32),
    /// Radii and centre, against the box.
    Radial { rx: Len, ry: Len, cx: Len, cy: Len },
    /// From one point to another, wherever the box is.
    Line(crate::geom::Point, crate::geom::Point),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub shape: Shape,
    pub stops: Vec<Stop>,
    pub oklab: bool,
}

impl Gradient {
    pub fn parse(s: &str, env: &Env) -> Option<Gradient> {
        let (name, args) = call(s)?;
        let mut parts = split_top(args, ',').peekable();
        let first = *parts.peek()?;
        let oklab = first.contains("in oklab");
        let head = first.replace("in oklab", "");
        let head = head.trim();
        let mut used = oklab;
        let shape = match name {
            "linear-gradient" => {
                if let Some(to) = head.strip_prefix("to ") {
                    used = true;
                    match (to.contains("top"), to.contains("right"), to.contains("bottom"), to.contains("left")) {
                        (true, true, ..) => Shape::Corner(1.0, -1.0),
                        (true, _, _, true) => Shape::Corner(-1.0, -1.0),
                        (_, true, true, _) => Shape::Corner(1.0, 1.0),
                        (_, _, true, true) => Shape::Corner(-1.0, 1.0),
                        (true, ..) => Shape::Angle(0.0),
                        (_, true, ..) => Shape::Angle(90.0),
                        (.., true) => Shape::Angle(270.0),
                        _ => Shape::Angle(180.0),
                    }
                } else if let Some(d) = degrees(head) {
                    used = true;
                    Shape::Angle(d)
                } else {
                    Shape::Angle(180.0)
                }
            }
            "radial-gradient" => {
                let half = Len { pct: 0.5, px: 0.0 };
                // Farthest corner of a centred ellipse, the default size.
                let far = Len { pct: std::f32::consts::FRAC_1_SQRT_2, px: 0.0 };
                let (size, place) = head.split_once(" at ").unwrap_or(if let Some(p) = head.strip_prefix("at ") { ("", p) } else { (head, "") });
                let mut lens = words(size).filter_map(|w| length(w, env));
                let sized = lens.next();
                used |= sized.is_some() || head.contains(" at ") || head.starts_with("at ") || head.starts_with("circle") || head.starts_with("ellipse");
                let spot = |w: &str| match w {
                    "left" | "top" => Some(Len::ZERO),
                    "right" | "bottom" => Some(Len { pct: 1.0, px: 0.0 }),
                    "center" => Some(half),
                    w => length(w, env),
                };
                let mut place = words(place).filter_map(spot);
                let cx = place.next().unwrap_or(half);
                Shape::Radial { rx: sized.unwrap_or(far), ry: lens.next().or(sized).unwrap_or(far), cx, cy: place.next().unwrap_or(half) }
            }
            _ => return None,
        };
        if used {
            parts.next();
        }
        let mut stops = Vec::new();
        for part in parts {
            let mut color_end = part.len();
            let mut at = Vec::new();
            for w in words(part).collect::<Vec<_>>().into_iter().rev() {
                match length(w, env) {
                    Some(l) if color_end > w.len() => {
                        at.push(l);
                        color_end = part[..color_end].trim_end().len() - w.len();
                    }
                    _ => break,
                }
            }
            let c = color(&part[..color_end], env)?;
            if at.is_empty() {
                stops.push(Stop { color: c, at: None });
            }
            stops.extend(at.into_iter().rev().map(|l| Stop { color: c, at: Some(l) }));
        }
        (stops.len() > 1).then_some(Gradient { shape, stops, oklab })
    }

    /// Stops as fractions of a line `length` long: gaps spread evenly, never going backwards,
    /// and with enough of them for oklab to look right on a renderer that mixes in sRGB.
    pub fn resolved(&self, length: f32) -> Vec<(f32, Color)> {
        let n = self.stops.len();
        let mut at: Vec<Option<f32>> = self.stops.iter().map(|s| s.at.map(|l| if length > 0.0 { l.at(length) / length } else { l.pct })).collect();
        at[0] = Some(at[0].unwrap_or(0.0));
        at[n - 1] = Some(at[n - 1].unwrap_or(1.0));
        let mut floor = f32::MIN;
        for a in at.iter_mut().flatten() {
            *a = a.max(floor);
            floor = *a;
        }
        let mut i = 0;
        while i < n {
            if at[i].is_none() {
                let end = (i..n).find(|&j| at[j].is_some()).unwrap_or(n - 1);
                let (a, b) = (at[i - 1].unwrap_or(0.0), at[end].unwrap_or(1.0));
                for j in i..end {
                    at[j] = Some(a + (b - a) * (j - i + 1) as f32 / (end - i + 1) as f32);
                }
                i = end;
            }
            i += 1;
        }
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let (a, c) = (at[i].unwrap_or(0.0), self.stops[i].color);
            if self.oklab && i > 0 {
                let (pa, pc) = (at[i - 1].unwrap_or(0.0), self.stops[i - 1].color);
                for k in 1..8 {
                    let t = k as f32 / 8.0;
                    out.push((pa + (a - pa) * t, mix(pc, c, t, true)));
                }
            }
            out.push((a, c));
        }
        out
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shadow {
    pub inset: bool,
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Color,
}

pub fn shadows(s: &str, env: &Env) -> Vec<Shadow> {
    split_top(s, ',').filter_map(|part| shadow(part, env)).filter(|s| s.color.a > 0.0).collect()
}

fn shadow(s: &str, env: &Env) -> Option<Shadow> {
    let mut out = Shadow { color: env.color, ..Default::default() };
    let mut n = [0.0; 4];
    let mut count = 0;
    for w in words(s) {
        if w == "inset" {
            out.inset = true;
        } else if let Some(l) = length(w, env) {
            *n.get_mut(count)? = l.px;
            count += 1;
        } else {
            out.color = color(w, env)?;
        }
    }
    (out.x, out.y, out.blur, out.spread) = (n[0], n[1], n[2], n[3]);
    (count >= 2).then_some(out)
}

/// `filter` and `backdrop-filter`. Factors are 1 when they change nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    pub blur: f32,
    pub brightness: f32,
    pub saturate: f32,
    pub hue: f32,
    pub contrast: f32,
    pub shadow: Option<Shadow>,
}

impl Default for Filter {
    fn default() -> Self {
        Filter { blur: 0.0, brightness: 1.0, saturate: 1.0, hue: 0.0, contrast: 1.0, shadow: None }
    }
}

impl Filter {
    pub fn parse(s: &str, env: &Env) -> Filter {
        let mut f = Filter::default();
        for (name, args) in words(s).filter_map(call) {
            match name {
                "blur" => f.blur = length(args, env).map_or(0.0, |l| l.px),
                "brightness" => f.brightness = number(args).unwrap_or(1.0),
                "contrast" => f.contrast = number(args).unwrap_or(1.0),
                "saturate" => f.saturate = number(args).unwrap_or(1.0),
                "hue-rotate" => f.hue = degrees(args).unwrap_or(0.0),
                "drop-shadow" => f.shadow = shadow(args, env),
                _ => {}
            }
        }
        f
    }
    pub fn is_none(&self) -> bool {
        *self == Filter::default()
    }
}

/// Translate, then rotate, then scale, about the element's origin. Enough for every transform
/// the UI writes: none nests a translation inside a rotation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub x: Len,
    pub y: Len,
    pub sx: f32,
    pub sy: f32,
    /// Degrees, clockwise.
    pub rotate: f32,
}

impl Default for Transform {
    fn default() -> Self {
        Transform { x: Len::ZERO, y: Len::ZERO, sx: 1.0, sy: 1.0, rotate: 0.0 }
    }
}

impl Transform {
    pub fn is_none(&self) -> bool {
        *self == Transform::default()
    }

    /// Adds the functions of a `transform` value.
    pub fn apply(&mut self, s: &str, env: &Env) {
        for (name, args) in words(s).filter_map(call) {
            let mut args = split_top(args, ',');
            let a = args.next().unwrap_or("");
            let b = args.next();
            let len = |s: &str| length(s, env).unwrap_or_default();
            let add = |to: &mut Len, l: Len| *to = Len { pct: to.pct + l.pct, px: to.px + l.px };
            match name {
                "translate" | "translate3d" => {
                    add(&mut self.x, len(a));
                    add(&mut self.y, b.map_or(Len::ZERO, len));
                }
                "translateX" => add(&mut self.x, len(a)),
                "translateY" => add(&mut self.y, len(a)),
                "scale" => {
                    let x = number(a).unwrap_or(1.0);
                    self.sx *= x;
                    self.sy *= b.and_then(number).unwrap_or(x);
                }
                "scaleX" => self.sx *= number(a).unwrap_or(1.0),
                "scaleY" => self.sy *= number(a).unwrap_or(1.0),
                "rotate" => self.rotate += degrees(a).unwrap_or(0.0),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Color, b: Color) -> bool {
        [(a.r, b.r), (a.g, b.g), (a.b, b.b), (a.a, b.a)].iter().all(|(x, y)| (x - y).abs() < 0.006)
    }

    #[test]
    fn lengths_add_up() {
        let env = Env { em: 10.0, vw: 1000.0, vh: 500.0, color: Color::WHITE };
        assert_eq!(length("calc(100% + 8px)", &env), Some(Len { pct: 1.0, px: 8.0 }));
        assert_eq!(length("min(340px, 100vw - 24px)", &env), Some(Len::px(340.0)));
        assert_eq!(length("min(360px,50vh)", &env), Some(Len::px(250.0)));
        assert_eq!(length("calc(8px * calc(1 - 0))", &env), Some(Len::px(8.0)));
        assert_eq!(length("-.5em", &env), Some(Len::px(-5.0)));
        assert_eq!(length("1fr", &env), None);
        assert_eq!(length("#fff", &env), None);
    }

    #[test]
    fn colours_match_the_browser() {
        let env = Env::default();
        // Read back from a canvas in Chrome.
        for (css, r, g, b) in [
            ("lab(75.0771% -60.7313 19.4146)", 0, 212, 146),
            ("lab(54.1736% 13.3368 -74.6839)", 43, 127, 255),
            ("lab(66.9756% -58.27 19.5419)", 0, 188, 125),
            ("lab(72.7183% 31.8672 97.9407)", 254, 154, 0),
            ("lab(48.295% 38.3129 -81.9673)", 97, 95, 255),
            ("lab(63.6946% 47.6127 -59.2066)", 194, 122, 255),
            ("oklch(0.7 0.15 150)", 76, 184, 106),
        ] {
            let c = color(css, &env).unwrap();
            assert!(close(c, Color::hex(r << 16 | g << 8 | b)), "{css} gave {c:?}");
        }
        assert!(close(color("color-mix(in oklab, #fff 10%, transparent)", &env).unwrap(), Color::white(0.1)));
        assert_eq!(color("rgba(0, 0, 0, .5)", &env), Some(Color::black(0.5)));
        assert_eq!(color("0px", &env), None);
    }

    #[test]
    fn gradients_fill_in_their_stops() {
        let env = Env::default();
        let g = Gradient::parse("linear-gradient(#0000,#000 26% 74%,#0000)", &env).unwrap();
        let at: Vec<f32> = g.resolved(100.0).iter().map(|s| s.0).collect();
        assert_eq!(at, [0.0, 0.26, 0.74, 1.0]);
        let g = Gradient::parse("linear-gradient(#000 calc(100% - 25px),#0000)", &env).unwrap();
        assert_eq!(g.resolved(100.0)[0].0, 0.75);
        let g = Gradient::parse("radial-gradient(70% 150% at 14% 50%, rgba(1,2,3,.4), transparent 78%)", &env).unwrap();
        assert_eq!(g.shape, Shape::Radial { rx: Len { pct: 0.7, px: 0.0 }, ry: Len { pct: 1.5, px: 0.0 }, cx: Len { pct: 0.14, px: 0.0 }, cy: Len { pct: 0.5, px: 0.0 } });
    }

    #[test]
    fn shadows_keep_their_order() {
        let s = shadows("0 12px 40px -14px #000000e6,inset 0 1px #ffffff14, 0 0 #0000", &Env::default());
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].y, s[0].blur, s[0].spread, s[0].inset), (12.0, 40.0, -14.0, false));
        assert!(s[1].inset);
    }
}
