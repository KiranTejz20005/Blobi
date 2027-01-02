//! One window's content: runs the view when something changed, moves what moves, and turns input
//! into events. It knows nothing of windows, so tests drive it directly.
use super::cx::{Bridge, Clock, Cx, Rt, Scope};
use super::field::Did;
use super::input::{Button, Ev, Mods};
use super::node::{Ask, Handler, Kind, Node, On, Part};
use super::paint::{thumbs, Painter};
use super::tree::{Id, Tree};
use crate::css::{Cursor, Vars};
use crate::geom::{pt, Point, Rect};
use crate::gfx::{Canvas, Gfx, Image};
use serde_json::Value;
use std::path::PathBuf;
use std::rc::Rc;

/// What the window has to do after a step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    /// What is on screen is out of date.
    pub paint: bool,
    /// Something is moving: step again at the next refresh.
    pub moving: bool,
    /// What moves only goes round and round, as a pulse does: it can do with fewer frames.
    pub looping: bool,
    /// Otherwise, step again at this time.
    pub wake: Option<f64>,
}

/// A hint to show after the pointer has rested on something.
#[derive(Clone, Debug, PartialEq)]
pub struct Tip {
    pub text: String,
    pub around: Rect,
}

type View = Box<dyn Fn(&Cx) -> Node>;

pub struct Page {
    rt: Rc<Rt>,
    scope: Rc<Scope>,
    tree: Tree,
    view: View,
    pointer: Option<Point>,
    mods: Mods,
    /// Hears every move until the button is let go.
    held: Option<Id>,
    pressed: Option<(Id, Button)>,
    /// Scroll bar being dragged: whose, which, and where it was taken hold of.
    bar: Option<(Id, usize, f32)>,
    over_bar: Option<(Id, usize)>,
    /// Text is being selected with the pointer.
    selecting: Option<Id>,
    last_down: (f64, Point, u32),
    files_over: Option<Vec<Id>>,
    active: bool,
    paint: bool,
    drawn_caret: bool,
    /// Text was drawn on the move: draw it once more where it comes to rest.
    unsettled: std::cell::Cell<bool>,
}

impl Page {
    pub fn new(gfx: Rc<Gfx>, bridge: Rc<dyn Bridge>, clock: Rc<dyn Clock>, view: impl Fn(&Cx) -> Node + 'static) -> Page {
        Page {
            rt: Rt::new(bridge, clock),
            scope: Rc::default(),
            tree: Tree::new(gfx),
            view: Box::new(view),
            pointer: None,
            mods: Mods::default(),
            held: None,
            pressed: None,
            bar: None,
            over_bar: None,
            selecting: None,
            last_down: (f64::MIN, pt(0.0, 0.0), 0),
            files_over: None,
            active: false,
            paint: true,
            drawn_caret: false,
            unsettled: Default::default(),
        }
    }

    pub fn resize(&mut self, w: f32, h: f32) {
        if self.tree.viewport != (w, h) {
            self.tree.viewport = (w, h);
            self.rt.viewport.set((w, h));
            self.rt.dirty.set(true);
            self.tree.stale = true;
        }
    }
    /// Where the window's corner is on the desktop, in window pixels (physical ones divided by the scale). Tell it
    /// whenever the window moves, before the pointer's next event: what is dragged across the desktop needs it.
    pub fn moved(&mut self, x: f32, y: f32) {
        self.rt.origin.set(Some(pt(x, y)));
    }
    /// Windows asks for less movement.
    pub fn calm(&mut self, on: bool) {
        self.rt.calm.set(on);
        self.rt.dirty.set(true);
    }
    /// The theme's colours.
    pub fn vars(&mut self, vars: Vars) {
        self.tree.set_vars(vars);
        self.rt.dirty.set(true);
    }
    pub fn reply(&mut self, ticket: u64, value: Value) {
        self.rt.reply(ticket, value);
    }
    pub fn emit(&mut self, channel: &str, value: &Value) {
        self.rt.emit(channel, value);
    }
    /// Text a view asked to be put on the clipboard. Look after each click, key and step.
    pub fn copied(&self) -> Option<String> {
        self.rt.copied.take()
    }
    /// Builds the view again at the next step.
    pub fn refresh(&mut self) {
        self.rt.dirty.set(true);
    }

    /// What time it is, for what happens before the next step. That may be long after the last one, and
    /// a movement begun by the clock of then would be over before it showed.
    pub fn clock(&mut self, now: f64) {
        self.rt.clock(now);
        self.tree.now = self.rt.now();
    }

    /// Brings everything up to `now`, in seconds.
    pub fn step(&mut self, now: f64) -> Frame {
        let moved = self.rt.advance(now);
        self.tree.now = self.rt.now();
        let (moving, lays) = self.tree.tick();
        self.tree.stale |= lays;
        self.paint |= moved || moving;
        // A build may lead to another: effects set state, and measurements come in.
        for _ in 0..5 {
            let ran = self.rt.dirty.get();
            let mut before = Vec::new();
            if ran {
                // Springs may have moved things in this frame already, which is no reason to glide.
                if std::mem::take(&mut self.tree.stale) {
                    self.tree.layout();
                }
                before = self.tree.note();
                self.rt.begin();
                let node = (self.view)(&Cx::root(&self.rt, &self.scope));
                self.tree.describe(node);
                self.paint = true;
            }
            if std::mem::take(&mut self.tree.restless) || ran || self.tree.fading {
                self.tree.fading = self.tree.restyle();
                self.paint = true;
            }
            if std::mem::take(&mut self.tree.stale) || ran {
                self.tree.layout();
                self.paint = true;
            }
            if ran {
                self.tree.glide(&before, self.rt.calm.get());
                self.scope.sweep(self.rt.pass());
            }
            if self.tree.sweep() {
                self.tree.stale = true;
                self.paint = true;
            }
            if std::mem::take(&mut self.tree.vacated) {
                self.rt.dirty.set(true);
            }
            if let Some(id) = self.tree.autofocus.take().filter(|id| self.tree.live(*id)) {
                self.focus(Some(id), false);
            }
            if self.tree.report() {
                self.rt.dirty.set(true);
            }
            if ran {
                self.rt.finish();
            }
            self.answer();
            self.scrolled();
            if !self.rt.dirty.get() && !self.tree.stale && !self.tree.restless {
                break;
            }
        }
        // What is under a still pointer may have changed.
        if self.paint {
            self.aim();
        }
        let plays = self.tree.plays();
        self.paint |= plays;
        let caret = self.caret_wake();
        if self.active && self.tree.focus.is_some_and(|f| self.tree.i(f).edit.is_some()) {
            let on = self.caret_on();
            self.paint |= on != self.drawn_caret;
            self.drawn_caret = on;
        }
        let settle = self.unsettled.take();
        self.paint |= settle;
        let again = self.rt.dirty.get() || self.tree.restless || self.tree.stale;
        let live = self.rt.live.borrow();
        // Text that scrolls is never settled: drawing it once more can wait for the next round.
        let moving = again || settle || plays || self.tree.fading || self.tree.moving() || !live.is_empty();
        let arriving = again || self.tree.fading || self.tree.arriving() || live.iter().any(|v| v.arriving());
        Frame { paint: std::mem::take(&mut self.paint), moving, looping: moving && !arriving, wake: self.rt.next_timer().into_iter().chain(caret).min_by(f64::total_cmp) }
    }

    // ---- looking in from outside: automation, the parity check, tests

    /// Every line of text on show: its words, and the box of its letters in the window, from their
    /// ascent to their descent, as a browser's `Range.getClientRects` has it.
    pub fn lines(&self) -> Vec<(String, Rect)> {
        let mut out = Vec::new();
        for id in self.tree.ids() {
            let i = self.tree.i(id);
            if !i.shown || i.paras.is_empty() || self.tree.path(id).iter().any(|up| self.tree.i(*up).opacity_at(self.tree.now) <= 0.001) {
                continue;
            }
            let m = self.tree.to_window(id);
            for p in &i.paras {
                let Some(laid) = p.shown() else { continue };
                let mut from = 0;
                for piece in &p.pieces {
                    let len = piece.text.encode_utf16().count() as u32;
                    let (up, down) = self.tree.gfx.letters(&piece.style);
                    let mut rows: Vec<Rect> = Vec::new();
                    for r in laid.letter_boxes(from, from + len) {
                        match rows.last_mut().filter(|l| (l.y - r.y).abs() < 0.5) {
                            Some(l) => *l = l.union(&r),
                            None => rows.push(r),
                        }
                    }
                    // The letters, not the padding around them.
                    if let Some(l) = rows.first_mut() {
                        (l.x, l.w) = (l.x + piece.room.0, l.w - piece.room.0);
                    }
                    if let Some(l) = rows.last_mut() {
                        l.w -= piece.room.1;
                    }
                    for r in rows {
                        let r = Rect { y: r.y + laid.baseline - up, h: up + down, ..r };
                        let at = |x: f32, y: f32| m.apply(pt(p.rect.x - i.scroll.0 + x, p.rect.y - i.scroll.1 + y));
                        let (a, b) = (at(r.x, r.y), at(r.right(), r.bottom()));
                        out.push((piece.text.to_string(), Rect { x: a.x, y: a.y, w: b.x - a.x, h: b.y - a.y }));
                    }
                    from += len;
                }
            }
        }
        out
    }

