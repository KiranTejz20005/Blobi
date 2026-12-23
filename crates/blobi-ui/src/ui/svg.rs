//! SVG, both as elements that move and as source to draw as it is.
use super::motion::Prop;
use super::node::Kind;
use super::paint::{pixel, snap};
use super::tree::{Id, Tree};
use crate::css::value::{color, number, Env, Shape as GradientShape, Stop};
use crate::css::Vars;
use crate::css::{Filter, Gradient, Len};
use crate::geom::{pt, rect, Color, Point, Rect};
use crate::gfx::{Canvas, Matrix, Paint, ParaOptions, Path, Run, Shape, Stroke};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

type Name = Cow<'static, str>;

/// One element, ready to draw.
#[derive(Clone, Default)]
struct Item {
    tag: Name,
    attrs: Vec<(Name, Rc<str>)>,
    kids: Vec<Item>,
    /// Text inside it.
    text: String,
    /// `currentColor`, when it has its own.
    color: Option<Color>,
    /// Moves, scale and turn about a point of its own box.
    pose: Option<Pose>,
    filter: Option<Box<Filter>>,
}

#[derive(Clone, Copy)]
struct Pose {
    x: Len,
    y: Len,
    sx: f32,
    sy: f32,
    turn: f32,
    origin: (Len, Len),
}

impl Item {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().rev().find(|(n, _)| n == name).map(|(_, v)| &**v)
    }
    fn num(&self, name: &str) -> f32 {
        self.attr(name).and_then(number).unwrap_or(0.0)
    }
}

pub(crate) fn view_box(s: &str) -> Option<[f32; 4]> {
    let mut n = s.split([' ', ',']).filter(|w| !w.is_empty()).map(|w| w.parse::<f32>().ok());
    Some([n.next()??, n.next()??, n.next()??, n.next()??])
}

// ---- reading source

fn entity(s: &str) -> Cow<'_, str> {
    if !s.contains('&') {
        return Cow::Borrowed(s);
    }
    Cow::Owned(s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&"))
}

/// Enough XML for SVG written by hand or by an exporter.
fn parse(s: &str) -> Vec<Item> {
    let mut stack: Vec<Item> = vec![Item::default()];
    let mut rest = s;
    while let Some(open) = rest.find('<') {
        let words = rest[..open].trim();
        if let (false, Some(top)) = (words.is_empty(), stack.last_mut()) {
            top.text.push_str(&entity(words));
        }
        rest = &rest[open + 1..];
        if let Some(r) = rest.strip_prefix("!--") {
            rest = r.find("-->").map_or("", |e| &r[e + 3..]);
            continue;
        }
        let Some(close) = tag_end(rest) else { break };
        let (tag, after) = (&rest[..close], &rest[close + 1..]);
        rest = after;
        if tag.starts_with(['?', '!']) {
            continue;
        }
        if tag.starts_with('/') {
            if stack.len() > 1 {
                let done = stack.pop().unwrap_or_default();
                if let Some(top) = stack.last_mut() {
                    top.kids.push(done);
                }
            }
            continue;
        }
        let (tag, alone) = tag.strip_suffix('/').map_or((tag, false), |t| (t, true));
        let name = tag.split_ascii_whitespace().next().unwrap_or("");
        let mut item = Item { tag: Cow::Owned(name.to_string()), attrs: attributes(&tag[name.len()..]), ..Default::default() };
        // `style="…"` counts as attributes that win.
        if let Some(css) = item.attr("style").map(str::to_string) {
            for (k, v) in css.split(';').filter_map(|d| d.split_once(':')) {
                item.attrs.push((Cow::Owned(k.trim().to_string()), v.trim().into()));
            }
        }
        if alone {
            if let Some(top) = stack.last_mut() {
                top.kids.push(item);
            }
        } else {
            stack.push(item);
        }
    }
    while stack.len() > 1 {
        let done = stack.pop().unwrap_or_default();
        if let Some(top) = stack.last_mut() {
            top.kids.push(done);
        }
    }
    stack.pop().map_or(Vec::new(), |r| r.kids)
}

