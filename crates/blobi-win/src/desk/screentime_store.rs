//! Where screen time is kept (`main/screenTimeStore.ts`): `screentime.json` in the
//! user's data folder, never trimmed; only the user's Clear removes history.
//!
//! Saves go to a temporary file, are fsynced, then renamed over the old file, and
//! the previous good copy is kept as `.bak`. On load, an unreadable main file is
//! set aside as `.corrupt-<ms>` (never overwritten) and the backup is used.
use serde::{Serialize, Serializer};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Day {
    pub total: u64,
    pub apps: BTreeMap<String, u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hours: Option<Vec<u64>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScreenTimeFile {
    pub days: BTreeMap<String, Day>,
    /// Where each counted app lives, by name, so its icon can be shown.
    pub apps: BTreeMap<String, String>,
}

impl Serialize for ScreenTimeFile {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = s.serialize_struct("ScreenTimeFile", 3)?;
        st.serialize_field("version", &1)?;
        st.serialize_field("days", &self.days)?;
        st.serialize_field("apps", &self.apps)?;
        st.end()
    }
}

fn num(v: &Value) -> u64 {
    v.as_u64()
        .or_else(|| {
            v.as_f64()
                .map(|f| if f > 0.0 { f.round() as u64 } else { 0 })
        })
        .unwrap_or(0)
}

fn day_from(v: &Value) -> Day {
    let apps = v
        .get("apps")
        .and_then(Value::as_object)
        .map(|m| m.iter().map(|(k, v)| (k.clone(), num(v))).collect())
        .unwrap_or_default();
    let hours = v
        .get("hours")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(num).collect());
    Day {
        total: v.get("total").map(num).unwrap_or(0),
        apps,
        hours,
    }
}

/// A file is valid when it is an object with an object `days`.
pub fn parse_file(text: &str) -> Option<ScreenTimeFile> {
    let json: Value = serde_json::from_str(text).ok()?;
    let days = json.get("days")?.as_object()?;
    let apps = json
        .get("apps")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default();
    Some(ScreenTimeFile {
        days: days.iter().map(|(k, v)| (k.clone(), day_from(v))).collect(),
        apps,
    })
}

fn parse_path(p: &Path) -> Option<ScreenTimeFile> {
    parse_file(&fs::read_to_string(p).ok()?)
}

pub struct ScreenTimeStore {
    dir: PathBuf,
    pub data: ScreenTimeFile,
}

/// What an older version kept inside the main store.
pub struct Legacy {
    pub days: ScreenTimeFile,
}

impl ScreenTimeStore {
    fn file(dir: &Path) -> PathBuf {
        dir.join("screentime.json")
    }
    fn backup(dir: &Path) -> PathBuf {
        dir.join("screentime.json.bak")
    }

    /// Loads (recovering from the backup if needed). `legacy` is consulted only when
    /// nothing readable exists; `Some(true)` in the second tuple slot means it was
    /// migrated and the caller should clear it from the main store.
    pub fn load(dir: PathBuf, legacy: Option<Legacy>) -> (Self, bool) {
        let file = Self::file(&dir);
        let main = parse_path(&file);
        if main.is_none() && file.exists() {
            let aside = dir.join(format!(
                "screentime.json.corrupt-{}",
                super::winutil::now_ms()
            ));
            let _ = fs::rename(&file, aside);
        }
        let mut loaded = main.clone().or_else(|| parse_path(&Self::backup(&dir)));
        let restored = main.is_none() && loaded.is_some();
        let mut migrated = false;
        if loaded.is_none() {
            let mut fresh = ScreenTimeFile::default();
            if let Some(l) = legacy {
                if !l.days.days.is_empty() {
                    fresh = l.days;
                    migrated = true;
                }
            }
            loaded = Some(fresh);
        }
        let store = ScreenTimeStore {
            dir,
            data: loaded.unwrap(),
        };
        if restored || migrated {
            store.persist();
        }
        let migrated_ok = migrated && parse_path(&Self::file(&store.dir)).is_some();
        (store, migrated_ok)
    }

