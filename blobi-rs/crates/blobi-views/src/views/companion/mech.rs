//! The mech: the one bot in use from the bot-avatars package (MIT licence), drawn as a stack of
//! slices of its shape that turn in space, with a glossy front and two eyes.
use super::gaze::{on_gaze, Look};
use super::mech_sim::{Doing, Pose, Pull, Sim};
use super::mech_skin::{detail, norm, Light, Part, Skin, PICTURE, V3};
use super::pal::{chance, PalState};
use blobi_ui::css::Filter;
use blobi_ui::geom::{rect, Color, Point, Rect};
use blobi_ui::gfx::{Canvas, Matrix, Paint, Shape, Stroke};
use blobi_ui::ui::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The picture is this much larger than the head, which sits a little below its middle.
const ROOM: f32 = 1.5;
const RISE: f32 = 0.1;
const FRAME: f64 = 1.0 / 60.0;
/// Slices from the back to the front.
const SLICES: usize = 17;
/// How much smaller the first and last slices are than the middle one.
const CAP: f64 = 0.95;
/// Where the light comes from, in degrees, clockwise from the top.
const LIGHT: f32 = 265.0;
const INK: Color = Color { r: 30.0 / 255.0, g: 26.0 / 255.0, b: 51.0 / 255.0, a: 1.0 };
/// The middle between the eyes is this far below the middle of the box of 100.
const FACE: f64 = 9.0;

thread_local! {
    static SEED: Cell<Option<f64>> = const { Cell::new(None) };
}

/// Pretends every mech was given this seed, from 0 to 1. For the parity check and tests.
pub fn pretend_seed(seed: Option<f64>) {
    SEED.set(seed);
}

/// The head in space. A turn of exactly a quarter would leave nothing to see, so what is drawn
/// never quite gets there; the light goes by the real one.
struct Stance {
    cy: f64,
    sy: f64,
    cp: f64,
    sp: f64,
    /// How much it faces the viewer; below 0 it shows its back.
    facing: f64,
}

impl Stance {
    fn of(p: &Pose) -> Stance {
        let never_flat = |v: f64| {
            if v.abs() < 0.22 {
                if v < 0.0 {
                    -0.22
                } else {
                    0.22
                }
            } else {
                v
            }
        };
        Stance { cy: never_flat(p.yaw.cos()), sy: p.yaw.sin(), cp: never_flat(p.pitch.cos()), sp: p.pitch.sin(), facing: p.yaw.cos() * p.pitch.cos() }
    }
    fn front(&self) -> f64 {
        if self.facing >= 0.0 {
            1.0
        } else {
            -1.0
        }
    }
    /// The slice `at` from the back (-1) to the front (1), on the head.
    fn slice(&self, at: f64, depth: f64) -> Matrix {
        let wide = CAP + (1.0 - CAP) * (1.0 - at * at).max(0.0).sqrt();
        let (a, b, d) = (self.cy * wide, self.sy * self.sp * wide, self.cp * wide);
        let away = at * depth;
        Matrix { a: a as f32, b: b as f32, c: 0.0, d: d as f32, e: (away * self.sy - 50.0 * a) as f32, f: (-away * self.cy * self.sp - 50.0 * b - 50.0 * d) as f32 }
    }
    /// The front, stretched along the way it is turned so that it meets the slices behind it.
    fn cap(&self, depth: f64) -> Matrix {
        let r = 1.0 / (self.cy * self.cp);
        let (h, z) = (self.sy * depth / self.cy, -self.sp * depth * r);
        let off = h.hypot(z);
        let g = self.front();
        let (u, n) = if off > 1e-6 { (g * h / off, g * z / off) } else { (1.0, 0.0) };
        let reach = 50.0 * CAP + (50.0 * (1.0 - CAP)).hypot(off);
        let (more, shift) = ((reach + 50.0) / 100.0 - 1.0, (reach - 50.0) / 2.0);
        let (f, k, y) = (1.0 + more * u * u, more * u * n, 1.0 + more * n * n);
        let stretch = Matrix { a: f as f32, b: k as f32, c: k as f32, d: y as f32, e: (shift * u - 50.0 * f - 50.0 * k) as f32, f: (shift * n - 50.0 * k - 50.0 * y) as f32 };
        stretch.then(Matrix { a: self.cy as f32, b: (self.sy * self.sp) as f32, c: 0.0, d: self.cp as f32, e: 0.0, f: 0.0 })
    }