fn tag_end(s: &str) -> Option<usize> {
    let mut quote = None;
    s.char_indices().find_map(|(i, c)| match (quote, c) {
        (Some(q), c) if c == q => {
            quote = None;
            None
        }
        (Some(_), _) => None,
        (None, '"' | '\'') => {
            quote = Some(c);
            None
        }
        (None, '>') => Some(i),
        _ => None,
    })
}

fn attributes(s: &str) -> Vec<(Name, Rc<str>)> {
    let (mut out, mut rest) = (Vec::new(), s);
    while let Some(eq) = rest.find('=') {
        let name = rest[..eq].split_ascii_whitespace().last().unwrap_or("").to_string();
        rest = rest[eq + 1..].trim_start();
        let Some(q) = rest.chars().next().filter(|c| matches!(c, '"' | '\'')) else { break };
        let Some(end) = rest[1..].find(q) else { break };
        out.push((Cow::Owned(name), entity(&rest[1..=end]).into()));
        rest = &rest[end + 2..];
    }
    out
}

thread_local! {
    static SOURCES: RefCell<HashMap<String, Rc<Vec<Item>>>> = RefCell::default();
}

fn source(s: &str) -> Rc<Vec<Item>> {
    SOURCES.with_borrow_mut(|all| {
        if let Some(found) = all.get(s) {
            return found.clone();
        }
        if all.len() > 200 {
            all.clear();
        }
        let v = Rc::new(parse(s));
        all.insert(s.to_string(), v.clone());
        v
    })
}

// ---- elements that move

fn live(tree: &Tree, id: Id) -> Option<Item> {
    let i = tree.i(id);
    if let Kind::Text(t) = &i.node.kind {
        return Some(Item { tag: "#text".into(), text: t.to_string(), ..Default::default() });
    }
    if !matches!(i.node.kind, Kind::Shape) {
        return None;
    }
    let mut item = Item { tag: Cow::Borrowed(i.node.tag), color: Some(i.cur.text.color), ..Default::default() };
    for (n, v) in i.node.extra.iter().flat_map(|e| &e.attrs) {
        item.attrs.push((Cow::Borrowed(n), v.clone()));
    }
    let mut set = |name: &'static str, v: String| item.attrs.push((Cow::Borrowed(name), v.into()));
    if let Some(c) = i.cur.fill {
        set("fill", css_color(c));
    }
    let opacity = i.opacity();
    if opacity < 1.0 {
        let own = i.attr("opacity").and_then(number).unwrap_or(1.0);
        set("opacity", (opacity * if i.num(Prop::Opacity).is_some() { 1.0 } else { own }).to_string());
    } else if i.num(Prop::Opacity).is_some() {
        set("opacity", "1".into());
    }
    for (prop, name) in [(Prop::Cx, "cx"), (Prop::Cy, "cy"), (Prop::R, "r"), (Prop::DashOffset, "stroke-dashoffset")] {
        if let Some(v) = i.num(prop) {
            set(name, v.to_string());
        }
    }
    for (prop, name) in [(Prop::D, "d"), (Prop::DashArray, "stroke-dasharray")] {
        match i.val(prop) {
            Some(super::motion::Val::Text(t)) => set(name, t.to_string()),
            Some(super::motion::Val::Num(n)) => set(name, n.to_string()),
            _ => {}
        }
    }
    if let Some(v) = i.num(Prop::PathLength) {
        set("pathLength", "1".into());
        set("stroke-dasharray", format!("{} 1", v.max(0.0)));
        set("stroke-dashoffset", "0".into());
    }
    if let Some(Prop::Width) = i.val(Prop::Width).map(|_| Prop::Width) {
        set("width", i.num(Prop::Width).unwrap_or(0.0).to_string());
    }
    if i.val(Prop::Height).is_some() {
        set("height", i.num(Prop::Height).unwrap_or(0.0).to_string());
    }
    let len = |p| i.val(p).map_or(Len::ZERO, |v| v.len());
    let one = |p| i.num(p).unwrap_or(1.0);
    let t = &i.cur.transform;
    let k = one(Prop::Scale);
    let add = |a: Len, b: Len| Len { pct: a.pct + b.pct, px: a.px + b.px };
    let pose = Pose { x: add(len(Prop::X), t.x), y: add(len(Prop::Y), t.y), sx: k * one(Prop::ScaleX) * t.sx, sy: k * one(Prop::ScaleY) * t.sy, turn: i.num(Prop::Rotate).unwrap_or(0.0) + t.rotate, origin: i.cur.origin };
    if pose.x != Len::ZERO || pose.y != Len::ZERO || pose.sx != 1.0 || pose.sy != 1.0 || pose.turn != 0.0 {
        item.pose = Some(pose);
    }
    if !i.cur.filter.is_none() {
        item.filter = Some(Box::new(i.cur.filter));
    }
    item.kids = tree.boxes(id).into_iter().filter_map(|k| live(tree, k)).collect();
    if item.tag == "text" {
        item.text = item.kids.iter().map(|k| k.text.as_str()).collect();
        item.kids.clear();
    }
    Some(item)
}

