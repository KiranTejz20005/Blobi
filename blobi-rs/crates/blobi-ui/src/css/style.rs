//! Works out an element's style from its class string, its inline declarations and what it inherits.
use super::table::{CLASSES, INITIAL, ROOT};
use super::value::{call, color, length, number, seconds, shadows, split_top, words, Env, Filter, Gradient, Len, Shadow, Transform};
use crate::anim::Curve;
use crate::geom::Color;
use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;
use taffy::geometry::MinMax;
use taffy::prelude::*;
use taffy::style::{MaxTrackSizingFunction, MinTrackSizingFunction, Overflow, TrackSizingFunction};

/// Custom properties, by name with their dashes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vars(pub Vec<(String, String)>);

impl Vars {
    /// The stylesheet's own colours, before a theme.
    pub fn root() -> Vars {
        Vars(ROOT.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())
    }
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.iter().rev().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
    pub fn set(&mut self, name: &str, value: impl Into<String>) {
        match self.0.iter_mut().find(|(k, _)| k == name) {
            Some((_, v)) => *v = value.into(),
            None => self.0.push((name.to_string(), value.into())),
        }
    }
    /// `value` with every `var()` replaced. None when one has neither a value nor a fallback.
    pub(crate) fn fill_in<'v>(&self, value: &'v str) -> Option<Cow<'v, str>> {
        Scope { own: &[], parent: self, root: self }.resolve(value, 0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// Where wrapped lines are broken (`text-wrap`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lines {
    /// Each holds all it can.
    #[default]
    Full,
    /// All about as long: `balance`.
    Even,
    /// No word alone on the last: `pretty`.
    Kept,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wrap {
    #[default]
    Normal,
    NoWrap,
    /// Spaces and line breaks kept, long lines cut.
    Pre,
    /// Spaces and line breaks kept, long lines wrapped.
    PreWrap,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    #[default]
    Default,
    Pointer,
    Text,
    Grab,
    Grabbing,
    NotAllowed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Leading {
    /// As the font has it.
    Normal,
    Times(f32),
    Px(f32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Case {
    #[default]
    AsIs,
    Upper,
    Lower,
    Capital,
}

/// Everything children inherit.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub color: Color,
    pub size: f32,
    pub weight: f32,
    pub mono: bool,
    pub italic: bool,
    /// Extra space after each character, in px.
    pub tracking: f32,
    pub leading: Leading,
    pub align: Align,
    pub wrap: Wrap,
    pub lines: Lines,
    /// Break inside a word that does not fit.
    pub break_word: bool,
    /// Lines end wherever they are full, in the middle of a word too.
    pub break_all: bool,
    pub tabular: bool,
    pub case: Case,
    pub cursor: Cursor,
    /// The pointer passes through.
    pub through: bool,
    pub visible: bool,
    pub shadow: Option<Shadow>,
    pub vars: Rc<Vars>,
}

impl Default for Text {
    fn default() -> Self {
        Text {
            color: Color::WHITE,
            size: 16.0,
            weight: 400.0,
            mono: false,
            italic: false,
            tracking: -0.096,
            leading: Leading::Times(1.5),
            align: Align::Left,
            wrap: Wrap::Normal,
            lines: Lines::Full,
            break_word: false,
            break_all: false,
            tabular: true,
            case: Case::AsIs,
            cursor: Cursor::Default,
            through: false,
            visible: true,
            shadow: None,
            vars: Rc::new(Vars::default()),
        }
    }
}

impl Text {
    /// Whether text comes out the same but for its colour.
    pub fn sets_like(&self, o: &Text) -> bool {
        std::ptr::eq(self, o)
            || (self.size, self.weight, self.mono, self.italic, self.tracking, self.leading) == (o.size, o.weight, o.mono, o.italic, o.tracking, o.leading)
                && (self.align, self.wrap, self.lines, (self.break_word, self.break_all), self.tabular, self.case) == (o.align, o.wrap, o.lines, (o.break_word, o.break_all), o.tabular, o.case)
    }
    pub fn line_height(&self, natural: f32) -> f32 {
        match self.leading {
            Leading::Normal => natural,
            // The stylesheet writes 4/3 as 1.33333; twelve pixels of it are 16, not a hair less.
            Leading::Times(n) => {
                let px = n * self.size;
                if (px - px.round()).abs() < 1e-3 {
                    px.round()
                } else {
                    px
                }
            }
            Leading::Px(px) => px,
        }
    }
}

/// Which properties a CSS transition covers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Transition {
    pub color: bool,
    pub opacity: bool,
    pub transform: bool,
    pub shadow: bool,
    pub filter: bool,
    /// width, height, insets and the like: the layout moves with them.
    pub layout: bool,
    pub secs: f32,
    pub delay: f32,
    pub ease: Curve,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyframes {
    Spin,
    Ping,
    Pulse,
    Bounce,
    Marquee,
    AirdropPulse,
    AirdropShimmer,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Animation {
    pub frames: Keyframes,
    pub secs: f32,
    pub delay: f32,
    pub ease: Curve,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub width: f32,
    pub color: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    pub width: f32,
    pub offset: f32,
    pub color: Color,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    #[default]
    Fill,
    Cover,
    Contain,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bars {
    /// The app's own 4 px scroll bar.
    #[default]
    Slim,
    /// `scrollbar-width: thin`: Chrome's own narrow one, with an arrow at each end.
    Thin,
    None,
}

impl Bars {
    /// How much of the box it takes where there is something to scroll.
    pub fn room(self) -> f32 {
        match self {
            Bars::Slim => 4.0,
            Bars::Thin => 10.0,
            Bars::None => 0.0,
        }
    }
    /// What the arrow at each end takes.
    pub fn arrow(self) -> f32 {
        if self == Bars::Thin {
            12.0
        } else {
            0.0
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub layout: taffy::Style,
    /// Sits in a line of text.
    pub inline: bool,
    /// A box of its own that sits in a line, as `inline-block` and `inline-flex` do.
    pub atom: bool,
    /// Its width and height are `!important`: a movement does not change them.
    pub fixed: (bool, bool),
    pub text: Rc<Text>,
    pub background: Color,
    /// Top layer first.
    pub images: Vec<Gradient>,
    /// Corner radii: top left, top right, bottom right, bottom left.
    pub radius: [Len; 4],
    pub squircle: bool,
    /// What is in it is stacked apart from everything else, however low: `isolation`, `will-change`.
    pub apart: bool,
    /// Top, right, bottom, left.
    pub border: [Border; 4],
    pub dashed: bool,
    pub shadows: Vec<Shadow>,
    pub outline: Option<Outline>,
    pub opacity: f32,
    pub transform: Transform,
    /// The point transforms turn about.
    pub origin: (Len, Len),
    pub filter: Filter,
    pub backdrop: Filter,
    pub mask: Option<Gradient>,
    pub screen_blend: bool,
    pub clip_x: bool,
    pub clip_y: bool,
    pub scroll_x: bool,
    pub scroll_y: bool,
    pub bars: Bars,
    /// Room is kept for the bar also while everything fits.
    pub keeps_gutter: bool,
    /// The thumb and the track of a thin one.
    pub bar_colors: (Color, Color),
    pub smooth_scroll: bool,
    pub z: Option<i32>,
    pub ellipsis: bool,
    pub line_clamp: Option<u16>,
    pub underline: Option<Color>,
    pub underline_offset: f32,
    pub strike: Option<Color>,
    pub transition: Option<Transition>,
    pub animation: Option<Animation>,
    pub fit: Fit,
    pub fill: Option<Color>,
    pub placeholder: Option<Rc<Text>>,
    pub caret: Option<Color>,
}

pub use std::primitive::str as Cond;

const FULL: f32 = 1.0e6;

impl Style {
    pub fn initial(text: Rc<Text>) -> Style {
        let none = Border { width: 0.0, color: text.color };
        Style {
            layout: taffy::Style { display: taffy::Display::Block, ..Default::default() },
            inline: false,
            atom: false,
            fixed: (false, false),
            text,
            background: Color::CLEAR,
            images: Vec::new(),
            radius: [Len::ZERO; 4],
            squircle: false,
            border: [none; 4],
            dashed: false,
            shadows: Vec::new(),
            outline: None,
            opacity: 1.0,
            transform: Transform::default(),
            origin: (Len { pct: 0.5, px: 0.0 }, Len { pct: 0.5, px: 0.0 }),
            filter: Filter::default(),
            backdrop: Filter::default(),
            mask: None,
            screen_blend: false,
            apart: false,
            clip_x: false,
            clip_y: false,
            scroll_x: false,
            scroll_y: false,
            bars: Bars::Slim,
            keeps_gutter: false,
            bar_colors: (Color::hex(0x8b8b8b), Color::hex(0xfcfcfc)),
            smooth_scroll: false,
            z: None,
            ellipsis: false,
            line_clamp: None,
            underline: None,
            underline_offset: 0.0,
            strike: None,
            transition: None,
            animation: None,
            fit: Fit::Fill,
            fill: None,
            placeholder: None,
            caret: None,
        }
    }
}

fn len(a: Len, b: Len, k: f32) -> Len {
    Len { pct: a.pct + (b.pct - a.pct) * k, px: a.px + (b.px - a.px) * k }
}
fn num(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}
fn blend_filter(a: &Filter, b: &Filter, k: f32) -> Filter {
    Filter { blur: num(a.blur, b.blur, k), brightness: num(a.brightness, b.brightness, k), saturate: num(a.saturate, b.saturate, k), contrast: num(a.contrast, b.contrast, k), hue: num(a.hue, b.hue, k), shadow: b.shadow }
}

impl Style {
    /// Whether everything keeps its box when one becomes the other.
    pub fn lays_like(&self, o: &Style) -> bool {
        (&self.layout, self.fixed) == (&o.layout, o.fixed)
            && (self.inline, self.atom, self.ellipsis, self.line_clamp, self.bars) == (o.inline, o.atom, o.ellipsis, o.line_clamp, o.bars)
            && (self.scroll_x, self.scroll_y, self.keeps_gutter) == (o.scroll_x, o.scroll_y, o.keeps_gutter)
            && self.text.sets_like(&o.text)
    }
    /// Part of the way from `a` to this style, for the properties a transition covers.
    pub fn blend(&self, a: &Style, t: &Transition, k: f32) -> Style {
        let mut s = self.clone();
        let mix = |a: Color, b: Color| super::value::mix(a, b, k, false);
        if t.color {
            if a.text.color != s.text.color {
                s.text = Rc::new(Text { color: mix(a.text.color, s.text.color), ..(*s.text).clone() });
            }
            s.background = mix(a.background, s.background);
            for (b, from) in s.border.iter_mut().zip(&a.border) {
                b.color = mix(from.color, b.color);
            }
            if let (Some(b), Some(from)) = (&mut s.fill, a.fill) {
                *b = mix(from, *b);
            }
        }
        if t.opacity {
            s.opacity = num(a.opacity, s.opacity, k);
        }
        if t.transform {
            let (x, y) = (a.transform, s.transform);
            s.transform = Transform { x: len(x.x, y.x, k), y: len(x.y, y.y, k), sx: num(x.sx, y.sx, k), sy: num(x.sy, y.sy, k), rotate: num(x.rotate, y.rotate, k) };
        }
        if t.filter {
            s.filter = blend_filter(&a.filter, &s.filter, k);
        }
        if t.shadow {
            // A shadow with nothing to match grows out of (or shrinks to) a clear one.
            let n = a.shadows.len().max(self.shadows.len());
            s.shadows = (0..n)
                .map(|i| {
                    let clear = |o: &Shadow| Shadow { x: 0.0, y: 0.0, blur: 0.0, spread: 0.0, color: Color::CLEAR, inset: o.inset };
                    let (x, y) = (a.shadows.get(i).copied(), self.shadows.get(i).copied());
                    let (x, y) = (x.or(y.as_ref().map(clear)).unwrap_or_default(), y.or(x.as_ref().map(clear)).unwrap_or_default());
                    Shadow { inset: y.inset, x: num(x.x, y.x, k), y: num(x.y, y.y, k), blur: num(x.blur, y.blur, k), spread: num(x.spread, y.spread, k), color: mix(x.color, y.color) }
                })
                .collect();
        }
        if t.layout {
            s.layout.size.width = dimension(a.layout.size.width, s.layout.size.width, k);
            s.layout.size.height = dimension(a.layout.size.height, s.layout.size.height, k);
            for (x, y) in [
                (a.layout.max_size.height, &mut s.layout.max_size.height),
                (a.layout.max_size.width, &mut s.layout.max_size.width),
                (a.layout.inset.left, &mut s.layout.inset.left),
                (a.layout.inset.right, &mut s.layout.inset.right),
                (a.layout.inset.top, &mut s.layout.inset.top),
                (a.layout.inset.bottom, &mut s.layout.inset.bottom),
                (a.layout.margin.left, &mut s.layout.margin.left),
            ] {
                if let (true, Some(from), Some(to)) = (x != *y, px(x), px(*y)) {
                    *y = LengthPercentageAuto::length(num(from, to, k));
                }
            }
            for (r, from) in s.radius.iter_mut().zip(&a.radius) {
                *r = len(*from, *r, k);
            }
        }
        s
    }
}

/// Lengths and percentages move to their own kind; anything else changes at once, as in CSS.
fn dimension(a: Dimension, b: Dimension, k: f32) -> Dimension {
    use taffy::style::CompactLength as C;
    let v = num(a.value(), b.value(), k);
    match (a.tag(), b.tag()) {
        (C::LENGTH_TAG, C::LENGTH_TAG) => Dimension::length(v),
        (C::PERCENT_TAG, C::PERCENT_TAG) => Dimension::percent(v),
        _ => b,
    }
}

/// The pixels of a plain length; None for `auto`, percentages and mixes.
fn px(l: LengthPercentageAuto) -> Option<f32> {
    let raw = l.into_raw();
    (raw.tag() == taffy::style::CompactLength::LENGTH_TAG).then(|| raw.value())
}

struct Decl<'a> {
    name: &'a str,
    value: &'a str,
    important: bool,
}

/// What an element's style is worked out from.
pub struct Input<'a> {
    pub class: &'a str,
    pub inline: &'a str,
    /// The parent's classes, for its `>*` and `space-y` rules.
    pub outer: &'a str,
    /// Whether anything follows this element in its parent.
    pub followed: bool,
    /// What the tag itself brings, as declarations. Everything else wins over them.
    pub tag: &'a str,
    pub parent: &'a Rc<Text>,
    pub root: &'a Vars,
    pub viewport: (f32, f32),
    /// Whether a state such as `hover` or `group/rail:hover` holds.
    pub is: &'a dyn Fn(&Cond) -> bool,
}

/// Every rule for a class name, in stylesheet order.
fn rules(name: &str) -> &'static [(&'static str, u16, &'static str, &'static str)] {
    let from = CLASSES.partition_point(|r| r.0 < name);
    let len = CLASSES[from..].iter().take_while(|r| r.0 == name).count();
    &CLASSES[from..from + len]
}

/// Whether the stylesheet knows `name`. `group` and its kind are markers, not styles.
pub fn known(name: &str) -> bool {
    name == "group" || name.starts_with("group/") || !rules(name).is_empty()
}

/// The states a class name's rules ask about, such as `hover` or `group/rail:hover`.
pub(crate) fn conditions(name: &str) -> impl Iterator<Item = &'static Cond> {
    rules(name).iter().map(|r| r.2).filter(|c| !c.is_empty() && !matches!(*c, "placeholder" | "child" | "between"))
}

pub fn compute(input: &Input) -> Style {
    let mut hits: Vec<(u32, &'static str)> = Vec::new();
    let mut placeholder: Vec<&'static str> = Vec::new();
    for name in input.class.split_ascii_whitespace() {
        for (_, order, cond, decls) in rules(name) {
            if cond.is_empty() {
                hits.push((*order as u32 + 1000, decls));
            } else if *cond == "placeholder" {
                placeholder.push(decls);
            } else if cond.split(' ').all(|c| !matches!(c, "child" | "between" | "first-letter") && (input.is)(c)) {
                hits.push((*order as u32 + 1000, decls));
            }
        }
    }
    for name in input.outer.split_ascii_whitespace() {
        for (_, order, cond, decls) in rules(name) {
            match *cond {
                "child" => hits.push((*order as u32 + 1000, decls)),
                // `:where` has no weight: anything the element says itself wins.
                "between" if input.followed => hits.push((0, decls)),
                _ => {}
            }
        }
    }
    hits.sort_by_key(|h| h.0);
    let mut decls = Vec::new();
    declarations(input.tag, &mut decls);
    if (input.is)("focus-visible") {
        declarations("outline:2px solid var(--color-ios-blue);outline-offset:2px", &mut decls);
    }
    for (_, d) in &hits {
        declarations(d, &mut decls);
    }
    declarations(input.inline, &mut decls);

    let mut text = (**input.parent).clone();
    let own: Vec<(&str, &str)> = decls.iter().filter(|d| d.name.starts_with("--")).map(|d| (d.name, d.value)).collect();
    if own.iter().any(|(k, _)| !k.starts_with("--tw-")) {
        let mut vars = (*text.vars).clone();
        for (k, v) in own.iter().filter(|(k, _)| !k.starts_with("--tw-")) {
            let value = Scope { own: &[], parent: &input.parent.vars, root: input.root }.resolve(v, 0).map(Cow::into_owned);
            vars.set(k, value.unwrap_or_default());
        }
        text.vars = Rc::new(vars);
    }
    let inherited = input.parent.vars.clone();
    let scope = Scope { own: &own, parent: &inherited, root: input.root };

    let style = Style::initial(input.parent.clone());
    let mut a = Apply {
        env: Env { em: text.size, vw: input.viewport.0, vh: input.viewport.1, color: text.color },
        text,
        style,
        parent: input.parent,
        border_color: [None; 4],
        outline: (0.0, 0.0, None, true),
        transition: (None, None, 0.0, Curve(0.25, 0.1, 0.25, 1.0)),
        decoration: (false, false, None),
    };
    // Font size and colour first: other values are measured in them.
    for pass in 0..4 {
        for d in &decls {
            let early = matches!(d.name, "font-size" | "color");
            if d.name.starts_with("--") || early != (pass < 2) || d.important != (pass % 2 == 1) {
                continue;
            }
            if let Some(value) = scope.resolve(d.value, 0) {
                a.set(d.name, value.trim());
            }
        }
    }
    let mut style = a.finish();
    let fixed = |name: &str| decls.iter().any(|d| d.important && d.name == name);
    style.fixed = (fixed("width"), fixed("height"));
    if !placeholder.is_empty() {
        let mut list = Vec::new();
        placeholder.iter().for_each(|d| declarations(d, &mut list));
        let mut p = Apply {
            env: Env { em: style.text.size, vw: input.viewport.0, vh: input.viewport.1, color: style.text.color },
            text: (*style.text).clone(),
            style: Style::initial(style.text.clone()),
            parent: &style.text,
            border_color: [None; 4],
            outline: (0.0, 0.0, None, true),
            transition: (None, None, 0.0, Curve::LINEAR),
            decoration: (false, false, None),
        };
        for d in list.iter().filter(|d| !d.name.starts_with("--")) {
            if let Some(v) = scope.resolve(d.value, 0) {
                p.set(d.name, v.trim());
            }
        }
        style.placeholder = Some(p.finish().text);
    }
    style
}

fn declarations<'a>(s: &'a str, out: &mut Vec<Decl<'a>>) {
    for part in split_top(s, ';') {
        if let Some((name, value)) = part.split_once(':') {
            let (value, important) = match value.trim().strip_suffix('!') {
                Some(v) => (v, true),
                None => (value.trim(), false),
            };
            out.push(Decl { name: name.trim(), value, important });
        }
    }
}

struct Scope<'a> {
    own: &'a [(&'a str, &'a str)],
    parent: &'a Vars,
    root: &'a Vars,
}

impl Scope<'_> {
    fn lookup(&self, name: &str) -> Option<&str> {
        let own = self.own.iter().rev().find(|(k, _)| *k == name).map(|(_, v)| *v);
        if name.starts_with("--tw-") {
            return own.or_else(|| INITIAL.binary_search_by(|(k, _)| (*k).cmp(name)).ok().map(|i| INITIAL[i].1));
        }
        own.or_else(|| self.parent.get(name)).or_else(|| self.root.get(name))
    }

    /// Replaces every `var()`. None when one has neither a value nor a fallback.
    fn resolve<'v>(&self, value: &'v str, depth: u8) -> Option<Cow<'v, str>> {
        let Some(at) = value.find("var(") else { return Some(Cow::Borrowed(value)) };
        if depth > 12 {
            return None;
        }
        let body = &value[at + 4..];
        let mut level = 1;
        let end = body.char_indices().find_map(|(i, c)| {
            match c {
                '(' => level += 1,
                ')' => level -= 1,
                _ => {}
            }
            (level == 0).then_some(i)
        })?;
        let (name, fallback) = match body[..end].split_once(',') {
            Some((n, f)) => (n.trim(), Some(f)),
            None => (body[..end].trim(), None),
        };
        let found = match (self.lookup(name), fallback) {
            (Some(v), _) => self.resolve(v, depth + 1),
            (None, Some(f)) => self.resolve(f, depth + 1),
            (None, None) => None,
        }?;
        let joined = format!("{}{}{}", &value[..at], found, &body[end + 1..]);
        Some(Cow::Owned(self.resolve(&joined, depth)?.into_owned()))
    }
}