    /// The element called `name`: by its label, else a button showing exactly that, else by its tooltip.
    fn named(&self, name: &str) -> Option<Id> {
        let shown = |id: &Id| self.tree.i(*id).shown;
        let label = |id: &Id| self.tree.i(*id).node.extra.as_ref().is_some_and(|e| e.label.as_deref() == Some(name));
        self.tree
            .ids()
            .filter(shown)
            .find(label)
            .or_else(|| {
                self.tree.ids().filter(shown).find(|id| {
                    let i = self.tree.i(*id);
                    i.node.extra.as_ref().is_some_and(|e| e.focusable == Some(true)) && i.edit.is_none() && self.words_in(*id).trim() == name
                })
            })
            .or_else(|| self.tree.ids().filter(shown).find(|id| self.tree.i(*id).node.extra.as_ref().is_some_and(|e| e.title.as_deref() == Some(name))))
    }
    fn words_in(&self, id: Id) -> String {
        let mut out = String::new();
        for k in &self.tree.i(id).kids {
            match &self.tree.i(*k).node.kind {
                Kind::Text(t) => out.push_str(t),
                _ => out.push_str(&self.words_in(*k)),
            }
        }
        out
    }
    /// Where the element called `name` is in the window.
    pub fn find(&self, name: &str) -> Option<Rect> {
        self.named(name).map(|id| self.tree.visible(id))
    }
    /// Clicks the element called `name`, wherever the pointer is. False when there is none.
    pub fn press(&mut self, name: &str) -> bool {
        let Some(id) = self.named(name) else { return false };
        let at = self.tree.visible(id).center();
        let path = self.tree.path(id);
        self.click(&path, at);
        true
    }

    pub fn paint(&self, c: &mut Canvas) {
        c.gfx().unsettled.set(false);
        Painter::new(&self.tree, self.bar.map(|b| (b.0, b.1)).or(self.over_bar), self.active).page(c);
        self.unsettled.set(c.gfx().unsettled.take());
    }

    fn caret_on(&self) -> bool {
        self.tree.focus.and_then(|f| self.tree.i(f).edit.as_ref()).is_some_and(|e| (self.tree.now - e.since) % 1.0 < 0.5)
    }
    fn caret_wake(&self) -> Option<f64> {
        let e = self.tree.i(self.tree.focus?).edit.as_ref().filter(|_| self.active)?;
        let t = self.tree.now - e.since;
        Some(e.since + ((t / 0.5).floor() + 1.0) * 0.5 + 0.001)
    }

    /// Does what was asked of elements through their handles.
    fn answer(&mut self) {
        for (id, ask) in self.tree.asks() {
            match ask {
                Ask::Focus => self.focus(Some(id), false),
                Ask::Blur if self.tree.focus == Some(id) => self.focus(None, false),
                Ask::Blur => {}
                Ask::Scroll(x, y, glide) => self.tree.scroll_to(id, (x, y), glide),
                Ask::ScrollToEnd => {
                    let to = self.tree.i(id).max_scroll();
                    self.tree.scroll_to(id, to, false);
                }
                Ask::FocusFirst => {
                    if let Some(first) = self.first_stop(id) {
                        self.focus(Some(first), true);
                    }
                }
                Ask::ScrollAround(dy) => {
                    if let Some(s) = self.tree.scroller(id) {
                        let (x, y) = self.tree.i(s).scroll;
                        self.tree.scroll_to(s, (x, y + dy), false);
                        // Known at once, for whoever goes on from there before the next look around.
                        let scroll = self.tree.i(s).scroll.1;
                        if let Some(h) = self.tree.i(id).node.extra.as_ref().and_then(|e| e.handle.as_ref()) {
                            h.0.around.set(h.0.around.get().map(|a| super::node::Around { scroll, ..a }));
                        }
                    }
                }
                Ask::SelectAll => {
                    if let Some(e) = &mut self.tree.m(id).edit {
                        e.select_all();
                    }
                }
            }
            self.paint = true;
        }
    }

    // ---- telling elements

    fn scrolled(&mut self) {
        for id in self.tree.ids().collect::<Vec<_>>() {
            let i = self.tree.m(id);
            if i.scroll == i.scroll_told {
                continue;
            }
            i.scroll_told = i.scroll;
            let most = i.max_scroll();
            let mut ev = Ev { dx: most.0 - i.scroll.0, dy: most.1 - i.scroll.1, ..Default::default() };
            self.tell(id, On::Scroll, true, &mut ev);
        }
    }

    fn handlers(&self, id: Id, on: On) -> Vec<Handler> {
        self.tree.i(id).node.on.iter().filter(|h| h.0 == on).map(|h| h.1.clone()).collect()
    }
    fn tell(&mut self, id: Id, on: On, target: bool, ev: &mut Ev) {
        let list = self.handlers(id, on);
        if list.is_empty() {
            return;
        }
        ev.rect = self.tree.visible(id);
        ev.target_is_self = target;
        for f in list {
            f(ev);
        }
        if std::mem::take(&mut ev.captured) {
            self.held = Some(id);
        }
    }
    /// From the innermost outwards, until someone stops it.
    fn bubble(&mut self, path: &[Id], on: On, ev: &mut Ev) {
        for (n, &id) in path.iter().enumerate() {
            if ev.stopped {
                break;
            }
            if self.tree.live(id) {
                self.tell(id, on, n == 0, ev);
            }
        }
    }
    fn event(&self, at: Point) -> Ev {
        let on_field = self.tree.over.first().is_some_and(|id| self.tree.live(*id) && self.tree.i(*id).edit.is_some());
        Ev { x: at.x, y: at.y, mods: self.mods, on_field, ..Default::default() }
    }

    // ---- pointer

    fn under(&self, at: Point) -> Vec<Id> {
        Painter::new(&self.tree, None, false).hit(at).map_or(Vec::new(), |id| self.tree.path(id))
    }
    /// Whether anything is at this point; clicks elsewhere are for the windows behind.
    pub fn solid(&self, x: f32, y: f32) -> bool {
        Painter::new(&self.tree, None, false).hit(pt(x, y)).is_some_and(|id| id != self.tree.root)
    }

    /// The surfaces marked as parts, where they are now. Those on their way out are left out.
    pub fn parts(&self) -> Vec<(Rect, Part)> {
        let part = |id: Id| Some((self.tree.visible(id), self.tree.i(id).node.extra.as_ref()?.part?));
        self.tree.ids().filter(|id| self.tree.i(*id).shown && !self.leaving(*id)).filter_map(part).collect()
    }
    /// Where there is something to press or type in, for a window that is dragged by the rest.
    pub fn stops(&self) -> Vec<Rect> {
        let stop = |id: &Id| {
            let i = self.tree.i(*id);
            i.shown && (self.tree.takes_focus(*id) || i.node.on.iter().any(|h| matches!(h.0, On::Click | On::Down)))
        };
        self.tree.ids().filter(stop).map(|id| self.tree.visible(id)).collect()
    }
    fn leaving(&self, id: Id) -> bool {
        self.tree.path(id).iter().any(|id| self.tree.i(*id).leaving)
    }
    /// How far a point is from the nearest part that keeps the pointer's company; infinite with none.
    pub fn away(&self, x: f32, y: f32) -> f32 {
        self.parts().iter().filter(|p| p.1.stay).map(|p| p.0.distance(pt(x, y))).fold(f32::INFINITY, f32::min)
    }

    /// Whether anything on show draws the pictures sent under this name, so they are worth making.
    pub fn watching(&self, film: &str) -> bool {
        self.rt.watching(film)
    }
    /// The next picture of a film and its place in the window; None when it stops.
    pub fn project(&mut self, film: &'static str, frame: Option<(Rc<Image>, Rect)>) {
        self.rt.project(film, frame);
        self.paint = true;
    }

