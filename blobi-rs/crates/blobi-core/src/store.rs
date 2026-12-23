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

const SETTINGS: &str = "settings";

/// Pause before a failed write is tried again.
const RETRY_DELAY: Duration = Duration::from_secs(5);

/// Keys inside `settings` that the backend writes itself. A window saves its whole copy of the
/// settings, which may be older than the last backend write, so `set("settings", ..)` keeps the
/// stored value of these; only [`Store::set_setting`] and [`Store::update_settings`] change them.
pub const BACKEND_SETTINGS: [&str; 3] = [GITHUB_TOKEN, "gitRepoPath", "notchHidden"];

/// The one secret in `settings`: [`Store::get`] never returns it, so neither a window nor a
/// layout exported by one can contain it.
const GITHUB_TOKEN: &str = "github_token";

struct Inner {
    file: PathBuf,
    data: Mutex<Map<String, Value>>,
    dirty: AtomicBool,
    /// The file on disk could not be used and has no copy yet: it must get one before the first write.
    unsaved_original: AtomicBool,
    /// One writer at a time: the writer thread and a `flush` at quit share the temporary file.
    writing: Mutex<()>,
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
        [
            "Tap this circle to tick it off",
            "Add your own with +",
            "Drop a file on the notch to park it",
        ]
        .iter()
        .map(|l| json!({ "id": uuid::Uuid::new_v4().to_string(), "label": l, "done": false }))
        .collect(),
    )
}

/// First start under the new name brings the old DeskNotch files over (copied).
fn migrate_legacy(old: &Path, dir: &Path, file: &Path) {
    if file.exists() {
        return;
    }
    for name in [
        "desknotch-store.json",
        "limits-cache.json",
        "screentime.json",
    ] {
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
        // Only the real profile takes over the old one: a store opened elsewhere (a test, a
        // portable folder) must not pull the user's data into it.
        if dir == paths::user_data_dir() {
            migrate_legacy(&paths::legacy_data_dir(), &dir, &file);
        }
        let mut data = defaults();
        let mut unusable = false;
        match read_retrying(&file) {
            Ok(bytes) => match serde_json::from_slice::<Value>(&bytes) {
                Ok(Value::Object(m)) => data.extend(m),
                // Corrupt: start clean, do not re-seed (matches Electron), but keep the file.
                _ => unusable = true,
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                data.insert("todos".into(), welcome_tasks());
            }
            Err(e) => {
                eprintln!("[store] cannot read {}: {e}", file.display());
                unusable = true;
            }
        }
        let unsaved_original = unusable && !keep_original(&file);
        let inner = Arc::new(Inner {
            file,
            data: Mutex::new(data),
            dirty: AtomicBool::new(false),
            unsaved_original: AtomicBool::new(unsaved_original),
            writing: Mutex::new(()),
            wake: StdMutex::new(false),
            cv: Condvar::new(),
        });
        // The writer holds only a weak reference's worth of lifetime: it ends with the process.
        let w = inner.clone();
        let _ = std::thread::Builder::new()
            .name("store-writer".into())
            .stack_size(256 * 1024)
            .spawn(move || loop {
                {
                    let mut pending = w.wake.lock().unwrap_or_else(|e| e.into_inner());
                    while !*pending {
                        pending = w.cv.wait(pending).unwrap_or_else(|e| e.into_inner());
                    }
                    *pending = false;
                }
                std::thread::sleep(WRITE_DELAY);
                while !w.flush() {
                    std::thread::sleep(RETRY_DELAY);
                }
            });
        Store { inner }
    }

    /// The stored value; `settings` comes without the GitHub token (see [`Store::github_token`]).
    pub fn get(&self, key: &str) -> Value {
        let mut value = self
            .inner
            .data
            .lock()
            .get(key)
            .cloned()
            .unwrap_or(Value::Null);
        if key == SETTINGS {
            if let Value::Object(m) = &mut value {
                m.remove(GITHUB_TOKEN);
            }
        }
        value
    }

    /// The saved GitHub token, `""` when there is none. For the GitHub service only.
    pub fn github_token(&self) -> String {
        let d = self.inner.data.lock();
        d.get(SETTINGS)
            .and_then(|s| s.get(GITHUB_TOKEN))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    }

    /// The settings a layout export may contain: none of the keys the backend owns.
    pub fn export_settings(&self) -> Value {
        let mut value = self.get(SETTINGS);
        if let Value::Object(m) = &mut value {
            BACKEND_SETTINGS.iter().for_each(|k| {
                m.remove(*k);
            });
        }
        value
    }

    /// Writes anything still pending. Call before the process exits.
    pub fn flush(&self) {
        self.inner.flush();
    }

    /// Returns false when the value was already stored (caller skips the broadcast).
    ///
    /// For `settings`, the [`BACKEND_SETTINGS`] in `value` are ignored and the stored ones kept.
    pub fn set(&self, key: &str, mut value: Value) -> bool {
        {
            let mut d = self.inner.data.lock();
            if key == SETTINGS {
                keep_backend_settings(d.get(SETTINGS), &mut value);
            }
            if d.get(key) == Some(&value) {
                return false;
            }
            d.insert(key.to_string(), value);
        }
        self.changed();
        true
    }

    /// Changes one key inside `settings`, leaving the others alone. This is how the backend
    /// writes its own keys. Returns false when nothing changed.
    pub fn set_setting(&self, key: &str, value: Value) -> bool {
        self.update_settings(|m| {
            m.insert(key.to_string(), value);
        })
    }

    /// Changes `settings` in place under the lock, so a save from a window cannot fall between
    /// the read and the write. `change` must not call the store. Returns false when nothing changed.
    pub fn update_settings(&self, change: impl FnOnce(&mut Map<String, Value>)) -> bool {
        {
            let mut d = self.inner.data.lock();
            let mut settings = d
                .get(SETTINGS)
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            change(&mut settings);
            let settings = Value::Object(settings);
            if d.get(SETTINGS) == Some(&settings) {
                return false;
            }
            d.insert(SETTINGS.to_string(), settings);
        }
        self.changed();
        true
    }

    fn changed(&self) {
        self.inner.dirty.store(true, Ordering::SeqCst);
        *self.inner.wake.lock().unwrap_or_else(|e| e.into_inner()) = true;
        self.inner.cv.notify_one();
    }
}