struct Apply<'a> {
    env: Env,
    text: Text,
    style: Style,
    parent: &'a Rc<Text>,
    border_color: [Option<Color>; 4],
    /// width, offset, colour, drawn
    outline: (f32, f32, Option<Color>, bool),
    /// properties, seconds, delay, curve
    transition: (Option<String>, Option<f32>, f32, Curve),
    /// underline, strike, colour
    decoration: (bool, bool, Option<Color>),
}

thread_local! {
    /// `calc()` mixes of percent and pixels: the layout engine holds these by address.
    static CALC: RefCell<Vec<&'static Mixed>> = const { RefCell::new(Vec::new()) };
}

#[repr(align(8))]
struct Mixed(Len);

fn mixed(l: Len) -> *const () {
    CALC.with_borrow_mut(|all| {
        let found = all.iter().find(|m| m.0 == l).copied();
        let m = found.unwrap_or_else(|| {
            let m: &'static Mixed = Box::leak(Box::new(Mixed(l)));
            all.push(m);
            m
        });
        m as *const Mixed as *const ()
    })
}

/// Turns a handle made by `mixed` back into pixels.
pub fn resolve_calc(handle: *const (), basis: f32) -> f32 {
    CALC.with_borrow(|all| all.iter().find(|m| std::ptr::eq(**m as *const Mixed as *const (), handle)).map_or(0.0, |m| m.0.at(basis)))
}

