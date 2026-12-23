//! Hooks: how a view remembers things, hears about changes and talks to the rest of the app.
//!
//! A view is a function from `&Cx` to `Node`. What it asks to remember is found again by where in
//! the source it asked and which `scope` it is in, so give each item of a list its own scope.
use super::motion::{Mv, Trans};
use super::node::Key;
use crate::geom::{Point, Rect};
use crate::gfx::Image;
use chrono::{DateTime, FixedOffset, TimeDelta, Timelike};
use serde_json::Value;
use std::any::Any;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::panic::Location;
use std::rc::Rc;

/// The rest of the app, as the views see it.
pub trait Bridge {
    /// Ask for something; the answer comes back on this thread through `Rt::reply`.
    fn invoke(&self, channel: &str, args: Vec<Value>, ticket: u64);
    /// Tell it something.
    fn send(&self, channel: &str, value: Value);
}

/// Says the time. Tests hold it still.
pub trait Clock {
    fn wall(&self) -> DateTime<FixedOffset>;
}

/// The computer's clock.
pub struct SystemClock;
impl Clock for SystemClock {
    fn wall(&self) -> DateTime<FixedOffset> {
        chrono::Local::now().fixed_offset()
    }
}

type Job = Box<dyn FnOnce()>;
type Listener = (u64, Rc<dyn Fn(&Value)>);
type PointerEar = Rc<dyn Fn(Option<Point>)>;

struct Timer {
    id: u64,
    at: f64,
    every: Option<f64>,
    run: Rc<RefCell<Option<Box<dyn FnMut()>>>>,
}

/// One window's running state, shared by everything its views hold on to.
pub struct Rt {
    pub(crate) dirty: Cell<bool>,
    /// Seconds on a clock that only goes forward.
    now: Cell<f64>,
    clock: Rc<dyn Clock>,
    bridge: Rc<dyn Bridge>,
    ids: Cell<u64>,
    pass: Cell<u64>,
    timers: RefCell<Vec<Timer>>,
    replies: RefCell<HashMap<u64, Box<dyn FnOnce(Value)>>>,
    listeners: RefCell<HashMap<String, Vec<Listener>>>,
    pub(crate) keys: RefCell<Vec<(u64, super::node::Handler)>>,
    pub(crate) presses: RefCell<Vec<(u64, super::node::Handler)>>,
    after: RefCell<Vec<Job>>,
    pub(crate) pointers: RefCell<Vec<(u64, PointerEar)>>,
    pub(crate) live: Rc<RefCell<Vec<Mv>>>,
    /// The view read a moving value, so it is built again on every frame while that moves.
    followed: RefCell<Vec<Mv>>,
    stores: RefCell<HashMap<&'static str, Rc<dyn Any>>>,
    films: RefCell<HashMap<&'static str, Film>>,
    pub(crate) calm: Cell<bool>,
    pub(crate) viewport: Cell<(f32, f32)>,
    /// Where the window's corner is on the desktop.
    pub(crate) origin: Cell<Option<Point>>,
    pub(crate) copied: RefCell<Option<String>>,
}

impl Rt {
    pub(crate) fn new(bridge: Rc<dyn Bridge>, clock: Rc<dyn Clock>) -> Rc<Rt> {
        Rc::new(Rt {
            dirty: Cell::new(true),
            now: Cell::new(0.0),
            clock,
            bridge,
            ids: Cell::new(1),
            pass: Cell::new(0),
            timers: RefCell::default(),
            replies: RefCell::default(),
            listeners: RefCell::default(),
            keys: RefCell::default(),
            presses: RefCell::default(),
            pointers: RefCell::default(),
            after: RefCell::default(),
            live: Rc::default(),
            followed: RefCell::default(),
            stores: RefCell::default(),
            films: RefCell::default(),
            calm: Cell::new(false),
            viewport: Cell::new((0.0, 0.0)),
            origin: Cell::new(None),
            copied: RefCell::default(),
        })
    }
    pub(crate) fn pass(&self) -> u64 {
        self.pass.get()
    }
    fn id(&self) -> u64 {
        self.ids.replace(self.ids.get() + 1)
    }
    pub fn now(&self) -> f64 {
        self.now.get()
    }

