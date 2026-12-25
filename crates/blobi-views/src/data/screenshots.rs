//! Screenshots and screen recordings for the Files page, after CatNotch's (MIT): the newest
//! captures, a pin that keeps one past the history limit, and a list the user can take one off
//! without the file going anywhere. Finder-style selection lives here too, for both rows.
use super::files::File;
use super::{on_event, read, stored, Stored};
use blobi_ui::ui::{App, Cx, State};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;

/// How many captures the Files page keeps by default; pinned ones come on top of that.
pub const HISTORY_LIMIT: u32 = 30;

/// One capture as the app lists it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Shot {
    pub path: String,
    pub video: bool,
    /// When it was taken, in ms.
    pub at: u64,
}

/// What the row shows: the newest first, without those taken off it, and no more than `limit`
/// that are not pinned. A pinned one is never cut. `limit` 0 keeps every one.
pub fn keep(all: &[Shot], hidden: &[String], pinned: &[String], limit: usize) -> Vec<Shot> {
    let mut unpinned = 0;
    all.iter()
        .filter(|s| !hidden.iter().any(|h| same(h, &s.path)))
        .filter(|s| {
            if pinned.iter().any(|p| same(p, &s.path)) {
                return true;
            }
            unpinned += 1;
            limit == 0 || unpinned <= limit
        })
        .cloned()
        .collect()
}

/// Windows paths compare without case.
pub fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Finder's way of picking: a click picks one, Ctrl adds or takes away, Shift picks a run from the
/// last one clicked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    pub picked: Vec<String>,
    anchor: Option<String>,
}
impl Selection {
    pub fn has(&self, id: &str) -> bool {
        self.picked.iter().any(|p| p == id)
    }
    pub fn is_empty(&self) -> bool {
        self.picked.is_empty()
    }
    /// Every one of `order` is picked (and there is at least one).
    pub fn all(&self, order: &[String]) -> bool {
        !order.is_empty() && order.iter().all(|id| self.has(id))
    }
    pub fn click(&mut self, id: &str, ctrl: bool, shift: bool, order: &[String]) {
        let at = |x: &str| order.iter().position(|o| o == x);
        match (shift, self.anchor.as_deref().and_then(at), at(id)) {
            (true, Some(a), Some(b)) => {
                let run = order[a.min(b)..=a.max(b)].iter().cloned();
                if ctrl {
                    for id in run {
                        if !self.has(&id) {
                            self.picked.push(id);
                        }
                    }
                } else {
                    self.picked = run.collect();
                }
                // The anchor stays where the run started.
                return;
            }
            _ if ctrl || shift => {
                if self.has(id) {
                    self.picked.retain(|p| p != id);
                } else {
                    self.picked.push(id.to_string());
                }
            }
            _ => self.picked = vec![id.to_string()],
        }
        self.anchor = Some(id.to_string());
    }
    /// The header's button: picks them all, or none when all are picked.
    pub fn toggle_all(&mut self, order: &[String]) {
        if self.all(order) {
            self.clear();
        } else {
            self.picked = order.to_vec();
            self.anchor = order.first().cloned();
        }
    }
    pub fn clear(&mut self) {
        self.picked.clear();
        self.anchor = None;
    }
    /// Forgets those that are gone.
    pub fn prune(&mut self, order: &[String]) {
        self.picked.retain(|p| order.contains(p));
        if self.anchor.as_ref().is_some_and(|a| !order.contains(a)) {
            self.anchor = None;
        }
    }
}

/// The captures on the Files page, while it is open.
#[derive(Clone)]
pub struct Screenshots {
    pub items: Vec<(Shot, File)>,
    pub pinned: Stored<Vec<String>>,
    hidden: Stored<Vec<String>>,
    app: App,
    refresh: State<u32>,
}