/// A padding or gap in pixels, for a container this wide.
pub(crate) fn length_of(l: LengthPercentage, basis: f32) -> f32 {
    use taffy::style::CompactLength as C;
    let raw = l.into_raw();
    match raw.tag() {
        C::LENGTH_TAG => raw.value(),
        C::PERCENT_TAG => raw.value() * basis,
        _ if raw.is_plain_calc() => resolve_calc(raw.calc_value(), basis),
        _ => 0.0,
    }
}

macro_rules! to_taffy {
    ($name:ident, $ty:ty) => {
        fn $name(l: Len) -> $ty {
            if l.pct == 0.0 {
                <$ty>::length(l.px)
            } else if l.px == 0.0 {
                <$ty>::percent(l.pct)
            } else {
                <$ty>::calc(mixed(l))
            }
        }
    };
}
to_taffy!(lp, LengthPercentage);
to_taffy!(lpa, LengthPercentageAuto);
to_taffy!(dim, Dimension);

fn track(s: &str, env: &Env) -> Option<TrackSizingFunction> {
    if let Some(("minmax", args)) = call(s) {
        let (a, b) = args.split_once(',')?;
        let (a, b) = (track(a, env)?, track(b, env)?);
        return Some(MinMax { min: a.min, max: b.max });
    }
    let s = s.trim();
    if s == "auto" {
        return Some(MinMax { min: MinTrackSizingFunction::AUTO, max: MaxTrackSizingFunction::AUTO });
    }
    if let Some(n) = s.strip_suffix("fr") {
        return Some(MinMax { min: MinTrackSizingFunction::AUTO, max: MaxTrackSizingFunction::fr(n.parse::<f32>().ok()?) });
    }
    let l = lp(length(s, env)?);
    Some(MinMax { min: l.into(), max: l.into() })
}

