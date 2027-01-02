//! Puts the tree on a canvas in the order CSS stacks things, and finds what is under a point by
//! going through the same order backwards.
use super::keyframes;
use super::motion::Prop;
use super::node::Kind;
use super::tree::{Id, Tree};
use crate::css::style::{Bars, Fit};
use crate::css::{Filter, Style, Text};
use crate::geom::{pt, rect, Color, Point, Rect};
use crate::gfx::{Canvas, Matrix, Paint, Shape, Stroke};
use std::cell::Cell;
use std::rc::Rc;
use taffy::prelude::{Display, Position};

/// An ancestor's edge that cuts what is in it.
struct Clip {
    shape: Shape,
    outer: Option<Rc<Clip>>,
    /// Everything that may show, ignoring round corners.
    bounds: Rect,
    /// Whose edge it is, and whether that is a place `absolute` children are measured from.
    placed: bool,
}

/// An element at its place in the space being painted.
struct Entry {
    id: Id,
    at: Point,
    clip: Option<Rc<Clip>>,
}

/// Things painted one after another, then the next group over them.
struct Layer {
    z: i32,
    /// It is a picture of its own: everything in it stays together.
    whole: bool,
    list: Vec<Entry>,
}

/// Scroll bar thumbs of an element, within its border box: across, then down.
pub(crate) fn thumbs(tree: &Tree, id: Id) -> [Option<Rect>; 2] {
    let i = tree.i(id);
    if i.cur.bars == Bars::None {
        return [None, None];
    }
    let ((w, h), (mx, my), (l, t)) = (i.client(), i.max_scroll(), i.edge());
    let thin = i.cur.bars == Bars::Thin;
    let thumb = |on: bool, long: f32, content: f32, most: f32, at: f32| {
        (on && most > 0.0).then(|| {
            // Chrome's own bar goes by whole pixels.
            let whole = |v: f32| if thin { v.round() } else { v };
            let (end, most) = if thin { (i.cur.bars.arrow(), content - long) } else { (0.0, most) };
            let track = if thin { long.floor() - 2.0 * end } else { long };
            let size = whole(track * long / content.max(1.0)).max(20.0).min(track);
            (end + whole((track - size) * at / most), size)
        })
    };
    let (inside, wide) = if thin { (2.0, 6.0) } else { (0.0, 4.0) };
    [thumb(i.gutter.0, w, i.content.0, mx, i.scroll.0).map(|(a, s)| rect(l + a, t + h + inside, s, wide)), thumb(i.gutter.1, h, i.content.1, my, i.scroll.1).map(|(a, s)| rect(l + w + inside, t + a, wide, s))]
}

/// A box's shape with its corners, moving ones included.
fn outline(tree: &Tree, id: Id, r: Rect) -> Shape {
    let i = tree.i(id);
    let css = &i.cur;
    let mut radii = match i.num(Prop::Radius) {
        Some(v) => [v; 4],
        None => css.radius.map(|l| if l.pct > 0.0 { l.at(r.w.min(r.h)) } else { l.px }),
    };
    if let Some(v) = i.num(Prop::RadiusBottom) {
        (radii[2], radii[3]) = (v, v);
    }
    Shape::rounded(r, radii, css.squircle)
}

fn inset(s: &Shape, by: [f32; 4]) -> Shape {
    let r = s.bounds();
    let inner = rect(r.x + by[3], r.y + by[0], (r.w - by[1] - by[3]).max(0.0), (r.h - by[0] - by[2]).max(0.0));
    match s {
        Shape::Round(_, k, sq) => {
            let k = [k[0] - by[0].max(by[3]), k[1] - by[0].max(by[1]), k[2] - by[2].max(by[1]), k[3] - by[2].max(by[3])].map(|v| v.max(0.0));
            Shape::rounded(inner, k, *sq)
        }
        _ => Shape::Rect(inner),
    }
}

/// The nearest whole device pixel. Halves go up, below zero too, as in Chrome.
pub(crate) fn pixel(v: f32, k: f32) -> f32 {
    (v * k + 0.5).floor() / k
}

/// How wide a border is painted: thin lines stay visible and never blur.
fn line(width: f32, k: f32) -> f32 {
    if width <= 0.0 {
        0.0
    } else {
        (width * k).floor().max(1.0) / k
    }
}