    /// Where the light and the eye are, for someone sitting on the head.
    fn light(&self, roll: f64) -> Light {
        let [cy, sy, cp, sp, facing] = [self.cy, self.sy, self.cp, self.sp, self.facing].map(|v| v as f32);
        let (s, c) = (roll as f32).sin_cos();
        let (lx, ly) = (LIGHT.to_radians().sin(), -LIGHT.to_radians().cos());
        let (a, i) = (c * lx + s * ly, -s * lx + c * ly);
        let side = if facing < 0.0 { -1.0 } else { 1.0 };
        let turned = |[x, y, z]: V3, v: f32| norm([cy * x + sy * sp * y - sy * cp * z, cp * y + sp * z, v * (sy * x - cy * sp * y + cy * cp * z)]);
        let (height, flat) = 48f32.to_radians().sin_cos();
        let from = turned([flat * a, flat * i, height], side * (facing.abs() / 0.16).min(1.0));
        let eye = turned([0.0, 0.0, 1.0], side);
        // The window that shines in it stands 80 degrees round from the light.
        let (s, c) = 80f32.to_radians().sin_cos();
        let g = norm([0.55 * (c * a - s * i), 0.55 * (s * a + c * i), 0.83]);
        let t = norm([g[1], -g[0], 0.0]);
        let p = [g[1] * t[2] - g[2] * t[1], g[2] * t[0] - g[0] * t[2], g[0] * t[1] - g[1] * t[0]];
        Light { from, eye, half: norm([from[0] + eye[0], from[1] + eye[1], from[2] + eye[2]]), up: turned([a, i, 0.0], side), window: [g, t, p].map(|v| turned(v, side)) }
    }
}

struct Mech {
    sim: Sim,
    skin: Option<Skin>,
    /// When it was last moved on.
    seen: f64,
    pointer: Option<Point>,
}

impl Mech {
    fn new(doing: Doing, now: f64) -> Mech {
        let seed = SEED.get().unwrap_or_else(chance);
        // The first frame only starts its clock.
        Mech { sim: Sim::new(seed, doing), skin: None, seen: now + FRAME, pointer: None }
    }

    /// Moves on to `now`, in frames of at most a sixtieth of a second. After a long sleep it does
    /// not make up for what nobody saw.
    fn advance(&mut self, now: f64) {
        let gap = now - self.seen;
        if gap <= 0.0 {
            return;
        }
        self.seen = now;
        if self.skin.is_none() {
            // Everything it does begins with that first frame.
            self.sim.update(0.0);
        }
        let steps = if gap > 10.0 { 1 } else { (gap / FRAME - 0.01).ceil().max(1.0) as u32 };
        for left in (0..steps).rev() {
            // A step is never longer than the simulation allows, 0.05 s.
            self.sim.update(gap / steps as f64);
            // The light follows over some ten frames, so older ones leave no trace.
            if left < 30 {
                self.shine(self.sim.pose);
            }
        }
    }

    fn shine(&mut self, p: Pose) {
        let light = Stance::of(&p).light(p.roll);
        match &mut self.skin {
            Some(s) => s.frame(light),
            None => self.skin = Some(Skin::new(light)),
        }
    }
}

/// How the pointer at `at` pulls at a head of `size` whose picture's middle is at `middle`.
fn pull(at: Point, middle: Point, size: f32) -> Pull {
    let size = size.max(1.0) as f64;
    let (x, y) = ((at.x - middle.x) as f64 / size, (at.y - middle.y) as f64 / size - RISE as f64);
    let far = x.hypot(y);
    let strength = if far < 1.0 {
        1.0
    } else if far > 3.0 {
        0.0
    } else {
        1.0 - (far - 1.0) / 2.0
    };
    Pull { x: x / far.max(1.0), y: y / far.max(1.0), strength }
}