fn tracks(s: &str, env: &Env) -> Vec<TrackSizingFunction> {
    let mut out = Vec::new();
    for w in words(s) {
        match call(w) {
            Some(("repeat", args)) => {
                if let Some((n, list)) = args.split_once(',') {
                    let list = tracks(list, env);
                    for _ in 0..n.trim().parse::<usize>().unwrap_or(1) {
                        out.extend(list.iter().copied());
                    }
                }
            }
            _ => out.extend(track(w, env)),
        }
    }
    out
}

fn template(s: &str, env: &Env) -> Vec<GridTemplateComponent<String>> {
    tracks(s, env).into_iter().map(GridTemplateComponent::Single).collect()
}

fn placement(s: &str) -> Line<GridPlacement> {
    let one = |s: &str| -> GridPlacement {
        let s = s.trim();
        match s.strip_prefix("span ") {
            Some(n) => n.trim().parse().map_or(GridPlacement::Auto, GridPlacement::Span),
            None => s.parse::<i16>().map_or(GridPlacement::Auto, |n| GridPlacement::Line(n.into())),
        }
    };
    match s.split_once('/') {
        Some((a, b)) => Line { start: one(a), end: one(b) },
        None => Line { start: one(s), end: GridPlacement::Auto },
    }
}

pub fn curve(s: &str) -> Option<Curve> {
    Some(match s.trim() {
        "linear" => Curve::LINEAR,
        "ease" => Curve(0.25, 0.1, 0.25, 1.0),
        "ease-in" => Curve(0.42, 0.0, 1.0, 1.0),
        "ease-out" => Curve(0.0, 0.0, 0.58, 1.0),
        "ease-in-out" => Curve(0.42, 0.0, 0.58, 1.0),
        s => {
            let ("cubic-bezier", args) = call(s)? else { return None };
            let mut n = args.split(',').filter_map(|v| v.trim().parse::<f32>().ok());
            Curve(n.next()?, n.next()?, n.next()?, n.next()?)
        }
    })
}