fn css_color(c: Color) -> String {
    format!("rgba({},{},{},{})", c.r * 255.0, c.g * 255.0, c.b * 255.0, c.a)
}

// ---- drawing

/// What shapes inherit.
#[derive(Clone)]
struct Look {
    fill: Rc<str>,
    stroke: Rc<str>,
    fill_alpha: f32,
    stroke_alpha: f32,
    line: Stroke,
    even_odd: bool,
    color: Color,
    size: f32,
    weight: f32,
    anchor: Rc<str>,
}

struct Drawing<'a> {
    vars: &'a Vars,
    defs: Vec<(&'a str, &'a Item)>,
}

/// Draws an `Svg` or `Markup` element into its box.
pub(crate) fn draw(c: &mut Canvas, tree: &Tree, id: Id, to: Rect) {
    let i = tree.i(id);
    let look = |root: &dyn Fn(&str) -> Option<Rc<str>>| {
        let mut l = Look {
            fill: "black".into(),
            stroke: "none".into(),
            fill_alpha: 1.0,
            stroke_alpha: 1.0,
            line: Stroke::new(1.0),
            even_odd: false,
            color: i.cur.text.color,
            size: i.cur.text.size,
            weight: i.cur.text.weight,
            anchor: "start".into(),
        };
        inherit(&mut l, root);
        if let Some(f) = i.cur.fill {
            l.fill = css_color(f).into();
        }
        l
    };
    let own = |n: &str| i.attr(n).map(Rc::from);
    match &i.node.kind {
        Kind::Svg => {
            let kids: Vec<Item> = tree.boxes(id).into_iter().filter_map(|k| live(tree, k)).collect();
            place(c, tree.vars(), &kids, look(&own), to, i.attr("viewBox"), i.attr("preserveAspectRatio"));
        }
        Kind::Markup(s) => {
            let items = source(s);
            // Whole files bring their own <svg> and fill whole pixels, as pictures do; icons are only its insides.
            match &items[..] {
                [svg] if svg.tag == "svg" => {
                    let attr = |n: &str| i.attr(n).or(svg.attr(n)).map(Rc::from);
                    let size = format!("0 0 {} {}", svg.num("width"), svg.num("height"));
                    let view = i.attr("viewBox").or(svg.attr("viewBox")).unwrap_or(&size);
                    place(c, tree.vars(), &svg.kids, look(&attr), snap(to, c.scale()), Some(view), svg.attr("preserveAspectRatio"));
                }
                items => place(c, tree.vars(), items, look(&own), to, i.attr("viewBox"), i.attr("preserveAspectRatio")),
            }
        }
        _ => {}
    }
}

fn place(c: &mut Canvas, vars: &Vars, items: &[Item], look: Look, to: Rect, view: Option<&str>, aspect: Option<&str>) {
    // The browser starts a drawing on a whole pixel and leaves its size alone.
    let mut m = Matrix::translate(pixel(to.x, c.scale()), pixel(to.y, c.scale()));
    if let Some([x, y, w, h]) = view.and_then(view_box).filter(|v| v[2] > 0.0 && v[3] > 0.0) {
        let (sx, sy) = (to.w / w, to.h / h);
        let fitted = match aspect {
            Some("none") => Matrix::scale(sx, sy),
            _ => {
                let k = if aspect.is_some_and(|a| a.ends_with("slice")) { sx.max(sy) } else { sx.min(sy) };
                Matrix::scale(k, k).then(Matrix::translate((to.w - w * k) / 2.0, (to.h - h * k) / 2.0))
            }
        };
        m = Matrix::translate(-x, -y).then(fitted).then(m);
    }
    let mut d = Drawing { vars, defs: Vec::new() };
    collect(items, &mut d.defs);
    c.with(m, |c| items.iter().for_each(|i| d.item(c, i, &look)));
}

