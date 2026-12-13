//! `desknotch-store.json`: same location, same shape, same defaults as `main/store.ts`.
use crate::{paths, Host};
use parking_lot::Mutex;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex as StdMutex};
use std::time::Duration;

/// Writes are coalesced: a burst of `set`s (typing in Notes, dragging a slider) costs one disk
/// write after this pause instead of one per call, and none of them blocks the caller.
const WRITE_DELAY: Duration = Duration::from_millis(400);

struct Inner {
    file: PathBuf,
    data: Mutex<Map<String, Value>>,
    dirty: AtomicBool,
    wake: StdMutex<bool>,
    cv: Condvar,
}

pub struct Store {
    inner: Arc<Inner>,
}

fn defaults() -> Map<String, Value> {
    let v = json!({
        "todos": [], "settings": {}, "photo": null, "shelf": [], "pins": [],
        "focusLog": [], "reminders": [], "notes": "", "aiConsent": null
    });
    v.as_object().cloned().unwrap()
}

fn welcome_tasks() -> Value {
    Value::Array(
        ["Tap this circle to tick it off", "Add your own with +", "Drop a file on the notch to park it"]
            .iter()
            .map(|l| json!({ "id": uuid::Uuid::new_v4().to_string(), "label": l, "done": false }))
            .collect(),
    )
}

/// First start under the new name brings the old DeskNotch files over (copied).
fn migrate_legacy(dir: &Path, file: &Path) {
    if file.exists() {
        return;
    }
    let old = paths::legacy_data_dir();
    for name in ["desknotch-store.json", "limits-cache.json", "screentime.json"] {
        let from = old.join(name);
        let to = dir.join(name);
        if from.exists() && !to.exists() {
            let _ = fs::create_dir_all(dir);
            let _ = fs::copy(from, to);
        }
    }
}

impl Store {
    pub fn open(host: &dyn Host) -> Self {
        Self::open_in(host.user_data_dir())
    }

    pub fn open_in(dir: PathBuf) -> Self {
        let file = dir.join("desknotch-store.json");
        migrate_legacy(&dir, &file);
        let mut data = defaults();
        match fs::read_to_string(&file) {
            Ok(text) => {
                // Corrupt: start clean, do not re-seed (matches Electron).
                if let Ok(Value::Object(m)) = serde_json::from_str::<Value>(&text) {
                    data.extend(m);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                data.insert("todos".into(), welcome_tasks());
            }
            Err(_) => {}
        }
        let inner = Arc::new(Inner {
            file,
            data: Mutex::new(data),
            dirty: AtomicBool::new(false),
            wake: StdMutex::new(false),
            cv: Condvar::new(),
        });
        // The writer holds only a weak reference's worth of lifetime: it ends with the process.
        let w = inner.clone();
        let _ = std::thread::Builder::new().name("store-writer".into()).stack_size(256 * 1024).spawn(move || loop {
            {
                let mut pending = w.wake.lock().unwrap_or_else(|e| e.into_inner());
                while !*pending {
                    pending = w.cv.wait(pending).unwrap_or_else(|e| e.into_inner());
                }
                *pending = false;
            }
            std::thread::sleep(WRITE_DELAY);
            w.flush();
        });
        Store { inner }
    }

    pub fn get(&self, key: &str) -> Value {
        self.inner.data.lock().get(key).cloned().unwrap_or(Value::Null)
    }

    /// Writes anything still pending. Call before the process exits.
    pub fn flush(&self) {
        self.inner.flush();
    }

    /// Returns false when the value was already stored (caller skips the broadcast).
    pub fn set(&self, key: &str, value: Value) -> bool {
        {
            let mut d = self.inner.data.lock();
            if d.get(key) == Some(&value) {
                return false;
            }
            d.insert(key.to_string(), value);
        }
        self.inner.dirty.store(true, Ordering::SeqCst);
        *self.inner.wake.lock().unwrap_or_else(|e| e.into_inner()) = true;
        self.inner.cv.notify_one();
        true
    }
}

impl Inner {
    fn flush(&self) {
        if !self.dirty.swap(false, Ordering::SeqCst) {
            return;
        }
        // Compact JSON, serialised under the lock only long enough to copy the text out.
        let text = match serde_json::to_string(&*self.data.lock()) {
            Ok(t) => t,
            Err(_) => return,
        };
        if let Some(dir) = self.file.parent() {
            let _ = fs::create_dir_all(dir);
        }
        // Atomic: temp + rename, so a crash never leaves half a file.
        let tmp = self.file.with_extension("json.tmp");
        if fs::write(&tmp, text).is_ok() {
            let _ = fs::rename(&tmp, &self.file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_launch_seeds_welcome_tasks_and_round_trips() {
        let dir = std::env::temp_dir().join(format!("blobi-test-{}", uuid::Uuid::new_v4()));
        let s = Store::open_in(dir.clone());
        assert_eq!(s.get("todos").as_array().unwrap().len(), 3);
        assert!(s.set("notes", json!("hi")));
        assert!(!s.set("notes", json!("hi")));
        s.flush();
        let again = Store::open_in(dir.clone());
        assert_eq!(again.get("notes"), json!("hi"));
        assert_eq!(again.get("aiConsent"), Value::Null);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn reads_existing_electron_file() {
        let dir = std::env::temp_dir().join(format!("blobi-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("desknotch-store.json"), r#"{"notes":"x","settings":{"a":1}}"#).unwrap();
        let s = Store::open_in(dir.clone());
        assert_eq!(s.get("notes"), json!("x"));
        assert_eq!(s.get("todos"), json!([]));
        let _ = fs::remove_dir_all(dir);
    }
}