fn covers(list: &str) -> Transition {
    let mut t = Transition { secs: 0.0, delay: 0.0, ease: Curve::LINEAR, ..Default::default() };
    for p in split_top(list, ',') {
        match p {
            "all" => (t.color, t.opacity, t.transform, t.shadow, t.filter, t.layout) = (true, true, true, true, true, true),
            "opacity" => t.opacity = true,
            "transform" | "translate" | "scale" | "rotate" => t.transform = true,
            "box-shadow" => t.shadow = true,
            "filter" => t.filter = true,
            p if p.contains("color") || matches!(p, "background" | "fill" | "stroke") => t.color = true,
            "width" | "height" | "right" | "left" | "top" | "bottom" | "gap" | "padding" | "margin" | "max-height" => t.layout = true,
            _ => {}
        }
    }
    t
}

fn auto(s: &str, env: &Env) -> Option<LengthPercentageAuto> {
    if s == "auto" {
        Some(LengthPercentageAuto::AUTO)
    } else {
        length(s, env).map(lpa)
    }
}

/// One to four values, as `padding` takes them: top, right, bottom, left.
fn sides<T: Copy>(s: &str, read: impl Fn(&str) -> Option<T>) -> Option<[T; 4]> {
    let v: Vec<T> = words(s).map(read).collect::<Option<_>>()?;
    Some(match v[..] {
        [a] => [a; 4],
        [a, b] => [a, b, a, b],
        [a, b, c] => [a, b, c, b],
        [a, b, c, d] => [a, b, c, d],
        _ => return None,
    })
}