/// The mech, `size` pixels wide, alive: it looks about, blinks and breathes, hops while it works and
/// nods off while it sleeps. It looks at the pointer when that is close, and a poke makes it jump
/// and turn round.
pub fn mech(cx: &Cx, size: f32, state: PalState, interactive: bool, paused: bool) -> Node {
    let cx = &cx.scope("Mech");
    let app = cx.app();
    let calm = cx.calm();
    let doing = match state {
        PalState::Default => Doing::Idle,
        PalState::Working => Doing::Working,
        PalState::Sleeping => Doing::Sleeping,
    };
    let now = app.seconds();
    let me = cx.memo((), |_| Rc::new(RefCell::new(Mech::new(doing, now))));
    {
        let mut m = me.borrow_mut();
        if paused || calm {
            m.seen = now;
        } else {
            m.advance(now);
        }
        m.sim.set(doing);
    }
    on_gaze(cx, {
        let me = me.clone();
        move |to| {
            me.borrow_mut().pointer = match to {
                Look::At(p) => Some(p),
                Look::Away => None,
            }
        }
    });

    let draw = {
        let me = me.clone();
        move |c: &mut Canvas, b: Rect, _: f32| {
            let m = &mut *me.borrow_mut();
            // Its picture always starts on a whole pixel, wherever it stands.
            let whole = |v: f32| (v * c.scale()).round() / c.scale();
            let b = rect(whole(b.x), whole(b.y), b.w, b.h);
            let size = b.w / ROOM;
            if calm {
                let pose = Pose::rest(doing);
                let mut skin = Skin::new(Stance::of(&pose).light(pose.roll));
                return paint(c, b, size, &pose, &mut skin);
            }
            if !paused {
                let to = m.pointer.filter(|_| interactive).map_or(Pull::default(), |p| {
                    let (k, on) = (c.scale(), c.matrix());
                    let middle = on.apply(Point { x: b.x + b.w / 2.0, y: b.y + b.h / 2.0 });
                    pull(p, Point { x: middle.x / k, y: middle.y / k }, size * on.factor() / k)
                });
                m.sim.pull(to);
                m.advance(app.seconds());
            }
            if m.skin.is_none() {
                m.shine(m.sim.pose);
            }
            if let Some(skin) = &mut m.skin {
                // The original is a picture of whole pixels: turned or stretched, it goes a little soft.
                let on = c.matrix();
                let straight = [on.a - c.scale(), on.b, on.c, on.d - c.scale()].iter().all(|v| v.abs() < 1e-3);
                if straight {
                    paint(c, b, size, &m.sim.pose, skin);
                } else {
                    c.filtered(&Filter { blur: 0.5 / c.scale(), ..Default::default() }, |c| paint(c, b, size, &m.sim.pose, skin));
                }
            }
        }
    };
    // Chrome cuts lengths to 64ths of a pixel, which is enough to move what is centred with it.
    let cut = |v: f32| (v * 64.0).trunc() / 64.0;
    let side = -(ROOM - 1.0) / 2.0 * size;
    let name = match doing {
        Doing::Idle => "idle",
        Doing::Working => "working",
        Doing::Sleeping => "sleeping",
    };
    let n = canvas("", !paused && !calm, draw)
        .css(format!("flex:none;vertical-align:middle;margin:{}px {side}px {}px", cut(side - RISE * size), cut(side + RISE * size)))
        .size(size * ROOM, size * ROOM)
        .label(format!("Mech bot, {name}"));
    if interactive && !paused {
        n.on_click(move |_| me.borrow_mut().sim.poke())
    } else {
        n
    }
}

