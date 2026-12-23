//! Points, rectangles and colours, in device-independent pixels.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn pt(x: f32, y: f32) -> Point {
    Point { x, y }
}

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn center(&self) -> Point {
        pt(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }

    /// Left and top edges are inside, right and bottom are not, so touching rectangles never both match.
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }

    /// Shrunk by `d` on every side (grown when negative); never below zero size.
    pub fn inset(&self, d: f32) -> Rect {
        self.inset_xy(d, d)
    }
    pub fn inset_xy(&self, dx: f32, dy: f32) -> Rect {
        rect(self.x + dx, self.y + dy, (self.w - dx * 2.0).max(0.0), (self.h - dy * 2.0).max(0.0))
    }
    pub fn offset(&self, dx: f32, dy: f32) -> Rect {
        rect(self.x + dx, self.y + dy, self.w, self.h)
    }

    pub fn intersect(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        rect(x, y, (self.right().min(o.right()) - x).max(0.0), (self.bottom().min(o.bottom()) - y).max(0.0))
    }
    /// The smallest rectangle holding both; an empty one adds nothing.
    pub fn union(&self, o: &Rect) -> Rect {
        if self.is_empty() {
            return *o;
        }
        if o.is_empty() {
            return *self;
        }
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        rect(x, y, self.right().max(o.right()) - x, self.bottom().max(o.bottom()) - y)
    }

    /// Straight-line distance from `p` to the nearest edge, zero inside.
    pub fn distance(&self, p: Point) -> f32 {
        let dx = (self.x - p.x).max(p.x - self.right()).max(0.0);
        let dy = (self.y - p.y).max(p.y - self.bottom()).max(0.0);
        dx.hypot(dy)
    }

    /// Cut a strip off one side, leaving the rest in `self`.
    pub fn take_top(&mut self, h: f32) -> Rect {
        let h = h.min(self.h);
        let r = rect(self.x, self.y, self.w, h);
        self.y += h;
        self.h -= h;
        r
    }
    pub fn take_bottom(&mut self, h: f32) -> Rect {
        let h = h.min(self.h);
        self.h -= h;
        rect(self.x, self.bottom(), self.w, h)
    }
    pub fn take_left(&mut self, w: f32) -> Rect {
        let w = w.min(self.w);
        let r = rect(self.x, self.y, w, self.h);
        self.x += w;
        self.w -= w;
        r
    }
    pub fn take_right(&mut self, w: f32) -> Rect {
        let w = w.min(self.w);
        self.w -= w;
        rect(self.right(), self.y, w, self.h)
    }

    /// A `w` x `h` box in the middle of this one.
    pub fn centered(&self, w: f32, h: f32) -> Rect {
        rect(self.x + (self.w - w) / 2.0, self.y + (self.h - h) / 2.0, w, h)
    }
}