impl Apply<'_> {
    fn set(&mut self, name: &str, v: &str) {
        let _ = self.try_set(name, v);
    }

    /// None when the value is not one this property takes: as in CSS, it is then ignored.
    fn try_set(&mut self, name: &str, v: &str) -> Option<()> {
        let env = self.env;
        let s = &mut self.style;
        match name {
            // ---- text
            "color" => {
                self.text.color = color(v, &Env { color: self.parent.color, ..env })?;
                self.env.color = self.text.color;
            }
            "font-size" => {
                let l = length(v, &Env { em: self.parent.size, ..env })?;
                self.text.size = l.at(self.parent.size);
                self.env.em = self.text.size;
            }
            "font-weight" => {
                self.text.weight = match v {
                    "normal" => 400.0,
                    "bold" => 700.0,
                    v => v.parse().ok()?,
                }
            }
            "font-family" => self.text.mono = v.contains("Mono") || v.contains("mono"),
            "font-style" => self.text.italic = v == "italic",
            "letter-spacing" => self.text.tracking = if v == "normal" { 0.0 } else { length(v, &env)?.px },
            "line-height" => {
                self.text.leading = match v.parse::<f32>() {
                    Ok(n) => Leading::Times(n),
                    Err(_) if v == "normal" => Leading::Normal,
                    Err(_) => {
                        let l = length(v, &env)?;
                        Leading::Px(l.at(self.text.size))
                    }
                }
            }
            "text-align" => {
                self.text.align = match v {
                    "center" => Align::Center,
                    "right" | "end" => Align::Right,
                    _ => Align::Left,
                }
            }
            "white-space" => {
                self.text.wrap = match v {
                    "nowrap" => Wrap::NoWrap,
                    "pre" => Wrap::Pre,
                    "pre-wrap" => Wrap::PreWrap,
                    _ => Wrap::Normal,
                }
            }
            // It says whether lines wrap too, so beside `truncate` it undoes the `nowrap`.
            "text-wrap" => {
                self.text.wrap = match (v, self.text.wrap) {
                    ("nowrap", Wrap::Normal) => Wrap::NoWrap,
                    ("nowrap", Wrap::PreWrap) => Wrap::Pre,
                    ("nowrap", w) => w,
                    (_, Wrap::NoWrap) => Wrap::Normal,
                    (_, Wrap::Pre) => Wrap::PreWrap,
                    (_, w) => w,
                };
                self.text.lines = match v {
                    "balance" => Lines::Even,
                    "pretty" => Lines::Kept,
                    _ => Lines::Full,
                };
            }
            "word-break" => (self.text.break_all, self.text.break_word) = (v == "break-all", v == "break-word"),
            "overflow-wrap" => self.text.break_word = v == "anywhere" || v == "break-word",
            "font-variant-numeric" => self.text.tabular = v.contains("tabular-nums"),
            "text-transform" => {
                self.text.case = match v {
                    "uppercase" => Case::Upper,
                    "lowercase" => Case::Lower,
                    "capitalize" => Case::Capital,
                    _ => Case::AsIs,
                }
            }
            "text-shadow" => self.text.shadow = shadows(v, &env).into_iter().next(),
            "cursor" => {
                self.text.cursor = match v {
                    "pointer" => Cursor::Pointer,
                    "text" => Cursor::Text,
                    "grab" => Cursor::Grab,
                    "grabbing" => Cursor::Grabbing,
                    "not-allowed" => Cursor::NotAllowed,
                    _ => Cursor::Default,
                }
            }
            "pointer-events" => self.text.through = v == "none",
            "visibility" => self.text.visible = v != "hidden",
            "text-decoration-line" => {
                self.decoration.0 |= v.contains("underline");
                self.decoration.1 |= v.contains("line-through");
            }
            "text-decoration-color" => self.decoration.2 = Some(color(v, &env)?),
            "text-underline-offset" => s.underline_offset = length(v, &env)?.px,
            "text-overflow" => s.ellipsis = v == "ellipsis",
            "-webkit-line-clamp" => s.line_clamp = v.parse().ok(),

            // ---- boxes
            "display" => {
                // Lines are only counted in that one kind of box: `block line-clamp-2` shows them all.
                if v != "-webkit-box" {
                    s.line_clamp = None;
                }
                s.inline = v == "inline";
                s.layout.display = match v {
                    "none" => taffy::Display::None,
                    "flex" | "inline-flex" => taffy::Display::Flex,
                    "grid" | "inline-grid" => taffy::Display::Grid,
                    _ => taffy::Display::Block,
                };
                s.atom = v.starts_with("inline-");
            }
            "position" => {
                s.layout.position = match v {
                    "relative" => Position::Relative,
                    "absolute" => Position::Absolute,
                    "fixed" => Position::Fixed,
                    _ => Position::Static,
                }
            }
            "top" => s.layout.inset.top = auto(v, &env)?,
            "right" => s.layout.inset.right = auto(v, &env)?,
            "bottom" => s.layout.inset.bottom = auto(v, &env)?,
            "left" => s.layout.inset.left = auto(v, &env)?,
            "inset" => {
                let [top, right, bottom, left] = sides(v, |w| auto(w, &env))?;
                self.style.layout.inset = Rect { top, right, bottom, left };
            }
            "inset-inline" => {
                let l = auto(v, &env)?;
                (self.style.layout.inset.left, self.style.layout.inset.right) = (l, l);
            }
            "inset-block" => {
                let l = auto(v, &env)?;
                (self.style.layout.inset.top, self.style.layout.inset.bottom) = (l, l);
            }
            "width" | "height" => {
                let l = match v {
                    "auto" => Dimension::AUTO,
                    v => dim(length(v, &env)?),
                };
                if name == "width" {
                    s.layout.size.width = l
                } else {
                    s.layout.size.height = l
                }
            }
            "min-width" => s.layout.min_size.width = auto(v, &env)?,
            "min-height" => s.layout.min_size.height = auto(v, &env)?,
            "max-width" => s.layout.max_size.width = if v == "none" { LengthPercentageAuto::AUTO } else { auto(v, &env)? },
            "max-height" => s.layout.max_size.height = if v == "none" { LengthPercentageAuto::AUTO } else { auto(v, &env)? },
            "aspect-ratio" => {
                s.layout.aspect_ratio = match v.split_once('/') {
                    Some((a, b)) => Some(number(a)? / number(b)?),
                    None => Some(number(v)?),
                }
            }
            "margin" => {
                let [top, right, bottom, left] = sides(v, |w| auto(w, &env))?;
                self.style.layout.margin = Rect { top, right, bottom, left };
            }
            "margin-top" | "margin-block-start" => s.layout.margin.top = auto(v, &env)?,
            "margin-right" => s.layout.margin.right = auto(v, &env)?,
            "margin-bottom" | "margin-block-end" => s.layout.margin.bottom = auto(v, &env)?,
            "margin-left" => s.layout.margin.left = auto(v, &env)?,
            "margin-inline" => {
                let l = auto(v, &env)?;
                (self.style.layout.margin.left, self.style.layout.margin.right) = (l, l);
            }
            "margin-block" => {
                let l = auto(v, &env)?;
                (self.style.layout.margin.top, self.style.layout.margin.bottom) = (l, l);
            }
            "padding" => {
                let [top, right, bottom, left] = sides(v, |w| length(w, &env).map(lp))?;
                self.style.layout.padding = Rect { top, right, bottom, left };
            }
            "padding-top" => s.layout.padding.top = lp(length(v, &env)?),
            "padding-right" => s.layout.padding.right = lp(length(v, &env)?),
            "padding-bottom" => s.layout.padding.bottom = lp(length(v, &env)?),
            "padding-left" => s.layout.padding.left = lp(length(v, &env)?),
            "padding-inline" => {
                let l = lp(length(v, &env)?);
                (s.layout.padding.left, s.layout.padding.right) = (l, l);
            }
            "padding-block" => {
                let l = lp(length(v, &env)?);
                (s.layout.padding.top, s.layout.padding.bottom) = (l, l);
            }
            "overflow" => (self.set("overflow-x", v), self.set("overflow-y", v)).0,
            "overflow-x" => {
                (s.clip_x, s.scroll_x) = (v != "visible", v == "auto" || v == "scroll");
                s.layout.overflow.x = overflow(v);
            }
            "overflow-y" => {
                (s.clip_y, s.scroll_y) = (v != "visible", v == "auto" || v == "scroll");
                s.layout.overflow.y = overflow(v);
            }
            "scrollbar-gutter" => s.keeps_gutter = v.starts_with("stable"),
            "scrollbar-width" => {
                s.bars = match v {
                    "none" => Bars::None,
                    "thin" => Bars::Thin,
                    _ => Bars::Slim,
                }
            }
            "scrollbar-color" => {
                let (thumb, track) = v.split_once(' ')?;
                s.bar_colors = (color(thumb, &env)?, color(track, &env)?);
            }
            "scroll-behavior" => s.smooth_scroll = v == "smooth",
            "z-index" => s.z = v.parse().ok(),

            // ---- flex and grid
            "flex-direction" => {
                s.layout.flex_direction = match v {
                    "column" => FlexDirection::Column,
                    "row-reverse" => FlexDirection::RowReverse,
                    "column-reverse" => FlexDirection::ColumnReverse,
                    _ => FlexDirection::Row,
                }
            }
            "flex-wrap" => s.layout.flex_wrap = if v == "wrap" { FlexWrap::Wrap } else { FlexWrap::NoWrap },
            "flex-grow" => s.layout.flex_grow = v.parse().ok()?,
            "flex-shrink" => s.layout.flex_shrink = v.parse().ok()?,
            "flex-basis" => s.layout.flex_basis = if v == "auto" { Dimension::AUTO } else { dim(length(v, &env)?) },
            "flex" => {
                let l = &mut s.layout;
                match v {
                    "none" => (l.flex_grow, l.flex_shrink, l.flex_basis) = (0.0, 0.0, Dimension::AUTO),
                    "auto" => (l.flex_grow, l.flex_shrink, l.flex_basis) = (1.0, 1.0, Dimension::AUTO),
                    v => {
                        let w: Vec<&str> = words(v).collect();
                        (l.flex_grow, l.flex_shrink, l.flex_basis) = (w.first()?.parse().ok()?, 1.0, Dimension::percent(0.0));
                        match w[1..] {
                            [] => {}
                            [b] => match b.parse::<f32>() {
                                Ok(shrink) => l.flex_shrink = shrink,
                                Err(_) => l.flex_basis = dim(length(b, &env)?),
                            },
                            [shrink, basis, ..] => {
                                l.flex_shrink = shrink.parse().ok()?;
                                l.flex_basis = if basis == "auto" { Dimension::AUTO } else { dim(length(basis, &env)?) };
                            }
                        }
                    }
                }
            }
            "gap" => {
                let mut w = words(v);
                let row = lp(length(w.next()?, &env)?);
                let col = match w.next() {
                    Some(c) => lp(length(c, &env)?),
                    None => row,
                };
                s.layout.gap = Size { width: col, height: row };
            }
            "row-gap" => s.layout.gap.height = lp(length(v, &env)?),
            "column-gap" => s.layout.gap.width = lp(length(v, &env)?),
            "align-items" => s.layout.align_items = items(v)?,
            "justify-items" => s.layout.justify_items = items(v)?,
            "place-items" => (s.layout.align_items, s.layout.justify_items) = (items(v)?, items(v)?),
            "align-self" => s.layout.align_self = if v == "auto" { None } else { Some(items(v)?) },
            "justify-self" => s.layout.justify_self = if v == "auto" { None } else { Some(items(v)?) },
            "place-self" => (s.layout.align_self, s.layout.justify_self) = (Some(items(v)?), Some(items(v)?)),
            "align-content" => s.layout.align_content = content(v)?,
            "justify-content" => s.layout.justify_content = content(v)?,
            "place-content" => (s.layout.align_content, s.layout.justify_content) = (content(v)?, content(v)?),
            "grid-template-columns" => s.layout.grid_template_columns = template(v, &env),
            "grid-template-rows" => s.layout.grid_template_rows = template(v, &env),
            "grid-auto-rows" => s.layout.grid_auto_rows = tracks(v, &env),
            "grid-auto-columns" => s.layout.grid_auto_columns = tracks(v, &env),
            "grid-auto-flow" => {
                s.layout.grid_auto_flow = match (v.contains("column"), v.contains("dense")) {
                    (false, false) => GridAutoFlow::Row,
                    (true, false) => GridAutoFlow::Column,
                    (false, true) => GridAutoFlow::RowDense,
                    (true, true) => GridAutoFlow::ColumnDense,
                }
            }
            "grid-column" => s.layout.grid_column = placement(v),
            "grid-row" => s.layout.grid_row = placement(v),
            "grid-column-start" => s.layout.grid_column.start = placement(v).start,
            "grid-row-start" => s.layout.grid_row.start = placement(v).start,

            // ---- paint
            "background-color" => s.background = color(v, &env)?,
            "background-image" => s.images = split_top(v, ',').filter_map(|g| Gradient::parse(g, &env)).collect(),
            "background" => {
                (s.background, s.images) = (Color::CLEAR, Vec::new());
                for part in split_top(v, ',') {
                    match Gradient::parse(part, &env) {
                        Some(g) => s.images.push(g),
                        None if part == "none" => {}
                        None => s.background = color(part, &env)?,
                    }
                }
            }
            "border-radius" => s.radius = sides(v, |w| length(w, &env).map(|l| Len { px: l.px.min(FULL), ..l }))?,
            "border-top-left-radius" => s.radius[0] = length(v, &env)?,
            "border-top-right-radius" => s.radius[1] = length(v, &env)?,
            "border-bottom-right-radius" => s.radius[2] = length(v, &env)?,
            "border-bottom-left-radius" => s.radius[3] = length(v, &env)?,
            "corner-shape" => s.squircle = v.starts_with("superellipse"),
            "border" => {
                let (mut width, mut c) = (0.0, None);
                for w in words(v) {
                    match length(w, &env) {
                        Some(l) => width = l.px,
                        None if w == "dashed" => s.dashed = true,
                        None if w == "solid" || w == "none" => {}
                        None => c = Some(color(w, &env)?),
                    }
                }
                s.border.iter_mut().for_each(|b| b.width = width);
                self.border_color = [c; 4];
            }
            "border-width" => {
                let w = length(v, &env)?.px;
                s.border.iter_mut().for_each(|b| b.width = w);
            }
            "border-top-width" => s.border[0].width = length(v, &env)?.px,
            "border-right-width" => s.border[1].width = length(v, &env)?.px,
            "border-bottom-width" => s.border[2].width = length(v, &env)?.px,
            "border-left-width" => s.border[3].width = length(v, &env)?.px,
            "border-inline-width" => (s.border[1].width, s.border[3].width) = (length(v, &env)?.px, length(v, &env)?.px),
            "border-color" => self.border_color = [Some(color(v, &env)?); 4],
            "border-top-color" => self.border_color[0] = Some(color(v, &env)?),
            "border-right-color" => self.border_color[1] = Some(color(v, &env)?),
            "border-bottom-color" => self.border_color[2] = Some(color(v, &env)?),
            "border-left-color" => self.border_color[3] = Some(color(v, &env)?),
            "border-inline-color" => (self.border_color[1], self.border_color[3]) = (Some(color(v, &env)?), Some(color(v, &env)?)),
            "border-style" => s.dashed = v == "dashed",
            "box-shadow" => s.shadows = shadows(v, &env),
            "outline" => {
                self.outline.3 = v != "none";
                for w in words(v) {
                    match length(w, &env) {
                        Some(l) => self.outline.0 = l.px,
                        None => self.outline.2 = color(w, &env).or(self.outline.2),
                    }
                }
            }
            "outline-width" => self.outline.0 = length(v, &env)?.px,
            "outline-offset" => self.outline.1 = length(v, &env)?.px,
            "outline-color" => self.outline.2 = Some(color(v, &env)?),
            "outline-style" => self.outline.3 = v != "none",
            "opacity" => s.opacity = number(v)?.clamp(0.0, 1.0),
            "filter" => s.filter = Filter::parse(v, &env),
            "backdrop-filter" => s.backdrop = Filter::parse(v, &env),
            "mask-image" | "-webkit-mask-image" => s.mask = Gradient::parse(v, &env),
            "mix-blend-mode" => s.screen_blend = v == "screen",
            "transform" => s.transform.apply(v, &env),
            "translate" => {
                let mut w = words(v);
                s.transform.x = length(w.next()?, &env)?;
                s.transform.y = w.next().and_then(|y| length(y, &env)).unwrap_or_default();
            }
            "scale" => {
                let mut w = words(v);
                let x = number(w.next()?)?;
                (s.transform.sx, s.transform.sy) = (x, w.next().and_then(number).unwrap_or(x));
            }
            "rotate" => s.transform.rotate = super::value::degrees(v)?,
            "transform-origin" => {
                let half = Len { pct: 0.5, px: 0.0 };
                let (mut x, mut y, mut n) = (half, half, 0);
                for w in words(v) {
                    match w {
                        "left" => x = Len::ZERO,
                        "right" => x = Len { pct: 1.0, px: 0.0 },
                        "top" => y = Len::ZERO,
                        "bottom" => y = Len { pct: 1.0, px: 0.0 },
                        "center" => {}
                        w => *(if n == 0 { &mut x } else { &mut y }) = length(w, &env)?,
                    }
                    n += 1;
                }
                s.origin = (x, y);
            }
            "transition-property" => self.transition.0 = Some(v.to_string()),
            "transition-duration" => self.transition.1 = seconds(v),
            "transition-delay" => self.transition.2 = seconds(v)?,
            "transition-timing-function" => self.transition.3 = curve(v)?,
            "transition" => {
                if v == "none" {
                    self.transition.0 = None;
                    return Some(());
                }
                let mut names = Vec::new();
                for part in split_top(v, ',') {
                    let mut times = 0;
                    for w in words(part) {
                        if let Some(t) = seconds(w) {
                            if times == 0 {
                                self.transition.1 = Some(t)
                            } else {
                                self.transition.2 = t
                            }
                            times += 1;
                        } else if let Some(c) = curve(w) {
                            self.transition.3 = c;
                        } else {
                            names.push(w);
                        }
                    }
                }
                self.transition.0 = Some(names.join(","));
            }
            "animation" => {
                let mut a = Animation { frames: Keyframes::Spin, secs: 0.0, delay: 0.0, ease: Curve(0.25, 0.1, 0.25, 1.0) };
                let (mut found, mut times) = (false, 0);
                for w in words(v) {
                    if let Some(t) = seconds(w) {
                        if times == 0 {
                            a.secs = t
                        } else {
                            a.delay = t
                        }
                        times += 1;
                    } else if let Some(c) = curve(w) {
                        a.ease = c;
                    } else if w != "infinite" {
                        found = true;
                        a.frames = match w {
                            "spin" => Keyframes::Spin,
                            "ping" => Keyframes::Ping,
                            "pulse" => Keyframes::Pulse,
                            "bounce" => Keyframes::Bounce,
                            "notch-marquee" => Keyframes::Marquee,
                            "airdrop-pulse" => Keyframes::AirdropPulse,
                            "airdrop-shimmer" => Keyframes::AirdropShimmer,
                            _ => return None,
                        };
                    }
                }
                s.animation = (found && a.secs > 0.0).then_some(a);
            }
            "animation-delay" => {
                if let Some(a) = &mut s.animation {
                    a.delay = seconds(v)?;
                }
            }
            "object-fit" => {
                s.fit = match v {
                    "cover" => Fit::Cover,
                    "contain" => Fit::Contain,
                    _ => Fit::Fill,
                }
            }
            "fill" => s.fill = color(v, &env),
            "caret-color" => s.caret = color(v, &env),
            "isolation" => s.apart = v == "isolate",
            "will-change" => s.apart = ["transform", "opacity", "filter"].iter().any(|p| v.contains(p)),
            // Hints and features with nothing to do here: user-select, touch-action…
            _ => {}
        }
        Some(())
    }

    fn finish(self) -> Style {
        let mut s = self.style;
        let l = |w: f32| LengthPercentage::length(w);
        s.layout.border = Rect { top: l(s.border[0].width), right: l(s.border[1].width), bottom: l(s.border[2].width), left: l(s.border[3].width) };
        for (b, c) in s.border.iter_mut().zip(self.border_color) {
            b.color = c.unwrap_or(self.text.color);
        }
        let (width, offset, c, drawn) = self.outline;
        s.outline = (drawn && width > 0.0).then_some(Outline { width, offset, color: c.unwrap_or(self.text.color) });
        let line = self.decoration.2.unwrap_or(self.text.color);
        s.underline = self.decoration.0.then_some(line);
        s.strike = self.decoration.1.then_some(line);
        if let (Some(names), Some(secs)) = (&self.transition.0, self.transition.1) {
            s.transition = (secs > 0.0).then(|| Transition { secs, delay: self.transition.2, ease: self.transition.3, ..covers(names) });
        }
        s.text = if self.text == **self.parent { self.parent.clone() } else { Rc::new(self.text) };
        s
    }
}

