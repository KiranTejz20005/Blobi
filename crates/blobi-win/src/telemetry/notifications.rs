//! `ipc/notifications.ts` + `services/notificationHistory.ts`: a ring buffer of the
//! last 40 toasts with an 8 s duplicate window.
//! Channels: `notifications:list`, `notifications:dismiss`, `notifications:clear`;
//! event `notifications:updated`.
use super::now_ms;
use blobi_core::{json, Router, SharedHost, Store, Value};
use serde::Serialize;
use std::collections::hash_map::RandomState;
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

const MAX: usize = 40;
const DEDUPE_MS: u64 = 8000;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct StoredNotification {
    pub id: String,
    pub app: String,
    pub title: String,
    pub body: String,
    pub at: u64,
}

#[derive(Default)]
pub struct History {
    items: Vec<StoredNotification>,
    recent: HashMap<String, u64>,
}

impl History {
    /// Adds a toast; `None` when it is empty or a duplicate inside the window.
    pub fn push(
        &mut self,
        app: &str,
        title: &str,
        body: &str,
        now: u64,
        id: String,
    ) -> Option<StoredNotification> {
        let title = title.trim();
        let body = body.trim();
        if title.is_empty() && body.is_empty() {
            return None;
        }
        let key = format!("{app}\0{title}\0{body}");
        if let Some(last) = self.recent.get(&key) {
            if now.saturating_sub(*last) < DEDUPE_MS {
                return None;
            }
        }
        // The TS map grows forever; entries older than the window can never matter.
        self.recent
            .retain(|_, t| now.saturating_sub(*t) < DEDUPE_MS);
        self.recent.insert(key, now);
        let shown = if !title.is_empty() {
            title.to_string()
        } else if !app.is_empty() {
            app.to_string()
        } else {
            "Notification".to_string()
        };
        let item = StoredNotification {
            id,
            app: app.to_string(),
            title: shown,
            body: body.to_string(),
            at: now,
        };
        self.items.insert(0, item.clone());
        self.items.truncate(MAX);
        Some(item)
    }

    pub fn list(&self) -> Vec<StoredNotification> {
        self.items.clone()
    }

    pub fn dismiss(&mut self, id: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|i| i.id != id);
        self.items.len() != before
    }

    pub fn clear(&mut self) -> bool {
        if self.items.is_empty() {
            return false;
        }
        self.items.clear();
        true
    }
}

static HISTORY: OnceLock<Mutex<History>> = OnceLock::new();
static HOST: OnceLock<SharedHost> = OnceLock::new();

fn history() -> &'static Mutex<History> {
    HISTORY.get_or_init(Default::default)
}

fn broadcast() {
    if let Some(h) = HOST.get() {
        h.emit_all("notifications:updated", vec![]);
    }
}

/// `Math.random().toString(36).slice(2, 9)`-alike.
fn random_suffix() -> String {
    let mut n = RandomState::new().build_hasher().finish();
    let mut s = String::new();
    for _ in 0..7 {
        s.push(std::char::from_digit((n % 36) as u32, 36).unwrap());
        n /= 36;
    }
    s
}

/// Called by the activity service for every toast Windows reports.
pub fn push_notification(app: &str, title: &str, body: &str) -> Option<StoredNotification> {
    let now = now_ms();
    let item =
        history()
            .lock()
            .unwrap()
            .push(app, title, body, now, format!("{now}-{}", random_suffix()));
    if item.is_some() {
        broadcast();
    }
    item
}

pub fn register(r: &mut Router, host: SharedHost, _store: Arc<Store>) {
    let _ = HOST.set(host);
    r.handle_sync("notifications:list", |_c, _a| {
        Ok(serde_json::to_value(history().lock().unwrap().list()).unwrap_or(Value::Null))
    });
    r.handle_sync("notifications:dismiss", |_c, a| {
        if let Some(Value::String(id)) = a.first() {
            let changed = history().lock().unwrap().dismiss(id);
            if changed {
                broadcast();
            }
        }
        Ok(Value::Null)
    });
    r.handle_sync("notifications:clear", |_c, _a| {
        let changed = history().lock().unwrap().clear();
        if changed {
            broadcast();
        }
        Ok(json!(null))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push(h: &mut History, app: &str, t: &str, b: &str, now: u64) -> Option<StoredNotification> {
        h.push(app, t, b, now, format!("id{now}"))
    }

    #[test]
    fn skips_empty_and_dedupes_within_8s() {
        let mut h = History::default();
        assert!(push(&mut h, "A", "  ", " ", 0).is_none());
        assert!(push(&mut h, "A", "hi", "there", 1000).is_some());
        assert!(push(&mut h, "A", " hi ", "there", 8999).is_none());
        assert!(push(&mut h, "A", "hi", "there", 9000).is_some());
        assert!(push(&mut h, "B", "hi", "there", 9001).is_some());
        assert_eq!(h.list().len(), 3);
    }

    #[test]
    fn title_falls_back_and_newest_first_capped_at_40() {
        let mut h = History::default();
        assert_eq!(push(&mut h, "Mail", "", "body", 1).unwrap().title, "Mail");
        assert_eq!(
            push(&mut h, "", "", "body2", 2).unwrap().title,
            "Notification"
        );
        for i in 0..50u64 {
            push(&mut h, "A", &format!("t{i}"), "", 100 + i);
        }
        let l = h.list();
        assert_eq!(l.len(), 40);
        assert_eq!(l[0].title, "t49");
    }

    #[test]
    fn dismiss_and_clear_report_changes() {
        let mut h = History::default();
        push(&mut h, "A", "x", "", 1);
        assert!(!h.dismiss("nope"));
        assert!(h.dismiss("id1"));
        assert!(!h.clear());
        push(&mut h, "A", "y", "", 2);
        assert!(h.clear());
    }
}
