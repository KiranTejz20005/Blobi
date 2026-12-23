//! What a view returns: a description of elements, in the shape React's JSX has. Class strings are
//! the web app's own.
use super::input::Ev;
use super::motion::{LayoutMove, MotionProps, Mv, Pose, Prop, Trans};
use crate::geom::Rect;
use crate::gfx::{Canvas, Image};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub type Str = Cow<'static, str>;

/// Tells siblings apart when they come, go or change places.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Str(Rc<str>),
    Num(i64),
}

macro_rules! key_from {
    ($($t:ty),+) => { $(impl From<$t> for Key { fn from(v: $t) -> Key { Key::Num(v as i64) } })+ };
}
key_from!(i32, u32, i64, u64, usize, u8, bool);
impl From<&str> for Key {
    fn from(v: &str) -> Key {
        Key::Str(v.into())
    }
}
impl From<&String> for Key {
    fn from(v: &String) -> Key {
        Key::Str(v.as_str().into())
    }
}
impl From<String> for Key {
    fn from(v: String) -> Key {
        Key::Str(v.into())
    }
}

/// How a `presence` group treats children on their way out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Leave {
    /// They keep their place until gone.
    #[default]
    Sync,
    /// The next child waits for them.
    Wait,
    /// They step out of the layout at once and fade where they were.
    Pop,
}

/// Draws into a box: the canvas, the box, and seconds since the element appeared.
pub type Draw = Rc<dyn Fn(&mut Canvas, Rect, f32)>;

pub(crate) enum Kind {
    /// Holds a place among siblings and shows nothing.
    Nothing,
    Box,
    Text(Rc<str>),
    /// Children only: no box of its own.
    Group,
    Presence {
        leave: Leave,
        skip_first: bool,
    },
    Svg,
    /// Something inside an `Svg`.
    Shape,
    /// SVG source, drawn as it is.
    Markup(Str),
    Image(Option<Rc<Image>>),
    /// `true` when it changes by itself every frame.
    Canvas(Draw, bool),
    Field(Box<Field>),
}

/// A text box.
#[derive(Clone, Default)]
pub struct Field {
    pub value: String,
    pub placeholder: Str,
    pub multiline: bool,
    pub password: bool,
    pub max: Option<usize>,
    /// Grows with its text (`field-sizing: content`).
    pub grows: bool,
    pub rows: u32,
    pub change: Option<Rc<dyn Fn(String)>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    Click,
    /// Before any child sees the click.
    ClickCapture,
    Double,
    Down,
    Move,
    Up,
    Enter,
    Leave,
    Wheel,
    /// What it holds was scrolled.
    Scroll,
    Menu,
    Key,
    Focus,
    Blur,
    /// Files held over it, and dropped on it.
    DragOver,
    DragLeave,
    Drop,
}

pub type Handler = Rc<dyn Fn(&mut Ev)>;

#[derive(Default)]
pub(crate) struct Extra {
    pub attrs: Vec<(&'static str, Rc<str>)>,
    pub label: Option<Str>,
    pub title: Option<Str>,
    pub disabled: bool,
    pub pressed: bool,
    pub focusable: Option<bool>,
    pub autofocus: bool,
    pub handle: Option<Handle>,
    pub part: Option<Part>,
    pub whole_pixels: bool,
}

/// What a surface means to the pointer, in a window that is mostly not there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    /// It takes the pointer; clicks beside it are for the windows behind.
    pub hit: bool,
    /// Being near it counts as being on the notch still.
    pub stay: bool,
}

/// One element, or a stand-in for some.
pub struct Node {
    pub(crate) kind: Kind,
    /// Declarations the tag brings.
    pub(crate) tag: &'static str,
    pub(crate) key: Option<Key>,
    pub(crate) class: Str,
    pub(crate) css: String,
    pub(crate) kids: Vec<Node>,
    pub(crate) motion: Option<Box<MotionProps>>,
    pub(crate) on: Vec<(On, Handler)>,
    pub(crate) extra: Option<Box<Extra>>,
}

/// Points at an element once it is on screen: where it is, and what can be asked of it.
#[derive(Clone, Default)]
pub struct Handle(pub(crate) Rc<HandleInner>);