    /// Works out what the pointer is on, and tells those it came to and went from.
    fn aim(&mut self) {
        let path = match self.pointer {
            Some(p) if self.held.is_none() => self.under(p),
            Some(_) => return,
            None => Vec::new(),
        };
        if path == self.tree.over {
            return;
        }
        let old = std::mem::replace(&mut self.tree.over, path.clone());
        let at = self.pointer.unwrap_or_default();
        let mut changed = Vec::new();
        for &id in old.iter().filter(|id| !path.contains(id)) {
            if self.tree.live(id) {
                let mut ev = self.event(at);
                self.tell(id, On::Leave, true, &mut ev);
                changed.push(id);
            }
        }
        for &id in path.iter().rev().filter(|id| !old.contains(id)) {
            if self.tree.live(id) {
                let mut ev = self.event(at);
                self.tell(id, On::Enter, true, &mut ev);
                changed.push(id);
            }
        }
        self.tree.aim(&changed);
        self.tree.restless = true;
    }

    /// The pointer moved in the window, or left it (None).
    pub fn pointer(&mut self, at: Option<Point>, mods: Mods) {
        self.mods = mods;
        self.pointer = at;
        self.rt.pointed(at);
        let Some(p) = at else {
            self.over_bar = None;
            return self.aim();
        };
        if let Some((id, n, grip)) = self.bar.filter(|b| self.tree.live(b.0)) {
            return self.drag_bar(id, n, grip, p);
        }
        self.aim();
        if let Some(id) = self.selecting.filter(|id| self.tree.live(*id)) {
            self.point_text(id, p, true);
        }
        let bar = self.bar_at(p);
        if bar.map(|b| (b.0, b.1)) != self.over_bar {
            self.over_bar = bar.map(|b| (b.0, b.1));
            self.paint = true;
        }
        let path = match self.held.filter(|id| self.tree.live(*id)) {
            Some(id) => self.tree.path(id),
            None => self.tree.over.clone(),
        };
        let mut ev = self.event(p);
        self.bubble(&path, On::Move, &mut ev);
    }

    /// The scroll bar at a point: whose, which way, and where on the thumb.
    fn bar_at(&self, p: Point) -> Option<(Id, usize, f32)> {
        self.tree.over.iter().find_map(|&id| {
            let m = self.tree.to_window(id).invert()?;
            let q = m.apply(p);
            thumbs(&self.tree, id).into_iter().enumerate().find_map(|(n, t)| {
                let t = t?;
                t.contains(q).then_some((id, n, if n == 0 { q.x - t.x } else { q.y - t.y }))
            })
        })
    }
    fn drag_bar(&mut self, id: Id, n: usize, grip: f32, p: Point) {
        let Some(m) = self.tree.to_window(id).invert() else { return };
        let q = m.apply(p);
        let Some(t) = thumbs(&self.tree, id)[n] else { return };
        let i = self.tree.m(id);
        let ((l, top), (w, h), most) = (i.edge(), i.client(), i.max_scroll());
        let end = i.cur.bars.arrow();
        i.scroll_to = None;
        if n == 0 {
            i.scroll.0 = ((q.x - grip - l - end) / (w - 2.0 * end - t.w).max(1.0) * most.0).clamp(0.0, most.0);
        } else {
            i.scroll.1 = ((q.y - grip - top - end) / (h - 2.0 * end - t.h).max(1.0) * most.1).clamp(0.0, most.1);
        }
        self.paint = true;
    }

    fn point_text(&mut self, id: Id, p: Point, extend: bool) {
        let Some(m) = self.tree.to_window(id).invert() else { return };
        let (q, now, gfx) = (m.apply(p), self.tree.now, self.tree.gfx.clone());
        let i = self.tree.m(id);
        if let (Kind::Field(f), Some(e)) = (&i.node.kind, &mut i.edit) {
            e.point(&gfx, f, &i.cur, (i.at.w, i.at.h), q, i.scroll.1, extend);
            e.since = now;
        }
        self.paint = true;
    }

    pub fn down(&mut self, at: Point, button: Button, mods: Mods) {
        (self.pointer, self.mods) = (Some(at), mods);
        self.aim();
        if button == Button::Left {
            if let Some(bar) = self.bar_at(at) {
                self.bar = Some(bar);
                return;
            }
        }
        let path = self.tree.over.clone();
        let Some(&first) = path.first() else { return self.pressed_anywhere(at, button) };
        self.pressed = Some((first, button));
        let near = (at.x - self.last_down.1.x).abs() < 4.0 && (at.y - self.last_down.1.y).abs() < 4.0;
        let count = if near && self.tree.now - self.last_down.0 < 0.5 { self.last_down.2 % 3 + 1 } else { 1 };
        self.last_down = (self.tree.now, at, count);
        if button == Button::Left {
            self.tree.down = path.clone();
            self.tree.aim(&path);
            self.tree.restless = true;
        }
        let mut ev = Ev { button, ..self.event(at) };
        self.bubble(&path, On::Down, &mut ev);
        self.pressed_anywhere(at, button);
        if ev.prevented || button != Button::Left {
            return;
        }
        let target = path.iter().copied().find(|id| self.tree.live(*id) && self.tree.takes_focus(*id));
        self.focus(target, false);
        if let Some(id) = target.filter(|id| self.tree.i(*id).edit.is_some()) {
            self.point_text(id, at, mods.shift);
            if let Some(e) = &mut self.tree.m(id).edit {
                match count {
                    2 => e.pick_word(),
                    3 => e.select_all(),
                    _ => self.selecting = Some(id),
                }
            }
        }
    }

    fn pressed_anywhere(&mut self, at: Point, button: Button) {
        let list: Vec<Handler> = self.rt.presses.borrow().iter().map(|k| k.1.clone()).collect();
        for f in list {
            f(&mut Ev { button, ..self.event(at) });
        }
    }

    pub fn up(&mut self, at: Point, button: Button, mods: Mods) {
        (self.pointer, self.mods) = (Some(at), mods);
        self.selecting = None;
        if self.bar.take().is_some() {
            self.paint = true;
            return;
        }
        let held = self.held.take().filter(|id| self.tree.live(*id));
        let path = held.map_or_else(|| self.under(at), |id| self.tree.path(id));
        let mut ev = Ev { button, ..self.event(at) };
        self.bubble(&path, On::Up, &mut ev);
        if button == Button::Left {
            let was = std::mem::take(&mut self.tree.down);
            self.tree.aim(&was);
            self.tree.restless = true;
        }
        self.aim();
        let Some((from, b)) = self.pressed.take().filter(|p| p.1 == button && self.tree.live(p.0)) else { return };
        // A click belongs to whatever holds both where it went down and where it came up.
        let (went, came) = (self.tree.path(from), self.under(at));
        let Some(n) = came.iter().position(|id| went.contains(id)) else { return };
        let path = &came[n..];
        match b {
            Button::Left => {
                self.click(path, at);
                if self.last_down.2 == 2 {
                    let mut ev = self.event(at);
                    self.bubble(path, On::Double, &mut ev);
                }
            }
            Button::Right => {
                let mut ev = Ev { button: b, ..self.event(at) };
                self.bubble(path, On::Menu, &mut ev);
            }
            Button::Middle => {}
        }
    }

    fn click(&mut self, path: &[Id], at: Point) {
        if path.iter().any(|id| self.tree.i(*id).disabled()) {
            return;
        }
        let mut ev = self.event(at);
        for (n, &id) in path.iter().enumerate().rev() {
            if ev.stopped {
                return;
            }
            self.tell(id, On::ClickCapture, n == 0, &mut ev);
        }
        self.bubble(path, On::Click, &mut ev);
    }

    /// The window stopped following the pointer: whatever was held is let go.
    pub fn cancel(&mut self) {
        let (held, at) = (self.held.take(), self.pointer.unwrap_or_default());
        (self.bar, self.selecting, self.pressed) = (None, None, None);
        if let Some(id) = held.filter(|id| self.tree.live(*id)) {
            let path = self.tree.path(id);
            let mut ev = self.event(at);
            self.bubble(&path, On::Up, &mut ev);
        }
        let was = std::mem::take(&mut self.tree.down);
        self.tree.aim(&was);
        self.tree.restless = true;
    }

    /// Distances in pixels, positive down and to the right.
    pub fn wheel(&mut self, at: Point, dx: f32, dy: f32, mods: Mods) {
        (self.pointer, self.mods) = (Some(at), mods);
        self.aim();
        let path = self.tree.over.clone();
        let (dx, dy) = if mods.shift && dx == 0.0 { (dy, 0.0) } else { (dx, dy) };
        let mut ev = Ev { dx, dy, ..self.event(at) };
        // Only one with more in it than it shows has a use for the wheel.
        ev.on_field &= path.first().is_some_and(|id| self.tree.i(*id).max_scroll().1 > 0.0);
        self.bubble(&path, On::Wheel, &mut ev);
        if ev.prevented {
            return;
        }
        for id in path {
            if !self.tree.live(id) {
                continue;
            }
            let i = self.tree.i(id);
            let (most, from) = (i.max_scroll(), i.scroll_to.map_or(i.scroll, |s| s.1));
            let to = ((from.0 + dx).clamp(0.0, most.0), (from.1 + dy).clamp(0.0, most.1));
            if to != from {
                return self.tree.scroll_to(id, to, true);
            }
        }
    }

