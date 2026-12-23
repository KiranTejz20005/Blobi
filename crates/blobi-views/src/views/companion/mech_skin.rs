//! What the mech is made of: glossy plastic, as the bot-avatars package (MIT licence) shades it.
//! Its shape is puffed up once into a form that knows which way each point faces and how much
//! light reaches it; a small lit ball then says what every direction looks like, and is made anew
//! whenever the head has turned enough.
use blobi_ui::geom::Rect;
use blobi_ui::gfx::{Image, Pixels};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

/// The body with its two ears, and the antennas behind it, in a box of 100.
pub const BODY: &str = "M10 48C10 38.06 18.06 30 28 30H72C81.94 30 90 38.06 90 48V70C90 79.94 81.94 88 72 88H28C18.06 88 10 79.94 10 70ZM3 54C3 51.79 4.79 50 7 50H11V72H7C4.79 72 3 70.21 3 68ZM89 50H93C95.21 50 97 51.79 97 54V68C97 70.21 95.21 72 93 72H89Z";
pub const ANTENNAS: &str = "M19.5 32L24.5 32L17 13L12 13ZM75.5 32L80.5 32L88 13L83 13ZM10 11.5A4.5 4.5 0 1 1 19 11.5A4.5 4.5 0 1 1 10 11.5ZM81 11.5A4.5 4.5 0 1 1 90 11.5A4.5 4.5 0 1 1 81 11.5Z";

/// The pictures of the form reach a little past the box of 100.
const PAD: f32 = 3.0;
const SPAN: f32 = 100.0 + 2.0 * PAD;
pub const PICTURE: Rect = Rect { x: -PAD, y: -PAD, w: SPAN, h: SPAN };

// The look, as the package has it unless told otherwise.
const SHADOW: f32 = 0.35;
const HIGHLIGHT: f32 = 1.3;
const SPREAD: f32 = 1.55;
const RIM: f32 = 0.5;
/// #95A6C4 with a quarter more colour in it, as red, green and blue from 0 to 1.
const BASE: [f32; 3] = [0.50266, 0.62804, 0.84934];

/// Cells along one side of the lit ball.
const BALL: usize = 64;

pub type V3 = [f32; 3];

pub fn norm(v: V3) -> V3 {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let l = if l == 0.0 { 1.0 } else { l };
    v.map(|c| c / l)
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    Body,
    Antennas,
}

impl Part {
    pub fn path(self) -> &'static str {
        match self {
            Part::Body => BODY,
            Part::Antennas => ANTENNAS,
        }
    }
    /// Half its thickness.
    pub fn depth(self) -> f32 {
        15.0 * 0.65 * if self == Part::Body { 1.0 } else { 0.4 }
    }
    /// Whether a point of the box of 100 is in it. Both halves are alike.
    fn holds(self, x: f32, y: f32) -> bool {
        let x = if x > 50.0 { 100.0 - x } else { x };
        // A box whose left corners are round.
        let round = |l: f32, t: f32, r: f32, b: f32, radius: f32| {
            let (cx, cy) = (x.max(l + radius), y.clamp(t + radius, b - radius));
            x <= r && (y - cy).hypot(x - cx) <= radius
        };
        match self {
            Part::Body => round(10.0, 30.0, 50.0, 88.0, 18.0) || round(3.0, 50.0, 11.0, 72.0, 4.0),
            Part::Antennas => {
                let lean = 12.0 + (y - 13.0) * 7.5 / 19.0;
                (x - 14.5).hypot(y - 11.5) <= 4.5 || (13.0..=32.0).contains(&y) && (lean..=lean + 5.0).contains(&x)
            }
        }
    }
    /// How much of each cell it covers, 0 to 255.
    fn cover(self, n: usize) -> Vec<u8> {
        let unit = SPAN / n as f32;
        let at = |x: f32, y: f32| self.holds(x * unit - PAD, y * unit - PAD);
        let mut out = Vec::with_capacity(n * n);
        for y in 0..n {
            for x in 0..n {
                let (x, y) = (x as f32, y as f32);
                let corners = [at(x, y), at(x + 1.0, y), at(x, y + 1.0), at(x + 1.0, y + 1.0), at(x + 0.5, y + 0.5)].into_iter().filter(|c| *c).count();
                out.push(match corners {
                    0 => 0,
                    5 => 255,
                    _ => {
                        let inside = (0..256).filter(|i| at(x + ((i % 16) as f32 + 0.5) / 16.0, y + ((i / 16) as f32 + 0.5) / 16.0)).count();
                        (inside as f32 * 255.0 / 256.0).round() as u8
                    }
                });
            }
        }
        out
    }
}

