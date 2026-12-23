//! What is on screen. A view's description is matched against what is already there, so elements
//! keep their state, their place in an animation and their scrolling when the view is built again.
use super::field::Edit;
use super::layout::{Arena, Para, Piece, Slot as Laid, What};
use super::motion::{Glide, LayoutMove, MotionProps, Mover, Prop, Val};
use super::node::{Around, Kind, Leave, Node};
use crate::css::style::{self, Animation, Bars, Input, Leading, Style, Text, Vars};
use crate::css::{Align, Cond, Wrap};
use crate::geom::{pt, rect, Point, Rect};
use crate::gfx::{Gfx, Matrix};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use taffy::prelude::{AlignItems, Dimension, Display, FlexDirection, FlexWrap, JustifyContent, LengthPercentageAuto, NodeId, Position, Size};

pub(crate) type Id = usize;

/// What tells an element from its siblings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    At(usize),
    Key(super::node::Key),
}

/// The states a class string asks about.
#[derive(Default)]
pub(crate) struct Conds {
    list: Vec<&'static Cond>,
    /// `group` and `group/name` markers it carries.
    groups: Vec<String>,
}

pub(crate) struct Inst {
    pub parent: Option<Id>,
    pub kids: Vec<Id>,
    slot: Slot,
    pub node: Node,
    conds: Rc<Conds>,
    pub born: f64,
    /// Where its style is heading, and what is shown of it now.
    goal: Rc<Style>,
    pub cur: Rc<Style>,
    fade: Option<(Rc<Style>, f64)>,
    seen: Option<(u64, Rc<Text>)>,
    /// When its keyframes began.
    pub played: Option<(Animation, f64)>,
    pub mover: Mover,
    pub glide: Option<Glide>,
    measure: bool,
    pub leaving: bool,
    /// Taken out of the layout on its way out: its box within its parent's.
    popped: Option<Rect>,
    /// Laid out, so it has a box.
    pub shown: bool,
    /// Only a stretch of a paragraph, which draws it.
    pub inlined: bool,
    /// Its border box in layout coordinates: before scrolling and transforms.
    pub at: Rect,
    /// The extent of its content from the padding box's corner.
    pub content: (f32, f32),
    pub gutter: (bool, bool),
    pub scroll: (f32, f32),
    pub scroll_to: Option<((f32, f32), (f32, f32), f64)>,
    /// Where it was scrolled to when it last heard of it.
    pub scroll_told: (f32, f32),
    pub paras: Vec<Para>,
    pub edit: Option<Box<Edit>>,
}

impl Inst {
    pub fn motion(&self) -> Option<&MotionProps> {
        self.node.motion.as_deref()
    }
    /// A property that something is moving, or has moved from what the style says.
    pub fn val(&self, prop: Prop) -> Option<Val> {
        if let Some((_, v)) = self.motion().and_then(|m| m.bound.iter().find(|(p, _)| *p == prop)) {
            return Some(Val::Num(v.get()));
        }
        self.mover.get(prop).cloned()
    }
    pub fn num(&self, prop: Prop) -> Option<f32> {
        self.val(prop).map(|v| v.num())
    }
    pub fn opacity(&self) -> f32 {
        self.num(Prop::Opacity).unwrap_or(self.cur.opacity).clamp(0.0, 1.0)
    }
    /// The same with what the stylesheet's own animation makes of it.
    pub fn opacity_at(&self, now: f64) -> f32 {
        self.played.as_ref().and_then(|(a, from)| super::keyframes::opacity(a, now - from)).unwrap_or_else(|| self.opacity())
    }
    /// The padding box's offset from the border box: left and top.
    pub fn edge(&self) -> (f32, f32) {
        (self.cur.border[3].width, self.cur.border[0].width)
    }
    /// Width and height inside borders and scroll bars.
    pub fn client(&self) -> (f32, f32) {
        let b = &self.cur.border;
        let bar = |on: bool| if on { self.cur.bars.room() } else { 0.0 };
        ((self.at.w - b[1].width - b[3].width - bar(self.gutter.1)).max(0.0), (self.at.h - b[0].width - b[2].width - bar(self.gutter.0)).max(0.0))
    }
    pub fn max_scroll(&self) -> (f32, f32) {
        let (w, h) = self.client();
        // Both are whole pixels to a browser.
        let far = |on: bool, content: f32, client: f32| if on { (content.round() - client.round()).max(0.0) } else { 0.0 };
        (far(self.cur.scroll_x, self.content.0, w), far(self.cur.scroll_y, self.content.1, h))
    }
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.node.extra.as_ref()?.attrs.iter().find(|(n, _)| *n == name).map(|(_, v)| &**v)
    }
    pub fn disabled(&self) -> bool {
        self.node.extra.as_ref().is_some_and(|e| e.disabled)
    }
    /// Whether it, and anything else that fades or turns it, is drawn as one picture.
    pub fn stacks(&self) -> bool {
        let s = &self.cur;
        s.apart || self.opacity() < 1.0 || !s.transform.is_none() || !s.filter.is_none() || !s.backdrop.is_none() || s.mask.is_some() || self.moved() || s.layout.position == Position::Fixed || s.screen_blend
    }
    fn moved(&self) -> bool {
        self.glide.is_some()
            || self.played.is_some()
            || self.num(Prop::Blur).is_some_and(|b| b > 0.0)
            || [(Prop::X, 0.0), (Prop::Y, 0.0), (Prop::Scale, 1.0), (Prop::ScaleX, 1.0), (Prop::ScaleY, 1.0), (Prop::Rotate, 0.0)]
                .iter()
                .any(|(p, rest)| self.val(*p).is_some_and(|v| v.num() != *rest || v.len().pct != 0.0))
    }
    /// Transforms, about its origin, for a box whose corner is at (0, 0).
    pub fn matrix(&self, now: f64) -> Matrix {
        let (w, h) = (self.at.w, self.at.h);
        let s = &self.cur;
        let (ox, oy) = (s.origin.0.at(w), s.origin.1.at(h));
        let t = &s.transform;
        let css = |sx: f32, sy: f32, rot: f32, x: f32, y: f32| Matrix::scale(sx, sy).then(Matrix::rotate(rot)).then(Matrix::translate(x, y));
        // Motion writes its own transform inside the style's.
        let len = |p: Prop, whole: f32| self.val(p).map_or(0.0, |v| v.len().at(whole));
        let n = |p: Prop| self.num(p).unwrap_or(1.0);
        let k = n(Prop::Scale);
        let mut m =
            Matrix::translate(-ox, -oy).then(Matrix::rotate(self.num(Prop::Rotate).unwrap_or(0.0))).then(Matrix::scale(k * n(Prop::ScaleX), k * n(Prop::ScaleY))).then(Matrix::translate(len(Prop::X, w), len(Prop::Y, h)));
        if let Some((a, from)) = &self.played {
            let (tx, sc, rot) = super::keyframes::transform(a, now - from, &self.cur, w, h);
            m = m.then(Matrix::scale(sc, sc)).then(Matrix::rotate(rot)).then(Matrix::translate(tx.0, tx.1));
        }
        m = m.then(css(t.sx, t.sy, t.rotate, t.x.at(w), t.y.at(h))).then(Matrix::translate(ox, oy));
        if let Some(g) = &self.glide {
            let [x, y, ..] = g.now();
            m = m.then(Matrix::translate(x, y));
        }
        m
    }
}

