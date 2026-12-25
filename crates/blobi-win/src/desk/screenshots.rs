//! Screenshots and screen recordings as they are taken (`main/ipc/screenshots.ts`), and the
//! list of recent ones the Files page shows (after CatNotch, MIT). Windows' Snipping Tool and
//! Win+PrtScn save every capture to the Screenshots known folder (which the user can move, and
//! OneDrive can take over), recordings to Videos\Screen Recordings, and Game Bar to
//! Videos\Captures. A folder watch (`notify`, i.e. ReadDirectoryChangesW) catches them as real
//! files. Folders that do not exist yet, or move, are looked for again every few seconds, so the
//! first capture on a new PC is not missed. A capture copied to the clipboard only (auto-save
//! off in Snipping Tool) is missed, as before.
use super::winutil::{now_ms, pcwstr, wide};
use blobi_core::{json, Router, SharedHost, Store, Value};
use notify::event::{ModifyKind, RenameMode};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use parking_lot::Mutex;
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, UNIX_EPOCH};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_Screenshots, SHFileOperationW, SHGetKnownFolderPath, FOF_ALLOWUNDO,
    FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE, KF_FLAG_DEFAULT, SHFILEOPSTRUCTW,
};

/// How many the Files page can be given at most; it keeps fewer.
const LIST_MAX: usize = 200;
/// How often missing or moved folders are looked for again.
const RECHECK: Duration = Duration::from_secs(15);

pub fn is_image(p: &Path) -> bool {
    matches!(ext(p).as_deref(), Some("png" | "jpg" | "jpeg"))
}

pub fn is_video(p: &Path) -> bool {
    matches!(ext(p).as_deref(), Some("mp4"))
}

fn ext(p: &Path) -> Option<String> {
    p.extension().map(|e| e.to_string_lossy().to_lowercase())
}

/// A screenshot or a screen recording, by its name.
fn is_capture_file(p: &Path) -> bool {
    is_image(p) || is_video(p)
}

/// Where Windows says screenshots go: the Screenshots known folder, moved or not.
fn known_screenshots() -> Option<PathBuf> {
    // SAFETY: the returned string is Windows' to free, with CoTaskMemFree, once read.
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.filter(|s| !s.is_empty()).map(PathBuf::from)
    }
}

/// The folders a capture can land in, where they exist.
fn folders() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = Vec::new();
    v.extend(known_screenshots());
    if let Some(p) = dirs::picture_dir() {
        v.push(p.join("Screenshots"));
    }
    if let Ok(od) = std::env::var("OneDrive") {
        if !od.is_empty() {
            v.push(PathBuf::from(od).join("Pictures").join("Screenshots"));
        }
    }
    if let Some(p) = dirs::video_dir() {
        v.push(p.join("Screen Recordings"));
        v.push(p.join("Captures"));
    }
    dedupe(v.into_iter().filter(|d| d.is_dir()).collect())
}