/// How finely a head of so many device pixels is shaded.
pub fn detail(size: f32) -> usize {
    if size <= 100.0 {
        64
    } else if size <= 224.0 {
        96
    } else {
        128
    }
}

/// Distances, squared, from every cell to the nearest one of `kind`, and which one that is.
fn distances(of: &[bool], kind: bool, n: usize) -> (Vec<f32>, Vec<usize>) {
    /// The same along one line, over what is known so far.
    fn along(f: &[f32]) -> Vec<(f32, usize)> {
        let sq = |v: usize| (v * v) as f64;
        let mut hull = vec![(0usize, f64::NEG_INFINITY)];
        for c in 1..f.len() {
            loop {
                let (h, from) = hull[hull.len() - 1];
                let meet = (f[c] as f64 + sq(c) - f[h] as f64 - sq(h)) / (2.0 * (c - h) as f64);
                if meet > from {
                    hull.push((c, meet));
                    break;
                }
                hull.pop();
            }
        }
        let mut r = 0;
        (0..f.len())
            .map(|c| {
                while hull.get(r + 1).is_some_and(|h| h.1 < c as f64) {
                    r += 1;
                }
                let h = hull[r].0;
                let d = c as f32 - h as f32;
                (d * d + f[h], h)
            })
            .collect()
    }
    const FAR: f32 = 1e12;
    let (mut down, mut row) = (vec![0.0f32; n * n], vec![0usize; n * n]);
    for x in 0..n {
        let line: Vec<f32> = (0..n).map(|y| if of[y * n + x] == kind { 0.0 } else { FAR }).collect();
        for (y, (d, from)) in along(&line).into_iter().enumerate() {
            (down[y * n + x], row[y * n + x]) = (d, from);
        }
    }
    let (mut out, mut which) = (vec![0.0f32; n * n], vec![0usize; n * n]);
    for y in 0..n {
        for (x, (d, from)) in along(&down[y * n..(y + 1) * n]).into_iter().enumerate() {
            (out[y * n + x], which[y * n + x]) = (d, row[y * n + from] * n + from);
        }
    }
    (out, which)
}

/// Blurs over five cells each way.
fn soften(v: &mut [f32], n: usize) {
    let mut pass = |step: usize, line: usize| {
        for l in 0..n {
            let at = |i: usize| l * line + i.min(n - 1) * step;
            let old: Vec<f32> = (0..n).map(|i| v[at(i)]).collect();
            let get = |i: isize| old[i.clamp(0, n as isize - 1) as usize];
            for i in 0..n {
                let k = i as isize;
                v[at(i)] = (get(k - 2) + 4.0 * get(k - 1) + 6.0 * get(k) + 4.0 * get(k + 1) + get(k + 2)) * 0.0625;
            }
        }
    };
    pass(1, n);
    pass(n, 1);
}

/// How a skin stretched over the shape bulges when blown up: solved coarsely first, then finer.
fn bulge(cover: &[u8], n: usize, unit: f32) -> Vec<f32> {
    let level = |r: usize| {
        let m = n / r;
        let mask: Vec<bool> = (0..m * m).map(|i| (0..r * r).map(|j| cover[(i / m * r + j / r) * n + i % m * r + j % r] as usize).sum::<usize>() >= 128 * r * r).collect();
        (m, mask)
    };
    let mut known: Option<(usize, Vec<f32>)> = None;
    for (r, rounds) in [(4usize, 100), (2, 30), (1, 16)] {
        let (m, mask) = level(r);
        let mut phi = vec![0.0f32; m * m];
        if let Some((d, coarse)) = &known {
            let place = |i: usize| {
                let p = ((i as f32 + 0.5) / 2.0 - 0.5).clamp(0.0, *d as f32 - 1.0);
                (p as usize, (p as usize + 1).min(d - 1), p.fract())
            };
            for i in (0..m * m).filter(|i| mask[*i]) {
                let ((y0, y1, fy), (x0, x1, fx)) = (place(i / m), place(i % m));
                let across = |y: usize| coarse[y * d + x0] * (1.0 - fx) + coarse[y * d + x1] * fx;
                phi[i] = across(y0) * (1.0 - fy) + across(y1) * fy;
            }
        }
        let source = (unit * r as f32).powi(2);
        let mut relax = |times: usize, by: f32| {
            for _ in 0..times {
                for y in 1..m - 1 {
                    for i in (y * m + 1..(y + 1) * m - 1).filter(|i| mask[*i]) {
                        phi[i] += by * ((phi[i - 1] + phi[i + 1] + phi[i - m] + phi[i + m] + source) * 0.25 - phi[i]);
                    }
                }
            }
        };
        relax(4, 1.0);
        relax(rounds, (2.0 / (1.0 + (std::f32::consts::PI / m as f32).sin()) - 0.05).min(1.9));
        relax(8, 1.0);
        known = Some((m, phi));
    }
    known.map(|k| k.1).unwrap_or_default()
}