    pub fn cursor(&self) -> Cursor {
        if self.bar.is_some() || self.over_bar.is_some() {
            return Cursor::Default;
        }
        let id = self.held.filter(|id| self.tree.live(*id)).or(self.tree.over.first().copied());
        id.map_or(Cursor::Default, |id| self.tree.i(id).cur.text.cursor)
    }
    /// The hint of whatever the pointer is on. None where it would only repeat words that can be read
    /// there in full: a widget's title has one for when it is cut short.
    pub fn tip(&self) -> Option<Tip> {
        let (id, text) = self.tree.over.iter().find_map(|&id| Some((id, self.tree.i(id).node.extra.as_ref()?.title.as_ref().filter(|t| !t.is_empty())?)))?;
        let readable = self.words_in(id).trim() == text.trim() && !self.tree.i(id).paras.iter().any(|p| p.cut());
        (!readable).then(|| Tip { text: text.to_string(), around: self.tree.visible(id) })
    }

    // ---- files

    /// Files or text are being dragged over the window. Returns whether something here wants them.
    pub fn drag_over(&mut self, at: Point, files: &[PathBuf], text: &str) -> bool {
        self.pointer = Some(at);
        self.aim();
        let path = self.tree.over.clone();
        let mut ev = Ev { files: files.to_vec(), text: text.into(), ..self.event(at) };
        self.bubble(&path, On::DragOver, &mut ev);
        if let Some(old) = self.files_over.replace(path.clone()) {
            for id in old.into_iter().filter(|id| !path.contains(id)) {
                if self.tree.live(id) {
                    let mut ev = self.event(at);
                    self.tell(id, On::DragLeave, true, &mut ev);
                }
            }
        }
        ev.prevented || path.iter().any(|id| self.tree.live(*id) && !self.handlers(*id, On::Drop).is_empty())
    }
    pub fn drag_leave(&mut self) {
        let at = self.pointer.take().unwrap_or_default();
        for id in self.files_over.take().into_iter().flatten() {
            if self.tree.live(id) {
                let mut ev = self.event(at);
                self.tell(id, On::DragLeave, true, &mut ev);
            }
        }
        self.aim();
    }
    pub fn drop(&mut self, at: Point, files: Vec<PathBuf>, text: String) {
        self.pointer = Some(at);
        self.aim();
        self.files_over = None;
        let path = self.tree.over.clone();
        let mut ev = Ev { files, text, ..self.event(at) };
        self.bubble(&path, On::Drop, &mut ev);
    }

    // ---- keyboard

    fn first_stop(&self, id: Id) -> Option<Id> {
        self.tree.i(id).kids.iter().find_map(|k| if self.tree.takes_focus(*k) { Some(*k) } else { self.first_stop(*k) })
    }

    /// The window got or lost the keyboard.
    pub fn active(&mut self, on: bool) {
        self.paint = true;
        if std::mem::replace(&mut self.active, on) == on {
            return;
        }
        // As in a browser: what has the focus keeps it, but hears that typing goes elsewhere now.
        if let Some(id) = self.tree.focus.filter(|id| self.tree.live(*id)) {
            if let Some(e) = self.tree.m(id).edit.as_mut().filter(|_| !on) {
                e.composing.clear();
            }
            let (path, mut ev) = (self.tree.path(id), self.event(self.pointer.unwrap_or_default()));
            self.bubble(&path, if on { On::Focus } else { On::Blur }, &mut ev);
        }
    }
    /// Whether typing would go somewhere.
    pub fn typing(&self) -> bool {
        self.tree.focus.is_some_and(|f| self.tree.i(f).edit.is_some())
    }

    fn focus(&mut self, to: Option<Id>, by_key: bool) {
        self.tree.focus_visible = by_key;
        let old = self.tree.focus;
        if old == to {
            return;
        }
        self.tree.focus = to;
        self.tree.restless = true;
        self.paint = true;
        let mut ev = self.event(self.pointer.unwrap_or_default());
        if let Some(id) = old.filter(|id| self.tree.live(*id)) {
            if let Some(e) = &mut self.tree.m(id).edit {
                e.composing.clear();
            }
            let path = self.tree.path(id);
            self.bubble(&path, On::Blur, &mut ev);
        }
        if let Some(id) = to.filter(|id| self.tree.live(*id)) {
            let now = self.tree.now;
            if let Some(e) = &mut self.tree.m(id).edit {
                e.since = now;
                if by_key {
                    e.select_all();
                }
            }
            ev.stopped = false;
            let path = self.tree.path(id);
            self.bubble(&path, On::Focus, &mut ev);
        }
    }

    /// A key went down. Returns text for the clipboard, or `Paste` when it wants some.
    pub fn key(&mut self, key: &str, repeat: bool, mods: Mods) -> Clip {
        self.mods = mods;
        let mut ev = Ev { key: key.into(), repeat, ..self.event(self.pointer.unwrap_or_default()) };
        let focus = self.tree.focus.filter(|id| self.tree.live(*id));
        if let Some(id) = focus {
            let path = self.tree.path(id);
            self.bubble(&path, On::Key, &mut ev);
        }
        if !ev.stopped {
            let list: Vec<Handler> = self.rt.keys.borrow().iter().map(|k| k.1.clone()).collect();
            list.iter().for_each(|f| f(&mut ev));
        }
        if ev.prevented {
            return Clip::None;
        }
        if key == "Tab" && !mods.ctrl && !mods.alt {
            let next = self.tree.next_focus(!mods.shift);
            self.focus(next, true);
            if let Some(id) = next {
                self.tree.reveal(id);
            }
            return Clip::None;
        }
        let Some(id) = focus.filter(|id| self.tree.live(*id)) else { return Clip::None };
        if self.tree.i(id).edit.is_some() {
            return self.type_key(id, key, mods);
        }
        if matches!(key, "Enter" | " ") && !repeat {
            let path = self.tree.path(id);
            let at = self.tree.visible(id).center();
            self.click(&path, at);
        }
        Clip::None
    }

    fn type_key(&mut self, id: Id, key: &str, mods: Mods) -> Clip {
        let (gfx, now) = (self.tree.gfx.clone(), self.tree.now);
        let i = self.tree.m(id);
        let (Kind::Field(f), Some(e)) = (&i.node.kind, &mut i.edit) else { return Clip::None };
        let did = e.key(&gfx, f, &i.cur, i.at.w, i.at.h, key, mods);
        if did != Did::Nothing {
            e.since = now;
            self.paint = true;
        }
        match did {
            Did::Nothing => {}
            Did::Moved => self.show_caret(id),
            Did::Changed => self.changed(id),
            Did::Copy(s) => return Clip::Copy(s),
            Did::Cut(s) => {
                self.changed(id);
                return Clip::Copy(s);
            }
            Did::Paste => return Clip::Paste,
        }
        Clip::None
    }

    /// Text was typed or pasted.
    pub fn text(&mut self, s: &str) {
        let Some(id) = self.tree.focus.filter(|id| self.tree.live(*id)) else { return };
        let now = self.tree.now;
        let i = self.tree.m(id);
        let (Kind::Field(f), Some(e)) = (&i.node.kind, &mut i.edit) else { return };
        if e.insert(s, f) {
            e.since = now;
            self.changed(id);
        }
    }
    /// Text an input method is still working on; empty when it is done.
    pub fn compose(&mut self, s: &str) {
        let Some(id) = self.tree.focus.filter(|id| self.tree.live(*id)) else { return };
        if let Some(e) = &mut self.tree.m(id).edit {
            e.composing = s.encode_utf16().collect();
            self.paint = true;
        }
    }
    /// Where an input method should put its list.
    pub fn caret(&mut self) -> Option<Rect> {
        let id = self.tree.focus.filter(|id| self.tree.live(*id))?;
        let gfx = self.tree.gfx.clone();
        let m = self.tree.to_window(id);
        let i = self.tree.m(id);
        let (Kind::Field(f), Some(e)) = (&i.node.kind, &mut i.edit) else { return None };
        let r = e.caret_box(&gfx, f, &i.cur, i.at.w, i.at.h);
        let p = m.apply(pt(r.x, r.y - i.scroll.1));
        Some(crate::geom::rect(p.x, p.y, r.w, r.h))
    }