    /// The window is gone. What is still waited for holds on to the page, and the page to it: all of
    /// it is let go of, since nothing would ever come to take it out.
    pub(crate) fn end(&self) {
        let _ = (self.timers.take(), self.replies.take(), self.listeners.take(), self.keys.take());
        let _ = (self.presses.take(), self.after.take(), self.pointers.take(), self.followed.take());
        let _ = (self.stores.take(), self.films.take(), self.live.take());
    }

    /// The answer to an `invoke`.
    pub(crate) fn reply(&self, ticket: u64, value: Value) {
        let f = self.replies.borrow_mut().remove(&ticket);
        if let Some(f) = f {
            f(value);
        }
    }
    /// Something happened elsewhere in the app.
    pub(crate) fn emit(&self, channel: &str, value: &Value) {
        let list: Vec<_> = self.listeners.borrow().get(channel).into_iter().flatten().map(|l| l.1.clone()).collect();
        list.iter().for_each(|f| f(value));
    }

    pub(crate) fn clock(&self, now: f64) {
        self.now.set(now.max(self.now.get()));
    }
    pub(crate) fn advance(&self, now: f64) -> bool {
        self.clock(now);
        let now = self.now.get();
        // One pass over what is due; anything they add waits for its own time.
        let due: Vec<_> = {
            let mut timers = self.timers.borrow_mut();
            let mut due: Vec<(f64, u64, Rc<_>)> = Vec::new();
            timers.retain_mut(|t| {
                if t.at > now {
                    return true;
                }
                due.push((t.at, t.id, t.run.clone()));
                match t.every {
                    // Missed turns are not made up for.
                    Some(every) => {
                        t.at = (t.at + every).max(now + every * 0.5);
                        true
                    }
                    None => false,
                }
            });
            due.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            due
        };
        for (_, _, run) in due {
            let f = run.borrow_mut().take();
            if let Some(mut f) = f {
                f();
                let mut slot = run.borrow_mut();
                if slot.is_none() {
                    *slot = Some(f);
                }
            }
        }
        let live: Vec<Mv> = self.live.borrow().clone();
        let still: Vec<Mv> = live.iter().filter(|v| v.tick(now)).cloned().collect();
        if self.followed.borrow().iter().any(|v| live.contains(v)) {
            self.dirty.set(true);
        }
        let moved = !live.is_empty();
        *self.live.borrow_mut() = still;
        moved
    }
    pub(crate) fn pointed(&self, at: Option<Point>) {
        let list: Vec<PointerEar> = self.pointers.borrow().iter().map(|l| l.1.clone()).collect();
        list.iter().for_each(|f| f(at));
    }
    /// When the next timer is due.
    pub(crate) fn next_timer(&self) -> Option<f64> {
        self.timers.borrow().iter().map(|t| t.at).min_by(f64::total_cmp)
    }

    fn timer(&self, secs: f64, every: Option<f64>, f: Box<dyn FnMut()>) -> u64 {
        let id = self.id();
        self.timers.borrow_mut().push(Timer { id, at: self.now.get() + secs, every, run: Rc::new(RefCell::new(Some(f))) });
        id
    }
    fn cancel(&self, id: u64) {
        let gone = {
            let mut timers = self.timers.borrow_mut();
            timers.iter().position(|t| t.id == id).map(|i| timers.swap_remove(i))
        };
        drop(gone);
    }

    pub(crate) fn begin(&self) {
        self.pass.set(self.pass.get() + 1);
        self.dirty.set(false);
        self.followed.borrow_mut().clear();
    }
    /// Runs what the views asked to have done once they were on screen.
    pub(crate) fn finish(&self) {
        for job in self.after.take() {
            job();
        }
    }
}

type Place = (&'static Location<'static>, u32);