/// `enabled` while the row is on screen; `limit` is the history limit (0 for no limit).
pub fn screenshots(cx: &Cx, enabled: bool, limit: u32) -> Screenshots {
    let cx = &cx.scope("screenshots");
    let app = cx.app();
    let pinned = stored(cx, "screenshotPins", Vec::<String>::new);
    let hidden = stored(cx, "screenshotHidden", Vec::<String>::new);
    let listed = cx.state(Vec::<Shot>::new);
    // Pictures are made once for each file, not each time the list is read.
    let described = cx.state(HashMap::<String, File>::new);
    let refresh = cx.state(|| 0u32);
    let ask = {
        let (app, listed, described, hidden) = (app.clone(), listed.clone(), described.clone(), hidden.clone());
        move || {
            let (app2, listed, described, hidden) = (app.clone(), listed.clone(), described.clone(), hidden.clone());
            app.ask("screenshot:list", vec![json!(200)], move |v| {
                let all: Vec<Shot> = read(&v).unwrap_or_default();
                // Taken off and since deleted: it will not come back, so it need not be kept.
                if hidden.loaded() && hidden.value_with(|h| h.iter().any(|p| !all.iter().any(|s| same(&s.path, p)))) {
                    hidden.update(|h| h.retain(|p| all.iter().any(|s| same(&s.path, p))));
                }
                let new: Vec<String> = described.with(|d| all.iter().filter(|s| !d.contains_key(&s.path)).map(|s| s.path.clone()).collect());
                listed.set(all);
                if !new.is_empty() {
                    app2.ask("files:describe", vec![json!(new)], move |v| {
                        let files: Vec<File> = read(&v).unwrap_or_default();
                        described.update(|d| d.extend(files.into_iter().map(|f| (f.path.clone(), f))));
                    });
                }
            });
        }
    };
    cx.effect((enabled, refresh.get()), {
        let ask = ask.clone();
        move || {
            if enabled {
                ask()
            }
        }
    });
    on_event::<serde_json::Value>(cx, "screenshot:changed", {
        let refresh = refresh.clone();
        move |_| {
            if enabled {
                refresh.update(|n| *n = n.wrapping_add(1));
            }
        }
    });
    let shown = keep(&listed.get(), &hidden.get(), &pinned.get(), limit as usize);
    let items = described.with(|d| shown.into_iter().filter_map(|s| d.get(&s.path).cloned().map(|f| (s, f))).collect());
    Screenshots { items, pinned, hidden, app, refresh }
}

impl Screenshots {
    pub fn paths(&self) -> Vec<String> {
        self.items.iter().map(|(s, _)| s.path.clone()).collect()
    }
    pub fn is_pinned(&self, path: &str) -> bool {
        self.pinned.value_with(|p| p.iter().any(|x| same(x, path)))
    }
    /// Pins them all, or unpins them all when every one is pinned already.
    pub fn toggle_pins(&self, paths: &[String]) {
        let all = paths.iter().all(|p| self.is_pinned(p));
        self.pinned.update(|list| {
            list.retain(|x| !paths.iter().any(|p| same(p, x)));
            if !all {
                list.extend(paths.iter().cloned());
            }
        });
    }
    /// Off the row; the files stay where they are.
    pub fn hide(&self, paths: &[String]) {
        self.hidden.update(|h| {
            h.extend(paths.iter().filter(|p| !h.iter().any(|x| same(x, p))).cloned().collect::<Vec<_>>());
        });
        self.pinned.update(|list| list.retain(|x| !paths.iter().any(|p| same(p, x))));
    }
    /// Everything that is not pinned, off the row.
    pub fn clear_unpinned(&self) {
        let paths: Vec<String> = self.paths().into_iter().filter(|p| !self.is_pinned(p)).collect();
        self.hide(&paths);
    }
    /// To the Recycle Bin, so a slip can be undone.
    pub fn recycle(&self, paths: &[String]) {
        for p in paths {
            self.app.invoke("screenshot:discard", vec![json!(p)]);
        }
        self.pinned.update(|list| list.retain(|x| !paths.iter().any(|p| same(p, x))));
        let refresh = self.refresh.clone();
        self.app.after(0.4, move || refresh.update(|n| *n = n.wrapping_add(1)));
    }
    /// Copies them as files: they paste into a chat, a mail or a folder.
    pub fn copy(&self, paths: &[String], then: impl FnOnce(bool) + 'static) {
        self.app.ask("screenshot:copy", vec![json!(paths)], move |v| then(v == true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(p: &str) -> Shot {
        Shot { path: p.into(), ..Default::default() }
    }
    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_limit_never_cuts_a_pinned_one_and_hidden_ones_stay_off() {
        let all: Vec<Shot> = ["a", "b", "c", "d", "e"].map(shot).to_vec();
        let paths = |v: Vec<Shot>| v.into_iter().map(|s| s.path).collect::<Vec<_>>();
        assert_eq!(paths(keep(&all, &[], &[], 2)), ["a", "b"]);
        assert_eq!(paths(keep(&all, &[], &ids(&["E"]), 2)), ["a", "b", "e"]);
        assert_eq!(paths(keep(&all, &ids(&["A"]), &[], 2)), ["b", "c"]);
        assert_eq!(keep(&all, &[], &[], 0).len(), 5);
    }

    #[test]
    fn picking_works_as_in_explorer() {
        let order = ids(&["a", "b", "c", "d"]);
        let mut s = Selection::default();
        s.click("b", false, false, &order);
        assert_eq!(s.picked, ["b"]);
        s.click("d", false, true, &order);
        assert_eq!(s.picked, ["b", "c", "d"]);
        s.click("c", true, false, &order);
        assert_eq!(s.picked, ["b", "d"]);
        s.click("a", false, false, &order);
        assert_eq!(s.picked, ["a"]);
        s.toggle_all(&order);
        assert!(s.all(&order));
        s.toggle_all(&order);
        assert!(s.is_empty());
        s.click("c", false, false, &order);
        s.prune(&ids(&["a", "b"]));
        assert!(s.is_empty());
    }
}