pub(crate) struct Tree {
    pub gfx: Rc<Gfx>,
    insts: Vec<Option<Box<Inst>>>,
    free: Vec<Id>,
    pub root: Id,
    pub now: f64,
    pub viewport: (f32, f32),
    vars: Vars,
    base: Rc<Text>,
    /// The elements under the pointer, innermost first; those held down; the one with the keyboard.
    pub over: Vec<Id>,
    pub down: Vec<Id>,
    pub focus: Option<Id>,
    pub focus_visible: bool,
    conds: HashMap<String, Rc<Conds>>,
    /// The boxes of the last layout, for the next one to start from.
    laid: Vec<Laid>,
    /// Which element had each shared name when the view was last built.
    shared: HashMap<Rc<str>, Id>,
    pub autofocus: Option<Id>,
    /// A leaving element is gone and its group may let the next one in.
    pub vacated: bool,
    /// Something changed that gives elements other boxes.
    pub stale: bool,
    /// What is pointed at, pressed or focused changed, so styles may have.
    pub restless: bool,
    /// Some style is still on its way.
    pub fading: bool,
}

fn kind_same(a: &Kind, b: &Kind) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
}

impl Tree {
    pub fn new(gfx: Rc<Gfx>) -> Tree {
        let mut t = Tree {
            gfx,
            insts: Vec::new(),
            free: Vec::new(),
            root: 0,
            now: 0.0,
            viewport: (0.0, 0.0),
            vars: Vars::root(),
            base: Rc::new(Text::default()),
            over: Vec::new(),
            down: Vec::new(),
            focus: None,
            focus_visible: false,
            conds: HashMap::new(),
            laid: Vec::new(),
            shared: HashMap::new(),
            autofocus: None,
            vacated: false,
            stale: true,
            restless: true,
            fading: false,
        };
        t.root = t.mount(None, super::node::div("").css("position:relative;width:100%;height:100%;overflow:hidden"), Slot::At(0), false);
        t
    }