/// What one part of the view remembers.
#[derive(Default)]
pub(crate) struct Scope {
    seen: Cell<u64>,
    counts: RefCell<HashMap<&'static Location<'static>, u32>>,
    keys: RefCell<HashMap<Key, u32>>,
    slots: RefCell<HashMap<Place, Rc<dyn Any>>>,
    kids: RefCell<HashMap<(Key, u32), Rc<Scope>>>,
    /// Undone when this part goes away.
    cleanups: RefCell<HashMap<Place, Job>>,
}

impl Scope {
    fn visit(&self, pass: u64) {
        if self.seen.replace(pass) != pass {
            self.counts.borrow_mut().clear();
            self.keys.borrow_mut().clear();
        }
    }
    fn place(&self, at: &'static Location<'static>) -> Place {
        let mut counts = self.counts.borrow_mut();
        let n = counts.entry(at).or_insert(0);
        *n += 1;
        (at, *n)
    }
    /// Forgets the parts that were not visited in this pass.
    pub(crate) fn sweep(&self, pass: u64) {
        let gone: Vec<Rc<Scope>> = {
            let mut kids = self.kids.borrow_mut();
            let keys: Vec<_> = kids.iter().filter(|(_, s)| s.seen.get() != pass).map(|(k, _)| k.clone()).collect();
            keys.iter().filter_map(|k| kids.remove(k)).collect()
        };
        gone.iter().for_each(|s| s.end());
        let kept: Vec<Rc<Scope>> = self.kids.borrow().values().cloned().collect();
        kept.iter().for_each(|s| s.sweep(pass));
    }
    pub(crate) fn end(&self) {
        let kids: Vec<Rc<Scope>> = self.kids.borrow_mut().drain().map(|(_, s)| s).collect();
        kids.iter().for_each(|s| s.end());
        let undo: Vec<Job> = self.cleanups.borrow_mut().drain().map(|(_, f)| f).collect();
        undo.into_iter().for_each(|f| f());
    }
}

struct Given {
    value: Rc<dyn Any>,
    outer: Option<Rc<Given>>,
}

/// What a view builds with.
#[derive(Clone)]
pub struct Cx {
    pub(crate) rt: Rc<Rt>,
    pub(crate) scope: Rc<Scope>,
    given: Option<Rc<Given>>,
}

/// Something remembered between builds. Changing it builds the view again.
pub struct State<T>(Rc<Cellar<T>>);

struct Cellar<T> {
    value: RefCell<T>,
    rt: Rc<Rt>,
}

impl<T> Clone for State<T> {
    fn clone(&self) -> Self {
        State(self.0.clone())
    }
}

impl<T: 'static> State<T> {
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        f(&self.0.value.borrow())
    }
    /// Change it in place.
    pub fn update<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        self.0.rt.dirty.set(true);
        f(&mut self.0.value.borrow_mut())
    }
    /// Replace it even though nobody can tell whether it changed.
    pub fn put(&self, v: T) {
        self.0.rt.dirty.set(true);
        let old = self.0.value.replace(v);
        drop(old);
    }
    /// Change it without building the view again, as a React ref does.
    pub fn quiet<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        f(&mut self.0.value.borrow_mut())
    }
}
impl<T: Clone + 'static> State<T> {
    pub fn get(&self) -> T {
        self.0.value.borrow().clone()
    }
}
impl<T: PartialEq + 'static> State<T> {
    /// Setting what it already is does nothing.
    pub fn set(&self, v: T) {
        if *self.0.value.borrow() != v {
            self.put(v);
        }
    }
}
impl State<bool> {
    pub fn toggle(&self) {
        self.set(!self.get());
    }
}

/// How often a view that shows the time has to be built again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Every {
    Second,
    Minute,
}

/// What undoes an effect; `()` when nothing does.
pub trait Undo {
    fn into_job(self) -> Option<Job>;
}
impl Undo for () {
    fn into_job(self) -> Option<Job> {
        None
    }
}
impl<F: FnOnce() + 'static> Undo for F {
    fn into_job(self) -> Option<Job> {
        Some(Box::new(self))
    }
}