/// Edges on whole device pixels, as a browser puts them.
pub(crate) fn snap(r: Rect, k: f32) -> Rect {
    let s = |v: f32| pixel(v, k);
    let (x, y) = (s(r.x), s(r.y));
    rect(x, y, s(r.right()) - x, s(r.bottom()) - y)
}

/// The shape an element cuts what is in it to, and the box around that. None when it does not.
fn edge(tree: &Tree, id: Id, at: Point) -> Option<(Shape, Rect)> {
    let i = tree.i(id);
    let css = &i.cur;
    if !(css.clip_x || css.clip_y || css.scroll_x || css.scroll_y) {
        return None;
    }
    let mut shape = inset(&outline(tree, id, rect(at.x, at.y, i.at.w, i.at.h)), css.border.map(|b| b.width));
    let mut edge = shape.bounds();
    // One way only: the other is as good as endless.
    if !(css.clip_x || css.scroll_x) {
        (edge.x, edge.w) = (edge.x - 1.0e4, edge.w + 2.0e4);
        shape = Shape::Rect(edge);
    } else if !(css.clip_y || css.scroll_y) {
        (edge.y, edge.h) = (edge.y - 1.0e4, edge.h + 2.0e4);
        shape = Shape::Rect(edge);
    }
    Some((shape, edge))
}

/// A clip on whole device pixels.
fn snapped(shape: &Shape, k: f32) -> Shape {
    match shape {
        Shape::Rect(r) => Shape::Rect(snap(*r, k)),
        Shape::Round(r, radii, sq) => Shape::Round(snap(*r, k), *radii, *sq),
        s => s.clone(),
    }
}

struct Order<'a> {
    tree: &'a Tree,
    layers: Vec<Layer>,
}

impl Order<'_> {
    /// Files an element's children under the layers they are painted in.
    fn open(&mut self, id: Id, at: Point, clip: &Option<Rc<Clip>>, onto: usize) {
        let tree = self.tree;
        let i = tree.i(id);
        if !matches!(i.node.kind, Kind::Box) {
            return;
        }
        let css = &i.cur;
        let holds = css.layout.position != Position::Static || i.stacks();
        let within = if let Some((shape, edge)) = edge(tree, id, at) {
            let bounds = clip.as_ref().map_or(edge, |c| c.bounds.intersect(&edge));
            Some(Rc::new(Clip { shape, outer: clip.clone(), bounds, placed: holds }))
        } else {
            clip.clone()
        };
        let flexes = matches!(css.layout.display, Display::Flex | Display::Grid);
        for k in tree.boxes(id) {
            let kid = tree.i(k);
            if !kid.shown || kid.inlined || matches!(kid.node.kind, Kind::Text(_) | Kind::Shape) {
                continue;
            }
            let ks = &kid.cur;
            let pos = ks.layout.position;
            let mut place = pt(at.x + kid.at.x - i.at.x, at.y + kid.at.y - i.at.y);
            let mut clip = within.clone();
            if pos == Position::Fixed {
                clip = None;
            } else {
                place = pt(place.x - i.scroll.0, place.y - i.scroll.1);
                if pos == Position::Absolute {
                    // Boxes between it and what it is placed against do not cut it.
                    while clip.as_ref().is_some_and(|c| !c.placed) {
                        clip = clip.and_then(|c| c.outer.clone());
                    }
                }
            }
            let entry = Entry { id: k, at: place, clip: clip.clone() };
            let z = ks.z.filter(|_| pos != Position::Static || flexes);
            if z.is_some() || kid.stacks() {
                self.layers.push(Layer { z: z.unwrap_or(0), whole: true, list: vec![entry] });
            } else if pos != Position::Static {
                self.layers.push(Layer { z: 0, whole: false, list: vec![entry] });
                let n = self.layers.len() - 1;
                self.open(k, place, &clip, n);
            } else {
                self.layers[onto].list.push(entry);
                self.open(k, place, &clip, onto);
            }
        }
    }
}

/// Everything in a stacking context but the element that makes it: what is under the flow, the flow, what is over it.
fn order(tree: &Tree, id: Id, at: Point) -> Vec<Layer> {
    let mut o = Order { tree, layers: vec![Layer { z: 0, whole: false, list: Vec::new() }] };
    o.open(id, at, &None, 0);
    // A stable sort keeps the flow first among equals.
    o.layers.sort_by_key(|l| l.z);
    o.layers
}

