//! Files: the shelf, the pins, what Windows opened last, and dragging them out.
use super::{read, save};
use blobi_ui::geom::{pt, Rect};
use blobi_ui::ui::{App, Cx, State};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct File {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    /// Data URLs.
    pub icon: Option<String>,
    pub thumb: Option<String>,
}

/// `useFileList`: the shelf or the pins. Adding a file that is already there moves it to the end.
#[derive(Clone)]
pub struct FileList {
    key: &'static str,
    items: State<Vec<File>>,
    loaded: State<bool>,
    app: App,
}

fn describe(app: &App, paths: Vec<String>, then: impl FnOnce(Vec<File>) + 'static) {
    app.ask("files:describe", vec![json!(paths)], move |v| then(read(&v).unwrap_or_default()));
}

/// Everyone in the window who asks for the same key shares the list.
pub fn file_list(cx: &Cx, key: &'static str) -> FileList {
    let cx = &cx.scope(key);
    let list = FileList {
        key,
        items: cx.store(if key == "pins" { "file list: pins" } else { "file list: shelf" }, Vec::new),
        loaded: cx.store(if key == "pins" { "file list: pins loaded" } else { "file list: shelf loaded" }, || false),
        app: cx.app(),
    };
    cx.effect((), {
        let l = list.clone();
        move || {
            let app = l.app.clone();
            app.ask("store:get", vec![json!(l.key)], move |v| {
                let app = l.app.clone();
                describe(&app, read(&v).unwrap_or_default(), move |files| {
                    l.items.set(files);
                    l.loaded.set(true);
                })
            });
        }
    });
    super::on_store_change(cx, key, {
        let l = list.clone();
        move |v| {
            let (paths, items) = (read::<Vec<String>>(v).unwrap_or_default(), l.items.clone());
            if items.with(|i| i.iter().map(|f| &f.path).ne(paths.iter())) {
                describe(&l.app, paths, move |files| items.set(files));
            }
        }
    });
    list
}

impl FileList {
    pub fn items(&self) -> Vec<File> {
        self.items.get()
    }
    pub fn loaded(&self) -> bool {
        self.loaded.get()
    }
    fn change(&self, f: impl FnOnce(&mut Vec<File>)) {
        self.items.update(f);
        if self.loaded.get() {
            save(&self.app, self.key, &self.items.with(|i| i.iter().map(|f| f.path.clone()).collect::<Vec<_>>()));
        }
    }
    /// New files join the right end, in the order they arrive.
    pub fn add(&self, paths: Vec<String>) {
        let me = self.clone();
        describe(&self.app, paths, move |found| {
            me.change(|items| {
                items.retain(|i| !found.iter().any(|f| f.path == i.path));
                items.extend(found);
            })
        });
    }
    pub fn remove(&self, path: &str) {
        self.change(|items| items.retain(|i| i.path != path));
    }
    /// Empties it, the last file first, a beat apart, so that it is swept away rather than blinking out.
    pub fn clear(&self) {
        self.clear_except(&[]);
    }
    /// The same, keeping `kept` (the pinned ones).
    pub fn clear_except(&self, kept: &[String]) {
        for (i, f) in self.items.get().into_iter().rev().filter(|f| !kept.contains(&f.path)).enumerate() {
            let me = self.clone();
            self.app.after(i as f64 * 0.045, move || me.remove(&f.path));
        }
    }
}

/// Puts files on the shelf from outside it, `then` told once they are kept.
pub fn put_on_shelf(app: &App, paths: Vec<String>, then: impl FnOnce(Vec<String>) + 'static) {
    let to = app.clone();
    app.ask("store:get", vec![json!("shelf")], move |v| {
        let mut list: Vec<String> = read(&v).unwrap_or_default();
        list.retain(|p| !paths.contains(p));
        list.extend(paths);
        save(&to, "shelf", &list);
        then(list);
    });
}

/// The same for a drop anywhere on the notch. The shelf may be on screen by then, or on its way:
/// a window is not told of its own changes, so it is shown the new list here.
pub fn drop_on_shelf(cx: &Cx) -> impl Fn(Vec<String>) + 'static {
    let (app, items) = (cx.app(), cx.store("file list: shelf", Vec::<File>::new));
    move |paths| {
        let (to, items) = (app.clone(), items.clone());
        put_on_shelf(&app, paths, move |list| describe(&to, list, move |files| items.set(files)));
    }
}

/// `useRecentFiles`: Windows' recent files, while `enabled`.
pub fn recent_files(cx: &Cx, enabled: bool) -> Option<Vec<File>> {
    let cx = &cx.scope("recent files");
    let items = cx.state(|| None::<Vec<File>>);
    let ask = {
        let (items, app) = (items.clone(), cx.app());
        move || {
            let items = items.clone();
            app.ask("files:recent", Vec::new(), move |v| items.set(Some(read(&v).unwrap_or_default())));
        }
    };
    cx.effect(enabled, {
        let ask = ask.clone();
        move || {
            if enabled {
                ask()
            }
        }
    });
    if enabled {
        cx.scope("again").interval((), 15.0, ask);
    }
    items.get()
}

pub fn open_file(app: &App, path: &str) {
    app.invoke("files:open", vec![json!(path)]);
}
pub fn reveal_file(app: &App, path: &str) {
    app.invoke("files:reveal", vec![json!(path)]);
}
/// Drags files out. `then` hears true when they were let go somewhere other than `home`, the box
/// they came from, and false when they came back. The window answers with where that was, in its
/// own coordinates; a drag that could not be followed to its end counts as out.
pub fn drag_files(app: &App, paths: &[String], home: Option<Rect>, then: impl FnOnce(bool) + 'static) {
    app.ask("files:drag", vec![json!(paths)], move |v: Value| {
        let n = |k: &str| v["at"][k].as_f64().unwrap_or_default() as f32;
        then(match (v.is_null(), v["blocked"] == true, home) {
            (true, ..) => false,
            (_, true, Some(home)) => !home.contains(pt(n("x"), n("y"))),
            _ => true,
        })
    });
}