/// A running timer. Dropping it lets it run; `cancel` stops it.
#[derive(Clone)]
pub struct Timeout(u64, Rc<Rt>);
impl Timeout {
    pub fn cancel(&self) {
        self.1.cancel(self.0);
    }
}

/// Pictures the app keeps sending: what is behind the window, a video. A canvas holds on to one and
/// draws whatever it shows last.
#[derive(Clone, Default)]
pub struct Film(Rc<RefCell<Option<(Rc<Image>, Rect)>>>);
impl Film {
    /// The newest picture and its place in the window.
    pub fn frame(&self) -> Option<(Rc<Image>, Rect)> {
        self.0.borrow().clone()
    }
    pub fn rolling(&self) -> bool {
        self.0.borrow().is_some()
    }
}
impl Rt {
    pub(crate) fn film(&self, name: &'static str) -> Film {
        self.films.borrow_mut().entry(name).or_default().clone()
    }
    /// Whether anything on show draws it.
    pub(crate) fn watching(&self, name: &str) -> bool {
        self.films.borrow().get(name).is_some_and(|f| Rc::strong_count(&f.0) > 1)
    }
    pub(crate) fn project(&self, name: &'static str, frame: Option<(Rc<Image>, Rect)>) {
        let f = self.film(name);
        // The first picture, and the last, change more than the picture.
        if f.0.replace(frame).is_some() != f.rolling() {
            self.dirty.set(true);
        }
    }
}

/// The parts of a `Cx` that event handlers and callbacks may keep.
#[derive(Clone)]
pub struct App(Rc<Rt>);

impl App {
    /// Ask the app for something.
    pub fn ask(&self, channel: &str, args: Vec<Value>, then: impl FnOnce(Value) + 'static) {
        let ticket = self.0.id();
        self.0.replies.borrow_mut().insert(ticket, Box::new(then));
        self.0.bridge.invoke(channel, args, ticket);
    }
    /// Have the app do something, whatever comes of it.
    pub fn invoke(&self, channel: &str, args: Vec<Value>) {
        self.0.bridge.invoke(channel, args, 0);
    }
    pub fn send(&self, channel: &str, value: Value) {
        self.0.bridge.send(channel, value);
    }
    /// `navigator.clipboard.writeText`: whoever has the window collects it with `Page::copied`.
    pub fn copy(&self, text: impl Into<String>) {
        *self.0.copied.borrow_mut() = Some(text.into());
    }
    /// Once, after so many seconds.
    pub fn after(&self, secs: f64, f: impl FnOnce() + 'static) -> Timeout {
        let mut f = Some(f);
        let id = self.0.timer(
            secs,
            None,
            Box::new(move || {
                if let Some(f) = f.take() {
                    f();
                }
            }),
        );
        Timeout(id, self.0.clone())
    }
    /// Goes through these values from the first, again each time it is asked: a reaction, not a place to be.
    pub fn play(&self, v: &Mv, frames: &[f32], trans: &Trans) {
        v.play(frames, trans, self.0.now.get());
    }
    pub fn glide(&self, v: &Mv, to: f32, trans: &Trans) {
        v.to(to, trans, self.0.now());
    }
    pub fn fling(&self, v: &Mv, to: f32, velocity: f32, trans: &Trans) {
        v.fling(to, velocity, trans, self.0.now());
    }
    /// Seconds on a clock that only goes forward.
    pub fn seconds(&self) -> f64 {
        self.0.now()
    }
    pub fn wall(&self) -> DateTime<FixedOffset> {
        self.0.clock.wall()
    }
    pub fn viewport(&self) -> (f32, f32) {
        self.0.viewport.get()
    }
    /// A place in this window as a place on the desktop, in the same pixels. None until the window says where it is.
    pub fn on_desktop(&self, x: f32, y: f32) -> Option<Point> {
        self.0.origin.get().map(|o| Point { x: o.x + x, y: o.y + y })
    }
    pub fn refresh(&self) {
        self.0.dirty.set(true);
    }
}

