//! Movement as the React app describes it: a pose to start from, one to rest in, one to leave by,
//! and how to travel. The defaults and the arithmetic are Motion's own, so a transition written
//! there means the same here.
use crate::anim::{Curve, Spring};
use crate::css::value::{color, length, mix};
use crate::css::{Env, Len};
use crate::geom::Color;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prop {
    Opacity,
    X,
    Y,
    Scale,
    ScaleX,
    ScaleY,
    Rotate,
    Width,
    Height,
    MarginLeft,
    Radius,
    /// The two lower corners only: the notch has none where it meets the screen's edge.
    RadiusBottom,
    /// `filter: blur()`.
    Blur,
    Background,
    DashOffset,
    /// `stroke-dasharray`, as text.
    DashArray,
    /// How much of a path is drawn, 0 to 1.
    PathLength,
    Cx,
    Cy,
    R,
    /// A path's `d`.
    D,
}

impl Prop {
    /// Whether the layout has to be worked out again when it changes.
    pub(crate) fn lays_out(self) -> bool {
        matches!(self, Prop::Width | Prop::Height | Prop::MarginLeft)
    }
    fn is_transform(self) -> bool {
        matches!(self, Prop::X | Prop::Y | Prop::Scale | Prop::ScaleX | Prop::ScaleY | Prop::Rotate)
    }
    /// What it is when nothing says otherwise.
    fn rest(self) -> Val {
        match self {
            Prop::Opacity | Prop::Scale | Prop::ScaleX | Prop::ScaleY | Prop::PathLength => Val::Num(1.0),
            Prop::Width | Prop::Height => Val::Auto,
            Prop::Background => Val::Color(Color::CLEAR),
            Prop::DashArray | Prop::D => Val::Text("".into()),
            _ => Val::Num(0.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Num(f32),
    Len(Len),
    /// As large as the content.
    Auto,
    Color(Color),
    /// Text whose numbers move, such as path data.
    Text(Rc<str>),
}

impl From<f32> for Val {
    fn from(v: f32) -> Val {
        Val::Num(v)
    }
}
impl From<i32> for Val {
    fn from(v: i32) -> Val {
        Val::Num(v as f32)
    }
}
impl From<Color> for Val {
    fn from(c: Color) -> Val {
        Val::Color(c)
    }
}
impl From<&str> for Val {
    /// `auto`, a CSS length such as `72%`, a colour, or text with numbers in it.
    fn from(s: &str) -> Val {
        let env = Env::default();
        if s == "auto" {
            Val::Auto
        } else if let Some(l) = length(s, &env) {
            if l.pct == 0.0 {
                Val::Num(l.px)
            } else {
                Val::Len(l)
            }
        } else if let Some(c) = color(s, &env) {
            Val::Color(c)
        } else {
            Val::Text(s.into())
        }
    }
}
impl From<String> for Val {
    fn from(s: String) -> Val {
        Val::from(s.as_str())
    }
}

impl Val {
    pub fn num(&self) -> f32 {
        match self {
            Val::Num(v) => *v,
            Val::Len(l) => l.px,
            _ => 0.0,
        }
    }
    pub fn len(&self) -> Len {
        match self {
            Val::Num(v) => Len::px(*v),
            Val::Len(l) => *l,
            _ => Len::ZERO,
        }
    }

    fn mix(&self, to: &Val, k: f32) -> Val {
        let n = |a: f32, b: f32| a + (b - a) * k;
        match (self, to) {
            (Val::Num(a), Val::Num(b)) => Val::Num(n(*a, *b)),
            (Val::Num(_) | Val::Len(_), Val::Num(_) | Val::Len(_)) => {
                let (a, b) = (self.len(), to.len());
                Val::Len(Len { pct: n(a.pct, b.pct), px: n(a.px, b.px) })
            }
            (Val::Color(a), Val::Color(b)) => Val::Color(mix(*a, *b, k.clamp(0.0, 1.0), false)),
            (Val::Text(a), Val::Text(b)) => Val::Text(mix_text(a, b, k)),
            _ if k < 1.0 => self.clone(),
            _ => to.clone(),
        }
    }
}

/// Moves each number in `a` towards the one in the same place in `b`.
fn mix_text(a: &str, b: &str, k: f32) -> Rc<str> {
    fn numbers(s: &str) -> Vec<(usize, usize, f32)> {
        let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
        while i < b.len() {
            let start = i;
            if matches!(b[i], b'-' | b'+') {
                i += 1;
            }
            let digits = i;
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                i += 1;
            }
            match s[start..i].parse() {
                Ok(v) if i > digits => out.push((start, i, v)),
                _ => i = start + s[start..].chars().next().map_or(1, char::len_utf8),
            }
        }
        out
    }
    let (from, to) = (numbers(a), numbers(b));
    if from.len() != to.len() {
        return if k < 1.0 { a.into() } else { b.into() };
    }
    let (mut out, mut at) = (String::with_capacity(b.len() + 16), 0);
    for ((.., x), (start, end, y)) in from.iter().zip(&to) {
        out.push_str(&b[at..*start]);
        out.push_str(&format!("{:.3}", x + (y - x) * k));
        at = *end;
    }
    out.push_str(&b[at..]);
    out.into()
}

/// One value to go to, or several to pass through.
pub struct Frames(Vec<Val>);

impl<T: Into<Val>> From<T> for Frames {
    fn from(v: T) -> Frames {
        Frames(vec![v.into()])
    }
}
impl<T: Into<Val>, const N: usize> From<[T; N]> for Frames {
    fn from(v: [T; N]) -> Frames {
        Frames(v.into_iter().map(Into::into).collect())
    }
}
impl<T: Into<Val>> From<Vec<T>> for Frames {
    fn from(v: Vec<T>) -> Frames {
        Frames(v.into_iter().map(Into::into).collect())
    }
}

/// How to get from one value to another.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trans {
    how: How,
    delay: f32,
    /// Times to go round again; infinity for ever.
    repeat: f32,
    repeat_delay: f32,
    /// Back and forth instead of from the start each time.
    mirror: bool,
    times: Vec<f32>,
    per: Vec<(Prop, Trans)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum How {
    /// Nothing said: Motion picks by property.
    #[default]
    Unsaid,
    Physical(Spring),
    /// A spring that is done after so many seconds, with this much bounce.
    Timed(f32, f32),
    Tween(f32, Curve),
}

/// A spring by its physics.
pub const fn spring(stiffness: f32, damping: f32) -> Trans {
    Trans::of(How::Physical(Spring { stiffness, damping, mass: 1.0 }))
}
/// A spring without bounce that settles in `secs`.
pub const fn settle(secs: f32) -> Trans {
    Trans::of(How::Timed(secs, 0.0))
}
/// So many seconds, easing out.
pub const fn tween(secs: f32) -> Trans {
    Trans::of(How::Tween(secs, EASE_OUT))
}
pub const fn instant() -> Trans {
    Trans::of(How::Tween(0.0, Curve::LINEAR))
}

pub const EASE_IN: Curve = Curve(0.42, 0.0, 1.0, 1.0);
pub const EASE_OUT: Curve = Curve(0.0, 0.0, 0.58, 1.0);
pub const EASE_IN_OUT: Curve = Curve(0.42, 0.0, 0.58, 1.0);
pub const LINEAR: Curve = Curve::LINEAR;

impl Trans {
    const fn of(how: How) -> Trans {
        Trans { how, delay: 0.0, repeat: 0.0, repeat_delay: 0.0, mirror: false, times: Vec::new(), per: Vec::new() }
    }
    pub fn mass(mut self, mass: f32) -> Trans {
        if let How::Physical(s) = &mut self.how {
            s.mass = mass;
        }
        self
    }
    pub fn bounce(mut self, bounce: f32) -> Trans {
        if let How::Timed(_, b) = &mut self.how {
            *b = bounce;
        }
        self
    }
    pub fn ease(mut self, curve: Curve) -> Trans {
        self.how = match self.how {
            How::Tween(secs, _) => How::Tween(secs, curve),
            _ => How::Tween(0.3, curve),
        };
        self
    }
    pub fn delay(mut self, secs: f32) -> Trans {
        self.delay = secs;
        self
    }
    pub fn forever(mut self) -> Trans {
        self.repeat = f32::INFINITY;
        self
    }
    pub fn repeat(mut self, times: u32) -> Trans {
        self.repeat = times as f32;
        self
    }
    pub fn repeat_delay(mut self, secs: f32) -> Trans {
        self.repeat_delay = secs;
        self
    }
    pub fn mirror(mut self) -> Trans {
        self.mirror = true;
        self
    }
    /// Where each keyframe falls, 0 to 1.
    pub fn times(mut self, times: &[f32]) -> Trans {
        self.times = times.to_vec();
        self
    }
    /// A different way for one property.
    pub fn on(mut self, prop: Prop, trans: Trans) -> Trans {
        self.per.push((prop, trans));
        self
    }

    fn for_prop(&self, prop: Prop, frames: &[Val]) -> Trans {
        let own = self.per.iter().find(|(p, _)| *p == prop).map(|(_, t)| t);
        let mut t = own.unwrap_or(self).clone();
        if t.delay == 0.0 {
            t.delay = self.delay;
        }
        if t.how == How::Unsaid {
            let last = frames.last().map_or(0.0, Val::num);
            t.how = if !t.per.is_empty() {
                // Something was said, only not about this.
                How::Tween(0.3, EASE_OUT)
            } else if frames.len() > 1 {
                How::Tween(0.8, EASE_OUT)
            } else if matches!(prop, Prop::Scale | Prop::ScaleX | Prop::ScaleY) {
                How::Physical(Spring::new(550.0, if last == 0.0 { 2.0 * 550f32.sqrt() } else { 30.0 }))
            } else if prop.is_transform() {
                How::Physical(Spring::new(500.0, 25.0))
            } else {
                How::Tween(0.3, Curve(0.25, 0.1, 0.35, 1.0))
            };
        }
        t.per.clear();
        t
    }
}

/// Where an element is: values for some of its properties.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pose {
    vals: Vec<(Prop, Vec<Val>)>,
    trans: Option<Trans>,
}

pub fn pose() -> Pose {
    Pose::default()
}

macro_rules! props {
    ($($name:ident $prop:ident),+ $(,)?) => {
        $(pub fn $name(self, v: impl Into<Frames>) -> Pose {
            self.set(Prop::$prop, v)
        })+
    };
}

impl Pose {
    pub fn set(mut self, prop: Prop, v: impl Into<Frames>) -> Pose {
        let v = v.into().0;
        match self.vals.iter_mut().find(|(p, _)| *p == prop) {
            Some(slot) => slot.1 = v,
            None => self.vals.push((prop, v)),
        }
        self
    }
    props! {
        opacity Opacity, x X, y Y, scale Scale, scale_x ScaleX, scale_y ScaleY, rotate Rotate, width Width, height Height,
        margin_left MarginLeft, radius Radius, radius_bottom RadiusBottom, blur Blur, background Background, dash_offset DashOffset, dash_array DashArray,
        path_length PathLength, cx Cx, cy Cy, r R, d D,
    }
    /// How to get to this pose, when not the element's usual way.
    pub fn with(mut self, trans: Trans) -> Pose {
        self.trans = Some(trans);
        self
    }
    pub(crate) fn get(&self, prop: Prop) -> Option<&[Val]> {
        self.vals.iter().find(|(p, _)| *p == prop).map(|(_, v)| v.as_slice())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LayoutMove {
    #[default]
    None,
    /// Glides when its place changes.
    Position,
    /// Glides and resizes.
    Full,
}

/// Everything an element says about moving.
#[derive(Clone, Default)]
pub struct MotionProps {
    pub(crate) initial: Option<Pose>,
    pub(crate) no_initial: bool,
    pub(crate) animate: Option<Pose>,
    pub(crate) exit: Option<Pose>,
    pub(crate) hover: Option<Pose>,
    pub(crate) tap: Option<Pose>,
    pub(crate) trans: Trans,
    pub(crate) layout: LayoutMove,
    pub(crate) shared: Option<Rc<str>>,
    pub(crate) bound: Vec<(Prop, Mv)>,
    pub(crate) done: Option<Rc<dyn Fn()>>,
}

/// One property on its way.
#[derive(Clone, Debug)]
struct Track {
    prop: Prop,
    value: Val,
    velocity: f32,
    /// What it was last told to do.
    goal: Vec<Val>,
    run: Option<Run>,
}

#[derive(Clone, Debug)]
struct Run {
    frames: Vec<Val>,
    trans: Trans,
    start: f64,
    velocity: f32,
}

impl Run {
    fn ends(&self) -> bool {
        self.trans.repeat.is_finite()
    }
    /// Value, speed, and whether it has arrived.
    fn at(&self, now: f64) -> (Val, f32, bool) {
        let t = (now - self.start) as f32 - self.trans.delay;
        if t < 0.0 {
            return (self.frames[0].clone(), 0.0, false);
        }
        let last = self.frames.len() - 1;
        match self.trans.how {
            How::Tween(secs, ease) => {
                let secs = secs.max(0.0);
                let cycle = secs + self.trans.repeat_delay;
                let total = secs + cycle * self.trans.repeat;
                if t >= total || secs == 0.0 {
                    let back = self.trans.mirror && self.trans.repeat as u32 % 2 == 1;
                    return (self.frames[if back { 0 } else { last }].clone(), 0.0, true);
                }
                let round = (t / cycle).floor();
                let mut p = ((t - round * cycle) / secs).min(1.0);
                if self.trans.mirror && round as u32 % 2 == 1 {
                    p = 1.0 - p;
                }
                let at = |i: usize| if self.trans.times.len() == last + 1 { self.trans.times[i] } else { i as f32 / last.max(1) as f32 };
                let i = (0..last).rev().find(|i| p >= at(*i)).unwrap_or(0);
                let span = (at(i + 1) - at(i)).max(1e-6);
                (self.frames[i].mix(&self.frames[i + 1], ease.at(((p - at(i)) / span).min(1.0))), 0.0, false)
            }
            How::Physical(_) | How::Timed(..) => {
                let (from, to) = (&self.frames[last - 1], &self.frames[last]);
                let (s, limit) = match self.trans.how {
                    How::Physical(s) => (s, None),
                    How::Timed(secs, bounce) => (timed(secs, bounce), Some(secs)),
                    _ => unreachable!(),
                };
                // Numbers and percentages spring themselves; anything else springs its share of the way, out of 100.
                let ends = same_unit(from, to);
                let (x0, x1, percent) = ends.unwrap_or((0.0, 100.0, false));
                let plain = ends.is_some();
                let v0 = if plain && limit.is_none() { self.velocity } else { 0.0 };
                let (x, v) = s.step(x0, v0, x1, t);
                let fine = (x1 - x0).abs() < 5.0;
                let done = match limit {
                    Some(secs) => t >= secs,
                    None => v.abs() <= if fine { 0.01 } else { 2.0 } && (x - x1).abs() <= if fine { 0.005 } else { 0.5 },
                };
                if done {
                    (to.clone(), 0.0, true)
                } else if plain {
                    (if percent { Val::Len(Len { pct: x / 100.0, px: 0.0 }) } else { Val::Num(x) }, v, false)
                } else {
                    (from.mix(to, x / 100.0), 0.0, false)
                }
            }
            How::Unsaid => (self.frames[last].clone(), 0.0, true),
        }
    }
}

/// Two ends that are both plain numbers, or both percentages (`true`), 100 being all of it.
fn same_unit(a: &Val, b: &Val) -> Option<(f32, f32, bool)> {
    let percent = |v: &Val| match v {
        Val::Len(l) if l.px == 0.0 => Some(l.pct * 100.0),
        // "0%" is read as a plain nought.
        Val::Num(0.0) => Some(0.0),
        _ => None,
    };
    match (a, b) {
        (Val::Num(a), Val::Num(b)) => Some((*a, *b, false)),
        _ => Some((percent(a)?, percent(b)?, true)),
    }
}

/// The spring that has 0.1% left to go after `secs`.
fn timed(secs: f32, bounce: f32) -> Spring {
    let ratio = (1.0 - bounce).clamp(0.05, 1.0);
    if ratio >= 1.0 {
        return Spring::settle(secs);
    }
    // Motion solves r w e^(-r w t) / (w sqrt(1 - r^2)) = 0.001; w cancels.
    let w = (ratio / (1.0 - ratio * ratio).sqrt() / 0.001).ln() / (ratio * secs.max(0.01));
    Spring { stiffness: w * w, damping: 2.0 * ratio * w, mass: 1.0 }
}

/// The moving side of one element.
#[derive(Clone, Default, Debug)]
pub(crate) struct Mover {
    tracks: Vec<Track>,
    leaving: bool,
    /// Sizes the layout gave last, for heights and widths that start from or end in `auto`.
    pub size: (f32, f32),
}

impl Mover {
    /// First appearance: everything where it starts. `still` skips the entrance.
    pub fn mount(&mut self, m: &MotionProps, still: bool) {
        let animate = m.animate.as_ref();
        let start = if still || m.no_initial { None } else { m.initial.as_ref() };
        for (prop, frames) in animate.into_iter().flat_map(|a| &a.vals) {
            let (value, goal) = match start {
                Some(p) => {
                    let from = p.get(*prop).map_or_else(|| prop.rest(), |v| v[0].clone());
                    (from.clone(), vec![from])
                }
                // Without an entrance it is where the pose ends, and frames only play once the pose changes.
                None if still || m.no_initial => (frames[frames.len() - 1].clone(), frames.clone()),
                // With one value to go to, it goes there from where it would be without: a spinner turns from 0.
                None if frames.len() == 1 && prop.is_transform() => (prop.rest(), vec![prop.rest()]),
                None => (frames[0].clone(), vec![frames[0].clone()]),
            };
            self.tracks.push(Track { prop: *prop, value, velocity: 0.0, goal, run: None });
        }
        for (prop, frames) in start.into_iter().flat_map(|p| &p.vals) {
            if animate.is_none_or(|a| a.get(*prop).is_none()) {
                self.tracks.push(Track { prop: *prop, value: frames[0].clone(), velocity: 0.0, goal: frames.clone(), run: None });
            }
        }
    }

    /// Whether it is about to head for the size of its content, which has to be measured first.
    pub fn wants_measure(&self, m: &MotionProps) -> bool {
        let Some(a) = &m.animate else { return false };
        a.vals.iter().any(|(p, v)| *v == [Val::Auto] && self.tracks.iter().find(|t| t.prop == *p).is_some_and(|t| t.goal != *v))
    }

    /// Points every property at what the strongest pose in force says.
    pub fn aim(&mut self, m: &MotionProps, hover: bool, tap: bool, now: f64) {
        let exit = m.exit.as_ref().filter(|_| self.leaving);
        let tap = m.tap.as_ref().filter(|_| tap && !self.leaving);
        let hover = m.hover.as_ref().filter(|_| hover && !self.leaving);
        let order = [exit, tap, hover, m.animate.as_ref()];
        let mut props: Vec<Prop> = self.tracks.iter().map(|t| t.prop).collect();
        for p in order.iter().flatten() {
            for (prop, _) in &p.vals {
                if !props.contains(prop) {
                    props.push(*prop);
                }
            }
        }
        for prop in props {
            let from = order.iter().flatten().find_map(|p| p.get(prop).map(|v| (v, p.trans.as_ref())));
            let (goal, own) = match from {
                Some((v, own)) => (v.to_vec(), own),
                // Only the starting pose named it: it stays there.
                None if m.animate.is_some() && m.initial.as_ref().is_some_and(|p| p.get(prop).is_some()) => continue,
                None => (vec![prop.rest()], None),
            };
            let i = match self.tracks.iter().position(|t| t.prop == prop) {
                Some(i) => i,
                None => {
                    self.tracks.push(Track { prop, value: prop.rest(), velocity: 0.0, goal: vec![prop.rest()], run: None });
                    self.tracks.len() - 1
                }
            };
            let size = self.size;
            let t = &mut self.tracks[i];
            if t.goal == goal {
                continue;
            }
            t.goal = goal.clone();
            let trans = own.unwrap_or(&m.trans).for_prop(prop, &goal);
            // `auto` moves in pixels; the size it had, or will have, is what the layout last said.
            let solid = |v: Val| match (&v, prop) {
                (Val::Auto, Prop::Width) => Val::Num(size.0),
                (Val::Auto, Prop::Height) => Val::Num(size.1),
                _ => v,
            };
            let mut frames: Vec<Val> = goal.into_iter().map(solid).collect();
            if frames.len() == 1 {
                frames.insert(0, solid(t.value.clone()));
            }
            t.value = frames[0].clone();
            t.run = Some(Run { frames, trans, start: now, velocity: t.velocity });
        }
        self.tick(now);
    }

    /// Starts the way out. False when there is none to wait for.
    pub fn leave(&mut self, m: &MotionProps, now: f64) -> bool {
        if m.exit.is_none() {
            return false;
        }
        self.leaving = true;
        self.aim(m, false, false, now);
        self.moving()
    }
    pub fn come_back(&mut self, m: &MotionProps, now: f64) {
        self.leaving = false;
        self.aim(m, false, false, now);
    }

    /// Moves on. Returns (still moving, the layout is affected).
    pub fn tick(&mut self, now: f64) -> (bool, bool) {
        let (mut moving, mut layout) = (false, false);
        for t in &mut self.tracks {
            let Some(run) = &t.run else { continue };
            let (value, velocity, done) = run.at(now);
            layout |= t.prop.lays_out();
            (t.value, t.velocity) = (value, velocity);
            if done {
                t.run = None;
                // Back to following the content.
                if t.goal.last() == Some(&Val::Auto) {
                    t.value = Val::Auto;
                }
            } else {
                moving = true;
            }
        }
        (moving, layout)
    }

    pub fn moving(&self) -> bool {
        self.tracks.iter().any(|t| t.run.is_some())
    }
    /// Moving, and not merely round and round for ever.
    pub fn arriving(&self) -> bool {
        self.tracks.iter().any(|t| t.run.as_ref().is_some_and(Run::ends))
    }

    pub fn get(&self, prop: Prop) -> Option<&Val> {
        self.tracks.iter().find(|t| t.prop == prop).map(|t| &t.value)
    }
}

/// An element on its way from an old box to the one the layout now gives it.
#[derive(Clone, Debug)]
pub(crate) struct Glide {
    /// Old minus new: x, y, width, height.
    off: [f32; 4],
    run: Run,
    share: f32,
}

impl Glide {
    pub fn new(off: [f32; 4], trans: &Trans, now: f64) -> Glide {
        let mut trans = trans.clone();
        trans.per.clear();
        if trans.how == How::Unsaid {
            trans.how = How::Tween(0.45, Curve(0.4, 0.0, 0.1, 1.0));
        }
        Glide { off, run: Run { frames: vec![Val::Num(0.0), Val::Num(1000.0)], trans, start: now, velocity: 0.0 }, share: 1.0 }
    }
    pub fn tick(&mut self, now: f64) -> bool {
        let (v, _, done) = self.run.at(now);
        self.share = 1.0 - v.num() / 1000.0;
        !done
    }
    /// What to add to the new box to get where it is shown.
    pub fn now(&self) -> [f32; 4] {
        self.off.map(|v| v * self.share)
    }
}

/// A number that moves on its own, shared by whatever is bound to it.
#[derive(Clone)]
pub struct Mv(Rc<MvInner>);

struct MvInner {
    value: Cell<f32>,
    velocity: Cell<f32>,
    goal: Cell<f32>,
    /// When it last moved.
    ticked: Cell<f64>,
    run: RefCell<Option<Run>>,
    /// Moving values, so the frame loop knows to keep going.
    live: Rc<RefCell<Vec<Mv>>>,
}

impl PartialEq for Mv {
    fn eq(&self, other: &Mv) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Mv {
    pub(crate) fn new(value: f32, live: Rc<RefCell<Vec<Mv>>>) -> Mv {
        Mv(Rc::new(MvInner { value: Cell::new(value), velocity: Cell::new(0.0), goal: Cell::new(value), ticked: Cell::new(f64::NEG_INFINITY), run: RefCell::default(), live }))
    }
    pub fn get(&self) -> f32 {
        self.0.value.get()
    }
    pub fn velocity(&self) -> f32 {
        self.0.velocity.get()
    }
    pub fn goal(&self) -> f32 {
        self.0.goal.get()
    }
    pub fn moving(&self) -> bool {
        self.0.run.borrow().is_some()
    }
    /// Moving, and not merely round and round for ever.
    pub(crate) fn arriving(&self) -> bool {
        self.0.run.borrow().as_ref().is_some_and(Run::ends)
    }
    /// It moved in the frame of this time, be it onto its last place.
    pub(crate) fn moved(&self, now: f64) -> bool {
        self.0.ticked.get() == now
    }
    /// Jump there.
    pub fn set(&self, v: f32) {
        self.0.value.set(v);
        self.0.goal.set(v);
        self.0.velocity.set(0.0);
        self.0.run.borrow_mut().take();
    }
    /// Goes through these values from the first, again each time it is asked.
    pub fn play(&self, frames: &[f32], trans: &Trans, now: f64) {
        let frames: Vec<Val> = frames.iter().map(|v| Val::Num(*v)).collect();
        let [first, .., last] = &frames[..] else { return };
        let trans = trans.for_prop(Prop::X, &frames);
        self.0.value.set(first.num());
        self.0.goal.set(last.num());
        self.start(Run { frames, trans, start: now, velocity: 0.0 });
    }
    /// Glide there. Asking for the same place again changes nothing.
    pub fn to(&self, v: f32, trans: &Trans, now: f64) {
        if self.0.goal.get() != v {
            self.fling(v, self.velocity(), trans, now);
        }
    }
    /// Glide there, starting at this speed.
    pub fn fling(&self, v: f32, velocity: f32, trans: &Trans, now: f64) {
        self.0.goal.set(v);
        let frames = vec![Val::Num(self.get()), Val::Num(v)];
        let trans = trans.for_prop(Prop::X, &frames[1..]);
        self.start(Run { frames, trans, start: now, velocity });
    }
    fn start(&self, run: Run) {
        *self.0.run.borrow_mut() = Some(run);
        let mut live = self.0.live.borrow_mut();
        if !live.contains(self) {
            live.push(self.clone());
        }
    }
    pub(crate) fn tick(&self, now: f64) -> bool {
        let Some((v, speed, done)) = self.0.run.borrow().as_ref().map(|r| r.at(now)) else { return false };
        self.0.value.set(v.num());
        self.0.velocity.set(speed);
        self.0.ticked.set(now);
        if done {
            self.0.run.borrow_mut().take();
        }
        !done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(m: &MotionProps, secs: f64) -> Mover {
        let mut mv = Mover::default();
        mv.mount(m, false);
        mv.aim(m, false, false, 0.0);
        mv.tick(secs);
        mv
    }

    #[test]
    fn enters_rests_and_leaves() {
        let m = MotionProps { initial: Some(pose().opacity(0.0).y(6.0)), animate: Some(pose().opacity(1.0).y(0.0)), exit: Some(pose().opacity(0.0).with(tween(0.1))), trans: spring(400.0, 32.0), ..Default::default() };
        let mut mv = Mover::default();
        mv.mount(&m, false);
        mv.aim(&m, false, false, 0.0);
        assert_eq!(mv.get(Prop::Y), Some(&Val::Num(6.0)));
        mv.tick(2.0);
        assert_eq!((mv.get(Prop::Y), mv.moving()), (Some(&Val::Num(0.0)), false));
        assert!(mv.leave(&m, 2.0));
        mv.tick(2.05);
        let o = mv.get(Prop::Opacity).unwrap().num();
        assert!(o > 0.0 && o < 1.0);
        assert_eq!(mv.tick(2.2), (false, false));
        assert_eq!(mv.get(Prop::Opacity), Some(&Val::Num(0.0)));
    }

    #[test]
    fn one_place_to_go_is_gone_to_even_without_a_start() {
        let m = MotionProps { animate: Some(pose().rotate(360.0)), trans: tween(8.0).ease(LINEAR).forever(), ..Default::default() };
        let mv = after(&m, 2.0);
        assert_eq!((mv.get(Prop::Rotate).map(|v| v.num().round()), mv.moving()), (Some(90.0), true));
    }

    #[test]
    fn skipping_the_entrance_starts_at_rest() {
        let m = MotionProps { initial: Some(pose().scale(0.5)), animate: Some(pose().scale(1.0)), ..Default::default() };
        let mut mv = Mover::default();
        mv.mount(&m, true);
        mv.aim(&m, false, false, 0.0);
        assert_eq!((mv.get(Prop::Scale), mv.moving()), (Some(&Val::Num(1.0)), false));
    }

    #[test]
    fn frames_wait_for_a_change_when_there_is_no_entrance() {
        let m = MotionProps { no_initial: true, animate: Some(pose().opacity([0.8, 1.0, 0.9])), trans: tween(1.0).forever(), ..Default::default() };
        let mut mv = Mover::default();
        mv.mount(&m, false);
        mv.aim(&m, false, false, 0.0);
        assert_eq!((mv.get(Prop::Opacity), mv.moving()), (Some(&Val::Num(0.9)), false));
        mv.aim(&MotionProps { animate: Some(pose().opacity([0.5, 1.0])), ..m }, false, false, 1.0);
        assert!(mv.moving());
    }

    #[test]
    fn a_press_wins_over_hover_and_both_let_go() {
        let m = MotionProps { hover: Some(pose().scale(1.04)), tap: Some(pose().scale(0.96)), trans: tween(0.1), ..Default::default() };
        let mut mv = Mover::default();
        mv.mount(&m, false);
        mv.aim(&m, false, false, 0.0);
        let settle = |mv: &mut Mover, h, t, now| {
            mv.aim(&m, h, t, now);
            mv.tick(now + 1.0);
            mv.get(Prop::Scale).map(Val::num)
        };
        assert_eq!(settle(&mut mv, true, false, 1.0), Some(1.04));
        assert_eq!(settle(&mut mv, true, true, 3.0), Some(0.96));
        assert_eq!(settle(&mut mv, false, false, 5.0), Some(1.0));
    }

    #[test]
    fn keyframes_go_round_for_ever() {
        let m = MotionProps { animate: Some(pose().y([0.0, 2.0, 0.0])), trans: tween(2.0).ease(LINEAR).forever().repeat_delay(1.0), ..Default::default() };
        for (t, want) in [(0.5, 1.0), (1.0, 2.0), (1.5, 1.0), (2.5, 0.0), (3.5, 1.0), (301.0, 2.0)] {
            let got = after(&m, t).get(Prop::Y).unwrap().num();
            assert!((got - want).abs() < 0.01, "at {t}: {got}");
        }
    }

    #[test]
    fn delays_hold_the_first_frame() {
        let m = MotionProps { initial: Some(pose().x(10.0)), animate: Some(pose().x(0.0)), trans: spring(400.0, 38.0).delay(0.5), ..Default::default() };
        assert_eq!(after(&m, 0.4).get(Prop::X), Some(&Val::Num(10.0)));
        assert!(after(&m, 0.6).get(Prop::X).unwrap().num() < 10.0);
    }

    #[test]
    fn auto_sizes_move_in_pixels_then_follow_the_content() {
        let m = MotionProps { initial: Some(pose().height(0.0)), animate: Some(pose().height("auto")), trans: tween(0.2).ease(LINEAR), ..Default::default() };
        let mut mv = Mover { size: (100.0, 80.0), ..Default::default() };
        mv.mount(&m, false);
        mv.aim(&m, false, false, 0.0);
        mv.tick(0.1);
        assert!((mv.get(Prop::Height).unwrap().num() - 40.0).abs() < 0.1);
        mv.tick(0.3);
        assert_eq!(mv.get(Prop::Height), Some(&Val::Auto));
    }

    #[test]
    fn a_percentage_keeps_its_speed_when_sent_elsewhere() {
        let to = |w: &'static str| MotionProps { initial: Some(pose().width("0%")), animate: Some(pose().width(w)), trans: spring(1000.0, 50.0), ..Default::default() };
        let mut mv = after(&to("40%"), 0.03);
        let before = mv.get(Prop::Width).unwrap().len().pct;
        mv.aim(&to("60%"), false, false, 0.03);
        mv.tick(0.04);
        let gone = mv.get(Prop::Width).unwrap().len().pct - before;
        // From a standstill it would get less than 0.03 further in this time.
        assert!(before > 0.05 && gone > 0.05, "{before} {gone}");
        mv.tick(2.0);
        assert_eq!(mv.get(Prop::Width), Some(&Val::from("60%")));
    }

    #[test]
    fn a_bouncy_timed_spring_matches_motion() {
        // Motion's findSpring for 0.8 s and a bounce of 0.3 gives a ratio of 0.7.
        let s = timed(0.8, 0.3);
        assert!((s.damping / (2.0 * s.stiffness.sqrt()) - 0.7).abs() < 1e-4);
        let left = 0.7 / (1.0f32 - 0.49).sqrt() * (-0.7 * s.stiffness.sqrt() * 0.8).exp();
        assert!((left - 0.001).abs() < 1e-5);
    }

    #[test]
    fn text_moves_number_by_number() {
        assert_eq!(&*mix_text("M0 0 L10 -20", "M10 0 L20 20", 0.5), "M5.000 0.000 L15.000 0.000");
        assert_eq!(&*mix_text("M0", "M0 1", 0.5), "M0");
    }

    #[test]
    fn a_shared_value_glides_and_reports_itself_live() {
        let live = Rc::new(RefCell::new(Vec::new()));
        let v = Mv::new(0.0, live.clone());
        v.to(100.0, &spring(400.0, 38.0), 0.0);
        assert_eq!(live.borrow().len(), 1);
        assert!(v.tick(0.05) && v.get() > 0.0 && v.velocity() > 0.0);
        assert!(!v.tick(3.0));
        assert_eq!(v.get(), 100.0);
    }
}