fn collect<'a>(items: &'a [Item], out: &mut Vec<(&'a str, &'a Item)>) {
    for i in items {
        if let Some(id) = i.attr("id") {
            out.push((id, i));
        }
        collect(&i.kids, out);
    }
}

fn inherit(l: &mut Look, attr: &dyn Fn(&str) -> Option<Rc<str>>) {
    let num = |n: &str| attr(n).and_then(|v| number(&v));
    if let Some(v) = attr("fill") {
        l.fill = v;
    }
    if let Some(v) = attr("stroke") {
        l.stroke = v;
    }
    if let Some(v) = num("fill-opacity") {
        l.fill_alpha = v;
    }
    if let Some(v) = num("stroke-opacity") {
        l.stroke_alpha = v;
    }
    if let Some(v) = num("stroke-width") {
        l.line.width = v;
    }
    if let Some(v) = attr("stroke-linecap") {
        (l.line.round_cap, l.line.square_cap) = (&*v == "round", &*v == "square");
    }
    if let Some(v) = attr("stroke-linejoin") {
        l.line.round_join = &*v == "round";
    }
    if let Some(v) = attr("stroke-dasharray") {
        l.line.dash = v.split([' ', ',']).filter_map(|n| n.trim().parse().ok()).collect();
        // An odd list is gone through twice, so dashes and gaps change places.
        if l.line.dash.len() % 2 == 1 {
            l.line.dash.extend_from_within(..);
        }
        if l.line.dash.iter().sum::<f32>() <= 0.0 {
            l.line.dash.clear();
        }
    }
    if let Some(v) = num("stroke-dashoffset") {
        l.line.offset = v;
    }
    if let Some(v) = attr("fill-rule").or_else(|| attr("clip-rule")) {
        l.even_odd = &*v == "evenodd";
    }
    if let Some(v) = num("font-size") {
        l.size = v;
    }
    if let Some(v) = num("font-weight") {
        l.weight = v;
    }
    if let Some(v) = attr("text-anchor") {
        l.anchor = v;
    }
}

/// `translate(…) rotate(…)` and the rest, outermost first.
fn transform(s: &str) -> Matrix {
    let mut m = Matrix::IDENTITY;
    for f in s.split(')') {
        let Some((name, args)) = f.split_once('(') else { continue };
        let n: Vec<f32> = args.split([' ', ',']).filter_map(|v| v.trim().parse().ok()).collect();
        let a = |i: usize| n.get(i).copied();
        let one = match name.trim_matches([' ', ',', '\n']) {
            "translate" => Matrix::translate(a(0).unwrap_or(0.0), a(1).unwrap_or(0.0)),
            "scale" => Matrix::scale(a(0).unwrap_or(1.0), a(1).or(a(0)).unwrap_or(1.0)),
            "rotate" => {
                let (x, y) = (a(1).unwrap_or(0.0), a(2).unwrap_or(0.0));
                Matrix::translate(-x, -y).then(Matrix::rotate(a(0).unwrap_or(0.0))).then(Matrix::translate(x, y))
            }
            "matrix" if n.len() == 6 => Matrix { a: n[0], b: n[1], c: n[2], d: n[3], e: n[4], f: n[5] },
            "skewX" => Matrix { c: a(0).unwrap_or(0.0).to_radians().tan(), ..Matrix::IDENTITY },
            "skewY" => Matrix { b: a(0).unwrap_or(0.0).to_radians().tan(), ..Matrix::IDENTITY },
            _ => continue,
        };
        m = one.then(m);
    }
    m
}