pub(crate) struct Painter<'a> {
    tree: &'a Tree,
    now: f64,
    /// Scroll bar under the pointer: whose, and which.
    bar: Option<(Id, usize)>,
    /// The window has the keyboard.
    active: bool,
    /// What rounding the glass being painted moved it by. Drawings in it are placed as if it had not been, as in Chrome.
    lost: Cell<Point>,
}

impl<'a> Painter<'a> {
    pub fn new(tree: &'a Tree, bar: Option<(Id, usize)>, active: bool) -> Painter<'a> {
        Painter { tree, now: tree.now, bar, active, lost: Cell::new(pt(0.0, 0.0)) }
    }

    pub fn page(&self, c: &mut Canvas) {
        self.whole(c, self.tree.root, pt(0.0, 0.0));
    }

    /// An element that is a picture of its own, with everything in it.
    fn whole(&self, c: &mut Canvas, id: Id, at: Point) {
        let i = self.tree.i(id);
        let opacity = i.opacity_at(self.now);
        if opacity <= 0.001 {
            return;
        }
        let m = i.matrix(self.now);
        if m != Matrix::IDENTITY {
            if (m.a * m.d - m.b * m.c).abs() < 1e-7 {
                return;
            }
            // Boxes inside line up with pixels as they would unmoved.
            let k = c.scale();
            let lost = self.lost.replace(pt(0.0, 0.0));
            let at = pt(at.x + lost.x, at.y + lost.y);
            let (x, y) = (pixel(at.x, k), pixel(at.y, k));
            c.with(m.then(Matrix::translate(x, y)), |c| self.looks(c, id, pt(at.x - x, at.y - y), opacity));
            self.lost.set(lost);
        } else {
            self.looks(c, id, at, opacity);
        }
    }

    fn looks(&self, c: &mut Canvas, id: Id, at: Point, opacity: f32) {
        let i = self.tree.i(id);
        let css = &i.cur;
        let k = c.scale();
        let lost = self.lost.get();
        let at = if css.backdrop.is_none() || !i.node.extra.as_ref().is_some_and(|e| e.whole_pixels) {
            at
        } else {
            let (x, y) = (at.x + lost.x, at.y + lost.y);
            let on = pt(pixel(x, k), pixel(y, k));
            self.lost.set(pt(x - on.x, y - on.y));
            on
        };
        let mut filter = css.filter;
        if let Some(b) = i.num(Prop::Blur) {
            filter.blur = b.max(0.0);
        }
        let insides = |c: &mut Canvas| {
            self.element(c, id, at);
            self.context(c, id, at);
        };
        let masked = |c: &mut Canvas| match &css.mask {
            Some(g) => c.masked(g, rect(at.x, at.y, i.at.w, i.at.h), insides),
            None => insides(c),
        };
        let filtered = |c: &mut Canvas| c.filtered(&filter, masked);
        if opacity < 1.0 && self.single(id) {
            c.faded(opacity, filtered)
        } else {
            c.group(opacity, filtered)
        }
        self.lost.set(lost);
    }

    /// Whether it paints one thing only, so fading that is the same as fading the whole.
    fn single(&self, id: Id) -> bool {
        let i = self.tree.i(id);
        let css = &i.cur;
        let box_ = (css.background.a > 0.0) as usize
            + css.images.len()
            + css.shadows.len()
            + css.border.iter().any(|b| b.width > 0.0 && b.color.a > 0.0) as usize
            + css.outline.is_some() as usize
            + i.val(Prop::Background).is_some() as usize;
        let kids = self.tree.boxes(id).iter().any(|k| {
            let k = self.tree.i(*k);
            k.shown && !k.inlined && !matches!(k.node.kind, Kind::Text(_))
        });
        let paints = !matches!(i.node.kind, Kind::Box) as usize * 2;
        let words = if i.cur.text.shadow.is_some() { 2 } else { 1 };
        !kids && box_ + paints + i.paras.len() * words <= 1 && css.mask.is_none() && css.filter.is_none()
    }

    fn context(&self, c: &mut Canvas, id: Id, at: Point) {
        for layer in order(self.tree, id, at) {
            let mut rest = &layer.list[..];
            while let Some(first) = rest.first() {
                // Neighbours cut by the same edge share one clip.
                let n = rest.iter().take_while(|e| same(&e.clip, &first.clip)).count();
                let (run, after) = rest.split_at(n);
                rest = after;
                cut(c, &first.clip, &mut |c| {
                    for e in run {
                        if layer.whole {
                            if self.near(e) {
                                self.whole(c, e.id, e.at);
                            }
                        } else if self.seen(e) {
                            self.element(c, e.id, e.at);
                        }
                    }
                });
            }
        }
    }

    /// Scrolled-away rows of a long list are not worth painting.
    fn seen(&self, e: &Entry) -> bool {
        let i = self.tree.i(e.id);
        e.clip.as_ref().is_none_or(|c| {
            let r = rect(e.at.x, e.at.y, i.at.w, i.at.h).inset(-64.0);
            !c.bounds.intersect(&r).is_empty()
        })
    }

    /// The same for one that is a picture of its own, wherever it is moved to. What it does not cut off
    /// may reach beyond it, so then it is painted in any case.
    fn near(&self, e: &Entry) -> bool {
        let i = self.tree.i(e.id);
        let Some(clip) = e.clip.as_ref().filter(|_| i.cur.clip_x && i.cur.clip_y) else { return true };
        let m = i.matrix(self.now);
        let c = [(0.0, 0.0), (i.at.w, 0.0), (0.0, i.at.h), (i.at.w, i.at.h)].map(|(x, y)| m.apply(pt(x, y)));
        let (x0, x1) = c.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
        let (y0, y1) = c.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
        !clip.bounds.intersect(&rect(e.at.x + x0, e.at.y + y0, x1 - x0, y1 - y0).inset(-64.0)).is_empty()
    }

    /// The element itself: its box, its text, its picture.
    fn element(&self, c: &mut Canvas, id: Id, at: Point) {
        let i = self.tree.i(id);
        let css = &*i.cur;
        if !css.text.visible {
            return;
        }
        let k = c.scale();
        let mut size = (i.at.w, i.at.h);
        if let Some(g) = &i.glide {
            let [.., w, h] = g.now();
            size = ((size.0 + w).max(0.0), (size.1 + h).max(0.0));
        }
        let exact = rect(at.x, at.y, size.0, size.1);
        // Whole pixels for the box it is laid out in; what a glide adds goes by fractions, or it would jump.
        let still = snap(rect(at.x, at.y, i.at.w, i.at.h), k);
        let r = rect(still.x, still.y, (still.w + size.0 - i.at.w).max(0.0), (still.h + size.1 - i.at.h).max(0.0));
        let shape = outline(self.tree, id, r);
        self.background(c, id, css, &shape, r);
        match &i.node.kind {
            Kind::Svg | Kind::Markup(_) => {
                let to = super::field::inner(css, size.0, size.1).offset(at.x + self.lost.get().x, at.y + self.lost.get().y);
                match edge(self.tree, id, at) {
                    Some((shape, _)) => c.clip(&snapped(&shape, k), |c| super::svg::draw(c, self.tree, id, to)),
                    None => super::svg::draw(c, self.tree, id, to),
                }
            }
            Kind::Image(Some(img)) => {
                let b = css.border.map(|b| b.width);
                let edge = inset(&shape, b);
                let to = edge.bounds();
                if !to.is_empty() {
                    let (iw, ih) = (img.width.max(1.0), img.height.max(1.0));
                    let scale = match css.fit {
                        Fit::Fill => None,
                        Fit::Cover => Some((to.w / iw).max(to.h / ih)),
                        Fit::Contain => Some((to.w / iw).min(to.h / ih)),
                    };
                    let place = scale.map_or(to, |s| to.centered(iw * s, ih * s));
                    if matches!(edge, Shape::Round(..)) || css.fit == Fit::Cover {
                        c.clip(&edge, |c| c.image(img, place, None));
                    } else {
                        c.image(img, place, None);
                    }
                }
            }
            Kind::Canvas(draw, _) => {
                let to = super::field::inner(css, size.0, size.1).offset(at.x, at.y);
                draw(c, to, (self.now - i.born) as f32);
            }
            Kind::Field(f) => {
                if let Some(e) = &i.edit {
                    let focus = (self.active && self.tree.focus == Some(id)).then_some(self.now);
                    e.draw(c, f, css, exact, i.scroll.1, focus);
                }
            }
            _ => {}
        }
        self.words(c, id, at);
        let bars = thumbs(self.tree, id);
        for (n, thumb) in bars.into_iter().enumerate() {
            if let Some(t) = thumb {
                let t = snap(t.offset(at.x, at.y), k);
                let hot = self.bar == Some((id, n));
                if css.bars == Bars::Thin {
                    self.thin_bar(c, id, at, n == 0, t);
                    continue;
                }
                c.fill(&Shape::rounded(t, [2.0; 4], false), Color::white(if hot { 0.32 } else { 0.16 }));
            }
        }
        if let Some(o) = css.outline {
            let near = grow(&shape, o.offset);
            c.fill_between(&grow(&near, o.width), &near, o.color);
        }
    }

    /// Chrome's narrow scroll bar: a track, an arrow at each end and the thumb.
    fn thin_bar(&self, c: &mut Canvas, id: Id, at: Point, across: bool, thumb: Rect) {
        let i = self.tree.i(id);
        let ((w, h), (l, t), (ink, ground)) = (i.client(), i.edge(), i.cur.bar_colors);
        let room = i.cur.bars.room();
        let bar = if across { rect(l, t + h, w, room) } else { rect(l + w, t, room, h) };
        let bar = snap(bar.offset(at.x, at.y), c.scale());
        c.fill(&Shape::Rect(bar), ground);
        c.fill(&Shape::rounded(thumb, [3.0; 4], false), ink);
        // Three steps, each two wider than the one before.
        for n in 0..3 {
            let (n, size) = (n as f32, 2.0 + 2.0 * n as f32);
            for far in [false, true] {
                let along = if far { -5.0 - n } else { 4.0 + n };
                let step = if across {
                    rect(if far { bar.right() + along } else { bar.x + along }, bar.y + (room - size) / 2.0, 1.0, size)
                } else {
                    rect(bar.x + (room - size) / 2.0, if far { bar.bottom() + along } else { bar.y + along }, size, 1.0)
                };
                c.fill(&Shape::Rect(step), ink);
            }
        }
    }

    fn background(&self, c: &mut Canvas, id: Id, css: &Style, shape: &Shape, r: Rect) {
        if r.is_empty() {
            return;
        }
        let i = self.tree.i(id);
        for s in css.shadows.iter().rev().filter(|s| !s.inset) {
            c.shadow(shape, s);
        }
        let color = match i.val(Prop::Background) {
            Some(super::motion::Val::Color(c)) => c,
            _ => css.background,
        };
        let b = css.border.map(|b| line(b.width, c.scale()));
        // A solid border hides where the colour ends; stopping halfway under it keeps that from showing round its edge.
        if matches!(shape, Shape::Round(..)) && !css.dashed && (0..4).all(|n| b[n] > 0.0 && css.border[n].color.a >= 1.0) {
            c.fill(&inset(shape, b.map(|w| w / 2.0)), color);
        } else {
            c.fill(shape, color);
        }
        if !css.images.is_empty() {
            // Pictures are measured from inside the border and painted under it.
            let within = rect(r.x + b[3], r.y + b[0], (r.w - b[1] - b[3]).max(0.0), (r.h - b[0] - b[2]).max(0.0));
            let slide = i.played.as_ref().and_then(|(a, from)| keyframes::slide(a, self.now - from));
            for g in css.images.iter().rev() {
                match slide {
                    Some(at) => {
                        let x = (at / 2.0).rem_euclid(1.0) * 2.0 * within.w;
                        c.clip(shape, |c| {
                            for x in [x - 2.0 * within.w, x] {
                                let tile = rect(within.x + x, within.y, within.w * 2.0, within.h);
                                c.fill(&Shape::Rect(tile), Paint::Gradient(g, tile));
                            }
                        });
                    }
                    None if b == [0.0; 4] => c.fill(shape, Paint::Gradient(g, within)),
                    // It repeats from there, so the top border shows its bottom row.
                    None => c.clip(shape, |c| {
                        for x in [-within.w, 0.0, within.w] {
                            for y in [-within.h, 0.0, within.h] {
                                let tile = within.offset(x, y);
                                let part = tile.intersect(&r);
                                if !part.is_empty() {
                                    c.fill(&Shape::Rect(part), Paint::Gradient(g, tile));
                                }
                            }
                        }
                    }),
                }
            }
        }
        if css.shadows.iter().any(|s| s.inset) {
            let edge = inset(shape, b);
            for s in css.shadows.iter().rev().filter(|s| s.inset) {
                c.shadow(&edge, s);
            }
        }
        self.border(c, css, shape, r);
    }

    fn border(&self, c: &mut Canvas, css: &Style, shape: &Shape, r: Rect) {
        let k = c.scale();
        let b = css.border;
        let w = b.map(|b| line(b.width, k));
        if w == [0.0; 4] {
            return;
        }
        if css.dashed {
            return self.dashes(c, css, shape, r, w);
        }
        let same = (1..4).all(|n| w[n] == w[0] && b[n].color == b[0].color);
        let inner = inset(shape, w);
        if same {
            return c.fill_between(shape, &inner, b[0].color);
        }
        let square = !matches!(shape, Shape::Round(..));
        let sides = [rect(r.x, r.y, r.w, w[0]), rect(r.right() - w[1], r.y, w[1], r.h), rect(r.x, r.bottom() - w[2], r.w, w[2]), rect(r.x, r.y, w[3], r.h)];
        for n in 0..4 {
            if w[n] <= 0.0 || b[n].color.a <= 0.0 {
                continue;
            }
            if square {
                let meets = |m: usize| w[m] > 0.0 && b[m].color != b[n].color;
                if !meets((n + 1) % 4) && !meets((n + 3) % 4) {
                    c.fill(&Shape::Rect(sides[n]), b[n].color);
                    continue;
                }
                // Sides of different colours share their corners along the diagonal.
                let (o, i) = (
                    [(r.x, r.y), (r.right(), r.y), (r.right(), r.bottom()), (r.x, r.bottom())],
                    [(r.x + w[3], r.y + w[0]), (r.right() - w[1], r.y + w[0]), (r.right() - w[1], r.bottom() - w[2]), (r.x + w[3], r.bottom() - w[2])],
                );
                let m = (n + 1) % 4;
                c.fill(&Shape::Path(c.gfx().path(&polygon(&[o[n], o[m], i[m], i[n]]))), b[n].color);
                continue;
            }
            // Round corners: this side's share of the ring, cut where the corners meet.
            let t = (r.w.min(r.h)) / 2.0;
            let (x, y, rr, bb) = (r.x, r.y, r.right(), r.bottom());
            let wedge = match n {
                0 => [(x, y), (rr, y), (rr - t, y + t), (x + t, y + t)],
                1 => [(rr, y), (rr, bb), (rr - t, bb - t), (rr - t, y + t)],
                2 => [(rr, bb), (x, bb), (x + t, bb - t), (rr - t, bb - t)],
                _ => [(x, bb), (x, y), (x + t, y + t), (x + t, bb - t)],
            };
            let path = c.gfx().path(&polygon(&wedge));
            c.clip(&Shape::Path(path), |c| c.fill_between(shape, &inner, b[n].color));
        }
    }

    fn dashes(&self, c: &mut Canvas, css: &Style, shape: &Shape, r: Rect, w: [f32; 4]) {
        let width = w[0].max(w[1]).max(w[2]).max(w[3]);
        // Chrome: dashes of three widths with gaps of two, or two and one when thick, stretched to fit.
        let (dash, gap) = if width >= 3.0 { (width * 2.0, width) } else { (width * 3.0, width * 2.0) };
        let fit = |len: f32, closed: bool| {
            let n = if closed { (len / (dash + gap)).floor() } else { ((len + gap) / (dash + gap)).floor() };
            let gaps = |n: f32| if closed { n } else { n - 1.0 };
            let size = |n: f32| if gaps(n) > 0.0 { (len - n * dash) / gaps(n) } else { 0.0 };
            let (more, less) = (size(n), size(n + 1.0));
            if less <= 0.0 || (more - gap).abs() < (less - gap).abs() {
                more
            } else {
                less
            }
        };
        if let (Shape::Round(..), true) = (shape, w.iter().all(|v| *v == w[0])) {
            // Counted along the outer edge in whole pixels, with a circle's quarter taken as four
            // straight pieces: a little short, but it is where Chrome's dashes fall.
            let corners: f32 = match shape {
                Shape::Round(_, k, squircle) => k.iter().sum::<f32>() * (2.0 - if *squircle { 1.67 } else { 1.5607 }),
                _ => 0.0,
            };
            let around = (2.0 * (r.w + r.h) - corners).floor();
            let stroke = Stroke { width: width * 2.0, dash: vec![dash, fit(around, true).max(0.1)], ..Default::default() };
            return c.clip(shape, |c| c.stroke(shape, &stroke, css.border[0].color));
        }
        let h = |v: f32| v / 2.0;
        let sides = [
            (pt(r.x, r.y + h(w[0])), pt(r.right(), r.y + h(w[0])), r.w),
            (pt(r.right() - h(w[1]), r.y), pt(r.right() - h(w[1]), r.bottom()), r.h),
            (pt(r.x, r.bottom() - h(w[2])), pt(r.right(), r.bottom() - h(w[2])), r.w),
            (pt(r.x + h(w[3]), r.y), pt(r.x + h(w[3]), r.bottom()), r.h),
        ];
        for (n, (a, b, len)) in sides.into_iter().enumerate().filter(|(n, _)| w[*n] > 0.0) {
            c.line(a, b, &Stroke { width: w[n], dash: vec![dash, fit(len, false).max(0.1)], ..Default::default() }, css.border[n].color);
        }
    }

    fn words(&self, c: &mut Canvas, id: Id, at: Point) {
        let i = self.tree.i(id);
        if i.paras.is_empty() {
            return;
        }
        // Its own edge cuts its own text too: the lines that did not fit.
        match edge(self.tree, id, at).map(|e| self.with_tails(c, id, e)) {
            Some((shape, r)) if !r.is_empty() => c.clip(&snapped(&shape, c.scale()), |c| self.letters(c, id, at)),
            Some(_) => {}
            None => self.letters(c, id, at),
        }
    }
    /// Text cut with an ellipsis is cut sideways only. Where its line is tighter than its letters (a
    /// title with `leading-none`), a browser also shears the tails off g, p and y: here they get room.
    fn with_tails(&self, c: &Canvas, id: Id, (shape, r): (Shape, Rect)) -> (Shape, Rect) {
        let i = self.tree.i(id);
        let css = &i.cur;
        let Some(laid) = i.paras.first().and_then(|p| p.shown()).filter(|_| css.ellipsis) else { return (shape, r) };
        let (up, down) = c.gfx().letters(&css.text);
        let over = ((up + down - laid.height) / 2.0).ceil();
        // One folding away, lower than its own line, shows no more than it has room for.
        if over <= 0.0 || r.h < laid.height - 0.5 {
            return (shape, r);
        }
        let r = rect(r.x, r.y - over, r.w, r.h + 2.0 * over);
        (Shape::Rect(r), r)
    }
    fn letters(&self, c: &mut Canvas, id: Id, at: Point) {
        let i = self.tree.i(id);
        for p in &i.paras {
            let Some(laid) = p.shown() else { continue };
            let to = pt(at.x + p.rect.x - i.scroll.0, at.y + p.rect.y - i.scroll.1);
            let style = |id: Id| -> &Text { &self.tree.i(id).cur.text };
            let colors: Vec<Color> = p.pieces.iter().map(|piece| if style(piece.from).visible { style(piece.from).color } else { Color::CLEAR }).collect();
            for (id, boxes) in &p.chips {
                self.chip(c, *id, boxes, to);
            }
            if let Some(s) = i.cur.text.shadow {
                let cast = |c: &mut Canvas| c.text(&laid, pt(to.x + s.x, to.y + s.y), s.color);
                if s.blur > 0.0 {
                    c.filtered(&Filter { blur: s.blur / 2.0, ..Default::default() }, cast)
                } else {
                    cast(c)
                }
            }
            c.text_in(&laid, to, &colors);
        }
    }

    /// The ground and border of an element that is part of a paragraph.
    fn chip(&self, c: &mut Canvas, id: Id, boxes: &[Rect], to: Point) {
        let css = &*self.tree.i(id).cur;
        for (n, b) in boxes.iter().enumerate() {
            let r = snap(b.offset(to.x, to.y), c.scale());
            // Cut off square where it goes on to the next line, as if it were one long box.
            let (before, after) = (if n > 0 { 64.0 } else { 0.0 }, if n + 1 < boxes.len() { 64.0 } else { 0.0 });
            let whole = rect(r.x - before, r.y, r.w + before + after, r.h);
            let shape = outline(self.tree, id, whole);
            if boxes.len() == 1 {
                self.background(c, id, css, &shape, whole);
            } else {
                c.clip(&Shape::Rect(r), |c| self.background(c, id, css, &shape, whole));
            }
        }
    }

    // ---- pointing

    /// The innermost element at a point of the window.
    pub fn hit(&self, at: Point) -> Option<Id> {
        self.hit_whole(self.tree.root, pt(0.0, 0.0), at)
    }

    fn hit_whole(&self, id: Id, at: Point, p: Point) -> Option<Id> {
        let i = self.tree.i(id);
        if i.leaving {
            return None;
        }
        let m = i.matrix(self.now);
        let (at, p) = if m == Matrix::IDENTITY { (at, p) } else { (pt(0.0, 0.0), m.then(Matrix::translate(at.x, at.y)).invert()?.apply(p)) };
        for layer in order(self.tree, id, at).iter().rev() {
            for e in layer.list.iter().rev() {
                if !inside(&e.clip, p) {
                    continue;
                }
                let found = if layer.whole { self.hit_whole(e.id, e.at, p) } else { self.hit_element(e.id, e.at, p) };
                if found.is_some() {
                    return found;
                }
            }
        }
        self.hit_element(id, at, p)
    }

    fn hit_element(&self, id: Id, at: Point, p: Point) -> Option<Id> {
        let i = self.tree.i(id);
        if !i.cur.text.visible || i.leaving {
            return None;
        }
        // Elements that are only text sit inside their paragraph.
        for piece in i.paras.iter().flat_map(|p| &p.pieces) {
            let mut e = piece.from;
            while e != id {
                let k = self.tree.i(e);
                let r = k.at.offset(at.x - i.at.x - i.scroll.0, at.y - i.at.y - i.scroll.1);
                if k.inlined && r.contains(p) && !k.cur.text.through {
                    return Some(e);
                }
                match k.parent {
                    Some(up) => e = up,
                    None => break,
                }
            }
        }
        (!i.cur.text.through && within(&outline(self.tree, id, rect(at.x, at.y, i.at.w, i.at.h)), p)).then_some(id)
    }
}

/// Path data through these corners and back.
fn polygon(corners: &[(f32, f32)]) -> String {
    corners.iter().enumerate().map(|(i, p)| format!("{}{} {}", if i == 0 { "M" } else { "L" }, p.0, p.1)).collect::<String>() + "Z"
}

fn grow(s: &Shape, by: f32) -> Shape {
    let r = s.bounds().inset(-by);
    match s {
        Shape::Round(_, k, sq) => Shape::rounded(r, k.map(|v| if v > 0.0 { (v + by).max(0.0) } else { 0.0 }), *sq),
        _ => Shape::Rect(r),
    }
}

/// Round corners do not catch the pointer.
fn within(s: &Shape, p: Point) -> bool {
    let r = s.bounds();
    if !r.contains(p) {
        return false;
    }
    let Shape::Round(_, k, _) = s else { return true };
    let corners = [(r.x + k[0], r.y + k[0], k[0], -1.0, -1.0), (r.right() - k[1], r.y + k[1], k[1], 1.0, -1.0), (r.right() - k[2], r.bottom() - k[2], k[2], 1.0, 1.0), (r.x + k[3], r.bottom() - k[3], k[3], -1.0, 1.0)];
    corners.iter().all(|(cx, cy, k, sx, sy)| {
        let (dx, dy) = ((p.x - cx) * sx, (p.y - cy) * sy);
        dx <= 0.0 || dy <= 0.0 || dx.hypot(dy) <= *k
    })
}

fn inside(clip: &Option<Rc<Clip>>, p: Point) -> bool {
    let mut at = clip.as_ref();
    while let Some(c) = at {
        if !within(&c.shape, p) {
            return false;
        }
        at = c.outer.as_ref();
    }
    true
}

fn same(a: &Option<Rc<Clip>>, b: &Option<Rc<Clip>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// Paints inside a clip and all the clips around it.
fn cut(c: &mut Canvas, clip: &Option<Rc<Clip>>, f: &mut dyn FnMut(&mut Canvas)) {
    match clip {
        None => f(c),
        Some(k) => cut(c, &k.outer, &mut |c| {
            let shape = snapped(&k.shape, c.scale());
            c.clip(&shape, |c| f(c))
        }),
    }
}
