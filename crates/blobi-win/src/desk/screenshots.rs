//! Screenshots as they are taken (`main/ipc/screenshots.ts`). Windows' Snipping Tool saves
//! every capture to Pictures\Screenshots; a folder watch (`notify`, i.e.
//! ReadDirectoryChangesW) catches them as real files. A capture copied to the clipboard
//! only (auto-save off in Snipping Tool) is missed, as before.
use super::winutil::{now_ms, pcwstr, wide};
use blobi_core::{json, Router, SharedHost, Store, Value};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use parking_lot::Mutex;
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use windows::Win32::UI::Shell::{
    SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE,
    SHFILEOPSTRUCTW,
};

pub fn is_image(p: &Path) -> bool {
    matches!(
        p.extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .as_deref(),
        Some("png" | "jpg" | "jpeg")
    )
}

/// The folders a capture can land in, where they exist.
fn folders() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = Vec::new();
    if let Some(p) = dirs::picture_dir() {
        v.push(p.join("Screenshots"));
    }
    if let Ok(od) = std::env::var("OneDrive") {
        if !od.is_empty() {
            v.push(PathBuf::from(od).join("Pictures").join("Screenshots"));
        }
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for d in v.into_iter().filter(|d| d.exists()) {
        if !out.iter().any(|o| same(o, &d)) {
            out.push(d);
        }
    }
    out
}

/// Windows paths compare case-insensitively.
fn same(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// `path.resolve` without touching the disk: drops `.`, refuses `..` tricks by folding them.
fn resolve(p: &str) -> Option<PathBuf> {
    let path = Path::new(p);
    if !path.is_absolute() {
        return None;
    }
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    Some(out)
}

/// An image directly inside a screenshot folder: the only files the capture card may
/// touch, so these handlers can never be pointed anywhere else.
fn is_capture(file: &Path) -> bool {
    is_image(file)
        && file
            .parent()
            .is_some_and(|d| folders().iter().any(|f| same(f, d)))
}

/// Characters Windows forbids in a name, and trailing dots or spaces it drops.
pub fn sanitize_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| {
            !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
                && (*c as u32) >= 0x20
        })
        .collect();
    cleaned.trim().trim_end_matches(['.', ' ']).to_string()
}

static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
static WATCHERS: OnceLock<Mutex<Vec<RecommendedWatcher>>> = OnceLock::new();

fn seen() -> &'static Mutex<HashSet<String>> {
    SEEN.get_or_init(Default::default)
}

fn key(p: &Path) -> String {
    p.to_string_lossy().to_string()
}

/// Waits until the file stops growing: the tool writes it in more than one go.
fn settled(file: &Path) -> bool {
    let mut last: i64 = -1;
    for _ in 0..20 {
        let size = std::fs::metadata(file)
            .map(|m| m.len() as i64)
            .unwrap_or(-1);
        if size > 0 && size == last {
            return true;
        }
        last = size;
        std::thread::sleep(Duration::from_millis(150));
    }
    false
}

fn trash(path: &Path) -> bool {
    let mut from: Vec<u16> = path.to_string_lossy().encode_utf16().collect();
    from.push(0);
    from.push(0);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: windows::core::PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_NOERRORUI.0 | FOF_SILENT.0) as u16,
        ..Default::default()
    };
    unsafe { SHFileOperationW(&mut op) == 0 && !op.fAnyOperationsAborted.as_bool() }
}