fn points(s: &str) -> String {
    let n: Vec<&str> = s.split([' ', ',']).filter(|w| !w.is_empty()).collect();
    n.as_chunks::<2>().0.iter().enumerate().map(|(i, p)| format!("{}{} {}", if i == 0 { "M" } else { "L" }, p[0], p[1])).collect()
}

/// The outline of a basic shape.
fn outline(c: &Canvas, i: &Item, even_odd: bool) -> Option<Shape> {
    let n = |a: &str| i.num(a);
    let path = |d: &str| Shape::Path(if even_odd { Rc::new(Path::parse_with(&c.gfx().d2d, d, true)) } else { c.gfx().path(d) });
    Some(match &*i.tag {
        "path" => path(i.attr("d")?),
        "circle" => Shape::Ellipse(rect(n("cx") - n("r"), n("cy") - n("r"), n("r") * 2.0, n("r") * 2.0)),
        "ellipse" => Shape::Ellipse(rect(n("cx") - n("rx"), n("cy") - n("ry"), n("rx") * 2.0, n("ry") * 2.0)),
        "rect" => {
            let r = rect(n("x"), n("y"), n("width"), n("height"));
            let k = i.attr("rx").or(i.attr("ry")).and_then(number).unwrap_or(0.0).min(r.w / 2.0).min(r.h / 2.0);
            Shape::rounded(r, [k; 4], false)
        }
        "line" => path(&format!("M{} {}L{} {}", n("x1"), n("y1"), n("x2"), n("y2"))),
        "polyline" => path(&points(i.attr("points")?)),
        "polygon" => path(&(points(i.attr("points")?) + "Z")),
        _ => return None,
    })
}

/// How it is moved from where its own numbers put it.
fn matrix(c: &Canvas, i: &Item) -> Matrix {
    let Some(p) = &i.pose else { return i.attr("transform").map_or(Matrix::IDENTITY, transform) };
    let b = extent(c, i);
    let (ox, oy) = (b.x + p.origin.0.at(b.w), b.y + p.origin.1.at(b.h));
    // Motion's transform takes the attribute's place.
    Matrix::translate(-ox, -oy).then(Matrix::rotate(p.turn)).then(Matrix::scale(p.sx, p.sy)).then(Matrix::translate(p.x.at(b.w) + ox, p.y.at(b.h) + oy))
}

fn extent(c: &Canvas, i: &Item) -> Rect {
    if let Some(s) = outline(c, i, false) {
        return match &s {
            Shape::Path(p) => p.bounds(),
            s => s.bounds(),
        };
    }
    let mut all: Option<Rect> = None;
    for k in &i.kids {
        if matches!(&*k.tag, "defs" | "clipPath" | "linearGradient" | "radialGradient") {
            continue;
        }
        let r = extent(c, k);
        let m = matrix(c, k);
        let p = [pt(r.x, r.y), pt(r.right(), r.y), pt(r.x, r.bottom()), pt(r.right(), r.bottom())].map(|p| m.apply(p));
        let (x0, y0) = p.iter().fold((f32::MAX, f32::MAX), |a, p| (a.0.min(p.x), a.1.min(p.y)));
        let (x1, y1) = p.iter().fold((f32::MIN, f32::MIN), |a, p| (a.0.max(p.x), a.1.max(p.y)));
        let r = rect(x0, y0, x1 - x0, y1 - y0);
        all = Some(match all {
            // A straight line has no area but still counts.
            Some(a) => {
                let (x, y) = (a.x.min(r.x), a.y.min(r.y));
                rect(x, y, a.right().max(r.right()) - x, a.bottom().max(r.bottom()) - y)
            }
            None => r,
        });
    }
    all.unwrap_or_default()
}