fn dedupe(v: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for d in v {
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

/// A capture directly inside a screenshot folder: the only files the capture card and the
/// Files page may touch, so these handlers can never be pointed anywhere else.
fn is_capture(file: &Path) -> bool {
    is_capture_file(file)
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
/// The folders watched now, each with its watch. Started again after a stop, it fills again:
/// it was set once before, so a second start used to watch nothing.
static WATCHES: OnceLock<Mutex<Vec<(PathBuf, RecommendedWatcher)>>> = OnceLock::new();
/// Bumped by every start and stop: a looker from an earlier start sees it and ends.
static TURN: AtomicU64 = AtomicU64::new(0);

fn seen() -> &'static Mutex<HashSet<String>> {
    SEEN.get_or_init(Default::default)
}

fn watches() -> &'static Mutex<Vec<(PathBuf, RecommendedWatcher)>> {
    WATCHES.get_or_init(Default::default)
}

/// When a file came to be, in ms; its last change where Windows does not say.
fn born_ms(file: &Path) -> u64 {
    std::fs::metadata(file)
        .and_then(|m| m.created().or_else(|_| m.modified()))
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// The newest captures in `dirs`, newest first: each once, however many folders it is in.
pub fn newest(dirs: &[PathBuf], max: usize) -> Vec<(PathBuf, u64)> {
    let mut all: Vec<(PathBuf, u64)> = Vec::new();
    for d in dirs {
        let Ok(entries) = std::fs::read_dir(d) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if is_capture_file(&p) && p.is_file() && !all.iter().any(|(q, _)| same(q, &p)) {
                let at = born_ms(&p);
                all.push((p, at));
            }
        }
    }
    all.sort_by_key(|s| std::cmp::Reverse(s.1));
    all.truncate(max);
    all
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

    // The newest captures, newest first, for the Files page; it hides and pins on its own.
    r.handle("screenshot:list", |_c, a| async move {
        let max = a
            .first()
            .and_then(Value::as_u64)
            .map_or(LIST_MAX, |n| (n as usize).min(LIST_MAX));
        let found = super::winutil::blocking(move || newest(&folders(), max))
            .await
            .unwrap_or_default();
        Ok(Value::Array(
            found
                .into_iter()
                .map(|(p, at)| json!({ "path": key(&p), "video": is_video(&p), "at": at }))
                .collect(),
        ))
    });

    // Copies captures as files, the way Explorer does: they paste into a chat or a folder.
    r.handle_sync("screenshot:copy", |_c, a| {
        let paths: Vec<String> = a
            .first()
            .and_then(Value::as_array)
            .map(|v| {
                v.iter()
                    .filter_map(Value::as_str)
                    .filter_map(resolve)
                    .filter(|p| is_capture(p))
                    .map(|p| key(&p))
                    .collect()
            })
            .unwrap_or_default();
        Ok(json!(super::clipboard::write_files(&paths).is_ok()))
    });

    start_watch(host);
}

fn on_event(host: &SharedHost, dir: &Path, ev: notify::Event) {
    let gone = matches!(
        ev.kind,
        EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(RenameMode::From))
    );
    if !gone
        && !matches!(
            ev.kind,
            EventKind::Create(_) | EventKind::Modify(_) | EventKind::Any
        )
    {
        return;
    }
    let mut changed = false;
    for p in ev.paths {
        let Some(name) = p.file_name() else { continue };
        let file = dir.join(name);
        if !is_capture_file(&file) {
            continue;
        }
        changed = true;
        if gone || !is_image(&file) {
            continue;
        }
        {
            let mut seen = seen().lock();
            // Names only grow; a long session would hold every one.
            if seen.len() > 2000 {
                seen.clear();
            }
            if !seen.insert(key(&file)) {
                continue;
            }
        }
        let host = host.clone();
        // Waiting for the file to settle takes up to three seconds: off this thread.
        let _ = std::thread::Builder::new()
            .name("screenshot-settle".into())
            .spawn(move || {
                // Only new captures: a rename or touch of an old file is not one.
                if now_ms().saturating_sub(born_ms(&file)) > 10_000 || !settled(&file) {
                    return;
                }
                host.emit_all("screenshot:new", vec![json!(key(&file))]);
                host.emit_all("screenshot:changed", vec![]);
            });
    }
    if changed {
        host.emit_all("screenshot:changed", vec![]);
    }
}

/// Watches the folders that are there now, and stops watching those that went. True when the set
/// changed, so the list is read again.
fn rewatch(host: &SharedHost) -> bool {
    let want = folders();
    let mut list = watches().lock();
    let before = list.len();
    list.retain(|(d, _)| want.iter().any(|w| same(w, d)) && d.is_dir());
    let mut changed = list.len() != before;
    for dir in want {
        if list.iter().any(|(d, _)| same(d, &dir)) {
            continue;
        }
        let (host, at) = (host.clone(), dir.clone());
        let made = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(ev) = res {
                on_event(&host, &at, ev);
            }
        });
        match made {
            Ok(mut w) => match w.watch(&dir, RecursiveMode::NonRecursive) {
                Ok(()) => {
                    list.push((dir, w));
                    changed = true;
                }
                Err(e) => eprintln!("[screenshots] cannot watch {}: {e}", dir.display()),
            },
            Err(e) => eprintln!("[screenshots] cannot watch {}: {e}", dir.display()),
        }
    }
    changed
}

fn start_watch(host: SharedHost) {
    let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
    rewatch(&host);
    // A folder made later (the first Win+PrtScn makes Screenshots), or moved in Explorer.
    let _ = std::thread::Builder::new()
        .name("screenshot-folders".into())
        .spawn(move || loop {
            std::thread::sleep(RECHECK);
            if TURN.load(Ordering::SeqCst) != turn {
                return;
            }
            if rewatch(&host) {
                host.emit_all("screenshot:changed", vec![]);
            }
        });
}

/// Stops the folder watches.
pub fn stop_screenshot_watch() {
    TURN.fetch_add(1, Ordering::SeqCst);
    watches().lock().clear();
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
    fn recordings_count_and_each_capture_is_listed_once() {
        assert!(is_video(Path::new("C:\\v\\Screen Recording 1.MP4")));
        assert!(is_capture_file(Path::new("a.mp4")) && !is_capture_file(Path::new("a.mov.txt")));
        let dir = std::env::temp_dir().join(format!("blobi-shots-{}", now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, wait) in [("old.png", true), ("note.txt", true), ("new.mp4", false)] {
            std::fs::write(dir.join(name), b"x").unwrap();
            if wait {
                std::thread::sleep(Duration::from_millis(30));
            }
        }
        // The same folder twice, as the known folder and Pictures\Screenshots often are.
        let found = newest(&[dir.clone(), dir.clone()], 10);
        let names: Vec<String> = found
            .iter()
            .map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["new.mp4", "old.png"]);
        assert_eq!(newest(std::slice::from_ref(&dir), 1).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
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
