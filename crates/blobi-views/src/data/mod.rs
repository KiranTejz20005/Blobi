//! What the views show, read from the rest of the app by channel name: one function for each of
//! the web app's hooks (`renderer/hooks`), and the shapes the channels answer with.
//!
//! An event carries the list of arguments it was sent with. A call that fails answers null.
pub mod agents;
#[cfg(test)]
pub(crate) mod desk;
pub mod feeds;
pub mod files;
pub mod flow;
pub mod media;
pub mod planner;
pub mod screenshots;
pub mod settings;
pub mod system;

use blobi_ui::ui::{App, Cx, State};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};
use std::rc::Rc;

/// Null, or anything of another shape, is None.
pub fn read<T: DeserializeOwned>(v: &Value) -> Option<T> {
    if v.is_null() {
        return None;
    }
    T::deserialize(v).ok()
}

/// Calls `f` with the first argument of every event on `channel`.
#[track_caller]
pub fn on_event<T: DeserializeOwned + 'static>(cx: &Cx, channel: &'static str, f: impl Fn(Option<T>) + 'static) {
    cx.on(channel, move |args| f(args.get(0).and_then(read)));
}

/// Calls `f` when another window, or the app itself, saves `key`.
#[track_caller]
pub fn on_store_change(cx: &Cx, key: &'static str, f: impl Fn(&Value) + 'static) {
    cx.on("store:changed", move |args| {
        if args[0] == key {
            f(&args[1]);
        }
    });
}

pub fn save(app: &App, key: &str, value: &impl Serialize) {
    app.invoke("store:set", vec![json!(key), json!(value)]);
}

/// A value kept on disk under a key, shared by every window. Setting it saves it at once.
pub struct Stored<T> {
    key: &'static str,
    value: State<T>,
    loaded: State<bool>,
    app: App,
}
impl<T> Clone for Stored<T> {
    fn clone(&self) -> Self {
        Stored { key: self.key, value: self.value.clone(), loaded: self.loaded.clone(), app: self.app.clone() }
    }
}
impl<T: Clone + Serialize + 'static> Stored<T> {
    pub fn get(&self) -> T {
        self.value.get()
    }
    /// Looks at it in place.
    pub fn value_with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        self.value.with(f)
    }
    /// What is on disk has been read.
    pub fn loaded(&self) -> bool {
        self.loaded.get()
    }
    pub fn set(&self, v: T) {
        save(&self.app, self.key, &v);
        self.value.put(v);
    }
    pub fn update(&self, f: impl FnOnce(&mut T)) {
        let mut v = self.value.get();
        f(&mut v);
        self.set(v);
    }
}

/// `useStored`
pub fn stored<T: Clone + Serialize + DeserializeOwned + 'static>(cx: &Cx, key: &'static str, initial: impl FnOnce() -> T) -> Stored<T> {
    let cx = &cx.scope(format!("stored {key}"));
    let s = Stored { key, value: cx.state(initial), loaded: cx.state(|| false), app: cx.app() };
    cx.effect((), {
        let s = s.clone();
        move || {
            let app = s.app.clone();
            app.ask("store:get", vec![json!(key)], move |v| {
                if let Some(v) = read(&v) {
                    s.value.put(v);
                }
                s.loaded.set(true);
            });
        }
    });
    on_store_change(cx, key, {
        let value = s.value.clone();
        move |v| {
            if let Some(v) = read(v) {
                value.put(v);
            }
        }
    });
    s
}

/// The last answer to a call made now and every `every` seconds while on screen. With `args` None
/// nothing is asked.
#[derive(Clone, Debug, PartialEq)]
pub struct Feed<T> {
    pub data: Option<T>,
    /// The last read failed and there is nothing held to show.
    pub failed: bool,
    /// Waiting for the first answer.
    pub loading: bool,
}

/// `useFeed`
pub fn feed<T: Clone + DeserializeOwned + 'static>(cx: &Cx, channel: &'static str, args: Option<Vec<Value>>, every: f64) -> Feed<T> {
    let cx = &cx.scope(channel);
    let asks = args.is_some();
    let state = cx.state(|| Feed { data: None, failed: false, loading: asks });
    let deps = json!(args).to_string();
    // Answers to a question no longer asked are not listened to.
    let turn = cx.state(|| 0u32);
    let ask = {
        let (state, turn, app) = (state.clone(), turn.clone(), cx.app());
        move |args: Vec<Value>| {
            let (state, turn, now) = (state.clone(), turn.clone(), turn.get());
            app.ask(channel, args, move |v| {
                if turn.get() == now {
                    state.update(|s| {
                        let data = read(&v);
                        s.failed = data.is_none() && s.data.is_none();
                        s.data = data.or(s.data.take());
                        s.loading = false;
                    });
                }
            });
        }
    };
    cx.effect(deps.clone(), {
        let (state, args, ask) = (state.clone(), args.clone(), ask.clone());
        move || {
            turn.quiet(|t| *t += 1);
            state.put(Feed { data: None, failed: false, loading: args.is_some() });
            if let Some(a) = args {
                ask(a);
            }
        }
    });
    if let Some(a) = args {
        cx.scope("again").interval(deps, every, move || ask(a.clone()));
    }
    state.get()
}

/// Asked once when shown, and again every `every` seconds if given; None until the first answer.
pub fn poll<T: Clone + DeserializeOwned + 'static>(cx: &Cx, channel: &'static str, every: Option<f64>) -> State<Option<T>> {
    let cx = &cx.scope(channel);
    let state = cx.state(|| None::<T>);
    poll_each(cx, channel, every, {
        let state = state.clone();
        move |v| state.put(Some(v))
    });
    state
}

/// The same, with every answer handed to `f`: also one that says what the last one did.
pub fn poll_each<T: DeserializeOwned + 'static>(cx: &Cx, channel: &'static str, every: Option<f64>, f: impl Fn(T) + 'static) {
    let cx = &cx.scope(format!("poll {channel}"));
    let ask = {
        let (f, app) = (Rc::new(f), cx.app());
        move || {
            let f = f.clone();
            app.ask(channel, Vec::new(), move |v| {
                if let Some(v) = read(&v) {
                    f(v);
                }
            });
        }
    };
    cx.effect((), {
        let ask = ask.clone();
        move || ask()
    });
    if let Some(secs) = every {
        cx.scope("again").interval((), secs, ask);
    }
}

/// Something the app tells of by itself: asked for once, then heard on `event`.
pub fn watched<T: Clone + DeserializeOwned + 'static>(cx: &Cx, channel: &'static str, event: &'static str) -> State<Option<T>> {
    let state = poll(cx, channel, None);
    let cx = &cx.scope(event);
    on_event(cx, event, {
        let state = state.clone();
        move |v| state.put(v)
    });
    state
}

pub fn now_ms(app: &App) -> i64 {
    app.wall().timestamp_millis()
}
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