/// Puts the stored value of every backend-owned key into `next`, dropping what `next` had.
fn keep_backend_settings(stored: Option<&Value>, next: &mut Value) {
    let owned: Vec<(&str, Value)> = BACKEND_SETTINGS
        .iter()
        .filter_map(|k| Some((*k, stored?.get(*k)?.clone())))
        .collect();
    if !next.is_object() && !owned.is_empty() {
        *next = Value::Object(Map::new());
    }
    if let Value::Object(m) = next {
        for k in BACKEND_SETTINGS {
            m.remove(k);
        }
        m.extend(owned.into_iter().map(|(k, v)| (k.to_string(), v)));
    }
}

/// Reads the file, giving a virus scanner or backup tool that holds it a moment to let go.
fn read_retrying(file: &Path) -> std::io::Result<Vec<u8>> {
    let mut tries = 0;
    loop {
        match fs::read(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound && tries < 4 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(50));
            }
            other => return other,
        }
    }
}

/// Copies an unusable store aside as `desknotch-store.corrupt-<ms>.json`. False when it failed.
pub fn keep_original(file: &Path) -> bool {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let copy = file.with_extension(format!("corrupt-{ms}.json"));
    match fs::copy(file, &copy) {
        Ok(_) => {
            eprintln!(
                "[store] the store could not be read; kept as {}",
                copy.display()
            );
            true
        }
        // Nothing there any more, so nothing to lose.
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

/// Writes a file and waits until it is on the disk, so that renaming it over another cannot leave
/// an empty one after a power cut.
pub fn write_through(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = fs::File::create(file)?;
    f.write_all(bytes)?;
    f.sync_all()
}

impl Inner {
    /// Writes the data if it changed. False when the write failed; the data stays marked as
    /// changed so the next call tries again.
    fn flush(&self) -> bool {
        let _writing = self.writing.lock();
        if !self.dirty.swap(false, Ordering::SeqCst) {
            return true;
        }
        let result = self.write();
        if let Err(e) = &result {
            eprintln!("[store] cannot write {}: {e}", self.file.display());
            self.dirty.store(true, Ordering::SeqCst);
        }
        result.is_ok()
    }

    fn write(&self) -> std::io::Result<()> {
        if self.unsaved_original.load(Ordering::SeqCst) {
            if !keep_original(&self.file) {
                return Err(std::io::Error::other(
                    "the unreadable store could not be copied aside first",
                ));
            }
            self.unsaved_original.store(false, Ordering::SeqCst);
        }
        // Compact JSON, serialised under the lock only long enough to copy the text out.
        let text = serde_json::to_string(&*self.data.lock()).map_err(std::io::Error::other)?;
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir)?;
        }
        // Atomic: temp + rename, so a crash never leaves half a file.
        let tmp = self.file.with_extension("json.tmp");
        write_through(&tmp, text.as_bytes())?;
        fs::rename(&tmp, &self.file)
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
        fs::write(
            dir.join("desknotch-store.json"),
            r#"{"notes":"x","settings":{"a":1}}"#,
        )
        .unwrap();
        let s = Store::open_in(dir.clone());
        assert_eq!(s.get("notes"), json!("x"));
        assert_eq!(s.get("todos"), json!([]));
        let _ = fs::remove_dir_all(dir);
    }

    fn temp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("blobi-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_stale_settings_save_keeps_what_the_backend_wrote() {
        let dir = temp();
        let s = Store::open_in(dir.clone());
        s.set("settings", json!({"theme": "dark"}));
        assert!(s.set_setting("github_token", json!("secret")));
        assert!(s.set_setting("gitRepoPath", json!("C:/repo")));
        assert!(s.set_setting("notchHidden", json!(true)));
        assert!(!s.set_setting("notchHidden", json!(true)));

        // A window that read its copy before any of that.
        assert!(s.set(
            "settings",
            json!({"theme": "light", "notchHidden": false, "gitRepoPath": ""})
        ));
        assert_eq!(
            s.get("settings"),
            json!({"theme": "light", "gitRepoPath": "C:/repo", "notchHidden": true})
        );
        assert_eq!(s.github_token(), "secret");
        // Only the owned keys differ: not a change, so nothing is announced.
        assert!(!s.set("settings", json!({"theme": "light"})));
        // A window cannot plant one either (an imported layout, say).
        let other = Store::open_in(dir.join("other"));
        other.set("settings", json!({"github_token": "planted"}));
        assert_eq!(other.github_token(), "");
        // Not even by saving something that is no object.
        s.set("settings", Value::Null);
        assert_eq!(s.github_token(), "secret");

        s.flush();
        let again = Store::open_in(dir.clone());
        assert_eq!(again.github_token(), "secret");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn the_token_is_not_readable_as_a_setting_or_exported() {
        let dir = temp();
        let s = Store::open_in(dir.clone());
        s.update_settings(|m| {
            m.extend([
                ("theme".to_string(), json!("dark")),
                ("github_token".to_string(), json!("secret")),
            ])
        });
        s.set_setting("gitRepoPath", json!("C:/repo"));
        assert!(!s.get("settings").to_string().contains("secret"));
        assert_eq!(s.export_settings(), json!({"theme": "dark"}));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_corrupt_store_is_kept_aside_before_it_is_replaced() {
        for bad in [&b"{\"notes\": \"half"[..], b"[1]", b"{\"notes\":\"\xff\"}"] {
            let dir = temp();
            fs::write(dir.join("desknotch-store.json"), bad).unwrap();
            let s = Store::open_in(dir.clone());
            assert_eq!(s.get("todos"), json!([]));
            s.set("notes", json!("new"));
            s.flush();
            let kept: Vec<_> = fs::read_dir(&dir)
                .unwrap()
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().contains(".corrupt-"))
                .collect();
            assert_eq!(kept.len(), 1);
            assert_eq!(fs::read(kept[0].path()).unwrap(), bad);
            assert_eq!(Store::open_in(dir.clone()).get("notes"), json!("new"));
            let _ = fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn a_failed_write_is_tried_again() {
        let dir = temp();
        let s = Store::open_in(dir.clone());
        // A folder in the temporary file's place makes the write fail.
        let block = dir.join("desknotch-store.json.tmp");
        fs::create_dir(&block).unwrap();
        s.set("notes", json!("kept"));
        assert!(!s.inner.flush());
        fs::remove_dir(&block).unwrap();
        assert!(s.inner.flush());
        assert_eq!(Store::open_in(dir.clone()).get("notes"), json!("kept"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn the_old_profile_is_copied_once() {
        let (old, dir) = (temp(), temp());
        fs::write(old.join("desknotch-store.json"), "{}").unwrap();
        let file = dir.join("desknotch-store.json");
        migrate_legacy(&old, &dir, &file);
        assert_eq!(fs::read_to_string(&file).unwrap(), "{}");
        fs::write(old.join("desknotch-store.json"), "{\"notes\":\"x\"}").unwrap();
        migrate_legacy(&old, &dir, &file);
        assert_eq!(fs::read_to_string(&file).unwrap(), "{}");
        let _ = fs::remove_dir_all(old);
        let _ = fs::remove_dir_all(dir);
    }
}