/// Draws one moment of it into `b`.
fn paint(c: &mut Canvas, b: Rect, size: f32, p: &Pose, skin: &mut Skin) {
    let k = size as f64 / 100.0;
    let (s, co) = p.roll.sin_cos();
    // Squashed, it stays on its feet.
    let down = 50.0 * (1.0 - p.sy) * k;
    let head = Matrix {
        a: (co * p.sx * k) as f32,
        b: (s * p.sx * k) as f32,
        c: (-s * p.sy * k) as f32,
        d: (co * p.sy * k) as f32,
        e: b.x + b.w / 2.0 - (s * down) as f32,
        f: b.y + b.h / 2.0 + RISE * size + (p.y * k + co * down) as f32,
    };
    let stance = Stance::of(p);
    let fine = detail(size * c.scale().min(2.0));
    let sides = skin.sides();
    c.with(head, |c| {
        for part in [Part::Antennas, Part::Body] {
            let depth = part.depth() as f64;
            let shape = Shape::Path(c.gfx().path(part.path()));
            let front = stance.front();
            for i in 0..SLICES - 1 {
                let near = i as f64 * 2.0 / (SLICES - 1) as f64 - 1.0;
                let side = match near {
                    v if v > 0.4 => 0,
                    v if v >= 0.0 => 1,
                    _ => 2,
                };
                c.with(stance.slice(near * front, depth), |c| c.fill(&shape, Paint::Image(&sides[side], rect(0.0, 0.0, 100.0, 100.0))));
            }
            let picture = skin.front(part, fine);
            c.with(stance.cap(depth), |c| c.fill(&shape, Paint::Image(&picture, PICTURE)));
        }
        if stance.facing > -0.2 {
            // The eyes stay on the front, though they are drawn as the head is, not as the front is.
            let on = stance.slice(stance.front(), Part::Body.depth() as f64);
            let Some(back) = on.invert() else { return };
            let shape = Shape::Path(c.gfx().path(Part::Body.path()));
            c.with(on, |c| c.clip(&shape, |c| c.with(back, |c| c.with(Matrix::translate(0.0, FACE as f32), |c| eyes(c, p)))));
        }
    });
}

/// What is left of `v` beyond `slack`, still reaching 1.
fn beyond(v: f64, slack: f64) -> f64 {
    let v = v.clamp(-1.0, 1.0);
    if v.abs() <= slack {
        0.0
    } else {
        v.signum() * (v.abs() - slack) / (1.0 - slack)
    }
}