/// Straight (not premultiplied) sRGB with alpha, each 0..=1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const WHITE: Color = Color::hex(0xffffff);
    pub const BLACK: Color = Color::hex(0x000000);
    pub const CLEAR: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };

    /// `0xRRGGBB`, opaque.
    pub const fn hex(v: u32) -> Color {
        Color { r: ((v >> 16) & 255) as f32 / 255.0, g: ((v >> 8) & 255) as f32 / 255.0, b: (v & 255) as f32 / 255.0, a: 1.0 }
    }
    /// White at `a`: the usual way to layer light on a dark surface.
    pub const fn white(a: f32) -> Color {
        Color { r: 1.0, g: 1.0, b: 1.0, a }
    }
    pub const fn black(a: f32) -> Color {
        Color { r: 0.0, g: 0.0, b: 0.0, a }
    }
    /// The same colour with its alpha replaced.
    pub const fn alpha(self, a: f32) -> Color {
        Color { a, ..self }
    }
    /// The same colour with its alpha scaled.
    pub fn fade(self, by: f32) -> Color {
        Color { a: self.a * by, ..self }
    }
    /// As CSS writes it.
    pub fn css(self) -> String {
        let n = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("rgb({} {} {} / {})", n(self.r), n(self.g), n(self.b), self.a)
    }
    pub fn mix(self, to: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let l = |a: f32, b: f32| a + (b - a) * t;
        Color { r: l(self.r, to.r), g: l(self.g, to.g), b: l(self.b, to.b), a: l(self.a, to.a) }
    }
    /// `#rgb` or `#rrggbb`.
    pub fn parse(s: &str) -> Option<Color> {
        let s = s.trim().strip_prefix('#')?;
        if !s.is_ascii() {
            return None;
        }
        let v = u32::from_str_radix(s, 16).ok()?;
        match s.len() {
            6 => Some(Color::hex(v)),
            3 => Some(Color::hex(((v >> 8) & 15) * 0x110000 + ((v >> 4) & 15) * 0x1100 + (v & 15) * 0x11)),
            _ => None,
        }
    }

    /// WCAG relative luminance, ignoring alpha.
    pub fn luminance(self) -> f32 {
        let f = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(self.r) + 0.7152 * f(self.g) + 0.0722 * f(self.b)
    }
    /// WCAG contrast ratio between two opaque colours, 1..=21.
    pub fn contrast(self, other: Color) -> f32 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    /// This colour laid over an opaque `under`.
    pub fn over(self, under: Color) -> Color {
        under.mix(self.alpha(1.0), self.a).alpha(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_is_half_open() {
        let r = rect(10.0, 0.0, 10.0, 10.0);
        assert!(r.contains(pt(10.0, 0.0)));
        assert!(!r.contains(pt(20.0, 5.0)));
        assert!(rect(20.0, 0.0, 5.0, 10.0).contains(pt(20.0, 5.0)));
    }

    #[test]
    fn distance_is_zero_inside_and_straight_outside() {
        let r = rect(0.0, 0.0, 10.0, 10.0);
        assert_eq!(r.distance(pt(5.0, 5.0)), 0.0);
        assert_eq!(r.distance(pt(13.0, 14.0)), 5.0);
        assert_eq!(r.distance(pt(-4.0, 5.0)), 4.0);
    }

    #[test]
    fn taking_strips_covers_the_whole_and_never_goes_negative() {
        let mut r = rect(0.0, 0.0, 100.0, 50.0);
        assert_eq!(r.take_top(20.0), rect(0.0, 0.0, 100.0, 20.0));
        assert_eq!(r.take_bottom(10.0), rect(0.0, 40.0, 100.0, 10.0));
        assert_eq!(r.take_right(30.0), rect(70.0, 20.0, 30.0, 20.0));
        assert_eq!(r.take_left(200.0), rect(0.0, 20.0, 70.0, 20.0));
        assert!(r.is_empty());
    }

    #[test]
    fn union_ignores_empty() {
        let r = rect(5.0, 5.0, 5.0, 5.0);
        assert_eq!(Rect::default().union(&r), r);
        assert_eq!(r.union(&rect(20.0, 0.0, 5.0, 5.0)), rect(5.0, 0.0, 20.0, 10.0));
    }

    #[test]
    fn parses_hex_and_rejects_junk() {
        assert_eq!(Color::parse("#ff453a"), Some(Color::hex(0xff453a)));
        assert_eq!(Color::parse("#f0a"), Some(Color::hex(0xff00aa)));
        assert_eq!(Color::parse("ff453a"), None);
        assert_eq!(Color::parse("#é12"), None);
        assert_eq!(Color::parse("#12345"), None);
    }

    #[test]
    fn contrast_matches_wcag_extremes() {
        assert!((Color::WHITE.contrast(Color::BLACK) - 21.0).abs() < 0.01);
        assert!((Color::WHITE.contrast(Color::WHITE) - 1.0).abs() < 0.01);
    }
}
