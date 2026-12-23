//! `desktop-companions.json`: same file, same shape, same behavior as `main/services/companionStore.ts`.
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::thread::sleep;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

/// Whole numbers are written without a ".0", as JavaScript's JSON.stringify does.
fn num<S: serde::Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
    if v.fract() == 0.0 && v.abs() < 9e15 {
        s.serialize_i64(*v as i64)
    } else {
        s.serialize_f64(*v)
    }
}

fn opt_num<S: serde::Serializer>(v: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
    match v {
        Some(v) => num(v, s),
        None => s.serialize_none(),
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CompanionTask {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub done: bool,
    #[serde(default, serialize_with = "num")]
    pub created_at: f64,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "opt_num"
    )]
    pub completed_at: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CompanionComment {
    pub id: String,
    pub text: String,
    #[serde(default, serialize_with = "num")]
    pub created_at: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Companion {
    pub id: String,
    pub name: String,
    pub avatar: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, serialize_with = "num")]
    pub x: f64,
    #[serde(default, serialize_with = "num")]
    pub y: f64,
    #[serde(default)]
    pub tasks: Vec<CompanionTask>,
    #[serde(default)]
    pub comments: Vec<CompanionComment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_bubble: Option<String>,
    #[serde(default)]
    pub is_docked: bool,
    #[serde(default, serialize_with = "num")]
    pub created_at: f64,
    #[serde(default, serialize_with = "num")]
    pub updated_at: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct CompanionsFile {
    version: u32,
    companions: Vec<Companion>,
}

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0)
}

fn uuid() -> String {
    Uuid::new_v4().to_string()
}

fn default_primary() -> Companion {
    let t = now();
    let hello = "Hi! I am your desktop buddy. Drag me around!";
    Companion {
        id: "primary".into(),
        name: "Mochi".into(),
        avatar: "mochi".into(),
        role: Some("Desktop Pal".into()),
        x: 200.0,
        y: 200.0,
        tasks: vec![
            CompanionTask {
                id: uuid(),
                title: "Drag me anywhere on your screen!".into(),
                done: false,
                created_at: t,
                completed_at: None,
                priority: Some("normal".into()),
            },
            CompanionTask {
                id: uuid(),
                title: "Click + to assign me a new task".into(),
                done: false,
                created_at: t,
                completed_at: None,
                priority: Some("high".into()),
            },
        ],
        comments: vec![CompanionComment {
            id: uuid(),
            text: hello.into(),
            created_at: t,
            pinned: Some(true),
        }],
        active_bubble: Some(hello.into()),
        is_docked: false,
        created_at: t,
        updated_at: t,
    }
}

/// `Math.random().toString(36).slice(2, 7)`: five base-36 characters.
fn random_suffix() -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let bytes = Uuid::new_v4();
    bytes
        .as_bytes()
        .iter()
        .take(5)
        .map(|b| DIGITS[(*b as usize) % 36] as char)
        .collect()
}

pub struct CompanionStore {
    file: PathBuf,
    data: Mutex<Option<CompanionsFile>>,
    /// The file there could not be read, and has yet to be copied aside.
    unsaved_original: AtomicBool,
}

