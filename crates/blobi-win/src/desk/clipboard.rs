//! Clipboard history (`main/ipc/clipboard.ts`). Text only, in memory until quit.
//! Driven by `WM_CLIPBOARDUPDATE` (via the shared message window) instead of a 1 s poll.
use blobi_core::{json, Router, SharedHost, Store, Value};
use parking_lot::Mutex;
use std::sync::Arc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::GlobalFree;
use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};

const CF_UNICODETEXT: u32 = 13;
const LONGEST: usize = 5000;

fn open_clipboard() -> bool {
    for _ in 0..10 {
        if unsafe { OpenClipboard(None) }.is_ok() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    false
}

/// The text in a clipboard block: up to the terminator, or all of it where there is none.
fn text_in(units: &[u16]) -> String {
    String::from_utf16_lossy(units.split(|&c| c == 0).next().unwrap_or(&[]))
}

/// Runs `f` on the bytes of a clipboard format. The clipboard must be open.
fn with_block<T>(format: u32, f: impl FnOnce(&[u8]) -> T) -> Option<T> {
    // SAFETY: the block belongs to the clipboard and stays valid while it is open; it is
    // read only between lock and unlock, and never past the size Windows gives for it.
    unsafe {
        IsClipboardFormatAvailable(format).ok()?;
        let g = HGLOBAL(GetClipboardData(format).ok()?.0);
        let p = GlobalLock(g) as *const u8;
        if p.is_null() {
            return None;
        }
        let out = f(std::slice::from_raw_parts(p, GlobalSize(g)));
        let _ = GlobalUnlock(g);
        Some(out)
    }
}

fn open_text() -> String {
    with_block(CF_UNICODETEXT, |b| {
        text_in(
            &b.as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .collect::<Vec<u16>>(),
        )
    })
    .unwrap_or_default()
}

/// Whether the program that copied allows its text in a history, by the formats
/// password managers and browsers set for exactly that.
fn may_keep(exclude: bool, can_include: Option<u32>) -> bool {
    !exclude && can_include != Some(0)
}

fn open_may_keep() -> bool {
    // SAFETY: registering a name returns its id, the same one each time.
    let format = |name: PCWSTR| unsafe { RegisterClipboardFormatW(name) };
    // SAFETY: a plain query.
    let has = |id: u32| id != 0 && unsafe { IsClipboardFormatAvailable(id) }.is_ok();
    let exclude = has(format(w!("ExcludeClipboardContentFromMonitorProcessing")))
        || has(format(w!("Clipboard Viewer Ignore")));
    let can = with_block(format(w!("CanIncludeInClipboardHistory")), |b| {
        b.first_chunk::<4>().map(|c| u32::from_le_bytes(*c))
    })
    .flatten();
    may_keep(exclude, can)
}

/// `clipboard.readText()`.
pub fn read_text() -> String {
    if !open_clipboard() {
        return String::new();
    }
    let out = open_text();
    // SAFETY: opened above by this thread.
    let _ = unsafe { CloseClipboard() };
    out
}

/// The text for the history: `None` where its owner asked to be left out.
fn read_for_history() -> Option<String> {
    if !open_clipboard() {
        return None;
    }
    let out = open_may_keep().then(open_text);
    // SAFETY: opened above by this thread.
    let _ = unsafe { CloseClipboard() };
    out
}

/// `clipboard.writeText(text)`.
pub fn write_text(text: &str) -> Result<(), String> {
    unsafe {
        if !open_clipboard() {
            return Err("Clipboard error".into());
        }
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let result = (|| {
            let _ = EmptyClipboard();
            let g = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2).map_err(|e| e.to_string())?;
            let p = GlobalLock(g) as *mut u16;
            if p.is_null() {
                let _ = GlobalFree(Some(g));
                return Err("Clipboard error".to_string());
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
            let _ = GlobalUnlock(g);
            if SetClipboardData(CF_UNICODETEXT, Some(HANDLE(g.0))).is_err() {
                let _ = GlobalFree(Some(g));
                return Err("Clipboard error".to_string());
            }
            Ok(())
        })();
        let _ = CloseClipboard();
        result
    }
}

/// Puts files on the clipboard as Explorer copies them (`CF_HDROP`): pasted into a chat, a mail or a
/// folder, they arrive as the files themselves.
pub fn write_files(paths: &[String]) -> Result<(), String> {
    const CF_HDROP: u32 = 15;
    // DROPFILES: where the names start, a point, whether that is client area, and wide names.
    let mut block: Vec<u8> = Vec::new();
    block.extend_from_slice(&20u32.to_le_bytes());
    block.extend_from_slice(&[0u8; 12]);
    block.extend_from_slice(&1u32.to_le_bytes());
    for p in paths {
        for u in p.encode_utf16().chain(std::iter::once(0)) {
            block.extend_from_slice(&u.to_le_bytes());
        }
    }
    block.extend_from_slice(&[0, 0]);
    unsafe {
        if paths.is_empty() || !open_clipboard() {
            return Err("Clipboard error".into());
        }
        let result = (|| {
            let _ = EmptyClipboard();
            let g = GlobalAlloc(GMEM_MOVEABLE, block.len()).map_err(|e| e.to_string())?;
            let p = GlobalLock(g) as *mut u8;
            if p.is_null() {
                let _ = GlobalFree(Some(g));
                return Err("Clipboard error".to_string());
            }
            std::ptr::copy_nonoverlapping(block.as_ptr(), p, block.len());
            let _ = GlobalUnlock(g);
            if SetClipboardData(CF_HDROP, Some(HANDLE(g.0))).is_err() {
                let _ = GlobalFree(Some(g));
                return Err("Clipboard error".to_string());
            }
            Ok(())
        })();
        let _ = CloseClipboard();
        result
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub text: String,
    pub pinned: bool,
    pub at: u64,
}

impl Entry {
    fn json(&self) -> Value {
        json!({ "id": self.id, "text": self.text, "pinned": self.pinned, "at": self.at })
    }
}

/// The history and the last text seen, with every rule of the original.
#[derive(Default)]
pub struct History {
    pub entries: Vec<Entry>,
    pub last: String,
}

/// `{enabled, max}` from the settings object.
pub fn settings(raw: &Value) -> (bool, usize) {
    let enabled = raw
        .get("clipboardHistoryEnabled")
        .is_none_or(|v| v != &Value::Bool(false));
    let max_raw = raw
        .get("clipboardHistoryMax")
        .and_then(Value::as_f64)
        .unwrap_or(15.0);
    (enabled, max_raw.round().clamp(5.0, 50.0) as usize)
}

fn base36(mut n: u64, len: usize) -> String {
    let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut s = Vec::new();
    while n > 0 && s.len() < len {
        s.push(digits[(n % 36) as usize]);
        n /= 36;
    }
    s.reverse();
    String::from_utf8(s).unwrap_or_default()
}

fn random_id(now: u64) -> String {
    use std::hash::{BuildHasher, Hasher};
    let r = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    format!("{now}-{}", base36(r, 7))
}

impl History {
    fn sort(&mut self) {
        // Stable: pinned first, then newest first.
        self.entries
            .sort_by(|a, b| b.pinned.cmp(&a.pinned).then(b.at.cmp(&a.at)));
    }

    pub fn trim(&mut self, max: usize) {
        let pinned: Vec<Entry> = self.entries.iter().filter(|e| e.pinned).cloned().collect();
        let keep = max.saturating_sub(pinned.len());
        let unpinned: Vec<Entry> = self
            .entries
            .iter()
            .filter(|e| !e.pinned)
            .take(keep)
            .cloned()
            .collect();
        self.entries = pinned.into_iter().chain(unpinned).collect();
        self.sort();
    }

    pub fn texts(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.text.clone()).collect()
    }

    /// A clipboard change. Returns true when history changed.
    pub fn observe(&mut self, text: &str, max: usize, now: u64) -> bool {
        if text.is_empty() || text == self.last {
            return false;
        }
        self.last = text.to_string();
        if text.trim().is_empty() || text.encode_utf16().count() > LONGEST {
            return false;
        }
        self.entries.retain(|e| e.text != text);
        self.entries.insert(
            0,
            Entry {
                id: random_id(now),
                text: text.to_string(),
                pinned: false,
                at: now,
            },
        );
        self.trim(max);
        true
    }

    /// `clipboard:copy`: the text to write, if the target exists. History is updated.
    pub fn copy(&mut self, target: &Value, max: usize, now: u64) -> Option<String> {
        let text = if let Some(i) = target.as_u64().filter(|_| target.is_number()) {
            self.texts().get(i as usize).cloned()
        } else if let Some(id) = target.as_str() {
            self.entries
                .iter()
                .find(|e| e.id == id)
                .map(|e| e.text.clone())
        } else {
            None
        }?;
        self.last = text.clone();
        self.entries.retain(|e| e.text != text);
        self.entries.insert(
            0,
            Entry {
                id: format!("{now}-copy"),
                text: text.clone(),
                pinned: false,
                at: now,
            },
        );
        self.trim(max);
        Some(text)
    }

    pub fn pin(&mut self, id: &str, max: usize, now: u64) -> bool {
        match self.entries.iter_mut().find(|e| e.id == id) {
            Some(e) => {
                e.pinned = !e.pinned;
                e.at = now;
                self.trim(max);
                true
            }
            None => false,
        }
    }

    pub fn delete(&mut self, id: &str) {
        self.entries.retain(|e| e.id != id);
    }

    pub fn clear(&mut self) {
        self.entries.retain(|e| e.pinned);
    }
}

struct Shared {
    host: SharedHost,
    store: Arc<Store>,
    history: Mutex<History>,
}

impl Shared {
    fn settings(&self) -> (bool, usize) {
        settings(&self.store.get("settings"))
    }
    fn broadcast(&self) {
        self.host.emit_all("clipboard:updated", vec![]);
    }
}

#[derive(Clone)]
pub struct Handle(Arc<Shared>);

impl Handle {
    /// `WM_CLIPBOARDUPDATE`.
    pub fn on_update(&self) {
        let s = &self.0;
        let (enabled, max) = s.settings();
        if !enabled {
            return;
        }
        let Some(text) = read_for_history() else {
            return;
        };
        if s.history
            .lock()
            .observe(&text, max, super::winutil::now_ms())
        {
            s.broadcast();
        }
    }
}

pub fn register(r: &mut Router, host: SharedHost, store: Arc<Store>) -> Handle {
    let shared = Arc::new(Shared {
        host,
        store,
        history: Mutex::new(History {
            entries: vec![],
            last: read_text(),
        }),
    });

    let s = shared.clone();
    r.handle_sync("clipboard:list", move |_c, _a| {
        Ok(Value::Array(
            s.history.lock().entries.iter().map(Entry::json).collect(),
        ))
    });
    let s = shared.clone();
    r.handle_sync("clipboard:get", move |_c, _a| {
        Ok(json!(s.history.lock().texts()))
    });
    let s = shared.clone();
    r.handle_sync("clipboard:copy", move |_c, a| {
        let (_, max) = s.settings();
        let target = a.first().cloned().unwrap_or(Value::Null);
        let text = {
            let mut h = s.history.lock();

            h.copy(&target, max, super::winutil::now_ms())
        };
        if let Some(text) = text {
            let _ = write_text(&text);
            s.broadcast();
        }
        Ok(Value::Null)
    });
    let s = shared.clone();
    r.handle_sync("clipboard:pin", move |_c, a| {
        let (_, max) = s.settings();
        if let Some(id) = a.first().and_then(Value::as_str) {
            if s.history.lock().pin(id, max, super::winutil::now_ms()) {
                s.broadcast();
            }
        }
        Ok(Value::Null)
    });
    let s = shared.clone();
    r.handle_sync("clipboard:delete", move |_c, a| {
        if let Some(id) = a.first().and_then(Value::as_str) {
            s.history.lock().delete(id);
            s.broadcast();
        }
        Ok(Value::Null)
    });
    let s = shared.clone();
    r.handle_sync("clipboard:clear", move |_c, _a| {
        s.history.lock().clear();
        s.broadcast();
        Ok(Value::Null)
    });
    Handle(shared)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(h: &History) -> Vec<&str> {
        h.entries.iter().map(|e| e.text.as_str()).collect()
    }

    #[test]
    fn text_stops_at_the_terminator_or_the_end() {
        let u = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        assert_eq!(text_in(&u("abc\0junk")), "abc");
        assert_eq!(text_in(&u("abc")), "abc"); // malformed: no terminator
        assert_eq!(text_in(&[]), "");
    }

    #[test]
    fn excluded_text_is_not_kept() {
        assert!(may_keep(false, None));
        assert!(may_keep(false, Some(1)));
        assert!(!may_keep(false, Some(0)));
        assert!(!may_keep(true, None));
        assert!(!may_keep(true, Some(1)));
    }

    #[test]
    fn settings_defaults_and_clamp() {
        assert_eq!(settings(&json!({})), (true, 15));
        assert_eq!(
            settings(&json!({"clipboardHistoryEnabled": false, "clipboardHistoryMax": 2})),
            (false, 5)
        );
        assert_eq!(settings(&json!({"clipboardHistoryMax": 99.4})), (true, 50));
    }

    #[test]
    fn observe_dedupes_ignores_blank_long_and_repeat() {
        let mut h = History::default();
        assert!(h.observe("a", 15, 1));
        assert!(!h.observe("a", 15, 2)); // same as last
        assert!(h.observe("b", 15, 3));
        assert!(h.observe("a", 15, 4)); // moves to the top, no duplicate
        assert_eq!(texts(&h), vec!["a", "b"]);
        assert!(!h.observe("   ", 15, 5));
        assert!(!h.observe(&"x".repeat(5001), 15, 6));
        assert_eq!(h.entries.len(), 2);
        assert!(h.entries[0].id.starts_with("4-"));
    }

    #[test]
    fn trim_keeps_pinned_and_orders() {
        let mut h = History::default();
        for i in 0..8 {
            h.observe(&format!("t{i}"), 5, 10 + i);
        }
        assert_eq!(h.entries.len(), 5);
        let id = h.entries[4].id.clone(); // t3
        assert!(h.pin(&id, 5, 100));
        assert_eq!(h.entries[0].text, "t3");
        assert!(h.entries[0].pinned);
        h.observe("new", 5, 200);
        assert_eq!(h.entries.len(), 5);
        assert_eq!(texts(&h)[0], "t3");
        h.clear();
        assert_eq!(texts(&h), vec!["t3"]);
        let id = h.entries[0].id.clone();
        h.delete(&id);
        assert!(h.entries.is_empty());
    }

    #[test]
    fn copy_by_index_and_id() {
        let mut h = History::default();
        h.observe("one", 15, 1);
        h.observe("two", 15, 2);
        assert_eq!(h.copy(&json!(1), 15, 5).as_deref(), Some("one"));
        assert_eq!(texts(&h), vec!["one", "two"]);
        assert_eq!(h.last, "one");
        assert_eq!(h.entries[0].id, "5-copy");
        let id = h.entries[1].id.clone();
        assert_eq!(h.copy(&json!(id), 15, 6).as_deref(), Some("two"));
        assert_eq!(h.copy(&json!(9), 15, 7), None);
        assert_eq!(h.copy(&Value::Null, 15, 7), None);
    }
}