#[derive(Default)]
pub(crate) struct HandleInner {
    /// In window pixels, after scrolling; None while it is not shown.
    pub rect: Cell<Option<Rect>>,
    /// Its place in the layout: before scrolling and transforms.
    pub laid: Cell<Option<Rect>>,
    /// The size of what it holds, which may be larger than itself.
    pub content: Cell<(f32, f32)>,
    pub scroll: Cell<(f32, f32)>,
    pub around: Cell<Option<Around>>,
    /// Someone read where it is while building the view, so a change means building it again.
    pub watched: Cell<bool>,
    /// The same for how large it, or its content, is.
    pub measured: Cell<bool>,
    pub asks: RefCell<Vec<Ask>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ask {
    Focus,
    Blur,
    /// Bring this offset to the top left; `true` to glide.
    Scroll(f32, f32, bool),
    ScrollToEnd,
    /// Move what it is in on by this much.
    ScrollAround(f32),
    SelectAll,
    /// The first thing in it that Tab would stop at.
    FocusFirst,
}

/// What an element is scrolled up and down by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Around {
    /// Its box in the window.
    pub rect: Rect,
    /// How far down it is, and could be.
    pub scroll: f32,
    pub most: f32,
}

impl PartialEq for Handle {
    fn eq(&self, o: &Handle) -> bool {
        Rc::ptr_eq(&self.0, &o.0)
    }
}

impl Handle {
    /// Its box in the window. Reading it while building a view builds the view again when it changes.
    pub fn rect(&self) -> Option<Rect> {
        self.0.watched.set(true);
        self.0.rect.get()
    }
    /// Its box, from an event handler: no subscription.
    pub fn peek(&self) -> Option<Rect> {
        self.0.rect.get()
    }
    /// The width and height its content wants.
    pub fn content(&self) -> (f32, f32) {
        self.0.measured.set(true);
        self.0.content.get()
    }
    /// Its own width and height in the layout: unlike `rect`, not what it is scaled to on screen.
    /// Reading them builds the view again when they change, but not when it only moves.
    pub fn size(&self) -> (f32, f32) {
        self.0.measured.set(true);
        self.0.laid.get().map_or((0.0, 0.0), |r| (r.w, r.h))
    }
    /// Its box in the layout, before scrolling and transforms: compare it with that of what it sits
    /// in for `offsetLeft` and the like. No subscription.
    pub fn laid(&self) -> Option<Rect> {
        self.0.laid.get()
    }
    pub fn scroll(&self) -> (f32, f32) {
        self.0.scroll.get()
    }
    pub fn focus(&self) {
        self.ask(Ask::Focus);
    }
    /// Puts the keyboard on the first thing in it that takes it.
    pub fn focus_first(&self) {
        self.ask(Ask::FocusFirst);
    }
    pub fn blur(&self) {
        self.ask(Ask::Blur);
    }
    pub fn select_all(&self) {
        self.ask(Ask::SelectAll);
    }
    pub fn scroll_to(&self, x: f32, y: f32, glide: bool) {
        self.ask(Ask::Scroll(x, y, glide));
    }
    pub fn scroll_to_end(&self) {
        self.ask(Ask::ScrollToEnd);
    }
    /// What scrolls it up and down, if anything does. No subscription.
    pub fn around(&self) -> Option<Around> {
        self.0.around.get()
    }
    pub fn scroll_around(&self, dy: f32) {
        self.ask(Ask::ScrollAround(dy));
    }
    fn ask(&self, a: Ask) {
        self.0.asks.borrow_mut().push(a);
    }
}

fn node(kind: Kind, tag: &'static str, class: impl Into<Str>) -> Node {
    Node { kind, tag, key: None, class: class.into(), css: String::new(), kids: Vec::new(), motion: None, on: Vec::new(), extra: None }
}

macro_rules! tags {
    ($($name:ident $css:literal),+ $(,)?) => {
        $(pub fn $name(class: impl Into<Str>) -> Node {
            node(Kind::Box, $css, class)
        })+
    };
}
tags! {
    div "",
    p "",
    h1 "",
    h2 "",
    h3 "",
    h4 "",
    ul "",
    li "",
    form "",
    aside "",
    header "",
    main_ "",
    section "",
    pre "font-family:mono;white-space:pre",
    label "display:inline",
    span "display:inline",
    code "display:inline;font-family:mono",
    strong "display:inline;font-weight:700",
    em "display:inline;font-style:italic",
}