pub fn register(r: &mut Router, host: SharedHost, _store: Arc<Store>) {
    // Discards a capture: to the Recycle Bin, so a slip can be undone.
    r.handle("screenshot:discard", |_c, a| async move {
        let Some(resolved) = a.first().and_then(Value::as_str).and_then(resolve) else {
            return Ok(json!(false));
        };
        if !is_capture(&resolved) {
            return Ok(json!(false));
        }
        if trash(&resolved) {
            Ok(json!(true))
        } else {
            Err("Failed to move to trash".into())
        }
    });

    // Renames a capture in its folder, keeping its extension: the new path, or null when
    // the name is empty or taken, or Windows refuses it.
    r.handle_sync("screenshot:rename", |_c, a| {
        let (Some(file), Some(name)) = (
            a.first().and_then(Value::as_str),
            a.get(1).and_then(Value::as_str),
        ) else {
            return Ok(Value::Null);
        };
        let Some(resolved) = resolve(file) else {
            return Ok(Value::Null);
        };
        if !is_capture(&resolved) {
            return Ok(Value::Null);
        }
        let base = sanitize_name(name);
        if base.is_empty() {
            return Ok(Value::Null);
        }
        let ext = resolved
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        let target = resolved
            .parent()
            .unwrap_or(Path::new(""))
            .join(format!("{base}{ext}"));
        if target == resolved {
            return Ok(json!(key(&resolved)));
        }
        // A change of case only is the same file to Windows, not a clash.
        if !same(&target, &resolved) && target.exists() {
            return Ok(Value::Null);
        }
        // The watcher sees the new name as a new file; it is not a new capture.
        seen().lock().insert(key(&target));
        Ok(match std::fs::rename(&resolved, &target) {
            Ok(()) => json!(key(&target)),
            Err(_) => Value::Null,
        })
    });

    start_watch(host);
}

fn start_watch(host: SharedHost) {
    let mut watchers = Vec::new();
    for dir in folders() {
        let host = host.clone();
        let dir_for_cb = dir.clone();
        let w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            let Ok(ev) = res else { return };
            if !matches!(
                ev.kind,
                EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
            ) {
                return;
            }
            for p in ev.paths {
                let Some(name) = p.file_name() else { continue };
                let file = dir_for_cb.join(name);
                if !is_image(&file) || !seen().lock().insert(key(&file)) {
                    continue;
                }
                let host = host.clone();
                // Waiting for the file to settle takes up to three seconds: off this thread.
                let _ = std::thread::Builder::new()
                    .name("screenshot-settle".into())
                    .spawn(move || {
                        // Only new captures: a rename or touch of an old file is not one.
                        let born = std::fs::metadata(&file)
                            .and_then(|m| m.created())
                            .ok()
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| d.as_millis() as u64)
                            .unwrap_or(0);
                        if now_ms().saturating_sub(born) > 10_000 || !settled(&file) {
                            return;
                        }
                        host.emit_all("screenshot:new", vec![json!(key(&file))]);
                    });
            }
        });
        match w {
            Ok(mut w) => match w.watch(&dir, RecursiveMode::NonRecursive) {
                Ok(()) => watchers.push(w),
                Err(e) => eprintln!("[screenshots] cannot watch {}: {e}", dir.display()),
            },
            Err(e) => eprintln!("[screenshots] cannot watch {}: {e}", dir.display()),
        }
    }
    let _ = WATCHERS.set(Mutex::new(watchers));
}

/// Stops the folder watches.
pub fn stop_screenshot_watch() {
    if let Some(w) = WATCHERS.get() {
        w.lock().clear();
    }
}

#[allow(dead_code)]
fn _unused(_: &[u16]) {
    let _ = (pcwstr, wide);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_extensions() {
        assert!(is_image(Path::new("C:\\a\\x.PNG")));
        assert!(is_image(Path::new("x.jpeg")));
        assert!(!is_image(Path::new("x.gif")));
        assert!(!is_image(Path::new("png")));
    }

    #[test]
    fn names_are_cleaned() {
        assert_eq!(sanitize_name("  my:shot*? . "), "myshot");
        assert_eq!(sanitize_name("a/b\\c"), "abc");
        assert_eq!(sanitize_name("..."), "");
        assert_eq!(sanitize_name("ok name"), "ok name");
    }

    #[test]
    fn resolve_folds_dots() {
        assert_eq!(
            resolve("C:\\a\\b\\..\\c.png").unwrap(),
            PathBuf::from("C:\\a\\c.png")
        );
        assert!(resolve("relative.png").is_none());
    }
}