    fn changed(&mut self, id: Id) {
        self.show_caret(id);
        self.paint = true;
        self.tree.stale = true;
        let i = self.tree.i(id);
        if let (Kind::Field(f), Some(e)) = (&i.node.kind, &i.edit) {
            if let Some(change) = f.change.clone() {
                change(e.value());
            }
        }
        // The view may have refused it, or tidied it up: it is asked again either way.
        self.rt.dirty.set(true);
    }
    fn show_caret(&mut self, id: Id) {
        let gfx = self.tree.gfx.clone();
        let i = self.tree.m(id);
        let (Kind::Field(f), Some(e)) = (&i.node.kind, &mut i.edit) else { return };
        let r = e.caret_box(&gfx, f, &i.cur, i.at.w, i.at.h);
        if f.multiline {
            let inner = super::field::inner(&i.cur, i.at.w, i.at.h);
            i.scroll.1 = i.scroll.1.clamp((r.bottom() - inner.bottom()).max(0.0), (r.y - inner.y).max(0.0));
        }
    }
}

/// What a key wants with the clipboard.
#[derive(Clone, Debug, PartialEq)]
pub enum Clip {
    None,
    Copy(String),
    /// Hand the clipboard's text to `Page::text`.
    Paste,
}

impl Drop for Page {
    fn drop(&mut self) {
        self.scope.end();
        self.rt.end();
    }
}

#[cfg(test)]
mod tests {
    use super::super::cx::tests::{still, Fake};
    use super::super::*;
    use super::*;
    use std::cell::RefCell;

    fn page(w: f32, h: f32, view: impl Fn(&Cx) -> Node + 'static) -> Page {
        let mut p = Page::new(Gfx::new().unwrap(), Rc::new(Fake::default()), still(), view);
        p.resize(w, h);
        p.step(0.0);
        p
    }
    /// Boxes of the elements whose class has `mark` in it.
    fn boxes(p: &Page, mark: &str) -> Vec<[f32; 4]> {
        let mut v: Vec<_> = p.tree.ids().filter(|id| p.tree.i(*id).shown && p.tree.i(*id).node.class.contains(mark)).map(|id| p.tree.visible(id)).map(|r| [r.x, r.y, r.w, r.h]).collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v
    }
    fn press(p: &mut Page, x: f32, y: f32) {
        p.down(pt(x, y), Button::Left, Mods::default());
        p.up(pt(x, y), Button::Left, Mods::default());
    }

    #[test]
    fn a_row_shares_its_space() {
        let p = page(200.0, 100.0, |_| {
            div("flex w-full items-center gap-2 px-3")
                .css("height:40px")
                .child(div("h-6 w-6 shrink-0 rounded-full"))
                .child(div("min-w-0 flex-1").child(p("truncate text-[13px]").child("A line of text that is much too long for the room it has")))
        });
        assert_eq!(boxes(&p, "h-6"), [[12.0, 8.0, 24.0, 24.0]]);
        // 200 less 2 x 12 of padding, the 24 of the dot and the gap of 8.
        assert_eq!(boxes(&p, "flex-1")[0][2], 144.0);
        assert_eq!(boxes(&p, "truncate")[0][2], 144.0);
    }

    #[test]
    fn a_drawing_gives_way_in_a_full_column() {
        let p = page(100.0, 100.0, |_| div("flex h-full flex-col").child(svg("art").view(0.0, 0.0, 50.0, 80.0).css("width:100%;height:80px")).child(div("shrink-0 rest").css("height:40px")));
        assert_eq!((boxes(&p, "art")[0][3], boxes(&p, "rest")[0][1]), (60.0, 60.0));
    }

    #[test]
    fn mixed_text_is_one_paragraph_and_small_boxes_sit_in_its_line() {
        let p = page(300.0, 100.0, |_| {
            div("")
                .child(p("text-[13px] first").child("You have ").child(span("font-semibold bold").child("three")).child(" new messages"))
                .child(p("text-[13px] second").child("Press ").child(span("inline-flex h-4 w-6 key")).child(" now"))
        });
        let (first, bold) = (boxes(&p, "first")[0], boxes(&p, "bold")[0]);
        assert_eq!(first[3], 19.5);
        assert!(bold[0] > 50.0 && bold[0] < 65.0 && bold[2] > 25.0, "{bold:?}");
        let key = boxes(&p, "key")[0];
        assert!(key[0] > 34.0 && key[0] < 44.0 && key[2] == 24.0, "{key:?}");
    }

    #[test]
    fn a_word_at_the_edge_keeps_its_width() {
        let p = page(100.0, 50.0, |_| div("relative h-full").css("width:100px").child(div("absolute flex flex-col items-center edge").css("left:100px").child(span("text-[11px]").child("60"))));
        let w = boxes(&p, "edge")[0][2];
        assert!(w > 10.0 && w < 16.0, "{w}");
    }

    #[test]
    fn a_button_with_too_little_room_stays_on_its_line() {
        let p = page(100.0, 50.0, |_| div("flex").css("width:20px").child(div("holder").child(button("shrink-0 px-4 py-2 text-[13px]").label("Resume").child("Resume"))));
        let (holder, b) = (boxes(&p, "holder")[0], p.find("Resume").unwrap());
        assert_eq!((b.y, b.h), (holder[1], holder[3]));
    }

    fn picture(p: &Page, w: u32, h: u32) -> crate::gfx::Pixels {
        let gfx = Gfx::new().unwrap();
        let device = crate::gfx::Device::new(&gfx, crate::gfx::Driver::Software).unwrap();
        crate::gfx::Offscreen::render(&device, &gfx, w, h, 1.0, |c| p.paint(c)).unwrap()
    }

    #[test]
    fn borders_of_an_empty_box_make_a_triangle() {
        let p = page(20.0, 20.0, |_| span("block border-x-[5px] border-b-[7px] border-x-transparent border-b-[var(--color-ios-orange)]").css("width:0px;height:0px"));
        let shot = picture(&p, 20, 20);
        let ink = |x: usize, y: usize| shot.data[(y * 20 + x) * 4 + 3];
        assert_eq!((ink(0, 1), ink(9, 1), ink(5, 5), ink(1, 6)), (0, 0, 255, 255));
    }

    #[test]
    fn a_gradient_begins_inside_the_border_and_repeats_under_it() {
        let p = page(20.0, 20.0, |_| div("border border-transparent").css("width:20px;height:20px;background-image:linear-gradient(180deg, #f00, #00f)"));
        let shot = picture(&p, 20, 20);
        let red = |y: usize| shot.data[(y * 20 + 10) * 4 + 2] > 128;
        assert_eq!([0, 1, 18, 19].map(red), [false, true, false, true]);
    }