/// A button: its text is centred, it takes the keyboard, and Enter or Space presses it.
pub fn button(class: impl Into<Str>) -> Node {
    let mut n = node(Kind::Box, "display:inline-block;text-align:center;letter-spacing:inherit;cursor:default", class);
    n.extra().focusable = Some(true);
    n
}

pub fn text(s: impl Into<Rc<str>>) -> Node {
    node(Kind::Text(s.into()), "", "")
}
/// `<br>`
pub fn br() -> Node {
    text("\u{2028}")
}
pub fn nothing() -> Node {
    node(Kind::Nothing, "", "")
}
/// Several elements where one is expected.
pub fn group() -> Node {
    node(Kind::Group, "", "")
}
/// Lets its children animate out. They need keys.
pub fn presence(leave: Leave) -> Node {
    node(Kind::Presence { leave, skip_first: false }, "", "")
}

/// An `<svg>`; give it a `viewBox` with `view`.
pub fn svg(class: impl Into<Str>) -> Node {
    // A browser cuts a drawing at its box unless told otherwise.
    node(Kind::Svg, "overflow:clip", class)
}
/// What goes inside an `<svg>`.
pub mod shape {
    use super::{node, Kind, Node};
    macro_rules! shapes {
        ($($name:ident $tag:literal),+ $(,)?) => {
            $(pub fn $name() -> Node {
                node(Kind::Shape, $tag, "")
            })+
        };
    }
    shapes!(
        g "g", path "path", circle "circle", ellipse "ellipse", rect "rect", line "line", polyline "polyline", polygon "polygon", text "text",
        linear_gradient "linearGradient", radial_gradient "radialGradient", stop "stop", clip_path "clipPath",
    );
}

/// SVG source at a size, taking its colour from the text around it.
pub fn markup(source: impl Into<Str>, width: f32, height: f32) -> Node {
    node(Kind::Markup(source.into()), "", "").css(format!("width:{width}px;height:{height}px"))
}

/// A Lucide icon by its React name.
pub fn icon(name: &str, size: f32) -> Node {
    icon_stroke(name, size, 2.0)
}
pub fn icon_stroke(name: &str, size: f32, stroke: f32) -> Node {
    let body = crate::icons::lucide(name).unwrap_or_else(|| {
        debug_assert!(false, "no icon called {name}");
        ""
    });
    let mut n = node(Kind::Markup(Cow::Borrowed(body)), "", "").css(format!("width:{size}px;height:{size}px"));
    n.set_attr("viewBox", "0 0 24 24".into());
    n.set_attr("fill", "none".into());
    n.set_attr("stroke", "currentColor".into());
    n.set_attr("stroke-width", stroke.to_string().into());
    n.set_attr("stroke-linecap", "round".into());
    n.set_attr("stroke-linejoin", "round".into());
    n
}

pub fn img(image: Option<Rc<Image>>, class: impl Into<Str>) -> Node {
    node(Kind::Image(image), "max-width:100%", class)
}
/// Paints itself. `live` when every frame is different.
pub fn canvas(class: impl Into<Str>, live: bool, draw: impl Fn(&mut Canvas, Rect, f32) + 'static) -> Node {
    node(Kind::Canvas(Rc::new(draw), live), "", class)
}

/// A one-line text box.
pub fn input(value: impl Into<String>, class: impl Into<Str>) -> Node {
    let mut n = node(Kind::Field(Box::new(Field { value: value.into(), ..Default::default() })), "display:inline-block;cursor:text;overflow:hidden", class);
    n.extra().focusable = Some(true);
    n
}
/// A text box of several lines.
pub fn textarea(value: impl Into<String>, rows: u32, class: impl Into<Str>) -> Node {
    let mut n =
        node(Kind::Field(Box::new(Field { value: value.into(), multiline: true, rows, ..Default::default() })), "display:inline-block;cursor:text;white-space:pre-wrap;overflow-wrap:break-word;overflow:auto", class);
    n.extra().focusable = Some(true);
    n
}