impl Cx {
    pub(crate) fn root(rt: &Rc<Rt>, scope: &Rc<Scope>) -> Cx {
        scope.visit(rt.pass.get());
        Cx { rt: rt.clone(), scope: scope.clone(), given: None }
    }

    /// A part that remembers on its own: one per component, one per item of a list.
    pub fn scope(&self, key: impl Into<Key>) -> Cx {
        let key = key.into();
        let n = {
            let mut keys = self.scope.keys.borrow_mut();
            let n = keys.entry(key.clone()).or_insert(0);
            *n += 1;
            *n
        };
        let scope = self.scope.kids.borrow_mut().entry((key, n)).or_default().clone();
        scope.visit(self.rt.pass.get());
        Cx { rt: self.rt.clone(), scope, given: self.given.clone() }
    }

    fn slot<T: 'static>(&self, at: &'static Location<'static>, init: impl FnOnce() -> T) -> Rc<T> {
        let place = self.scope.place(at);
        if let Some(found) = self.scope.slots.borrow().get(&place).cloned() {
            if let Ok(v) = found.downcast::<T>() {
                return v;
            }
        }
        let v = Rc::new(init());
        self.scope.slots.borrow_mut().insert(place, v.clone());
        v
    }

    #[track_caller]
    pub fn state<T: 'static>(&self, init: impl FnOnce() -> T) -> State<T> {
        let rt = self.rt.clone();
        State(self.slot(Location::caller(), || State(Rc::new(Cellar { value: RefCell::new(init()), rt }))).0.clone())
    }

    /// Works something out again only when `deps` changes.
    #[track_caller]
    pub fn memo<D: PartialEq + 'static, T: Clone + 'static>(&self, deps: D, make: impl FnOnce(&D) -> T) -> T {
        let slot = self.slot(Location::caller(), || RefCell::new(None::<(D, T)>));
        if let Some((d, v)) = &*slot.borrow() {
            if *d == deps {
                return v.clone();
            }
        }
        let v = make(&deps);
        *slot.borrow_mut() = Some((deps, v.clone()));
        v
    }

    /// Runs after the view is on screen, at first and whenever `deps` changes. What it returns runs
    /// before the next time and when this part goes away.
    #[track_caller]
    pub fn effect<D: PartialEq + 'static, U: Undo>(&self, deps: D, run: impl FnOnce() -> U + 'static) {
        let at = Location::caller();
        let place = self.scope.place(at);
        let same = self.scope.slots.borrow().get(&place).and_then(|s| s.downcast_ref::<D>()).is_some_and(|d| *d == deps);
        if same {
            return;
        }
        self.scope.slots.borrow_mut().insert(place, Rc::new(deps));
        let scope = self.scope.clone();
        self.rt.after.borrow_mut().push(Box::new(move || {
            let old = scope.cleanups.borrow_mut().remove(&place);
            if let Some(undo) = old {
                undo();
            }
            if let Some(undo) = run().into_job() {
                scope.cleanups.borrow_mut().insert(place, undo);
            }
        }));
    }

    /// Something that keeps going while this part is on screen. It starts again when `deps` changes.
    #[track_caller]
    pub fn interval<D: PartialEq + 'static>(&self, deps: D, secs: f64, f: impl FnMut() + 'static) {
        let rt = self.rt.clone();
        self.effect((deps, secs.to_bits()), move || {
            let id = rt.timer(secs, Some(secs), Box::new(f));
            move || rt.cancel(id)
        });
    }

    /// Hears events by name for as long as this part is on screen.
    #[track_caller]
    pub fn on(&self, channel: impl Into<Cow<'static, str>>, f: impl Fn(&Value) + 'static) {
        let channel = channel.into();
        // Kept fresh, so it sees what the latest build of the view saw.
        let latest: Rc<RefCell<Rc<dyn Fn(&Value)>>> = self.slot(Location::caller(), || Rc::new(RefCell::new(Rc::new(|_: &Value| {}) as Rc<dyn Fn(&Value)>))).as_ref().clone();
        *latest.borrow_mut() = Rc::new(f);
        let rt = self.rt.clone();
        self.effect(channel.clone(), move || {
            let id = rt.id();
            rt.listeners.borrow_mut().entry(channel.to_string()).or_default().push((
                id,
                Rc::new(move |v| {
                    let f = latest.borrow().clone();
                    f(v)
                }),
            ));
            move || {
                if let Some(list) = rt.listeners.borrow_mut().get_mut(&*channel) {
                    list.retain(|l| l.0 != id);
                }
            }
        });
    }

    /// Hears every key press in the window, after the focused element has.
    #[track_caller]
    pub fn on_key(&self, f: impl Fn(&mut super::input::Ev) + 'static) {
        self.hears(|rt| &rt.keys, Rc::new(f));
    }
    /// Hears every press of a mouse button in the window, wherever it is, after what is under it
    /// has: to close what is open when something else is pressed.
    #[track_caller]
    pub fn on_press(&self, f: impl Fn(&mut super::input::Ev) + 'static) {
        self.hears(|rt| &rt.presses, Rc::new(f));
    }
    #[track_caller]
    fn hears(&self, list: fn(&Rt) -> &RefCell<Vec<(u64, super::node::Handler)>>, f: super::node::Handler) {
        let latest: Rc<RefCell<super::node::Handler>> = self.slot(Location::caller(), || Rc::new(RefCell::new(Rc::new(|_: &mut super::input::Ev| {}) as super::node::Handler))).as_ref().clone();
        *latest.borrow_mut() = f;
        let rt = self.rt.clone();
        self.effect((), move || {
            let id = rt.id();
            list(&rt).borrow_mut().push((
                id,
                Rc::new(move |ev| {
                    let f = latest.borrow().clone();
                    f(ev)
                }),
            ));
            move || list(&rt).borrow_mut().retain(|k| k.0 != id)
        });
    }

    /// Hears where the pointer goes, anywhere in the window, and None when it leaves.
    #[track_caller]
    pub fn on_pointer(&self, f: impl Fn(Option<Point>) + 'static) {
        let latest: Rc<RefCell<PointerEar>> = self.slot(Location::caller(), || Rc::new(RefCell::new(Rc::new(|_: Option<Point>| {}) as PointerEar))).as_ref().clone();
        *latest.borrow_mut() = Rc::new(f);
        let rt = self.rt.clone();
        self.effect((), move || {
            let id = rt.id();
            rt.pointers.borrow_mut().push((
                id,
                Rc::new(move |at| {
                    let f = latest.borrow().clone();
                    f(at)
                }),
            ));
            move || rt.pointers.borrow_mut().retain(|k| k.0 != id)
        });
    }

    /// The time, built again as often as said.
    #[track_caller]
    pub fn now(&self, every: Every) -> DateTime<FixedOffset> {
        let now = self.rt.clock.wall();
        let due = self.slot(Location::caller(), || Cell::new(None::<(u64, f64)>));
        let fresh = due.get().is_some_and(|(_, at)| at > self.rt.now());
        if !fresh {
            let next = match every {
                Every::Second => now.with_nanosecond(0).map(|t| t + TimeDelta::seconds(1)),
                Every::Minute => now.with_nanosecond(0).and_then(|t| t.with_second(0)).map(|t| t + TimeDelta::minutes(1)),
            };
            // A hair late rather than a hair early, or it would show the old time.
            let wait = next.and_then(|n| (n - now).num_microseconds()).map_or(1.0, |us| us as f64 / 1e6) + 0.005;
            let rt = self.rt.clone();
            let id = self.rt.timer(wait, None, Box::new(move || rt.dirty.set(true)));
            due.set(Some((id, self.rt.now() + wait)));
            let rt = self.rt.clone();
            let due = due.clone();
            // Nobody is looking any more: let the timer go.
            self.scope.cleanups.borrow_mut().entry((Location::caller(), 0)).or_insert_with(|| {
                Box::new(move || {
                    if let Some((id, _)) = due.get() {
                        rt.cancel(id);
                    }
                })
            });
        }
        now
    }

    /// A value everything in this window shares under one name.
    pub fn store<T: 'static>(&self, name: &'static str, init: impl FnOnce() -> T) -> State<T> {
        let found = self.rt.stores.borrow().get(name).cloned();
        if let Some(s) = found.and_then(|s| s.downcast::<State<T>>().ok()) {
            return (*s).clone();
        }
        let s = State(Rc::new(Cellar { value: RefCell::new(init()), rt: self.rt.clone() }));
        self.rt.stores.borrow_mut().insert(name, Rc::new(s.clone()));
        s
    }

    /// Hands a value to everything built with the `Cx` this returns, as a React context does.
    pub fn give<T: 'static>(&self, value: T) -> Cx {
        Cx { given: Some(Rc::new(Given { value: Rc::new(value), outer: self.given.clone() })), ..self.clone() }
    }
    /// The nearest value of this type given above.
    pub fn given<T: 'static>(&self) -> Option<Rc<T>> {
        let mut at = self.given.as_ref();
        while let Some(g) = at {
            if let Ok(v) = g.value.clone().downcast::<T>() {
                return Some(v);
            }
            at = g.outer.as_ref();
        }
        None
    }

    #[track_caller]
    pub fn handle(&self) -> super::node::Handle {
        (*self.slot(Location::caller(), super::node::Handle::default)).clone()
    }

    /// A number that moves on its own; bind it to a property, or read it with `follow`.
    #[track_caller]
    pub fn motion(&self, value: f32) -> Mv {
        let live = self.rt.live.clone();
        (*self.slot(Location::caller(), || Mv::new(value, live))).clone()
    }
    /// Reads a moving value and has the view built again on every frame while it moves.
    pub fn follow(&self, v: &Mv) -> f32 {
        self.rt.followed.borrow_mut().push(v.clone());
        v.get()
    }

    /// Pictures the app sends under this name for as long as something holds on to them.
    pub fn film(&self, name: &'static str) -> Film {
        self.rt.film(name)
    }
    /// Windows asks for less movement.
    pub fn calm(&self) -> bool {
        self.rt.calm.get()
    }
    pub fn viewport(&self) -> (f32, f32) {
        self.rt.viewport.get()
    }
    pub fn app(&self) -> App {
        App(self.rt.clone())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use chrono::TimeZone;
    use serde_json::json;

    #[derive(Default)]
    pub struct Fake {
        pub asked: RefCell<Vec<(String, Vec<Value>, u64)>>,
    }
    impl Bridge for Fake {
        fn invoke(&self, channel: &str, args: Vec<Value>, ticket: u64) {
            self.asked.borrow_mut().push((channel.into(), args, ticket));
        }
        fn send(&self, channel: &str, value: Value) {
            self.asked.borrow_mut().push((channel.into(), vec![value], 0));
        }
    }
    pub struct Still(pub Cell<DateTime<FixedOffset>>);
    impl Clock for Still {
        fn wall(&self) -> DateTime<FixedOffset> {
            self.0.get()
        }
    }
    pub fn still() -> Rc<Still> {
        Rc::new(Still(Cell::new(FixedOffset::east_opt(19800).unwrap().with_ymd_and_hms(2026, 11, 17, 10, 9, 30).unwrap())))
    }

    fn pass(rt: &Rc<Rt>, scope: &Rc<Scope>, view: impl Fn(&Cx)) {
        rt.begin();
        view(&Cx::root(rt, scope));
        scope.sweep(rt.pass.get());
        rt.finish();
    }

    #[test]
    fn state_is_found_again_and_kept_apart_by_scope() {
        let (rt, root) = (Rt::new(Rc::new(Fake::default()), still()), Rc::new(Scope::default()));
        let part = |cx: &Cx| cx.state(|| 0);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let s = seen.clone();
        let view = move |cx: &Cx| {
            let (a, b) = (part(&cx.scope("a")), part(&cx.scope("b")));
            s.borrow_mut().push((a.get(), b.get()));
            a.update(|v| *v += 1);
            b.update(|v| *v += 10);
        };
        pass(&rt, &root, &view);
        pass(&rt, &root, &view);
        assert_eq!(*seen.borrow(), [(0, 0), (1, 10)]);
        assert!(rt.dirty.get());
    }

    #[test]
    fn effects_follow_their_deps_and_undo_themselves() {
        let (rt, root) = (Rt::new(Rc::new(Fake::default()), still()), Rc::new(Scope::default()));
        let log = Rc::new(RefCell::new(Vec::new()));
        let view = |dep: Option<i32>| {
            let log = log.clone();
            move |cx: &Cx| {
                if let Some(dep) = dep {
                    let log = log.clone();
                    cx.scope("part").effect(dep, move || {
                        log.borrow_mut().push(format!("on {dep}"));
                        move || log.borrow_mut().push(format!("off {dep}"))
                    });
                }
            }
        };
        for d in [Some(1), Some(1), Some(2), None] {
            pass(&rt, &root, view(d));
        }
        assert_eq!(*log.borrow(), ["on 1", "off 1", "on 2", "off 2"]);
    }

    #[test]
    fn timers_run_in_order_and_stop_when_told() {
        let rt = Rt::new(Rc::new(Fake::default()), still());
        let (app, log) = (App(rt.clone()), Rc::new(RefCell::new(Vec::new())));
        let add = |name: &'static str| {
            let log = log.clone();
            move || log.borrow_mut().push(name)
        };
        app.after(0.2, add("second"));
        app.after(0.1, add("first"));
        app.after(0.1, add("never")).cancel();
        assert!((rt.next_timer().unwrap() - 0.1).abs() < 1e-9);
        rt.advance(1.0);
        assert_eq!(*log.borrow(), ["first", "second"]);
        assert_eq!(rt.next_timer(), None);
    }

    #[test]
    fn answers_and_events_reach_the_view() {
        let fake = Rc::new(Fake::default());
        let (rt, root) = (Rt::new(fake.clone(), still()), Rc::new(Scope::default()));
        let got = Rc::new(RefCell::new(Vec::new()));
        let view = |cx: &Cx| {
            let g = got.clone();
            cx.on("battery:changed", move |v| g.borrow_mut().push(v.clone()));
            let (app, g) = (cx.app(), got.clone());
            cx.effect((), move || app.ask("battery:get", vec![], move |v| g.borrow_mut().push(v)));
        };
        pass(&rt, &root, view);
        let ticket = fake.asked.borrow()[0].2;
        rt.reply(ticket, json!(80));
        rt.reply(ticket, json!(81));
        rt.emit("battery:changed", &json!(79));
        pass(&rt, &root, |_| {});
        root.end();
        rt.emit("battery:changed", &json!(78));
        assert_eq!(*got.borrow(), [json!(80), json!(79)]);
    }

    #[test]
    fn a_clock_wakes_the_view_on_the_minute() {
        let (rt, root) = (Rt::new(Rc::new(Fake::default()), still()), Rc::new(Scope::default()));
        pass(&rt, &root, |cx| {
            cx.now(Every::Minute);
        });
        assert!((rt.next_timer().unwrap() - 30.005).abs() < 1e-6);
        rt.advance(30.01);
        assert!(rt.dirty.get());
    }

    #[test]
    fn what_is_given_reaches_down_only() {
        let (rt, root) = (Rt::new(Rc::new(Fake::default()), still()), Rc::new(Scope::default()));
        pass(&rt, &root, |cx| {
            let inner = cx.give(7u8).give("name").scope("deep");
            assert_eq!((inner.given::<u8>().as_deref(), inner.given::<&str>().as_deref()), (Some(&7), Some(&"name")));
            assert!(cx.given::<u8>().is_none());
        });
    }
}