    pub fn i(&self, id: Id) -> &Inst {
        self.insts[id].as_deref().expect("a live element")
    }
    pub fn m(&mut self, id: Id) -> &mut Inst {
        self.insts[id].as_deref_mut().expect("a live element")
    }
    pub fn live(&self, id: Id) -> bool {
        self.insts.get(id).is_some_and(|i| i.is_some())
    }
    pub fn ids(&self) -> impl Iterator<Item = Id> + '_ {
        self.insts.iter().enumerate().filter(|(_, i)| i.is_some()).map(|(n, _)| n)
    }
    /// An element and all it sits in, innermost first.
    pub fn path(&self, id: Id) -> Vec<Id> {
        std::iter::successors(Some(id), |i| self.i(*i).parent).collect()
    }

    // ---- matching

    fn conds(&mut self, class: &str) -> Rc<Conds> {
        if let Some(c) = self.conds.get(class) {
            return c.clone();
        }
        let mut c = Conds::default();
        for name in class.split_ascii_whitespace() {
            if name == "group" || name.starts_with("group/") {
                c.groups.push(name.to_string());
            }
            if !style::known(name) {
                UNKNOWN.with_borrow_mut(|u| u.insert(name.to_string()));
            }
            for cond in style::conditions(name) {
                if !c.list.contains(&cond) {
                    c.list.push(cond);
                }
            }
        }
        let c = Rc::new(c);
        if self.conds.len() > 3000 {
            self.conds.clear();
        }
        self.conds.insert(class.to_string(), c.clone());
        c
    }

    fn mount(&mut self, parent: Option<Id>, mut node: Node, slot: Slot, still: bool) -> Id {
        let kids = std::mem::take(&mut node.kids);
        let conds = self.conds(&node.class);
        let blank = Rc::new(Style::initial(self.base.clone()));
        let mut mover = Mover::default();
        let mut measure = false;
        if let Some(m) = &node.motion {
            mover.mount(m, still);
            measure = mover.wants_measure(m);
            if !measure {
                mover.aim(m, false, false, self.now);
            }
        }
        let auto = node.extra.as_ref().is_some_and(|e| e.autofocus);
        let edit = match &node.kind {
            Kind::Field(f) => {
                let mut e = Box::<Edit>::default();
                e.follow(&f.value);
                Some(e)
            }
            _ => None,
        };
        let inst = Box::new(Inst {
            parent,
            kids: Vec::new(),
            slot,
            node,
            conds,
            born: self.now,
            goal: blank.clone(),
            cur: blank,
            fade: None,
            seen: None,
            played: None,
            mover,
            glide: None,
            measure,
            leaving: false,
            popped: None,
            shown: false,
            inlined: false,
            at: Rect::default(),
            content: (0.0, 0.0),
            gutter: (false, false),
            scroll: (0.0, 0.0),
            scroll_to: None,
            scroll_told: (0.0, 0.0),
            paras: Vec::new(),
            edit,
        });
        let id = match self.free.pop() {
            Some(id) => {
                self.insts[id] = Some(inst);
                id
            }
            None => {
                self.insts.push(Some(inst));
                self.insts.len() - 1
            }
        };
        if auto {
            self.autofocus = Some(id);
        }
        self.set_kids(id, kids, still, true);
        id
    }

    fn set_node(&mut self, id: Id, mut node: Node) {
        let kids = std::mem::take(&mut node.kids);
        if self.i(id).node.class != node.class {
            self.m(id).conds = self.conds(&node.class);
        }
        let (now, hover, tap) = (self.now, self.over.contains(&id), self.down.contains(&id));
        let inst = self.m(id);
        if let Some(m) = &node.motion {
            if inst.node.motion.is_none() {
                inst.mover.mount(m, true);
            }
            if inst.mover.wants_measure(m) {
                inst.measure = true;
            } else if !inst.leaving {
                inst.mover.aim(m, hover, tap, now);
            }
        }
        if let (Kind::Field(f), Some(e)) = (&node.kind, &mut inst.edit) {
            e.follow(&f.value);
        }
        inst.node = node;
        self.set_kids(id, kids, false, false);
    }

    /// The whole view, described again.
    pub fn describe(&mut self, node: Node) {
        self.set_kids(self.root, vec![node], false, false);
    }

    fn set_kids(&mut self, id: Id, kids: Vec<Node>, still: bool, first: bool) {
        let presence = match self.i(id).node.kind {
            Kind::Presence { leave, skip_first } => Some((leave, skip_first && first)),
            _ => None,
        };
        let still = presence.map_or(still, |p| p.1);
        let way_out = presence.and(self.i(id).motion()).and_then(|m| m.exit.clone());
        let kids = if presence.is_some() { flatten(kids) } else { kids };
        let old = std::mem::take(&mut self.m(id).kids);
        let slot = |n: usize, node: &Node| node.key.clone().map_or(Slot::At(n), Slot::Key);
        let slots: Vec<Slot> = kids.iter().enumerate().map(|(n, k)| slot(n, k)).collect();
        let stays = |t: &Tree, o: Id| slots.iter().zip(&kids).any(|(s, k)| *s == t.i(o).slot && kind_same(&k.kind, &t.i(o).node.kind) && k.tag == t.i(o).node.tag);

        // Out with the old first: in `Wait`, they decide whether the new may come in.
        let mut kept: Vec<Id> = Vec::new();
        let mut going = false;
        for &o in &old {
            if stays(self, o) {
                kept.push(o);
                continue;
            }
            if let (Some(p), Some(m)) = (&way_out, &mut self.m(o).node.motion) {
                m.exit = Some(p.clone());
            }
            if presence.is_some() && (self.i(o).leaving || self.send_off(o, presence.map_or(Leave::Sync, |p| p.0))) {
                kept.push(o);
                going = true;
            } else {
                self.unmount(o);
            }
        }
        let hold = going && presence.is_some_and(|p| p.0 == Leave::Wait);
        let mut list: Vec<Id> = Vec::with_capacity(kids.len());
        for (node, slot) in kids.into_iter().zip(slots) {
            let found = kept.iter().copied().find(|&o| self.i(o).slot == slot && kind_same(&node.kind, &self.i(o).node.kind) && node.tag == self.i(o).node.tag);
            match found {
                Some(o) => {
                    if self.i(o).leaving {
                        self.bring_back(o);
                    }
                    self.set_node(o, node);
                    list.push(o);
                }
                None if hold => {}
                None => list.push(self.mount(Some(id), node, slot, still)),
            }
        }
        // Those on their way out stay after whoever they followed.
        for (n, &o) in kept.iter().enumerate() {
            if !list.contains(&o) {
                let after = kept[..n].iter().rev().find_map(|p| list.iter().position(|l| l == p));
                list.insert(after.map_or(0, |p| p + 1), o);
            }
        }
        self.m(id).kids = list;
    }

    /// Those in `id` that take part in its going: not the ones a group further in looks after.
    fn party(&self, id: Id, out: &mut Vec<Id>) {
        out.push(id);
        for &k in &self.i(id).kids {
            if !matches!(self.i(k).node.kind, Kind::Presence { .. }) {
                self.party(k, out);
            }
        }
    }
    /// Starts an element on its way out. False when it has no way to go.
    fn send_off(&mut self, id: Id, how: Leave) -> bool {
        let mut party = Vec::new();
        self.party(id, &mut party);
        let now = self.now;
        let mut any = false;
        for p in party {
            let inst = self.m(p);
            if let Some(m) = &inst.node.motion {
                any |= inst.mover.leave(m, now);
            }
        }
        if any {
            let from = self.boxed_parent(id).map_or(pt(0.0, 0.0), |p| pt(self.i(p).at.x, self.i(p).at.y));
            let inst = self.m(id);
            inst.leaving = true;
            if how == Leave::Pop && inst.shown {
                inst.popped = Some(inst.at.offset(-from.x, -from.y));
            }
        }
        any
    }
    fn bring_back(&mut self, id: Id) {
        let mut party = Vec::new();
        self.party(id, &mut party);
        let now = self.now;
        for p in party {
            let inst = self.m(p);
            if let Some(m) = &inst.node.motion {
                inst.mover.come_back(m, now);
            }
        }
        let inst = self.m(id);
        (inst.leaving, inst.popped) = (false, None);
    }
    /// Lets go of what has finished leaving.
    pub fn sweep(&mut self) -> bool {
        let done: Vec<Id> = self
            .ids()
            .filter(|&id| self.i(id).leaving)
            .filter(|&id| {
                let mut party = Vec::new();
                self.party(id, &mut party);
                !party.iter().any(|p| self.i(*p).motion().is_some_and(|m| m.exit.is_some()) && self.i(*p).mover.moving())
            })
            .collect();
        let any = !done.is_empty();
        for id in done {
            if !self.live(id) {
                continue;
            }
            if let Some(p) = self.i(id).parent {
                self.m(p).kids.retain(|k| *k != id);
            }
            let waited = std::iter::successors(self.i(id).parent, |p| self.i(*p).parent).find(|p| !matches!(self.i(*p).node.kind, Kind::Group));
            self.vacated |= waited.is_some_and(|p| matches!(self.i(p).node.kind, Kind::Presence { leave: Leave::Wait, .. }));
            self.unmount(id);
        }
        any
    }

    fn unmount(&mut self, id: Id) {
        let Some(inst) = self.insts[id].take() else { return };
        for k in inst.kids.iter() {
            self.unmount(*k);
        }
        if let Some(h) = inst.node.extra.as_ref().and_then(|e| e.handle.as_ref()) {
            h.0.rect.set(None);
            h.0.laid.set(None);
        }
        self.over.retain(|o| *o != id);
        self.down.retain(|o| *o != id);
        if self.focus == Some(id) {
            self.focus = None;
        }
        self.free.push(id);
    }

    // ---- style

    fn holds(&self, id: Id, cond: &str, followed: bool) -> bool {
        if let Some((group, state)) = cond.split_once(':') {
            let found = self.path(id).into_iter().skip(1).find(|a| self.i(*a).conds.groups.iter().any(|g| g == group));
            return found.is_some_and(|g| self.holds(g, state, true));
        }
        match cond {
            "hover" => self.over.contains(&id),
            "active" => self.down.contains(&id),
            "focus" => self.focus == Some(id),
            "focus-visible" => self.focus == Some(id) && (self.focus_visible || self.i(id).edit.is_some()),
            "focus-within" => self.focus.is_some_and(|f| self.path(f).contains(&id)),
            "disabled" => self.i(id).disabled(),
            "enabled" => !self.i(id).disabled(),
            "pressed" => self.i(id).node.extra.as_ref().is_some_and(|e| e.pressed),
            "last" => !followed,
            c => c.strip_prefix("minw").and_then(|n| n.parse::<f32>().ok()).is_some_and(|n| self.viewport.0 >= n),
        }
    }

    /// Works out every element's style. Returns whether any is still fading.
    pub fn restyle(&mut self) -> bool {
        let base = self.base.clone();
        self.style(self.root, &base, "", false)
    }

    fn style(&mut self, id: Id, parent: &Rc<Text>, outer: &str, followed: bool) -> bool {
        match self.i(id).node.kind {
            Kind::Nothing | Kind::Text(_) => return false,
            Kind::Group | Kind::Presence { .. } => return self.style_kids(id, parent, outer, followed),
            _ => {}
        }
        let conds = self.i(id).conds.clone();
        let mut held: u32 = 0;
        for (n, c) in conds.list.iter().enumerate() {
            held |= (c.split(' ').all(|c| self.holds(id, c, followed)) as u32) << n.min(31);
        }
        let ring = self.focus == Some(id) && self.holds(id, "focus-visible", followed);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let inst = self.i(id);
        (&*inst.node.class, &inst.node.css, outer, followed, inst.node.tag, held, ring, self.viewport.0.to_bits(), self.viewport.1.to_bits()).hash(&mut h);
        let hash = h.finish();
        let same = inst.seen.as_ref().is_some_and(|(s, p)| *s == hash && Rc::ptr_eq(p, parent));
        if !same {
            let tag = if matches!(inst.node.kind, Kind::Shape) { "" } else { inst.node.tag };
            let mut new = style::compute(&Input { class: &inst.node.class, inline: &inst.node.css, outer, followed, tag, parent, root: &self.vars, viewport: self.viewport, is: &|c| self.holds(id, c, followed) });
            if matches!(&self.i(id).node.kind, Kind::Field(f) if !f.multiline) {
                self.uncramp(&mut new);
            }
            let now = self.now;
            let inst = self.m(id);
            let first = inst.seen.is_none();
            inst.seen = Some((hash, parent.clone()));
            let moved = first || !inst.goal.lays_like(&new);
            if first || *inst.goal != new {
                let new = Rc::new(new);
                if !first && new.transition.is_some() {
                    inst.fade = Some((inst.cur.clone(), now));
                } else {
                    inst.fade = None;
                    inst.cur = new.clone();
                }
                inst.played = match (new.animation, inst.played) {
                    (Some(a), Some((b, from))) if a == b => Some((a, from)),
                    (a, _) => a.map(|a| (a, now)),
                };
                inst.goal = new;
            }
            self.stale |= moved;
        }
        let now = self.now;
        let inst = self.m(id);
        let (mut fading, mut lays) = (false, false);
        if let (Some((from, start)), Some(t)) = (&inst.fade, inst.goal.transition) {
            let k = ((now - start) as f32 - t.delay) / t.secs;
            if k >= 1.0 {
                inst.cur = inst.goal.clone();
                inst.fade = None;
            } else {
                inst.cur = Rc::new(inst.goal.blend(from, &t, t.ease.at(k.max(0.0))));
                fading = true;
            }
            lays = t.layout;
        }
        self.stale |= lays;
        let inst = self.m(id);
        let (text, class) = (inst.cur.text.clone(), std::mem::take(&mut inst.node.class));
        fading |= self.style_kids(id, &text, &class, false);
        self.m(id).node.class = class;
        fading
    }

    /// Chrome never sets the line of a one-line input lower than its font asks for.
    fn uncramp(&self, css: &mut Style) {
        let low = |t: &Text| {
            let (up, down) = self.gfx.letters(t);
            t.line_height(up + down) < up + down
        };
        if low(&css.text) {
            Rc::make_mut(&mut css.text).leading = Leading::Normal;
        }
        if let Some(p) = css.placeholder.as_mut().filter(|p| low(p)) {
            Rc::make_mut(p).leading = Leading::Normal;
        }
    }

    /// `followed` is about the group itself, for the last of its children.
    fn style_kids(&mut self, id: Id, text: &Rc<Text>, outer: &str, followed: bool) -> bool {
        let kids = self.i(id).kids.clone();
        let last = kids.iter().rposition(|k| self.has_element(*k));
        let mut fading = false;
        for (n, k) in kids.into_iter().enumerate() {
            fading |= self.style(k, text, outer, followed || last.is_some_and(|l| n < l));
        }
        fading
    }
    fn has_element(&self, id: Id) -> bool {
        match self.i(id).node.kind {
            Kind::Nothing | Kind::Text(_) => false,
            Kind::Group | Kind::Presence { .. } => self.i(id).kids.iter().any(|k| self.has_element(*k)),
            _ => true,
        }
    }

    // ---- layout

    /// Children with groups opened up.
    pub fn boxes(&self, id: Id) -> Vec<Id> {
        let mut out = Vec::new();
        self.open(id, &mut out);
        out
    }
    fn open(&self, id: Id, out: &mut Vec<Id>) {
        for &k in &self.i(id).kids {
            match self.i(k).node.kind {
                Kind::Nothing => {}
                Kind::Group | Kind::Presence { .. } => self.open(k, out),
                _ => out.push(k),
            }
        }
    }
    /// The nearest element around it that has a box.
    pub fn boxed_parent(&self, id: Id) -> Option<Id> {
        let mut at = self.i(id).parent;
        while let Some(p) = at {
            if !matches!(self.i(p).node.kind, Kind::Group | Kind::Presence { .. }) {
                return Some(p);
            }
            at = self.i(p).parent;
        }
        None
    }

    fn flow(&self, id: Id) -> Flow {
        let inst = self.i(id);
        let s = &inst.cur;
        if let Kind::Text(t) = &inst.node.kind {
            return if t.is_empty() { Flow::Gone } else { Flow::Text };
        }
        if s.layout.display == Display::None {
            return Flow::Gone;
        }
        if inst.popped.is_some() {
            return Flow::Popped;
        }
        if s.layout.position.is_out_of_flow() {
            return Flow::Out;
        }
        if s.atom || (s.inline && !matches!(inst.node.kind, Kind::Box)) {
            return Flow::Atom;
        }
        if !s.inline {
            return Flow::Block;
        }
        if s.layout.margin != taffy::Rect::zero() || inst.stacks() {
            // Its own box. A browser would let it break over two lines; nothing here is that long.
            return Flow::Atom;
        }
        let (mut flow, mut empty) = (Flow::Text, true);
        for k in self.boxes(id) {
            match self.flow(k) {
                Flow::Block => return Flow::Block,
                Flow::Atom | Flow::Out => flow = Flow::Atom,
                Flow::Text => empty = false,
                _ => {}
            }
        }
        if empty && self.chip(id) {
            Flow::Atom
        } else {
            flow
        }
    }

    /// Whether an inline element shows as more than its letters.
    fn chip(&self, id: Id) -> bool {
        let s = &self.i(id).cur;
        s.layout.padding != taffy::Rect::zero() || s.layout.border != taffy::Rect::zero() || s.background.a > 0.0 || !s.images.is_empty() || !s.shadows.is_empty() || self.i(id).val(Prop::Background).is_some()
    }

    /// Padding and border of an inline element: top, right, bottom, left. Shares of a width count as none.
    fn rim(&self, id: Id) -> [f32; 4] {
        let (p, b) = (&self.i(id).cur.layout.padding, &self.i(id).cur.border);
        let len = |v: taffy::LengthPercentage| crate::css::style::length_of(v, 0.0);
        [len(p.top) + b[0].width, len(p.right) + b[1].width, len(p.bottom) + b[2].width, len(p.left) + b[3].width]
    }

    /// The text in an inline element, piece by piece.
    fn pieces(&self, id: Id, holder: Id, (under, strike): (bool, bool), out: &mut Vec<Piece>) {
        let inst = self.i(id);
        if let Kind::Text(t) = &inst.node.kind {
            out.push(Piece { text: t.clone(), style: self.i(holder).cur.text.clone(), underline: under, strike, room: (0.0, 0.0), drop: self.i(holder).cur.underline_offset, from: holder });
            return;
        }
        let line = (under || inst.cur.underline.is_some(), strike || inst.cur.strike.is_some());
        let first = out.len();
        for k in self.boxes(id) {
            self.pieces(k, id, line, out);
        }
        if first < out.len() {
            let [_, right, _, left] = self.rim(id);
            out[first].room.0 += left;
            if let Some(last) = out.last_mut() {
                last.room.1 += right;
            }
        }
    }

    fn para(&mut self, a: &mut Arena, id: Id, run: &[Id], goes_on: bool, old: &mut Vec<Para>, kids: &mut Vec<NodeId>) {
        let mut pieces = Vec::new();
        let css = self.i(id).cur.clone();
        for &k in run {
            self.pieces(k, id, (css.underline.is_some(), css.strike.is_some()), &mut pieces);
        }
        if pieces.is_empty() {
            return;
        }
        let mut p = Para::new(pieces, &css);
        p.goes_on = goes_on;
        if let Some(n) = old.iter().position(|o| o.same(&p)) {
            let pieces = std::mem::take(&mut p.pieces);
            p = old.swap_remove(n);
            p.pieces = pieces;
        }
        a.paras.push(p);
        let n = a.paras.len() - 1;
        kids.push(a.add(What::Para(id, n), taffy::Style { display: Display::Block, ..Default::default() }, Vec::new()));
    }

    fn build(&mut self, a: &mut Arena, id: Id, popped: &mut Vec<Id>) -> Option<NodeId> {
        let css = self.i(id).cur.clone();
        if css.layout.display == Display::None {
            return None;
        }
        let mut st = css.layout.clone();
        let inst = self.m(id);
        let mut old = std::mem::take(&mut inst.paras);
        for (prop, measuring) in [(Prop::Width, inst.measure), (Prop::Height, inst.measure)] {
            if if prop == Prop::Width { css.fixed.0 } else { css.fixed.1 } {
                continue;
            }
            let d = match inst.val(prop) {
                None => continue,
                Some(Val::Auto) => Dimension::auto(),
                Some(_) if measuring && inst.motion().and_then(|m| m.animate.as_ref()).is_some_and(|p| p.get(prop) == Some(&[Val::Auto])) => Dimension::auto(),
                Some(v) => {
                    let l = v.len();
                    if l.pct != 0.0 {
                        Dimension::percent(l.pct)
                    } else {
                        Dimension::length(l.px)
                    }
                }
            };
            if prop == Prop::Width {
                st.size.width = d
            } else {
                st.size.height = d
            }
        }
        if let Some(v) = inst.num(Prop::MarginLeft) {
            st.margin.left = LengthPercentageAuto::length(v);
        }
        if css.bars != Bars::None {
            st.scrollbar_width = css.bars.room();
            if inst.gutter.0 {
                st.overflow.x = taffy::Overflow::Scroll;
            }
            if inst.gutter.1 {
                st.overflow.y = taffy::Overflow::Scroll;
            }
        }
        match &inst.node.kind {
            Kind::Box => {}
            kind => {
                let mut wants = Size { width: 0.0, height: 0.0 };
                match kind {
                    Kind::Image(Some(img)) => {
                        wants = Size { width: img.width, height: img.height };
                        if st.size.width.is_auto() != st.size.height.is_auto() && st.aspect_ratio.is_none() {
                            st.aspect_ratio = Some(img.width / img.height.max(1.0));
                        }
                    }
                    Kind::Svg | Kind::Markup(_) => {
                        // Browsers cut an <svg> off at its edge, which also lets it shrink to nothing in a row.
                        for least in [&mut st.min_size.width, &mut st.min_size.height] {
                            if least.is_auto() {
                                *least = LengthPercentageAuto::length(0.0);
                            }
                        }
                        if let Some([_, _, w, h]) = inst.attr("viewBox").and_then(super::svg::view_box) {
                            if st.size.width.is_auto() != st.size.height.is_auto() && st.aspect_ratio.is_none() {
                                st.aspect_ratio = Some(w / h.max(1e-3));
                            }
                            wants = Size { width: 300.0, height: 150.0 };
                        }
                    }
                    Kind::Field(f) => {
                        let line = a.gfx.line(&css.text).0;
                        wants = Size { width: css.text.size * 12.0, height: line * if f.multiline { f.rows.max(1) as f32 } else { 1.0 } };
                        if f.grows {
                            wants.height = wants.height.max(inst.edit.as_ref().map_or(0.0, |e| e.tall));
                        }
                    }
                    _ => {}
                }
                st.display = Display::Block;
                let n = a.add(What::Element(id), st, Vec::new());
                a.slots[usize::from(n)].wants = Some(wants);
                return Some(n);
            }
        }
        let mut flows = st.display == Display::Block;
        if flows && inst.node.tag.starts_with("display:inline-block") {
            // A button keeps its content in the middle of its height.
            (st.display, st.flex_direction, st.justify_content) = (Display::Flex, FlexDirection::Column, JustifyContent::CENTER);
            st.align_items = AlignItems::STRETCH;
            flows = true;
        }
        let all = self.boxes(id);
        let mut kids: Vec<NodeId> = Vec::with_capacity(all.len());
        let mut line: Vec<Id> = Vec::new();
        for (n, &k) in all.iter().enumerate() {
            let flow = self.flow(k);
            let inline = flow == Flow::Text && (flows || matches!(self.i(k).node.kind, Kind::Text(_))) || flows && flow == Flow::Atom;
            if inline {
                line.push(k);
            }
            if !line.is_empty() && (!inline && !matches!(flow, Flow::Gone | Flow::Popped) || n + 1 == all.len()) {
                let run = std::mem::take(&mut line);
                self.line(a, id, &run, &mut old, &mut kids, popped);
            }
            match flow {
                Flow::Popped => popped.push(k),
                Flow::Gone => self.hide(k),
                _ if !inline => kids.extend(self.build(a, k, popped)),
                _ => {}
            }
        }
        if !line.is_empty() {
            self.line(a, id, &line, &mut old, &mut kids, popped);
        }
        Some(a.add(What::Element(id), st, kids))
    }

    /// Inline content in a row: plain text, or text with small boxes in it.
    fn line(&mut self, a: &mut Arena, id: Id, run: &[Id], old: &mut Vec<Para>, kids: &mut Vec<NodeId>, popped: &mut Vec<Id>) {
        if run.iter().all(|k| self.flow(*k) == Flow::Text) {
            return self.para(a, id, run, false, old, kids);
        }
        let text = self.i(id).cur.text.clone();
        let mut parts = vec![a.strut(&text)];
        let mut words: Vec<Id> = Vec::new();
        for &k in run {
            if self.flow(k) == Flow::Text {
                words.push(k);
                continue;
            }
            if !words.is_empty() {
                self.para(a, id, &std::mem::take(&mut words), true, old, &mut parts);
            }
            parts.extend(self.build(a, k, popped));
        }
        if !words.is_empty() {
            self.para(a, id, &words, false, old, &mut parts);
        }
        let style = taffy::Style {
            display: Display::Flex,
            // A box by itself stays on its line, however little room there is; the strut does not count.
            flex_wrap: if run.len() == 1 || matches!(text.wrap, Wrap::NoWrap | Wrap::Pre) { FlexWrap::NoWrap } else { FlexWrap::Wrap },
            align_items: AlignItems::BASELINE,
            justify_content: match text.align {
                Align::Left => JustifyContent::START,
                Align::Center => JustifyContent::CENTER,
                Align::Right => JustifyContent::END,
            },
            ..Default::default()
        };
        kids.push(a.add(What::Line, style, parts));
    }

    fn hide(&mut self, id: Id) {
        if self.i(id).shown {
            self.m(id).shown = false;
        }
        for k in self.i(id).kids.clone() {
            self.hide(k);
        }
    }

    /// Gives every element its box.
    pub fn layout(&mut self) {
        let waiting: Vec<Id> = self.ids().filter(|id| self.i(*id).measure).collect();
        if !waiting.is_empty() {
            // Once with those elements as large as their content wants, to know where they are headed.
            self.lay();
            let (now, over, down) = (self.now, self.over.clone(), self.down.clone());
            for id in waiting {
                let inst = self.m(id);
                inst.measure = false;
                inst.mover.size = (inst.at.w, inst.at.h);
                if let Some(m) = &inst.node.motion {
                    inst.mover.aim(m, over.contains(&id), down.contains(&id), now);
                }
            }
        }
        for _ in 0..3 {
            self.lay();
            if !self.gutters() {
                break;
            }
        }
        for id in self.ids().collect::<Vec<_>>() {
            let inst = self.m(id);
            if !inst.shown {
                continue;
            }
            inst.mover.size = (inst.at.w, inst.at.h);
            let (x, y) = inst.max_scroll();
            inst.scroll = (inst.scroll.0.clamp(0.0, x), inst.scroll.1.clamp(0.0, y));
        }
    }

    /// Scroll bars take room only where there is something to scroll to, or where it is kept for them.
    fn gutters(&mut self) -> bool {
        let mut changed = false;
        for id in self.ids().collect::<Vec<_>>() {
            let gfx = self.gfx.clone();
            let inst = self.m(id);
            if let (Kind::Field(f), Some(e), true) = (&inst.node.kind, &mut inst.edit, inst.shown) {
                let tall = e.height(&gfx, f, &inst.cur, inst.at.w);
                changed |= f.grows && (tall - e.tall).abs() > 0.1;
                e.tall = tall;
                inst.content = (0.0, tall + super::field::pad(&inst.cur, inst.at.w).1);
            }
            let inst = self.m(id);
            if !inst.shown || inst.cur.bars == Bars::None || !(inst.cur.scroll_x || inst.cur.scroll_y) {
                continue;
            }
            let (w, h) = inst.client();
            let want = (inst.cur.scroll_x && inst.content.0 > w + 0.5, inst.cur.scroll_y && inst.content.1 > h + 0.5);
            // Once there, it stays for this layout: taking it away could bring it straight back.
            let want = (want.0 || inst.gutter.0 && inst.content.0 > w, want.1 || inst.gutter.1 && inst.content.1 > h || inst.cur.scroll_y && inst.cur.keeps_gutter);
            if want != inst.gutter {
                inst.gutter = want;
                changed = true;
            }
        }
        changed
    }

    fn lay(&mut self) {
        let gfx = self.gfx.clone();
        let mut a = Arena::new(&gfx, std::mem::take(&mut self.laid));
        let mut popped = Vec::new();
        let Some(root) = self.build(&mut a, self.root, &mut popped) else { return };
        a.run(root, self.viewport.0, self.viewport.1);
        self.read(&mut a, 0, pt(0.0, 0.0));
        let mut done = 0;
        while let Some(id) = popped.pop() {
            done = done.max(a.slots.len());
            let Some(node) = self.build_popped(&mut a, id, &mut popped) else { continue };
            let Some(was) = self.i(id).popped else { continue };
            a.run(node, was.w, was.h);
            let from = self.boxed_parent(id).map_or(pt(0.0, 0.0), |p| pt(self.i(p).at.x, self.i(p).at.y));
            self.read(&mut a, done, pt(from.x + was.x, from.y + was.y));
        }
        let mut paras: Vec<Option<Para>> = std::mem::take(&mut a.paras).into_iter().map(Some).collect();
        for s in &a.slots {
            if let What::Para(owner, n) = s.what {
                self.m(owner).paras.extend(paras[n].take());
            }
        }
        self.laid = a.slots;
    }

    fn build_popped(&mut self, a: &mut Arena, id: Id, popped: &mut Vec<Id>) -> Option<NodeId> {
        let was = self.i(id).popped?;
        let n = self.build(a, id, popped)?;
        let st = &mut a.slots[usize::from(n)].style;
        st.position = Position::Relative;
        st.inset = taffy::Rect::auto();
        st.margin = taffy::Rect::zero();
        st.size = Size { width: Dimension::length(was.w), height: Dimension::length(was.h) };
        Some(n)
    }

    /// Copies boxes out of a layout, from slot `first` on, moved by `by`.
    fn read(&mut self, a: &mut Arena, first: usize, by: Point) {
        for s in &a.slots[first..] {
            if let What::Element(id) = s.what {
                let over = s.out.scrollable_overflow_rect;
                let inst = self.m(id);
                (inst.shown, inst.inlined) = (true, false);
                inst.at = s.at.offset(by.x, by.y);
                inst.content = (over.right, over.bottom);
                if inst.cur.scroll_x || inst.cur.scroll_y {
                    inst.content = a.reach(s);
                }
            }
        }
        // Elements have their boxes now, so what is within them can be placed.
        for s in &a.slots[first..] {
            if let What::Para(owner, n) = s.what {
                let at = s.at.offset(by.x, by.y);
                let o = self.i(owner).at;
                a.paras[n].rect = rect(at.x - o.x, at.y - o.y, at.w, at.h);
                // Measuring may have tried other widths last.
                a.paras[n].at(&self.gfx, at.w);
                self.inline_boxes(&mut a.paras[n], owner, at);
            }
        }
    }

    /// Boxes for elements that are only a stretch of text, so they can be pointed at.
    fn inline_boxes(&mut self, para: &mut Para, owner: Id, at: Rect) {
        let mut seen: Vec<(Id, u32, u32)> = Vec::new();
        let mut from = 0;
        for p in &para.pieces {
            let len = p.text.encode_utf16().count() as u32;
            let mut e = p.from;
            while e != owner {
                match seen.iter_mut().find(|s| s.0 == e) {
                    Some(s) => s.2 = from + len,
                    None => seen.push((e, from, from + len)),
                }
                match self.i(e).parent {
                    Some(up) => e = up,
                    None => break,
                }
            }
            from += len;
        }
        para.chips.clear();
        for (id, a, b) in seen {
            let mut spans = para.spans(&self.gfx, at.w, a, b);
            if self.chip(id) {
                // As tall as its own letters and what is around them, wherever the line's edges are.
                let ([top, _, bottom, _], (up, down)) = (self.rim(id), self.gfx.letters(&self.i(id).cur.text));
                let baseline = para.at(&self.gfx, at.w).map_or(0.0, |p| p.baseline);
                for s in &mut spans {
                    *s = rect(s.x, s.y + baseline - up - top, s.w, up + down + top + bottom);
                }
                para.chips.push((id, spans.clone()));
            }
            let inst = self.m(id);
            (inst.shown, inst.inlined) = (true, true);
            inst.at = spans.into_iter().fold(Rect::default(), |r, s| r.union(&s)).offset(at.x, at.y);
        }
    }

    // ---- after the layout

    /// Where an element shows in the window: with scrolling and transforms, as an upright box.
    pub fn visible(&self, id: Id) -> Rect {
        self.boxed(id, self.to_window(id))
    }
    /// Where it will show once its own glide is over, if nothing else moves.
    fn headed(&self, id: Id) -> Rect {
        let inst = self.i(id);
        let [x, y, ..] = inst.glide.as_ref().map_or([0.0; 4], Glide::now);
        let own = if inst.stacks() { inst.matrix(self.now).then(Matrix::translate(-x, -y)) } else { Matrix::IDENTITY };
        self.boxed(id, self.placed(id, own))
    }
    fn boxed(&self, id: Id, m: Matrix) -> Rect {
        let r = self.i(id).at;
        let at = |x: f32, y: f32| m.apply(pt(x, y));
        let c = [at(0.0, 0.0), at(r.w, 0.0), at(0.0, r.h), at(r.w, r.h)];
        let (x0, x1) = (c.iter().map(|p| p.x).fold(f32::MAX, f32::min), c.iter().map(|p| p.x).fold(f32::MIN, f32::max));
        let (y0, y1) = (c.iter().map(|p| p.y).fold(f32::MAX, f32::min), c.iter().map(|p| p.y).fold(f32::MIN, f32::max));
        rect(x0, y0, x1 - x0, y1 - y0)
    }

    /// From an element's own box, its corner at (0, 0), to the window.
    pub fn to_window(&self, id: Id) -> Matrix {
        let inst = self.i(id);
        self.placed(id, if inst.stacks() { inst.matrix(self.now) } else { Matrix::IDENTITY })
    }
    fn placed(&self, id: Id, m: Matrix) -> Matrix {
        let inst = self.i(id);
        match self.boxed_parent(id) {
            Some(p) => {
                let up = self.i(p);
                let fixed = inst.cur.layout.position == Position::Fixed;
                let scroll = if fixed { (0.0, 0.0) } else { up.scroll };
                m.then(Matrix::translate(inst.at.x - up.at.x - scroll.0, inst.at.y - up.at.y - scroll.1)).then(self.to_window(p))
            }
            None => m.then(Matrix::translate(inst.at.x, inst.at.y)),
        }
    }

    /// The elements that glide, before the layout changes under them: where each shows, and where it is
    /// headed. The layout must be up to date, or what springs moved since is taken for a change.
    pub fn note(&self) -> Vec<(Id, Rect, Rect)> {
        self.ids().filter(|id| self.i(*id).shown && self.i(*id).motion().is_some_and(|m| m.layout != LayoutMove::None || m.shared.is_some())).map(|id| (id, self.visible(id), self.headed(id))).collect()
    }

    /// Sends off those whose box has changed since `before`.
    pub fn glide(&mut self, before: &[(Id, Rect, Rect)], calm: bool) {
        let now = self.now;
        let shared: Vec<(Rc<str>, Id)> = self.ids().filter(|id| !self.i(*id).leaving).filter_map(|id| Some((self.i(id).motion()?.shared.clone()?, id))).collect();
        for id in self.ids().collect::<Vec<_>>() {
            let inst = self.i(id);
            let Some(m) = inst.motion() else { continue };
            if !inst.shown || calm {
                continue;
            }
            let (kind, trans) = (m.layout, m.trans.clone());
            if inst.glide.is_some() {
                // Already on its way there: starting again would hold it back at every build.
                let is = self.headed(id);
                let near = |a: f32, b: f32| (a - b).abs() <= 0.5;
                if before.iter().any(|(b, _, to)| *b == id && near(to.x, is.x) && near(to.y, is.y) && near(to.w, is.w) && near(to.h, is.h)) {
                    continue;
                }
            }
            let was = match &m.shared {
                // Where the one that had the name was a moment ago. One long gone is not come from.
                Some(name) => self.shared.get(name).and_then(|had| before.iter().find(|b| b.0 == *had)).map(|b| b.1),
                None if kind == LayoutMove::None => continue,
                None => before.iter().find(|b| b.0 == id).map(|b| b.1),
            };
            let Some(was) = was else { continue };
            let full = kind == LayoutMove::Full || m.shared.is_some();
            // Where it would show if it were not gliding already.
            self.m(id).glide = None;
            let is = self.visible(id);
            let off = [was.x - is.x, was.y - is.y, if full { was.w - is.w } else { 0.0 }, if full { was.h - is.h } else { 0.0 }];
            if off.iter().any(|v| v.abs() > 0.5) {
                self.m(id).glide = Some(Glide::new(off, &trans, now));
                self.m(id).glide.as_mut().expect("just set").tick(now);
            }
        }
        self.shared.clear();
        for (name, id) in shared {
            if self.i(id).shown {
                self.shared.insert(name, id);
            }
        }
    }

    /// Moves every animation on. Returns (something moves, the layout is affected).
    pub fn tick(&mut self) -> (bool, bool) {
        let now = self.now;
        let (mut moving, mut layout) = (false, false);
        let mut rested: Vec<Rc<dyn Fn()>> = Vec::new();
        for id in self.ids().collect::<Vec<_>>() {
            let inst = self.m(id);
            if inst.mover.moving() {
                let (m, l) = inst.mover.tick(now);
                moving = true;
                layout |= l;
                if !m {
                    rested.extend(inst.motion().and_then(|m| m.done.clone()));
                }
            }
            if let Some(m) = &inst.node.motion {
                for (prop, v) in &m.bound {
                    layout |= v.moved(now) && prop.lays_out();
                }
            }
            if let Some(g) = &mut inst.glide {
                moving = true;
                if !g.tick(now) {
                    inst.glide = None;
                }
            }
            if let Some((from, to, start)) = inst.scroll_to {
                // About how long a browser takes over a wheel's notch.
                let k = ((now - start) / 0.18).min(1.0) as f32;
                let e = super::motion::EASE_OUT.at(k);
                let (x, y) = inst.max_scroll();
                inst.scroll = ((from.0 + (to.0 - from.0) * e).clamp(0.0, x), (from.1 + (to.1 - from.1) * e).clamp(0.0, y));
                if k >= 1.0 {
                    inst.scroll_to = None;
                }
                moving = true;
            }
        }
        // Remember where shared elements are while they can still be asked.
        rested.iter().for_each(|f| f());
        (moving, layout)
    }

    /// Whether anything on screen moves for ever: a spinner, a pulse, a canvas that plays.
    pub fn plays(&self) -> bool {
        self.ids().any(|id| {
            let i = self.i(id);
            i.shown && (i.played.is_some() || matches!(i.node.kind, Kind::Canvas(_, true)))
        })
    }

    /// Points `while_hover` and `while_tap` at the pointer's new state.
    pub fn aim(&mut self, ids: &[Id]) {
        let now = self.now;
        for &id in ids {
            if !self.live(id) {
                continue;
            }
            let (hover, tap) = (self.over.contains(&id), self.down.contains(&id));
            let inst = self.m(id);
            if inst.leaving || inst.measure {
                continue;
            }
            if let Some(m) = &inst.node.motion {
                if m.hover.is_some() || m.tap.is_some() {
                    inst.mover.aim(m, hover, tap, now);
                }
            }
        }
    }

    /// Whether anything is on its way somewhere.
    pub fn moving(&self) -> bool {
        self.ids().any(|id| {
            let i = self.i(id);
            i.mover.moving() || i.glide.is_some() || i.scroll_to.is_some()
        })
    }
    /// Something is on its way to where it will rest.
    pub fn arriving(&self) -> bool {
        self.ids().any(|id| {
            let i = self.i(id);
            i.mover.arriving() || i.glide.is_some() || i.scroll_to.is_some()
        })
    }

    pub fn vars(&self) -> &Vars {
        &self.vars
    }
    pub fn set_vars(&mut self, vars: Vars) {
        self.vars = vars;
        for id in self.ids().collect::<Vec<_>>() {
            self.m(id).seen = None;
        }
        self.restless = true;
    }

    pub fn scroll_to(&mut self, id: Id, to: (f32, f32), glide: bool) {
        let now = self.now;
        let i = self.m(id);
        let most = i.max_scroll();
        let to = (to.0.clamp(0.0, most.0), to.1.clamp(0.0, most.1));
        if glide {
            i.scroll_to = Some((i.scroll, to, now));
        } else {
            (i.scroll, i.scroll_to) = (to, None);
        }
    }

    /// What scrolls an element up and down: the nearest it is in that can.
    pub fn scroller(&self, id: Id) -> Option<Id> {
        self.path(id).into_iter().skip(1).find(|s| self.i(*s).cur.scroll_y)
    }

    // ---- handles

    /// Tells handles where their elements are. True when a view that read one has to be built again.
    pub fn report(&mut self) -> bool {
        let mut again = false;
        for id in self.ids() {
            let i = self.i(id);
            let Some(h) = i.node.extra.as_ref().and_then(|e| e.handle.as_ref()) else { continue };
            let (rect, laid) = (i.shown.then(|| self.visible(id)), i.shown.then_some(i.at));
            let near = |a: f32, b: f32| (a - b).abs() < 0.05;
            let still = match (h.0.rect.get(), rect) {
                (Some(a), Some(b)) => near(a.x, b.x) && near(a.y, b.y) && near(a.w, b.w) && near(a.h, b.h),
                (a, b) => a.is_none() == b.is_none(),
            };
            let as_large = match (h.0.laid.get(), laid) {
                (Some(a), Some(b)) => near(a.w, b.w) && near(a.h, b.h),
                (a, b) => a.is_none() == b.is_none(),
            } && near(h.0.content.get().0, i.content.0)
                && near(h.0.content.get().1, i.content.1);
            // Its size stays the one last told of, so that a slow change adds up until it counts.
            h.0.laid.set(match (h.0.laid.get(), laid) {
                (Some(old), Some(new)) if as_large => Some(Rect { w: old.w, h: old.h, ..new }),
                _ => laid,
            });
            if !still {
                h.0.rect.set(rect);
                again |= h.0.watched.get();
            }
            if !as_large {
                h.0.content.set(i.content);
                again |= h.0.measured.get();
            }
            h.0.scroll.set(i.scroll);
            h.0.around.set(self.scroller(id).map(|s| Around { rect: self.visible(s), scroll: self.i(s).scroll.1, most: self.i(s).max_scroll().1 }));
        }
        again
    }
    pub fn asks(&self) -> Vec<(Id, super::node::Ask)> {
        let mut out = Vec::new();
        for id in self.ids() {
            if let Some(h) = self.i(id).node.extra.as_ref().and_then(|e| e.handle.as_ref()) {
                out.extend(h.0.asks.borrow_mut().drain(..).map(|a| (id, a)));
            }
        }
        out
    }

    // ---- focus

    pub fn takes_focus(&self, id: Id) -> bool {
        let i = self.i(id);
        i.shown && !i.disabled() && i.node.extra.as_ref().is_some_and(|e| e.focusable == Some(true))
    }
    /// Where Tab goes from here.
    pub fn next_focus(&self, forward: bool) -> Option<Id> {
        fn walk(t: &Tree, id: Id, out: &mut Vec<Id>) {
            if t.takes_focus(id) && t.i(id).cur.text.visible {
                out.push(id);
            }
            t.i(id).kids.iter().for_each(|k| walk(t, *k, out));
        }
        let mut all = Vec::new();
        walk(self, self.root, &mut all);
        if !forward {
            all.reverse();
        }
        let at = self.focus.and_then(|f| all.iter().position(|a| *a == f));
        all.get(at.map_or(0, |n| (n + 1) % all.len())).copied()
    }
    /// Scrolls whatever holds it so that it can be seen.
    pub fn reveal(&mut self, id: Id) {
        for up in self.path(id).into_iter().skip(1) {
            let (is, box_) = (self.visible(id), self.visible(up));
            let i = self.i(up);
            let most = i.max_scroll();
            if most == (0.0, 0.0) {
                continue;
            }
            let shift = |a: f32, b: f32, from: f32, to: f32| {
                if a < from {
                    a - from
                } else if b > to {
                    b - to
                } else {
                    0.0
                }
            };
            let to = (i.scroll.0 + shift(is.x, is.right(), box_.x, box_.right()), i.scroll.1 + shift(is.y, is.bottom(), box_.y, box_.bottom()));
            self.scroll_to(up, to, false);
        }
    }
}

thread_local! {
    static UNKNOWN: std::cell::RefCell<std::collections::BTreeSet<String>> = const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}

/// Class names used so far that the stylesheet has nothing for: a slip, or dead in the original too.
pub fn unknown_classes() -> Vec<String> {
    UNKNOWN.with_borrow(|u| u.iter().cloned().collect())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flow {
    Gone,
    Text,
    /// A box in a line.
    Atom,
    Block,
    /// `absolute` or `fixed`.
    Out,
    Popped,
}

fn flatten(kids: Vec<Node>) -> Vec<Node> {
    let mut out = Vec::with_capacity(kids.len());
    for k in kids {
        if matches!(k.kind, Kind::Group) && k.key.is_none() {
            out.extend(flatten(k.kids));
        } else {
            out.push(k);
        }
    }
    out
}