/// Anything that can sit inside an element.
pub trait IntoNodes {
    fn add_to(self, kids: &mut Vec<Node>);
}
impl IntoNodes for Node {
    fn add_to(self, kids: &mut Vec<Node>) {
        kids.push(self);
    }
}
impl<T: IntoNodes> IntoNodes for Option<T> {
    /// None keeps its place, so the siblings after it stay themselves.
    fn add_to(self, kids: &mut Vec<Node>) {
        match self {
            Some(n) => n.add_to(kids),
            None => kids.push(nothing()),
        }
    }
}
impl IntoNodes for Vec<Node> {
    /// A list is one place among its siblings, however long it is.
    fn add_to(self, kids: &mut Vec<Node>) {
        let mut g = group();
        g.kids = self;
        kids.push(g);
    }
}
impl IntoNodes for &str {
    fn add_to(self, kids: &mut Vec<Node>) {
        kids.push(text(self));
    }
}
impl IntoNodes for &String {
    fn add_to(self, kids: &mut Vec<Node>) {
        kids.push(text(self.as_str()));
    }
}
impl IntoNodes for String {
    fn add_to(self, kids: &mut Vec<Node>) {
        kids.push(text(self));
    }
}

macro_rules! handlers {
    ($($(#[$doc:meta])* $name:ident $on:ident),+ $(,)?) => {
        $($(#[$doc])* pub fn $name(mut self, f: impl Fn(&mut Ev) + 'static) -> Node {
            self.on.push((On::$on, Rc::new(f)));
            self
        })+
    };
}

impl Node {
    fn extra(&mut self) -> &mut Extra {
        self.extra.get_or_insert_with(Default::default)
    }
    /// Glass that begins on a whole pixel, with what is in it placed from there. Chrome does so with the glass of a
    /// companion on the desktop, but not with that of the settings or of an agent's chat.
    pub fn whole_pixels(mut self) -> Node {
        self.extra().whole_pixels = true;
        self
    }
    fn moves(&mut self) -> &mut MotionProps {
        self.motion.get_or_insert_with(Default::default)
    }
    fn set_attr(&mut self, name: &'static str, value: Rc<str>) {
        let attrs = &mut self.extra().attrs;
        match attrs.iter_mut().find(|(n, _)| *n == name) {
            Some((_, v)) => *v = value,
            None => attrs.push((name, value)),
        }
    }
    pub(crate) fn field(&mut self) -> Option<&mut Field> {
        match &mut self.kind {
            Kind::Field(f) => Some(f),
            _ => None,
        }
    }

    // ---- content
    pub fn child(mut self, c: impl IntoNodes) -> Node {
        c.add_to(&mut self.kids);
        self
    }
    /// A list, usually with keys.
    pub fn children(self, list: impl IntoIterator<Item = Node>) -> Node {
        self.child(list.into_iter().collect::<Vec<_>>())
    }
    pub fn key(mut self, k: impl Into<Key>) -> Node {
        self.key = Some(k.into());
        self
    }

    // ---- looks
    /// More classes, after the ones it has.
    pub fn class(mut self, c: impl AsRef<str>) -> Node {
        let c = c.as_ref();
        if !c.is_empty() {
            self.class = if self.class.is_empty() { Cow::Owned(c.to_string()) } else { Cow::Owned(format!("{} {c}", self.class)) };
        }
        self
    }
    pub fn class_if(self, on: bool, c: &str) -> Node {
        if on {
            self.class(c)
        } else {
            self
        }
    }
    /// Inline declarations, as a `style` attribute has them. Later ones win.
    pub fn css(mut self, css: impl AsRef<str>) -> Node {
        let css = css.as_ref();
        if !css.is_empty() {
            if !self.css.is_empty() {
                self.css.push(';');
            }
            self.css.push_str(css);
        }
        self
    }

    // ---- SVG
    pub fn attr(mut self, name: &'static str, value: impl ToString) -> Node {
        self.set_attr(name, value.to_string().into());
        self
    }
    pub fn view(self, x: f32, y: f32, w: f32, h: f32) -> Node {
        self.attr("viewBox", format!("{x} {y} {w} {h}"))
    }
    /// `width` and `height` in pixels.
    pub fn size(self, w: f32, h: f32) -> Node {
        let css = format!("width:{w}px;height:{h}px");
        let mut n = self;
        n.css = if n.css.is_empty() { css } else { format!("{css};{}", n.css) };
        n
    }

    // ---- meaning
    pub fn label(mut self, s: impl Into<Str>) -> Node {
        self.extra().label = Some(s.into());
        self
    }
    /// Shown by Windows after the pointer rests on it.
    pub fn title(mut self, s: impl Into<Str>) -> Node {
        self.extra().title = Some(s.into());
        self
    }
    pub fn disabled(mut self, on: bool) -> Node {
        self.extra().disabled = on;
        self
    }
    /// `aria-pressed`
    pub fn pressed(mut self, on: bool) -> Node {
        self.extra().pressed = on;
        self
    }
    /// Whether Tab stops here.
    pub fn focusable(mut self, on: bool) -> Node {
        self.extra().focusable = Some(on);
        self
    }
    pub fn autofocus(mut self) -> Node {
        self.extra().autofocus = true;
        self
    }
    pub fn handle(mut self, h: &Handle) -> Node {
        self.extra().handle = Some(h.clone());
        self
    }

    /// See `Part`, `Page::parts` and `Page::away`.
    pub fn part(mut self, hit: bool, stay: bool) -> Node {
        self.extra().part = Some(Part { hit, stay });
        self
    }

    // ---- text boxes
    pub fn placeholder(mut self, s: impl Into<Str>) -> Node {
        if let Some(f) = self.field() {
            f.placeholder = s.into();
        }
        self
    }
    pub fn password(mut self, on: bool) -> Node {
        if let Some(f) = self.field() {
            f.password = on;
        }
        self
    }
    pub fn max_length(mut self, n: usize) -> Node {
        if let Some(f) = self.field() {
            f.max = Some(n);
        }
        self
    }
    /// As tall as its text.
    pub fn grows(mut self) -> Node {
        if let Some(f) = self.field() {
            f.grows = true;
        }
        self
    }
    pub fn on_change(mut self, change: impl Fn(String) + 'static) -> Node {
        if let Some(f) = self.field() {
            f.change = Some(Rc::new(change));
        }
        self
    }

    // ---- events
    handlers! {
        on_click Click,
        on_click_capture ClickCapture,
        on_double Double,
        on_down Down,
        /// Also while the pointer is outside, once `Ev::capture` was asked for.
        on_move Move,
        on_up Up,
        on_enter Enter,
        on_leave Leave,
        on_wheel Wheel,
        /// What it holds was scrolled, by whatever means: `dx` and `dy` say how far it can still go.
        on_scroll Scroll,
        on_menu Menu,
        on_key Key,
        on_focus Focus,
        on_blur Blur,
        on_drag_over DragOver,
        on_drag_leave DragLeave,
        on_drop Drop,
    }
    /// Keeps clicks from reaching what is behind.
    pub fn stop_clicks(self) -> Node {
        self.on_click(|ev| ev.stop())
    }

    // ---- movement
    pub fn initial(mut self, p: Pose) -> Node {
        self.moves().initial = Some(p);
        self
    }
    /// Appears where it rests.
    pub fn no_initial(mut self) -> Node {
        self.moves().no_initial = true;
        self
    }
    pub fn animate(mut self, p: Pose) -> Node {
        self.moves().animate = Some(p);
        self
    }
    /// How it leaves. On a `presence`: how those leaving it now go, whatever they last said themselves.
    pub fn exit(mut self, p: Pose) -> Node {
        self.moves().exit = Some(p);
        self
    }
    pub fn while_hover(mut self, p: Pose) -> Node {
        self.moves().hover = Some(p);
        self
    }
    pub fn while_tap(mut self, p: Pose) -> Node {
        self.moves().tap = Some(p);
        self
    }
    pub fn transition(mut self, t: Trans) -> Node {
        self.moves().trans = t;
        self
    }
    /// Glides when its place in the layout changes.
    pub fn layout_position(mut self) -> Node {
        self.moves().layout = LayoutMove::Position;
        self
    }
    /// Glides when its place or size changes.
    pub fn layout(mut self) -> Node {
        self.moves().layout = LayoutMove::Full;
        self
    }
    /// Continues from whichever element had this name before (`layoutId`).
    pub fn shared(mut self, id: impl Into<Rc<str>>) -> Node {
        self.moves().shared = Some(id.into());
        self
    }
    /// Follows a value that moves on its own.
    pub fn bind(mut self, prop: Prop, v: &Mv) -> Node {
        self.moves().bound.push((prop, v.clone()));
        self
    }
    /// Called when a movement of this element comes to rest.
    pub fn on_rest(mut self, f: impl Fn() + 'static) -> Node {
        self.moves().done = Some(Rc::new(f));
        self
    }
    /// For `presence`: children there from the start do not animate in.
    pub fn skip_first(mut self) -> Node {
        if let Kind::Presence { skip_first, .. } = &mut self.kind {
            *skip_first = true;
        }
        self
    }
}