fn eyes(c: &mut Canvas, p: &Pose) {
    /// They sit on a ball of this radius.
    const BALL: f64 = 30.0;
    const APART: f64 = 12.5;
    let [idle, working, sleeping] = p.w;
    let up = beyond(-p.pitch / 0.26 - p.look.1 / 7.0, 0.34);
    let aside = beyond(p.look.0 / 4.5, 0.4).abs();
    let tall = (1.0 + 0.55 * up - 0.1 * aside).max(0.3);
    let thick = 1.0 - 0.05 * up + 0.12 * aside;
    // How much of an eye is open, shut in a blink, laughing, and asleep.
    let awake = idle + working * (1.0 - p.laugh);
    let laugh = working * p.laugh;
    let lid = (1.0 - p.blink).clamp(0.0, 1.0);
    let (open, shut) = (awake * lid, awake * (1.0 - lid));
    let high = (-p.y).max(0.0) / 26.0;
    let breath = 0.5 + 0.5 * p.breath;
    let half = open * 0.01 + shut * 5.4 + laugh * 6.2 + sleeping * 6.0;
    let ends = open * 1.1 * tall + shut * 0.6 + laugh * (2.2 - high * 1.5) + sleeping * (-1.4 + breath);
    let middle = open * -3.3 * tall + shut * 0.6 + laugh * (-11.4 - 4.0 * high) + sleeping * (5.4 + 2.0 * breath);
    let line = open * 12.6 * thick + shut * 2.8 + laugh * 4.4 + sleeping * 4.0;

    // The curve as eight straight pieces, on a grid so that few different ones are ever made.
    let grid = |v: f64| (v * 50.0).round() / 50.0;
    let (half, ends, middle) = (grid(half), grid(ends), grid(middle));
    let d = (0..=8).fold(String::new(), |mut d, i| {
        let t = i as f64 / 8.0;
        let u = 1.0 - t;
        let (x, y) = ((t * t - u * u) * half, (u * u + t * t) * ends + 2.0 * u * t * middle);
        d.push_str(&format!("{}{x:.3} {y:.3}", if i == 0 { "M" } else { " L" }));
        d
    });
    let shape = Shape::Path(c.gfx().path(&d));
    for side in [-1.0, 1.0] {
        let x = side * APART + p.look.0 * (open + 0.5 * (shut + laugh));
        let y = 1.0 + p.look.1 * (open + 0.5 * shut);
        let across = (x / BALL).clamp(-1.0, 1.0).asin() + p.yaw;
        let along = (-y / BALL).clamp(-1.0, 1.0).asin() + p.pitch;
        let near = across.cos() * along.cos();
        if near <= 0.02 {
            continue;
        }
        let place = Matrix { a: across.cos().max(0.02) as f32, b: 0.0, c: 0.0, d: along.cos().max(0.02) as f32, e: (BALL * across.sin() * along.cos()) as f32, f: (-BALL * along.sin()) as f32 };
        c.faded((near * 5.0).min(1.0) as f32, |c| c.with(place, |c| c.stroke(&shape, &Stroke::round(line as f32), Paint::Color(INK))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(sim: &mut Sim, secs: f64) -> Vec<Pose> {
        (0..(secs * 60.0) as usize)
            .map(|_| {
                sim.update(1.0 / 60.0);
                sim.pose
            })
            .collect()
    }

    #[test]
    fn idle_it_looks_about_and_blinks() {
        let poses = run(&mut Sim::new(0.38, Doing::Idle), 20.0);
        let (least, most) = poses.iter().fold((0.0f64, 0.0f64), |(a, b), p| (a.min(p.yaw), b.max(p.yaw)));
        assert!(least < -0.2 && most > 0.2 && most - least < 1.2, "{least} {most}");
        assert!(poses.iter().any(|p| p.blink > 0.9));
        assert!(poses.iter().all(|p| p.y.abs() < 2.1 && p.laugh == 0.0));
    }

    #[test]
    fn working_it_hops_and_a_poke_turns_it_round() {
        let mut sim = Sim::new(0.1, Doing::Idle);
        sim.set(Doing::Working);
        let poses = run(&mut sim, 6.0);
        assert!(poses.iter().any(|p| p.y < -24.0) && poses.iter().any(|p| p.laugh > 0.9));
        sim.set(Doing::Sleeping);
        run(&mut sim, 4.0);
        let before = sim.pose;
        assert!(before.pitch < -0.1 && before.w == [0.0, 0.0, 1.0]);
        sim.poke();
        let poses = run(&mut sim, 2.0);
        assert!(poses.iter().any(|p| p.yaw > 3.0) && poses.iter().any(|p| p.y < -20.0));
        assert!((sim.pose.y - 3.0).abs() < 0.5 && sim.pose.yaw.abs() < 0.5);
    }

    #[test]
    fn a_near_pointer_pulls_more_than_a_far_one() {
        let at = |x: f32| pull(Point { x, y: 110.0 }, Point { x: 100.0, y: 100.0 }, 100.0);
        assert!(at(100.0).strength == 1.0 && at(100.0).y.abs() < 1e-6);
        assert!((at(300.0).strength - 0.5).abs() < 0.01 && at(300.0).x == 1.0);
        assert_eq!(at(500.0).strength, 0.0);
    }

    #[test]
    fn slept_through_time_is_not_made_up_for() {
        let mut m = Mech::new(Doing::Idle, 0.0);
        m.advance(3600.0);
        assert_eq!(m.seen, 3600.0);
        assert!(m.skin.is_some());
    }
}