/// One cell of a form: the four cells of the ball it takes its colour from, how it mixes them, and
/// how much light gets there.
#[derive(Clone, Copy, Default)]
struct Cell {
    at: usize,
    x: f32,
    y: f32,
    /// None where nothing is drawn.
    light: Option<u8>,
}

pub struct Form {
    n: usize,
    cells: Vec<Cell>,
}

impl Form {
    fn bake(part: Part, n: usize) -> Form {
        let unit = SPAN / n as f32;
        let cover = part.cover(n);
        let inside: Vec<bool> = cover.iter().map(|c| *c >= 128).collect();
        let (to_out, _) = distances(&inside, false, n);
        let (to_in, nearest) = distances(&inside, true, n);
        let mut edge: Vec<f32> = (0..n * n)
            .map(|i| {
                let c = cover[i] as f32 / 255.0;
                unit * if c > 0.0 && c < 1.0 {
                    c - 0.5
                } else if inside[i] {
                    to_out[i].sqrt() - 0.5
                } else {
                    0.5 - to_in[i].sqrt()
                }
            })
            .collect();
        soften(&mut edge, n);
        soften(&mut edge, n);
        let phi = bulge(&cover, n, unit);
        let most = phi.iter().copied().fold(0.0, f32::max).sqrt();
        let high = (0.9 * part.depth() + 0.24 * most).min(2.4 * most);
        let scale = if most > 0.0 { high / most } else { 0.0 };
        let mut height: Vec<f32> = phi.iter().map(|p| scale * p.max(0.0).sqrt()).collect();
        soften(&mut height, n);

        let reach: &[usize] = match n {
            64 => &[1, 2, 3, 5, 8],
            96 => &[1, 2, 4, 7, 11],
            _ => &[1, 2, 4, 7, 11, 15],
        };
        let last = n - 1;
        let cells = (0..n * n)
            .map(|i| {
                // A little past its edge a form goes on as it is at the nearest point of the edge.
                let from = if inside[i] {
                    i
                } else if to_in[i] <= 9.0 {
                    nearest[i]
                } else {
                    return Cell::default();
                };
                let (x, y) = (from % n, from / n);
                let slope = |v: &[f32]| (v[y * n + (x + 1).min(last)] - v[y * n + x.saturating_sub(1)], v[(y + 1).min(last) * n + x] - v[y.saturating_sub(1) * n + x]);
                let (dx, dy) = slope(&height);
                let mut face = norm([-dx / (2.0 * unit), -dy / (2.0 * unit), 1.0]);
                let deep = edge[from].max(0.0);
                if deep < 2.0 {
                    // Near the rim it turns fully sideways.
                    let (ex, ey) = slope(&edge);
                    let l = ex.hypot(ey);
                    let l = if l == 0.0 { 1.0 } else { l };
                    let v = 0.7 * (1.0 - deep / 2.0);
                    face = norm([face[0] + v * (-ex / l - face[0]), face[1] + v * (-ey / l - face[1]), face[2] * (1.0 - v)]);
                }
                let mut hidden = 0.0;
                for (ox, oy) in [(1isize, 0isize), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)] {
                    let far = (ox as f32).hypot(oy as f32);
                    let steepest = reach.iter().fold(0.0f32, |most, r| {
                        let go = |v: usize, o: isize| (v as isize + o * *r as isize).clamp(0, last as isize) as usize;
                        most.max((height[go(y, oy) * n + go(x, ox)] - height[from]) / (*r as f32 * unit * far))
                    });
                    hidden += steepest / (1.0 + steepest * steepest).sqrt();
                }
                let rim = 1.0 - (deep / 3.0).min(1.0);
                let light = (1.0 - 0.9 * hidden / 8.0).powf(1.5) * (1.0 - 0.2 * rim * rim);
                let (at, fx, fy) = spot(face[0], face[1]);
                Cell { at, x: fx, y: fy, light: Some((255.0 * light.powf(1.0 / 2.2)).round().max(1.0) as u8) }
            })
            .collect();
        Form { n, cells }
    }

    /// The form of a part, made once.
    pub fn of(part: Part, n: usize) -> Rc<Form> {
        thread_local! {
            static MADE: RefCell<HashMap<(Part, usize), Rc<Form>>> = RefCell::default();
        }
        MADE.with_borrow_mut(|m| m.entry((part, n)).or_insert_with(|| Rc::new(Form::bake(part, n))).clone())
    }

    /// The form under this light.
    pub fn picture(&self, ball: &Ball) -> Rc<Image> {
        let mut data = Vec::with_capacity(self.n * self.n * 4);
        for c in &self.cells {
            let Some(light) = c.light else {
                data.extend([0; 4]);
                continue;
            };
            let by = 1.0 - 1.2 * SHADOW * (1.0 - light as f32 / 255.0);
            let [r, g, b] = ball.mix(c.at, c.x, c.y).map(|v| (v * by).round() as u8);
            data.extend([b, g, r, 255]);
        }
        Image::new(Pixels { width: self.n as u32, height: self.n as u32, data })
    }
}