fn overflow(v: &str) -> Overflow {
    match v {
        "visible" => Overflow::Visible,
        "clip" => Overflow::Clip,
        _ => Overflow::Hidden,
    }
}

fn items(v: &str) -> Option<AlignItems> {
    Some(match v {
        "center" => AlignItems::CENTER,
        "start" => AlignItems::START,
        "end" => AlignItems::END,
        "flex-start" => AlignItems::FLEX_START,
        "flex-end" => AlignItems::FLEX_END,
        "baseline" => AlignItems::BASELINE,
        "stretch" | "normal" => AlignItems::STRETCH,
        _ => return None,
    })
}

fn content(v: &str) -> Option<AlignContent> {
    Some(match v {
        "center" => AlignContent::CENTER,
        "start" => AlignContent::START,
        "end" => AlignContent::END,
        "flex-start" => AlignContent::FLEX_START,
        "flex-end" => AlignContent::FLEX_END,
        "space-between" => AlignContent::SPACE_BETWEEN,
        "space-around" => AlignContent::SPACE_AROUND,
        "space-evenly" => AlignContent::SPACE_EVENLY,
        "stretch" => AlignContent::STRETCH,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(class: &str, inline: &str) -> Style {
        with(class, inline, "", false)
    }
    fn with(class: &str, inline: &str, outer: &str, hover: bool) -> Style {
        let parent = Rc::new(Text::default());
        let root = Vars::root();
        compute(&Input { class, inline, outer, followed: true, tag: "", parent: &parent, root: &root, viewport: (1920.0, 640.0), is: &|c| c == "hover" && hover })
    }

    #[test]
    fn the_table_is_sorted() {
        assert!(CLASSES.windows(2).all(|w| (w[0].0, w[0].1) <= (w[1].0, w[1].1)));
        assert!(INITIAL.windows(2).all(|w| w[0].0 < w[1].0));
    }

    #[test]
    fn type_utilities() {
        let s = style("t-caption", "");
        assert_eq!((s.text.size, s.text.weight), (11.0, 500.0));
        assert!((s.text.tracking - 0.044).abs() < 1e-5);
        assert!((s.text.color.a - 0.65).abs() < 0.01);
        assert_eq!(style("text-[13px] font-semibold leading-none", "").text.line_height(0.0), 13.0);
        let (one, two) = (style("truncate", ""), style("truncate text-balance", ""));
        assert_eq!([(one.text.wrap, one.text.lines), (two.text.wrap, two.text.lines)], [(Wrap::NoWrap, Lines::Full), (Wrap::Normal, Lines::Even)]);
        assert_eq!((style("line-clamp-2", "").line_clamp, style("block line-clamp-2", "").line_clamp), (Some(2), None));
    }

    #[test]
    fn boxes_and_variables() {
        let s = style("absolute inset-x-0 h-[calc(var(--dock-btn,24px)_+_8px)] px-2 rounded-card squircle", "--dock-btn: 30px; width: 63px");
        assert_eq!(s.layout.size.height, Dimension::length(38.0));
        assert_eq!(s.layout.size.width, Dimension::length(63.0));
        assert_eq!(s.radius[2], Len::px(20.0));
        assert!(s.squircle);
        assert_eq!(s.layout.position, Position::Absolute);
        assert_eq!(s.layout.padding.left, LengthPercentage::length(8.0));
    }

    #[test]
    fn shadows_and_rings_compose() {
        let s = style("ring-1 ring-white/20 shadow-[0_2px_5px_rgba(0,0,0,0.4)]", "");
        let known = known("shadow-[0_2px_5px_rgba(0,0,0,0.4)]");
        assert_eq!(s.shadows.len(), 1 + known as usize);
        assert_eq!(s.shadows[0].spread, 1.0);
        assert!((s.shadows[0].color.a - 0.2).abs() < 0.01);
    }

    #[test]
    fn states_and_parents() {
        assert_eq!(with("hover:bg-white/10", "", "", false).background, Color::CLEAR);
        assert!((with("hover:bg-white/10", "", "", true).background.a - 0.1).abs() < 0.003);
        // An unlayered rule beats a utility, as it does in the browser.
        assert_eq!(with("absolute", "", "frost", false).layout.position, Position::Relative);
        assert_eq!(with("", "", "space-y-2", false).layout.margin.bottom, LengthPercentageAuto::length(8.0));
    }

    #[test]
    fn gradients_from_utilities() {
        let s = style("bg-gradient-to-b from-[#0A84FF] to-[#0a84ff]", "");
        if known("bg-gradient-to-b") {
            assert_eq!(s.images.len(), 1);
        }
        assert_eq!(style("", "background: linear-gradient(180deg, #1a5fa8, #2a74bc)").images.len(), 1);
    }
}