    /// Atomic write, keeping the last good copy beside it.
    pub fn persist(&self) {
        let target = Self::file(&self.dir);
        let tmp = self.dir.join("screentime.json.tmp");
        let result = (|| -> std::io::Result<()> {
            fs::create_dir_all(&self.dir)?;
            let mut f = fs::File::create(&tmp)?;
            f.write_all(
                serde_json::to_string(&self.data)
                    .map_err(std::io::Error::other)?
                    .as_bytes(),
            )?;
            // To the disk, not just to the system's cache.
            f.sync_all()?;
            drop(f);
            // Only a copy that reads back is worth keeping as the backup.
            if parse_path(&target).is_some() {
                fs::copy(&target, Self::backup(&self.dir))?;
            }
            fs::rename(&tmp, &target)
        })();
        if let Err(e) = result {
            eprintln!("[screentime] save failed: {e}");
        }
    }

    /// The user's own Clear: the one way history goes.
    pub fn clear(&mut self) {
        self.data = ScreenTimeFile::default();
        self.persist();
        let _ = fs::remove_file(Self::backup(&self.dir));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> PathBuf {
        let d = std::env::temp_dir()
            .join(format!("blobi-st-{}", std::process::id()))
            .join(format!(
                "{}",
                super::super::winutil::now_ms() ^ (rand_bits())
            ));
        fs::create_dir_all(&d).unwrap();
        d
    }
    fn rand_bits() -> u64 {
        use std::hash::{BuildHasher, Hasher};
        std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish()
    }

    fn sample() -> ScreenTimeFile {
        let mut f = ScreenTimeFile::default();
        f.days.insert(
            "2026-01-01".into(),
            Day {
                total: 10,
                apps: [("Chrome".to_string(), 10)].into(),
                hours: Some(vec![0; 24]),
            },
        );
        f.apps.insert("Chrome".into(), "C:\\chrome.exe".into());
        f
    }

    #[test]
    fn round_trip_and_backup_kept() {
        let dir = tmp();
        let (mut s, _) = ScreenTimeStore::load(dir.clone(), None);
        s.data = sample();
        s.persist();
        s.data.days.get_mut("2026-01-01").unwrap().total = 20;
        s.persist();
        let (again, _) = ScreenTimeStore::load(dir.clone(), None);
        assert_eq!(again.data.days["2026-01-01"].total, 20);
        let bak = parse_path(&dir.join("screentime.json.bak")).unwrap();
        assert_eq!(bak.days["2026-01-01"].total, 10);
        let json: Value =
            serde_json::from_str(&fs::read_to_string(dir.join("screentime.json")).unwrap())
                .unwrap();
        assert_eq!(json["version"], 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupt_main_is_set_aside_and_backup_restored() {
        let dir = tmp();
        let (mut s, _) = ScreenTimeStore::load(dir.clone(), None);
        s.data = sample();
        s.persist();
        s.persist(); // bak now exists
        fs::write(dir.join("screentime.json"), "{ not json").unwrap();
        let (again, _) = ScreenTimeStore::load(dir.clone(), None);
        assert_eq!(again.data, sample());
        let aside = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| e.file_name().to_string_lossy().contains(".corrupt-"));
        assert!(aside);
        // The main file was written again at once.
        assert!(parse_path(&dir.join("screentime.json")).is_some());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn legacy_is_migrated_once_and_clear_removes_backup() {
        let dir = tmp();
        let (mut s, migrated) = ScreenTimeStore::load(dir.clone(), Some(Legacy { days: sample() }));
        assert!(migrated);
        assert_eq!(s.data, sample());
        s.persist();
        s.clear();
        assert!(s.data.days.is_empty());
        assert!(!dir.join("screentime.json.bak").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn tolerates_float_numbers() {
        let f = parse_file(r#"{"days":{"2026-01-01":{"total":10.0,"apps":{"A":5.4}}}}"#).unwrap();
        assert_eq!(f.days["2026-01-01"].total, 10);
        assert_eq!(f.days["2026-01-01"].apps["A"], 5);
        assert!(parse_file(r#"{"days":null}"#).is_none());
    }
}