impl Drawing<'_> {
    fn find(&self, url: &str) -> Option<&Item> {
        let id = url.strip_prefix("url(#")?.strip_suffix(')')?;
        self.defs.iter().find(|(n, _)| *n == id).map(|(_, i)| *i)
    }

    fn item(&self, c: &mut Canvas, i: &Item, from: &Look) {
        if matches!(&*i.tag, "defs" | "clipPath" | "linearGradient" | "radialGradient" | "title" | "mask" | "#text") {
            return;
        }
        let opacity = i.attr("opacity").and_then(number).unwrap_or(1.0);
        if opacity <= 0.0 {
            return;
        }
        let mut look = from.clone();
        if let Some(own) = i.color {
            look.color = own;
        }
        inherit(&mut look, &|n| i.attr(n).map(Rc::from));
        let m = matrix(c, i);
        if m.a * m.d - m.b * m.c == 0.0 {
            return;
        }
        c.with(m, |c| {
            let clip = i.attr("clip-path").and_then(|u| self.find(u));
            let shape = clip.and_then(|k| k.kids.iter().find_map(|k| outline(c, k, false)));
            let paint = |c: &mut Canvas| {
                let one = i.kids.is_empty() && (&*look.fill == "none" || &*look.stroke == "none");
                let inner = |c: &mut Canvas| self.insides(c, i, &look);
                if one {
                    c.faded(opacity, inner)
                } else {
                    c.group(opacity, inner)
                }
            };
            let clipped = |c: &mut Canvas| match shape {
                Some(s) => c.clip(&s, paint),
                None => paint(c),
            };
            match &i.filter {
                Some(f) => c.filtered(f, clipped),
                None => clipped(c),
            }
        });
    }

    fn insides(&self, c: &mut Canvas, i: &Item, l: &Look) {
        if i.tag == "text" {
            return self.words(c, i, l);
        }
        if let Some(shape) = outline(c, i, l.even_odd) {
            let around = match &shape {
                Shape::Path(p) => p.bounds(),
                s => s.bounds(),
            };
            if i.tag != "line" {
                self.paint(&l.fill, l, l.fill_alpha, around, |p| c.fill(&shape, p));
            }
            if l.line.width > 0.0 {
                let mut line = l.line.clone();
                if i.attr("vector-effect") == Some("non-scaling-stroke") {
                    let m = c.matrix();
                    // Thin along one axis and wide along the other: draw it already stretched instead.
                    if let (Shape::Path(_), Some(d)) = (&shape, stretched(i, &m, c.scale())) {
                        let flat = Shape::Path(c.gfx().path(&d));
                        let back = m.invert().unwrap_or(Matrix::IDENTITY);
                        let k = c.scale();
                        return c.with(Matrix::scale(k, k).then(back), |c| self.paint(&l.stroke, l, l.stroke_alpha, around, |p| c.stroke(&flat, &line, p)));
                    }
                }
                if let (Some(whole), false) = (i.attr("pathLength").and_then(number), line.dash.is_empty()) {
                    let real = match &shape {
                        Shape::Path(p) => p.length(),
                        Shape::Ellipse(r) => std::f32::consts::PI * (r.w + r.h) / 2.0,
                        s => (s.bounds().w + s.bounds().h) * 2.0,
                    };
                    let k = real / whole.max(1e-6);
                    line.dash.iter_mut().for_each(|d| *d *= k);
                    line.offset *= k;
                    // Nothing drawn yet: round ends would still show as a dot.
                    if line.dash[0] <= 0.0 {
                        return;
                    }
                }
                self.paint(&l.stroke, l, l.stroke_alpha, around, |p| c.stroke(&shape, &line, p));
            }
        }
        for k in &i.kids {
            self.item(c, k, l);
        }
    }

    /// Resolves a `fill` or `stroke` and hands it on.
    fn paint(&self, s: &str, l: &Look, alpha: f32, around: Rect, f: impl FnOnce(Paint)) {
        if s == "none" || s == "transparent" {
            return;
        }
        let Some(s) = self.vars.fill_in(s) else { return };
        let s = &*s;
        let env = Env { em: l.size, color: l.color, ..Env::default() };
        if s.starts_with("url(") {
            let Some(g) = self.find(s) else { return };
            let stops: Vec<Stop> = g
                .kids
                .iter()
                .filter(|k| k.tag == "stop")
                .filter_map(|k| {
                    let c = color(&self.vars.fill_in(k.attr("stop-color").unwrap_or("black"))?, &env)?;
                    let a = k.attr("stop-opacity").and_then(number).unwrap_or(1.0) * alpha;
                    let at = k.attr("offset").and_then(number).unwrap_or(0.0);
                    Some(Stop { color: c.fade(a), at: Some(Len { pct: at, px: 0.0 }) })
                })
                .collect();
            let user = g.attr("gradientUnits") == Some("userSpaceOnUse");
            let base = if user { rect(0.0, 0.0, 1.0, 1.0) } else { around };
            let n = |name: &str, or: f32| g.attr(name).and_then(number).unwrap_or(or);
            let at = |x: f32, y: f32| -> Point { pt(base.x + x * base.w, base.y + y * base.h) };
            let (shape, within) = if g.tag == "radialGradient" {
                let (p, r) = (at(n("cx", 0.5), n("cy", 0.5)), n("r", 0.5));
                (GradientShape::Radial { rx: Len::px(r * base.w), ry: Len::px(r * base.h), cx: Len::px(p.x), cy: Len::px(p.y) }, Rect::default())
            } else {
                let (a, b) = (at(n("x1", 0.0), n("y1", 0.0)), at(n("x2", 1.0), n("y2", 0.0)));
                (GradientShape::Line(a, b), Rect::default())
            };
            return f(Paint::Gradient(&Gradient { shape, stops, oklab: false }, within));
        }
        if let Some(c) = color(s, &env) {
            f(Paint::Color(c.fade(alpha)));
        }
    }

    fn words(&self, c: &mut Canvas, i: &Item, l: &Look) {
        let style = crate::css::Text { size: l.size, weight: l.weight, color: l.color, leading: crate::css::style::Leading::Normal, ..Default::default() };
        let run = Run::new(&*i.text, &style);
        let Ok(p) = c.gfx().paragraph(&[run], &style, ParaOptions::default()) else { return };
        let x = i.num("x") + i.num("dx")
            - match &*l.anchor {
                "middle" => p.width / 2.0,
                "end" => p.width,
                _ => 0.0,
            };
        // `central` puts the middle of the letters' box on the line, with letters measured in whole pixels of the screen.
        let base = if i.attr("dominant-baseline").is_some_and(|b| b == "central" || b == "middle") {
            let k = c.matrix().factor().max(1e-3);
            let (up, down) = c.gfx().letters(&crate::css::Text { size: l.size * k, ..style.clone() });
            p.baseline - (up - down) / 2.0 / k
        } else {
            p.baseline
        };
        self.paint(&l.fill, l, l.fill_alpha, Rect::default(), |paint| {
            if let Paint::Color(col) = paint {
                c.text(&p, pt(x, i.num("y") + i.num("dy") - base), col);
            }
        });
    }
}