/// Where on the ball a direction is: the cell, and how far towards the next ones.
fn spot(x: f32, y: f32) -> (usize, f32, f32) {
    let place = |v: f32| {
        let p = (v * 0.5 + 0.5) * (BALL - 1) as f32;
        let i = p.clamp(0.0, (BALL - 2) as f32) as usize;
        (i, (p - i as f32).clamp(0.0, 1.0))
    };
    let ((x, fx), (y, fy)) = (place(x), place(y));
    (y * BALL + x, fx, fy)
}

/// Where the light and the eye are, as a point of the head sees them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub from: V3,
    pub eye: V3,
    pub half: V3,
    pub up: V3,
    /// A window that shines in it: its middle, and its two sides.
    pub window: [V3; 3],
}

fn step(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

const TONES: usize = 2048;
const BRIGHTEST: f32 = 2.5;

/// Light to what a screen shows of it, 0 to 255; what is too bright levels off.
fn tone(v: f32) -> f32 {
    static TABLE: OnceLock<Vec<f32>> = OnceLock::new();
    let per = TONES as f32 / BRIGHTEST;
    let table = TABLE.get_or_init(|| {
        (0..TONES)
            .map(|i| {
                let e = (i as f32 + 0.5) / per;
                let s = if e <= 0.75 { e } else { 0.75 + 0.25 * (1.0 - (-(e - 0.75) / 0.25).exp()) };
                255.0 * if s <= 0.0031308 { 12.92 * s } else { 1.055 * s.powf(1.0 / 2.4) - 0.055 }
            })
            .collect()
    });
    table[((v.max(0.0) * per) as usize).min(TONES - 1)]
}

/// A lit ball: the colour of every direction, 0 to 255.
#[derive(Clone)]
pub struct Ball(Vec<V3>);

impl Ball {
    fn lit(l: &Light) -> Ball {
        let base = BASE.map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
        let strongest = base.into_iter().fold(0.05, f32::max);
        let wrap = 0.15 + 0.14 * SPREAD;
        let dim = (0.3 - 0.15 * SHADOW).max(0.03);
        let sharp = (110.0 / SPREAD.powf(1.3)).round().min(90.0) as i32;
        let wide = (8.0 / SPREAD).round().max(2.0) as i32;
        let mut out = vec![[0.0; 3]; BALL * BALL];
        for (i, cell) in out.iter_mut().enumerate() {
            let place = |v: usize| v as f32 / (BALL - 1) as f32 * 2.0 - 1.0;
            let (mut x, mut y) = (place(i % BALL), place(i / BALL));
            let mut v = x * x + y * y;
            if v > 1.14 {
                continue;
            }
            if v > 1.0 {
                (x, y, v) = (x / v.sqrt(), y / v.sqrt(), 1.0);
            }
            let n = [x, y, (1.0 - v).sqrt()];
            let seen = dot(n, l.eye).max(0.0);
            let lit = ((dot(n, l.from) + wrap) / (1.0 + wrap)).clamp(0.0, 1.0);
            let slant = 1.0 - seen;
            let shine = (dot(n, l.half).max(0.0) * 1024.0).floor() / 1024.0;
            let gloss = HIGHLIGHT * (0.45 * shine.powi(sharp) + 0.1 * shine.powi(wide)) * (1.0 + 3.0 * slant.powi(5));
            let back: V3 = std::array::from_fn(|k| 2.0 * seen * n[k] - l.eye[k]);
            let sky = 0.45 + 0.55 * step(-0.4, 0.6, dot(back, l.up));
            let [ahead, across, along] = l.window.map(|w| dot(back, w));
            let pane = |half: f32, soft: f32, v: f32| 1.0 - step(half - soft, half + soft, v);
            let window = if ahead > 0.5 { pane(0.34, 0.12, (across / ahead).abs()) * pane(0.12, 0.06, (along / ahead).abs()) } else { 0.0 };
            let glow = 0.3 * RIM * slant.powi(3) * sky + 0.11 * HIGHLIGHT * window;
            *cell = std::array::from_fn(|k| tone(base[k] * (dim * base[k] / strongest + 0.85 * lit) + gloss * [1.0, 0.98, 0.95][k] + glow * [0.92, 0.96, 1.0][k]));
        }
        Ball(out)
    }

    fn mix(&self, at: usize, x: f32, y: f32) -> V3 {
        let c = [(at, (1.0 - x) * (1.0 - y)), (at + 1, x * (1.0 - y)), (at + BALL, (1.0 - x) * y), (at + BALL + 1, x * y)];
        std::array::from_fn(|k| c.iter().map(|(i, w)| self.0[*i][k] * w).sum())
    }

    /// The colour of the sides that lean `z` towards the front, all the way round.
    fn ring(&self, z: f32, darker: f32) -> Rc<Image> {
        const STOPS: usize = 24;
        const SIDE: usize = 64;
        let r = (1.0 - z * z).sqrt();
        let stops: [V3; STOPS + 1] = std::array::from_fn(|i| {
            let (s, c) = (i as f32 / STOPS as f32 * std::f32::consts::TAU).sin_cos();
            let (at, x, y) = spot(r * c, r * s);
            self.mix(at, x, y).map(|v| (v * (1.0 - darker)).floor())
        });
        let mut data = Vec::with_capacity(SIDE * SIDE * 4);
        for i in 0..SIDE * SIDE {
            let off = |v: usize| (v as f32 + 0.5) - SIDE as f32 / 2.0;
            let turn = (off(i / SIDE).atan2(off(i % SIDE)) / std::f32::consts::TAU).rem_euclid(1.0) * STOPS as f32;
            let k = (turn as usize).min(STOPS - 1);
            let [r, g, b]: V3 = std::array::from_fn(|c| stops[k][c] + (stops[k + 1][c] - stops[k][c]) * (turn - k as f32));
            data.extend([b.round() as u8, g.round() as u8, r.round() as u8, 255]);
        }
        Image::new(Pixels { width: SIDE as u32, height: SIDE as u32, data })
    }
}

/// The light on a head, following how it turns.
pub struct Skin {
    light: Light,
    now: Ball,
    before: Ball,
    mixed: Ball,
    /// How far it has gone from one to the other, and in how many frames it goes.
    blend: f32,
    frames: f32,
    since: u32,
    sides: Option<[Rc<Image>; 3]>,
    fronts: Option<(usize, [Rc<Image>; 2])>,
}

impl Skin {
    pub fn new(light: Light) -> Skin {
        let now = Ball::lit(&light);
        Skin { light, before: now.clone(), mixed: now.clone(), now, blend: 1.0, frames: 1.0, since: 1, sides: None, fronts: None }
    }

    /// One frame later, with the light here.
    pub fn frame(&mut self, light: Light) {
        let moved = |a: V3, b: V3| (0..3).any(|k| (a[k] - b[k]).abs() >= 1.0 / 48.0);
        if moved(light.from, self.light.from) || moved(light.eye, self.light.eye) {
            self.before = self.mixed.clone();
            self.now = Ball::lit(&light);
            self.light = light;
            self.frames = self.since.clamp(1, 10) as f32;
            (self.blend, self.since) = (0.0, 0);
            self.sides = None;
        }
        self.since += 1;
        if self.blend < 1.0 {
            self.blend = (self.blend + 1.0 / self.frames).min(1.0);
            let w = if self.blend >= 1.0 { 1.0 } else { self.blend * self.blend * (3.0 - 2.0 * self.blend) };
            for ((m, a), b) in self.mixed.0.iter_mut().zip(&self.before.0).zip(&self.now.0) {
                *m = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * w);
            }
            self.fronts = None;
        }
    }

    /// The colours of the sides: towards the front, the edge, and the back.
    pub fn sides(&mut self) -> [Rc<Image>; 3] {
        let now = &self.now;
        self.sides.get_or_insert_with(|| [now.ring(0.55, 0.0), now.ring(0.0, 0.0), now.ring(0.0, 0.25 * SHADOW)]).clone()
    }

    /// The front of a part, drawn over `PICTURE`.
    pub fn front(&mut self, part: Part, n: usize) -> Rc<Image> {
        if self.fronts.as_ref().is_none_or(|f| f.0 != n) {
            self.fronts = Some((n, [Part::Body, Part::Antennas].map(|p| Form::of(p, n).picture(&self.mixed))));
        }
        self.fronts.as_ref().map(|f| f.1[part as usize].clone()).expect("just made")
    }
}