impl CompanionStore {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            file: dir.join("desktop-companions.json"),
            data: Mutex::new(None),
            unsaved_original: AtomicBool::new(false),
        }
    }

    fn load<'a>(&self, slot: &'a mut Option<CompanionsFile>) -> &'a mut CompanionsFile {
        if slot.is_none() {
            let read = self.read();
            if !matches!(&read, Err(e) if e.kind() == ErrorKind::NotFound) {
                self.unsaved_original.store(true, SeqCst);
            }
            let parsed = read
                .ok()
                .and_then(|raw| serde_json::from_str::<CompanionsFile>(&raw).ok())
                .filter(|f| f.version == 1);
            match parsed {
                Some(f) => {
                    self.unsaved_original.store(false, SeqCst);
                    *slot = Some(f)
                }
                None => {
                    // Missing or unreadable: start with the primary companion and write it out,
                    // over an unreadable file only once that is copied aside.
                    let fresh = CompanionsFile {
                        version: 1,
                        companions: vec![default_primary()],
                    };
                    self.persist(&fresh);
                    *slot = Some(fresh);
                }
            }
        }
        slot.as_mut().unwrap()
    }

    /// The file's text. Another program may be busy with it for a moment.
    fn read(&self) -> std::io::Result<String> {
        for _ in 0..5 {
            match fs::read_to_string(&self.file) {
                Err(e) if e.kind() != ErrorKind::NotFound => sleep(Duration::from_millis(40)),
                done => return done,
            }
        }
        fs::read_to_string(&self.file)
    }

    fn persist(&self, data: &CompanionsFile) {
        let tmp = self.file.with_extension("json.tmp");
        let write = || -> std::io::Result<()> {
            if self.unsaved_original.load(SeqCst) {
                if !blobi_core::store::keep_original(&self.file) {
                    return Err(std::io::Error::other(
                        "the unreadable file could not be copied aside first",
                    ));
                }
                self.unsaved_original.store(false, SeqCst);
            }
            if let Some(dir) = self.file.parent() {
                fs::create_dir_all(dir)?;
            }
            let text = serde_json::to_string_pretty(data).map_err(std::io::Error::other)?;
            blobi_core::store::write_through(&tmp, text.as_bytes())?;
            fs::rename(&tmp, &self.file)
        };
        if let Err(e) = write() {
            eprintln!("Failed to write desktop-companions.json: {e}");
        }
    }

    /// Runs `f` on the loaded data and persists when it says it changed something.
    fn with<R>(&self, f: impl FnOnce(&mut CompanionsFile) -> (R, bool)) -> R {
        let mut slot = self.data.lock();
        let data = self.load(&mut slot);
        let (r, changed) = f(data);
        if changed {
            self.persist(data);
        }
        r
    }

    pub fn all(&self) -> Vec<Companion> {
        self.with(|d| (d.companions.clone(), false))
    }

    pub fn get(&self, id: &str) -> Option<Companion> {
        self.with(|d| (d.companions.iter().find(|c| c.id == id).cloned(), false))
    }

    pub fn create(
        &self,
        name: Option<String>,
        avatar: Option<String>,
        role: Option<String>,
        x: Option<f64>,
        y: Option<f64>,
    ) -> Companion {
        self.with(|d| {
            let avatar = avatar
                .filter(|a| !a.is_empty())
                .unwrap_or_else(|| "bun".into());
            let name = name.filter(|n| !n.is_empty()).unwrap_or_else(|| {
                let mut cs = avatar.chars();
                cs.next()
                    .map(|f| f.to_uppercase().collect::<String>() + cs.as_str())
                    .unwrap_or_default()
            });
            let t = now();
            let hello = format!("Hello! I'm {name}. Assign me a task!");
            let c = Companion {
                id: format!("comp_{}_{}", t as u64, random_suffix()),
                name,
                avatar,
                role: Some(
                    role.filter(|r| !r.is_empty())
                        .unwrap_or_else(|| "Companion".into()),
                ),
                x: x.unwrap_or(250.0),
                y: y.unwrap_or(250.0),
                tasks: vec![],
                comments: vec![CompanionComment {
                    id: uuid(),
                    text: hello.clone(),
                    created_at: t,
                    pinned: Some(true),
                }],
                active_bubble: Some(hello),
                is_docked: false,
                created_at: t,
                updated_at: t,
            };
            d.companions.push(c.clone());
            (c, true)
        })
    }

    /// `updateCompanion(id, { avatar, ...(name ? { name } : {}) })`.
    pub fn update_avatar(
        &self,
        id: &str,
        avatar: String,
        name: Option<String>,
    ) -> Option<Companion> {
        self.with(|d| match d.companions.iter_mut().find(|c| c.id == id) {
            None => (None, false),
            Some(c) => {
                c.avatar = avatar;
                if let Some(n) = name.filter(|n| !n.is_empty()) {
                    c.name = n;
                }
                c.updated_at = now();
                (Some(c.clone()), true)
            }
        })
    }

    pub fn delete(&self, id: &str) -> bool {
        self.with(|d| match d.companions.iter().position(|c| c.id == id) {
            None => (false, false),
            Some(i) => {
                d.companions.remove(i);
                (true, true)
            }
        })
    }

    pub fn add_task(
        &self,
        id: &str,
        title: &str,
        priority: Option<String>,
    ) -> Option<CompanionTask> {
        self.with(|d| match d.companions.iter_mut().find(|c| c.id == id) {
            None => (None, false),
            Some(c) => {
                let t = now();
                let task = CompanionTask {
                    id: uuid(),
                    title: title.trim().to_string(),
                    done: false,
                    created_at: t,
                    completed_at: None,
                    priority: Some(priority.unwrap_or_else(|| "normal".into())),
                };
                c.tasks.insert(0, task.clone());
                c.updated_at = t;
                (Some(task), true)
            }
        })
    }

    pub fn toggle_task(&self, id: &str, task_id: &str) -> Option<CompanionTask> {
        self.with(|d| {
            let Some(c) = d.companions.iter_mut().find(|c| c.id == id) else {
                return (None, false);
            };
            let Some(task) = c.tasks.iter_mut().find(|t| t.id == task_id) else {
                return (None, false);
            };
            task.done = !task.done;
            task.completed_at = if task.done { Some(now()) } else { None };
            let out = task.clone();
            c.updated_at = now();
            (Some(out), true)
        })
    }

    pub fn delete_task(&self, id: &str, task_id: &str) -> bool {
        self.with(|d| {
            let Some(c) = d.companions.iter_mut().find(|c| c.id == id) else {
                return (false, false);
            };
            let Some(i) = c.tasks.iter().position(|t| t.id == task_id) else {
                return (false, false);
            };
            c.tasks.remove(i);
            c.updated_at = now();
            (true, true)
        })
    }

    pub fn add_comment(&self, id: &str, text: &str, pin: bool) -> Option<CompanionComment> {
        self.with(|d| {
            let Some(c) = d.companions.iter_mut().find(|c| c.id == id) else {
                return (None, false);
            };
            if pin {
                for cm in &mut c.comments {
                    cm.pinned = Some(false);
                }
            }
            let t = now();
            let comment = CompanionComment {
                id: uuid(),
                text: text.trim().to_string(),
                created_at: t,
                pinned: Some(pin),
            };
            c.comments.insert(0, comment.clone());
            if pin {
                c.active_bubble = Some(comment.text.clone());
            }
            c.updated_at = t;
            (Some(comment), true)
        })
    }

    pub fn delete_comment(&self, id: &str, comment_id: &str) -> bool {
        self.with(|d| {
            let Some(c) = d.companions.iter_mut().find(|c| c.id == id) else {
                return (false, false);
            };
            let Some(i) = c.comments.iter().position(|x| x.id == comment_id) else {
                return (false, false);
            };
            let was_pinned = c.comments[i].pinned == Some(true);
            c.comments.remove(i);
            if was_pinned {
                c.active_bubble = Some(
                    c.comments
                        .iter()
                        .find(|x| x.pinned == Some(true))
                        .map(|x| x.text.clone())
                        .unwrap_or_default(),
                );
            }
            c.updated_at = now();
            (true, true)
        })
    }

    pub fn pin_comment(&self, id: &str, comment_id: Option<&str>) -> Option<CompanionComment> {
        self.with(|d| {
            let Some(c) = d.companions.iter_mut().find(|c| c.id == id) else {
                return (None, false);
            };
            let mut pinned = None;
            for cm in &mut c.comments {
                if Some(cm.id.as_str()) == comment_id {
                    cm.pinned = Some(true);
                    pinned = Some(cm.clone());
                } else {
                    cm.pinned = Some(false);
                }
            }
            c.active_bubble = Some(pinned.as_ref().map(|p| p.text.clone()).unwrap_or_default());
            c.updated_at = now();
            (pinned, true)
        })
    }

    pub fn update_position(&self, id: &str, x: f64, y: f64) {
        self.with(|d| match d.companions.iter_mut().find(|c| c.id == id) {
            None => ((), false),
            Some(c) => {
                c.x = x.round();
                c.y = y.round();
                c.updated_at = now();
                ((), true)
            }
        })
    }

    pub fn set_docked(&self, id: &str, docked: bool) {
        self.with(|d| match d.companions.iter_mut().find(|c| c.id == id) {
            None => ((), false),
            Some(c) => {
                c.is_docked = docked;
                c.updated_at = now();
                ((), true)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(tag: &str) -> (CompanionStore, PathBuf) {
        let dir = std::env::temp_dir().join(format!("blobi-companions-{tag}-{}", Uuid::new_v4()));
        (CompanionStore::new(dir.clone()), dir)
    }

    #[test]
    fn seeds_primary_and_persists() {
        let (s, dir) = temp_store("seed");
        let all = s.all();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].id, "primary");
        assert_eq!(all[0].tasks.len(), 2);
        let text = fs::read_to_string(dir.join("desktop-companions.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["version"], 1);
        assert_eq!(v["companions"][0]["isDocked"], false);
        assert_eq!(
            v["companions"][0]["activeBubble"],
            "Hi! I am your desktop buddy. Drag me around!"
        );
        // A fresh store over the same file reads it back.
        let again = CompanionStore::new(dir);
        assert_eq!(again.all(), all);
    }

    #[test]
    fn tasks_unshift_toggle_and_delete() {
        let (s, _) = temp_store("tasks");
        let t1 = s.add_task("primary", "  first  ", None).unwrap();
        assert_eq!(t1.title, "first");
        assert_eq!(t1.priority.as_deref(), Some("normal"));
        let t2 = s
            .add_task("primary", "second", Some("high".into()))
            .unwrap();
        assert_eq!(s.get("primary").unwrap().tasks[0].id, t2.id);
        let done = s.toggle_task("primary", &t1.id).unwrap();
        assert!(done.done && done.completed_at.is_some());
        let undone = s.toggle_task("primary", &t1.id).unwrap();
        assert!(!undone.done && undone.completed_at.is_none());
        assert!(s.delete_task("primary", &t1.id));
        assert!(!s.delete_task("primary", &t1.id));
        assert!(s.add_task("nobody", "x", None).is_none());
    }

    #[test]
    fn comments_pin_and_bubble() {
        let (s, _) = temp_store("comments");
        let a = s.add_comment("primary", "alpha", true).unwrap();
        assert_eq!(
            s.get("primary").unwrap().active_bubble.as_deref(),
            Some("alpha")
        );
        // Pinning a new one unpins the rest.
        let b = s.add_comment("primary", "beta", true).unwrap();
        let c = s.get("primary").unwrap();
        assert_eq!(
            c.comments.iter().filter(|x| x.pinned == Some(true)).count(),
            1
        );
        assert_eq!(c.active_bubble.as_deref(), Some("beta"));
        // Deleting the pinned one falls back to the next pinned (none left: empty bubble).
        assert!(s.delete_comment("primary", &b.id));
        assert_eq!(s.get("primary").unwrap().active_bubble.as_deref(), Some(""));
        // pin_comment pins exactly the chosen one; null clears.
        assert_eq!(s.pin_comment("primary", Some(&a.id)).unwrap().text, "alpha");
        assert_eq!(
            s.get("primary").unwrap().active_bubble.as_deref(),
            Some("alpha")
        );
        assert!(s.pin_comment("primary", None).is_none());
        assert_eq!(s.get("primary").unwrap().active_bubble.as_deref(), Some(""));
    }

    #[test]
    fn create_update_delete_and_position() {
        let (s, _) = temp_store("crud");
        let c = s.create(None, Some("mochi".into()), None, Some(10.4), None);
        assert!(c.id.starts_with("comp_"));
        assert_eq!(c.name, "Mochi");
        assert_eq!(c.role.as_deref(), Some("Companion"));
        assert_eq!(c.y, 250.0);
        let named = s.create(None, None, None, None, None);
        assert_eq!((named.avatar.as_str(), named.name.as_str()), ("bun", "Bun"));
        s.update_position(&c.id, 99.6, 12.2);
        let got = s.get(&c.id).unwrap();
        assert_eq!((got.x, got.y), (100.0, 12.0));
        let updated = s
            .update_avatar(&c.id, "bun".into(), Some("Pip".into()))
            .unwrap();
        assert_eq!(
            (updated.avatar.as_str(), updated.name.as_str()),
            ("bun", "Pip")
        );
        let kept = s.update_avatar(&c.id, "mochi".into(), None).unwrap();
        assert_eq!(kept.name, "Pip");
        s.set_docked(&c.id, true);
        assert!(s.get(&c.id).unwrap().is_docked);
        assert!(s.delete(&c.id));
        assert!(!s.delete(&c.id));
        assert!(s.update_avatar("gone", "x".into(), None).is_none());
    }

    #[test]
    fn corrupt_file_reinitialises_and_is_kept_aside() {
        let (s, dir) = temp_store("corrupt");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("desktop-companions.json"), "{ nope").unwrap();
        assert_eq!(s.all()[0].id, "primary");
        let kept: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|f| f.file_name().to_string_lossy().contains("corrupt-"))
            .map(|f| fs::read_to_string(f.path()).unwrap())
            .collect();
        assert_eq!(kept, ["{ nope"]);
    }

    #[test]
    fn a_companion_without_its_times_or_place_is_still_read() {
        let (s, dir) = temp_store("sparse");
        fs::create_dir_all(&dir).unwrap();
        let text = r#"{"version":1,"companions":[{"id":"a","name":"Pip","avatar":"bun","tasks":[{"id":"t","title":"x"}]}]}"#;
        fs::write(dir.join("desktop-companions.json"), text).unwrap();
        assert_eq!((s.all().len(), s.all()[0].tasks.len()), (1, 1));
        assert_eq!(s.all()[0].name, "Pip");
    }
}