/// A polyline's points where they show, in the window's pixels.
fn stretched(i: &Item, m: &Matrix, scale: f32) -> Option<String> {
    let s = i.attr("points")?;
    let n: Vec<f32> = s.split([' ', ',']).filter_map(|w| w.parse().ok()).collect();
    let k = 1.0 / scale;
    Some(
        n.as_chunks::<2>()
            .0
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let q = m.apply(pt(p[0], p[1]));
                format!("{}{} {}", if i == 0 { "M" } else { "L" }, q.x * k, q.y * k)
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_becomes_a_tree() {
        let v = parse("<!-- hi --><svg viewBox='0 0 24 24'><g fill=\"red\" style=\"opacity:.5;stroke: blue\"><path d=\"M0 0L5 5\"/></g><text>a &amp; b</text></svg>");
        assert_eq!(v.len(), 1);
        assert_eq!((&*v[0].tag, v[0].kids.len()), ("svg", 2));
        assert_eq!((v[0].kids[0].attr("stroke"), v[0].kids[0].attr("opacity")), (Some("blue"), Some(".5")));
        assert_eq!(v[0].kids[0].kids[0].attr("d"), Some("M0 0L5 5"));
        assert_eq!(v[0].kids[1].text, "a & b");
    }

    #[test]
    fn transforms_apply_right_to_left() {
        let p = transform("translate(10 0) rotate(90)").apply(pt(1.0, 0.0));
        assert!((p.x - 10.0).abs() < 1e-5 && (p.y - 1.0).abs() < 1e-5);
        let p = transform("rotate(180, 5, 5)").apply(pt(0.0, 0.0));
        assert!((p.x - 10.0).abs() < 1e-4 && (p.y - 10.0).abs() < 1e-4);
    }
}