    #[test]
    fn a_drawing_starts_on_a_whole_pixel_and_keeps_its_size() {
        let full = || shape::rect().attr("width", 10).attr("height", 10).attr("fill", "#fff");
        let ink = |css: &'static str| {
            let p = page(40.0, 40.0, move |_| div("relative").child(svg("absolute").view(0.0, 0.0, 10.0, 10.0).css(css).child(full())));
            let shot = picture(&p, 40, 40);
            [9, 10, 11, 19, 20, 21].map(|y| shot.data[(y * 40 + 15) * 4 + 3])
        };
        let [above, first, _, last, part, below] = ink("left:10px;top:10.3px;width:10.4px;height:10.4px");
        assert_eq!([above, first, last, below], [0, 255, 255, 0]);
        assert!((90..115).contains(&part), "{part}");
        // Half a pixel goes up, and what is turned goes with it.
        assert_eq!(ink("left:9.5px;top:10.5px;width:10px;height:10px;transform:rotate(-90deg)"), [0, 0, 255, 255, 255, 0]);
    }

    #[test]
    fn every_line_of_text_goes_to_the_pixel_nearest_to_it() {
        // Lines 16.5 apart from half a pixel down: at 0.5, 17 and 33.5.
        let p = page(60.0, 60.0, |_| div("").css("padding-top:0.5px;font-size:12px;line-height:16.5px;color:#fff;width:12px").child("H H H"));
        let shot = picture(&p, 60, 60);
        let inked: Vec<bool> = (0..60).map(|y| (0..60).any(|x| shot.data[(y * 60 + x) * 4 + 3] > 100)).collect();
        let feet: Vec<usize> = (1..60).filter(|y| inked[y - 1] && !inked[*y]).collect();
        assert_eq!(feet.len(), 3);
        assert_eq!((feet[1] - feet[0], feet[2] - feet[1]), (16, 17));
    }

    #[test]
    fn text_in_glass_moves_with_it_only_where_that_is_asked_for() {
        // 0.53 down is drawn at 1; its text, 0.9 further on, is nearer to 1 than to 2 unless the glass took it along.
        let feet = |on: bool| {
            let glass = move || div("backdrop-blur-md").css("padding-top:0.9px;font-size:12px;line-height:16px;color:#fff").child("H");
            let p = page(40.0, 40.0, move |_| div("").css("padding-top:0.53px").child(if on { glass().whole_pixels() } else { glass() }));
            let shot = picture(&p, 40, 40);
            (0..40).rev().find(|y| (0..40).any(|x| shot.data[(y * 40 + x) * 4 + 3] > 100)).unwrap()
        };
        assert_eq!(feet(true), feet(false) + 1);
    }

    #[test]
    fn a_word_on_its_own_ground_wraps_with_the_text_around_it() {
        let p = page(200.0, 200.0, |_| {
            div("")
                .child(p("text-[13px] one").child("Run ").child(span("bg-white/10 px-1 py-0.5 border chip").child("go")).child(" and then read what it says about the rest of it"))
                .child(p("text-[13px] two").child("Read ").child(span("bg-white/10 px-1 long").child("a name so long that it cannot sit on one line")).child(" now"))
        });
        // Three lines of 19.5, not a line for each piece; the padding above and below pushes nothing.
        assert_eq!(boxes(&p, "one")[0][3], 39.0);
        let chip = boxes(&p, "chip")[0];
        // The letters, 2 x 4 of padding and 2 x 1 of border.
        assert!(chip[0] > 25.0 && chip[0] < 32.0 && chip[2] > 23.0 && chip[2] < 28.0, "{chip:?}");
        // 17 of letters, 2 x 2 and 2 x 1.
        assert_eq!(chip[3], 23.0);
        let long = p.tree.ids().find_map(|id| p.tree.i(id).paras.iter().find(|q| q.chips.iter().any(|c| c.1.len() > 1)).map(|q| q.chips[0].1.clone())).unwrap();
        assert_eq!(long.len(), 2);
        assert!(long[0].x > 30.0 && long[1].x == 0.0 && long[1].y - long[0].y == 19.5, "{long:?}");
    }

    #[test]
    fn a_small_picture_does_not_make_its_box_scroll() {
        let p = page(100.0, 40.0, |_| div("room h-full overflow-y-auto").child(svg("").view(0.0, 0.0, 24.0, 24.0).size(14.0, 14.0)));
        let id = p.tree.ids().find(|id| p.tree.i(*id).node.class.contains("room")).unwrap();
        assert_eq!(p.tree.i(id).max_scroll(), (0.0, 0.0));
    }

    #[test]
    fn a_thin_scroll_bar_takes_its_room_and_stands_between_its_arrows() {
        let p = page(100.0, 355.0, |_| div("room h-full overflow-y-auto [scrollbar-width:thin]").child(div("tall").css("height:443px")));
        let id = p.tree.ids().find(|id| p.tree.i(*id).node.class.contains("room")).unwrap();
        assert_eq!(boxes(&p, "tall")[0][2], 90.0);
        assert_eq!(thumbs(&p.tree, id)[1], Some(crate::geom::rect(92.0, 12.0, 6.0, 265.0)));
    }

    #[test]
    fn words_that_may_not_wrap_are_not_squeezed() {
        let p = page(60.0, 40.0, |_| div("flex whitespace-nowrap text-[13px]").child(span("first").child("Claude Code")).child(span("second").child("Working")));
        // Side by side, however little room there is.
        assert!(boxes(&p, "first")[0][2] > 70.0 && boxes(&p, "second")[0][0] >= boxes(&p, "first")[0][2]);
    }

    #[test]
    fn a_label_hung_from_a_small_button_holds_its_words() {
        // The dock's names: a pill under a 24 px circle, half of which is all the room it is given.
        let p = page(300.0, 120.0, |_| {
            div("p-10").child(
                button("relative")
                    .css("width:24px;height:24px")
                    .child(span("pill absolute left-1/2 top-[calc(100%+10px)] -translate-x-1/2 whitespace-nowrap rounded-full px-2.5 py-[3.5px] text-[11px] font-semibold tracking-[0.01em]").child("Edit Home")),
            )
        });
        let pill = boxes(&p, "pill")[0];
        let (_, line) = p.lines().into_iter().find(|l| l.0 == "Edit Home").expect("the label is shown");
        // One line, inside the pill with its padding on both sides.
        assert!(line.h < 20.0, "{line:?}");
        assert!(line.x >= pill[0] + 9.0 && line.right() <= pill[0] + pill[2] - 9.0, "{line:?} in {pill:?}");
    }

    #[test]
    fn a_tight_title_keeps_the_tails_of_its_letters() {
        // Rows of pixels with ink in them, for the same words in a tight line and in a roomy one.
        let inked = |css: &'static str| {
            let p = page(200.0, 60.0, move |_| div("relative h-full").child(span("absolute truncate text-white").css(format!("left:8px;width:160px;font-size:20px;{css}")).child("Cupertino gpy")));
            picture(&p, 200, 60).data.chunks(200 * 4).filter(|row| row.chunks(4).any(|c| c[3] > 40)).count()
        };
        assert_eq!(inked("top:16px;line-height:20px"), inked("top:6px;line-height:40px"));
        // Sideways it is still cut, and one folded to nothing shows nothing.
        let p = page(200.0, 60.0, |_| span("absolute truncate text-white").css("left:8px;top:16px;width:40px;font-size:20px;line-height:20px").child("gpy gpy gpy gpy"));
        assert!(picture(&p, 200, 60).data.chunks(4).enumerate().all(|(i, c)| i % 200 < 49 || c[3] == 0));
        assert_eq!(inked("top:16px;line-height:20px;height:0px"), 0);
    }

    #[test]
    fn a_hint_does_not_repeat_what_can_be_read() {
        let hint = |width: &'static str, words: &'static str, title: &'static str| {
            let mut p = page(200.0, 60.0, move |_| span("block truncate text-[13px]").css(format!("width:{width}")).title(title).child(words));
            p.pointer(Some(pt(5.0, 5.0)), Mods::default());
            p.step(0.1);
            p.tip().map(|t| t.text)
        };
        assert_eq!(hint("160px", "Weather", "Weather"), None);
        assert_eq!(hint("20px", "Weather", "Weather").as_deref(), Some("Weather"), "cut short");
        assert_eq!(hint("160px", "S", "Small").as_deref(), Some("Small"));
    }

    #[test]
    fn clicks_find_their_element_and_stop_when_told() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let l = log.clone();
        let mut p = page(200.0, 200.0, move |_| {
            let say = |s: &'static str| {
                let l = l.clone();
                move |_: &mut Ev| l.borrow_mut().push(s)
            };
            let l2 = l.clone();
            div("relative h-full w-full")
                .on_click(say("back"))
                .child(button("absolute left-0 top-0").css("width:40px;height:40px").on_click(move |ev| {
                    l2.borrow_mut().push("stops");
                    ev.stop();
                }))
                .child(button("absolute left-0").css("top:80px;width:40px;height:40px").disabled(true).on_click(say("never")))
                .child(div("absolute top-0 pointer-events-none").css("left:80px;width:40px;height:40px").on_click(say("never")))
                .child(div("absolute left-0 top-0 z-10").css("width:20px;height:20px").on_click(say("over")))
        });
        press(&mut p, 30.0, 30.0);
        press(&mut p, 10.0, 90.0);
        press(&mut p, 90.0, 10.0);
        press(&mut p, 5.0, 5.0);
        assert_eq!(*log.borrow(), ["stops", "back", "over", "back"]);
    }

    #[test]
    fn hover_styles_and_state_reach_the_screen() {
        let mut p = page(100.0, 100.0, |cx| {
            let on = cx.state(|| false);
            let set = on.clone();
            button("group h-10 w-10 bg-white/10 hover:bg-white/20").on_click(move |_| set.toggle()).child(if on.get() { Some(div("h-2 w-2 lit")) } else { None })
        });
        let color = |p: &Page| p.tree.ids().find(|id| p.tree.i(*id).node.class.contains("group")).map(|id| p.tree.i(id).cur.background.a).unwrap();
        assert!((color(&p) - 0.1).abs() < 0.01);
        p.pointer(Some(pt(5.0, 5.0)), Mods::default());
        assert!(p.step(0.1).paint);
        assert!((color(&p) - 0.2).abs() < 0.01);
        press(&mut p, 5.0, 5.0);
        p.step(0.2);
        assert_eq!(boxes(&p, "lit").len(), 1);
        // Nothing left to do: the page sleeps.
        assert_eq!(p.step(0.3), Frame { paint: false, moving: false, looping: false, wake: None });
    }

    #[test]
    fn text_that_scrolls_for_ever_is_drawn_no_more_often_than_the_rest_that_does() {
        let mut p = page(100.0, 100.0, |_| span("inline-block").animate(pose().x([0.0, 9.0, 0.0])).transition(tween(4.0).forever()).child("title"));
        p.step(0.5);
        p.unsettled.set(true);
        assert!(p.step(1.0).looping);
        // Standing still, it is still drawn once more.
        let mut p = page(100.0, 100.0, |_| span("").child("title"));
        p.step(0.5);
        p.unsettled.set(true);
        assert_eq!(p.step(1.0), Frame { paint: true, moving: true, looping: true, wake: None });
        assert!(!p.step(1.1).moving);
    }

    #[test]
    fn what_leaves_fades_out_and_the_next_waits_for_it() {
        let mut p =
            page(100.0, 100.0, |cx| {
                let n = cx.state(|| 0);
                let set = n.clone();
                div("h-full w-full").on_click(move |_| set.update(|v| *v += 1)).child(presence(Leave::Wait).child(
                    div("h-4 w-4 item").class(if n.get() == 0 { "one" } else { "two" }).css("").key(n.get()).initial(pose().opacity(0.0)).animate(pose().opacity(1.0)).exit(pose().opacity(0.0)).transition(tween(0.2)),
                ))
            });
        p.step(0.5);
        press(&mut p, 50.0, 50.0);
        assert!(p.step(1.0).moving);
        assert_eq!((boxes(&p, "one").len(), boxes(&p, "two").len()), (1, 0));
        p.step(1.1);
        assert_eq!((boxes(&p, "one").len(), boxes(&p, "two").len()), (1, 0));
        p.step(1.25);
        assert_eq!((boxes(&p, "one").len(), boxes(&p, "two").len()), (0, 1));
        assert!(!p.step(2.0).moving);
    }

    #[test]
    fn an_opening_panel_grows_to_its_content() {
        let mut p =
            page(100.0, 100.0, |_| div("").child(div("overflow-hidden panel").initial(pose().height(0.0)).animate(pose().height("auto")).transition(tween(0.2)).child(div("h-10 w-4"))).child(div("h-2 w-2 after")));
        assert_eq!(boxes(&p, "after")[0][1], 0.0);
        p.step(0.1);
        let half = boxes(&p, "after")[0][1];
        assert!(half > 15.0 && half < 39.0, "{half}");
        p.step(0.5);
        p.step(0.6);
        assert_eq!(boxes(&p, "after")[0][1], 40.0);
    }

    #[test]
    fn typing_reaches_the_view_and_comes_back() {
        let mut p = page(200.0, 50.0, |cx| {
            let v = cx.state(String::new);
            let set = v.clone();
            div("").child(input(v.get(), "h-8 w-full").autofocus().on_change(move |s| set.set(s.to_uppercase()))).child(div("shown").child(v.get()))
        });
        p.active(true);
        assert!(p.typing());
        p.text("h");
        p.step(0.1);
        p.text("i");
        p.step(0.2);
        let field = p.tree.focus.unwrap();
        assert_eq!(p.tree.i(field).edit.as_ref().unwrap().value(), "HI");
        p.key("Backspace", false, Mods::default());
        p.step(0.3);
        assert_eq!(p.tree.i(field).edit.as_ref().unwrap().value(), "H");
    }

    #[test]
    fn a_field_hears_when_the_window_stops_being_typed_in() {
        let heard = Rc::new(std::cell::RefCell::new(vec![]));
        let (a, b) = (heard.clone(), heard.clone());
        let mut p = page(200.0, 50.0, move |_| {
            let (a, b) = (a.clone(), b.clone());
            div("").child(input("", "h-8 w-full").autofocus().on_focus(move |_| a.borrow_mut().push("focus")).on_blur(move |_| b.borrow_mut().push("blur")))
        });
        p.active(true);
        heard.borrow_mut().clear();
        p.active(false);
        p.active(false);
        assert!(p.typing(), "it keeps the focus");
        p.active(true);
        assert_eq!(*heard.borrow(), ["blur", "focus"]);
    }

    #[test]
    fn a_button_can_copy_text_once() {
        let mut p = page(100.0, 50.0, |cx| {
            let app = cx.app();
            button("h-8 w-8").label("Copy").on_click(move |_| app.copy("a link"))
        });
        assert!(p.copied().is_none() && p.press("Copy"));
        assert_eq!((p.copied().as_deref(), p.copied()), (Some("a link"), None));
    }

    #[test]
    fn an_important_width_wins_over_a_moving_one() {
        let p = page(100.0, 100.0, |_| div("[&>*]:!w-full").css("width:80px").child(div("item h-4").animate(pose().width(60.0).height(20.0))));
        assert_eq!(boxes(&p, "item"), [[0.0, 0.0, 80.0, 20.0]]);
    }

    #[test]
    fn what_is_isolated_keeps_what_is_under_it_over_its_background() {
        let red = |outer: &'static str| {
            let p = page(8.0, 8.0, move |_| div("w-full h-full").class(outer).css("background:#00ff00").child(div("absolute inset-0 -z-10").css("background:#ff0000")));
            let gfx = crate::gfx::Gfx::new().unwrap();
            let device = crate::gfx::Device::new(&gfx, crate::gfx::Driver::Software).unwrap();
            let drawn = crate::gfx::Offscreen::render(&device, &gfx, 8, 8, 1.0, |c| p.paint(c)).unwrap();
            // Blue, green, red.
            drawn.data[2] == 255
        };
        assert_eq!(["relative", "relative isolate", "relative will-change-transform"].map(red), [false, true, true]);
    }

    #[test]
    fn a_presence_says_which_way_to_go() {
        let next = Rc::new(std::cell::Cell::new((0, 1.0)));
        let n = next.clone();
        let mut p = page(100.0, 100.0, move |_| {
            let (key, way) = n.get();
            let child = div("absolute inset-0 item").key(key).initial(pose().y(way * 100.0)).animate(pose().y(0.0)).exit(pose().y(-way * 100.0)).transition(tween(1.0).ease(LINEAR));
            presence(Leave::Sync).skip_first().exit(pose().y(-way * 100.0)).child(child)
        });
        next.set((1, -1.0));
        p.refresh();
        p.step(0.1);
        p.step(0.6);
        let ys: Vec<f32> = boxes(&p, "item").iter().map(|b| b[1].round()).collect();
        assert_eq!(ys, [-50.0, 50.0], "the new one from above, the old one down");
    }

    #[test]
    fn scrolling_is_told_of_and_can_be_asked_for_from_inside() {
        let told = Rc::new(RefCell::new(Vec::new()));
        let (t, row) = (told.clone(), Handle::default());
        let r = row.clone();
        let mut p = page(100.0, 100.0, move |_| {
            let t = t.clone();
            div("h-full overflow-y-auto").on_scroll(move |ev| t.borrow_mut().push(ev.dy)).child(div("").css("height:300px").child(div("").css("height:20px").handle(&r)))
        });
        assert_eq!(row.around(), Some(Around { rect: crate::geom::rect(0.0, 0.0, 100.0, 100.0), scroll: 0.0, most: 200.0 }));
        assert!(told.borrow().is_empty());
        row.scroll_around(30.0);
        p.refresh();
        p.step(0.1);
        p.step(0.2);
        p.wheel(pt(50.0, 50.0), 0.0, 9000.0, Mods::default());
        p.step(0.21);
        p.step(1.0);
        p.step(1.1);
        assert_eq!((told.borrow()[0], *told.borrow().last().unwrap()), (170.0, 0.0));
        assert_eq!(row.around().unwrap().scroll, 200.0);
    }

    #[test]
    fn room_can_be_kept_for_a_bar_that_is_not_there() {
        let wide = |class: &'static str| boxes(&page(100.0, 100.0, move |_| div("h-full overflow-y-auto").class(class).child(div("h-1 inside"))), "inside")[0][2];
        assert_eq!([wide(""), wide("[scrollbar-gutter:stable]")], [100.0, 96.0]);
    }

    #[test]
    fn long_content_scrolls_with_the_wheel_and_gets_a_bar() {
        let mut p = page(100.0, 100.0, |_| div("h-full overflow-y-auto list").children((0..10).map(|n| div("h-10 w-full row").key(n))));
        assert_eq!(boxes(&p, "row")[0], [0.0, 0.0, 96.0, 40.0]);
        p.wheel(pt(50.0, 50.0), 0.0, 100.0, Mods::default());
        p.step(0.05);
        p.step(1.0);
        assert_eq!(boxes(&p, "row")[0][1], -100.0);
        p.wheel(pt(50.0, 50.0), 0.0, 9000.0, Mods::default());
        p.step(2.0);
        p.step(3.0);
        assert_eq!(boxes(&p, "row")[0][1], -300.0);
    }

    #[test]
    fn a_size_is_measured_without_what_scales_it_and_moving_builds_nothing() {
        let built = Rc::new(std::cell::Cell::new(0));
        let n = built.clone();
        let mut p = page(200.0, 50.0, move |cx| {
            n.set(n.get() + 1);
            let h = cx.handle();
            let w = h.size().0;
            div("").child(div("h-4 w-10").handle(&h).initial(pose().scale(0.5).x(0)).animate(pose().scale(1).x(60)).transition(tween(1.0))).child(div("measured h-1").css(format!("width:{w}px")))
        });
        p.step(0.1);
        let before = built.get();
        assert_eq!(boxes(&p, "measured")[0][2], 40.0);
        assert!(p.step(0.5).moving);
        p.step(0.8);
        assert_eq!(built.get(), before);
    }

    #[test]
    fn a_line_cut_short_begins_at_the_left() {
        let p = page(200.0, 60.0, |_| div("").child(div("text-center").css("width:80px").child(div("truncate").child("Visual Studio Code")).child(div("truncate").child("Hi")).child(div("").child("many words wrap"))));
        let lines = p.lines();
        assert_eq!(lines[0].1.x, 0.0, "{lines:?}");
        assert!(lines[1].1.x > 20.0);
        // Both rows of what wraps are in the middle: the space between them is not counted.
        for (_, r) in &lines[2..] {
            assert!((r.x + r.w / 2.0 - 40.0).abs() < 0.6, "{lines:?}");
        }
    }

    #[test]
    fn a_one_line_field_is_no_lower_than_its_font() {
        let p = page(200.0, 60.0, |_| div("").child(input("1", "field text-[20px] leading-none")).child(div("text-[20px] leading-none plain").child("1")));
        assert!(boxes(&p, "field")[0][3] > 23.0);
        assert_eq!(boxes(&p, "plain")[0][3], 20.0);
    }

    /// Building the view again must not send it back to where it was when it came.
    #[test]
    fn what_came_with_something_that_moves_stays_with_it() {
        let mut p = page(200.0, 80.0, |cx| {
            let n = cx.state(|| 0);
            div("flex flex-col")
                .child(button("").focusable(true).css("width:10px;height:10px").on_click(move |_| n.update(|n| *n += 1)))
                .child(div("").initial(pose().y(-12)).animate(pose().y(0)).transition(tween(0.2).ease(LINEAR)).child(div("pill").css("height:10px").shared("pill").transition(tween(0.4))))
        });
        p.step(0.5);
        assert_eq!(boxes(&p, "pill")[0][1], 10.0);
        for n in 0..4 {
            press(&mut p, 5.0, 5.0);
            p.step(0.55 + 0.05 * f64::from(n));
            assert_eq!(boxes(&p, "pill")[0][1], 10.0);
        }
    }

    #[test]
    fn a_press_anywhere_is_heard() {
        let mut p = page(200.0, 50.0, |cx| {
            let n = cx.state(|| 0);
            let (heard, taken) = (n.clone(), n.clone());
            cx.on_press(move |ev| heard.update(|n| *n += ev.x as i32));
            // Even one that an element kept for itself, and after that element has heard it.
            div("")
                .css("width:200px;height:50px")
                .child(div("").css("width:20px;height:20px").on_down(move |ev| {
                    ev.stop();
                    taken.set(100);
                }))
                .child(n.get().to_string())
        });
        press(&mut p, 150.0, 40.0);
        p.step(0.1);
        assert_eq!(p.lines()[0].0, "150");
        press(&mut p, 5.0, 5.0);
        p.step(0.2);
        assert_eq!(p.lines()[0].0, "105");
    }

    #[test]
    fn a_pill_glides_from_tab_to_tab() {
        let mut p = page(200.0, 50.0, |cx| {
            let at = cx.state(|| 0);
            div("flex").children((0..2).map(|n| {
                let set = at.clone();
                button("relative h-8").css("width:80px").key(n).on_click(move |_| set.set(n)).child((at.get() == n).then(|| div("absolute inset-0 pill").shared("pill").transition(tween(0.2).ease(LINEAR))))
            }))
        });
        press(&mut p, 100.0, 10.0);
        p.step(1.0);
        assert_eq!(boxes(&p, "pill")[0][0], 0.0);
        p.step(1.1);
        let half = boxes(&p, "pill")[0];
        assert!((half[0] - 40.0).abs() < 1.0, "{half:?}");
        p.step(1.3);
        assert_eq!(boxes(&p, "pill")[0][0], 80.0);
    }

    /// Two tabs with a pill between them, in a row under something that can grow. Each press of the
    /// first button only builds the view again.
    fn tabs_under_a_box() -> Page {
        let mut p = page(300.0, 300.0, |cx| {
            let (at, n) = (cx.state(|| 0), cx.state(|| 0));
            let tall = cx.motion(20.0);
            cx.app().glide(&tall, if at.get() == 0 { 20.0 } else { 120.0 }, &tween(0.4).ease(LINEAR));
            div("flex flex-col").child(button("").css("width:10px;height:10px").on_click(move |_| n.update(|n| *n += 1))).child(div("").bind(Prop::Height, &tall)).child(div("flex row").children((0..2).map(|n| {
                let set = at.clone();
                button("relative h-8").css("width:80px").key(n).on_click(move |_| set.set(n)).child((at.get() == n).then(|| div("absolute inset-0 pill").shared("pill").transition(tween(0.4).ease(LINEAR))))
            })))
        });
        p.step(0.0);
        p
    }

    #[test]
    fn a_pill_stays_on_its_row_while_the_row_moves() {
        let mut p = tabs_under_a_box();
        press(&mut p, 100.0, 40.0);
        for n in 0..10 {
            // Built again in every frame, as a view with something live in it is.
            p.step(1.0 + 0.05 * f64::from(n));
            let (pill, row) = (boxes(&p, "pill")[0], boxes(&p, "row")[0]);
            assert!((pill[1] - row[1]).abs() < 0.01, "frame {n}: pill {pill:?}, row {row:?}");
            press(&mut p, 5.0, 5.0);
        }
    }

    #[test]
    fn a_pill_that_was_gone_does_not_fly_in_from_where_it_had_been() {
        let mut p = page(300.0, 300.0, |cx| {
            let at = cx.state(|| 0);
            div("flex").children((0..3).map(|n| {
                let set = at.clone();
                button("relative h-8").css("width:80px").key(n).on_click(move |_| set.set(n)).child((at.get() == n && n != 1).then(|| div("absolute inset-0 pill").shared("pill").transition(tween(0.4).ease(LINEAR))))
            }))
        });
        p.step(0.0);
        press(&mut p, 100.0, 10.0);
        p.step(1.0);
        assert!(boxes(&p, "pill").is_empty());
        press(&mut p, 180.0, 10.0);
        for t in [2.0, 2.1] {
            p.step(t);
            assert_eq!(boxes(&p, "pill")[0][0], 160.0);
        }
    }

    #[test]
    fn what_begins_after_a_rest_is_not_over_at_once() {
        let mut p = page(200.0, 50.0, |_| div("h-10 w-10 box").while_hover(pose().x(10)).transition(tween(0.4).ease(LINEAR)));
        p.step(0.0);
        p.clock(30.0);
        p.pointer(Some(pt(5.0, 5.0)), Mods::default());
        p.step(30.0);
        p.step(30.2);
        assert!((boxes(&p, "box")[0][0] - 5.0).abs() < 0.1, "{:?}", boxes(&p, "box"));
    }

    #[test]
    fn building_again_does_not_hold_a_pill_back() {
        let mut p = tabs_under_a_box();
        press(&mut p, 100.0, 40.0);
        p.step(1.0);
        for n in 1..=8 {
            press(&mut p, 5.0, 5.0);
            p.step(1.0 + 0.05 * f64::from(n));
            let x = boxes(&p, "pill")[0][0];
            assert!((x - 10.0 * n as f32).abs() < 0.5, "frame {n}: {x}");
        }
    }

    #[test]
    fn the_pointer_is_heard_wherever_it_is() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let to = seen.clone();
        let mut p = page(200.0, 50.0, move |cx| {
            let to = to.clone();
            cx.on_pointer(move |at| to.borrow_mut().push(at.map(|p| p.x)));
            div("h-4 w-10")
        });
        p.pointer(Some(pt(150.0, 40.0)), Mods::default());
        p.pointer(None, Mods::default());
        assert_eq!(*seen.borrow(), [Some(150.0), None]);
    }

    #[test]
    fn a_reaction_can_be_played_again() {
        let mut p = page(200.0, 50.0, |cx| {
            let y = cx.motion(0.0);
            let app = cx.app();
            div("h-10 w-10 box").bind(Prop::Y, &y).on_click(move |_| app.play(&y, &[0.0, -10.0, 0.0], &tween(1.0).ease(LINEAR)))
        });
        for start in [1.0, 3.0] {
            p.step(start);
            press(&mut p, 5.0, 5.0);
            p.step(start + 0.5);
            assert!((boxes(&p, "box")[0][1] + 10.0).abs() < 0.1);
            p.step(start + 1.1);
            assert_eq!(boxes(&p, "box")[0][1], 0.0);
        }
    }
}
