//! Global shortcuts (shortcut.ts): Ctrl+Alt+Space toggles the notch on
//! the display under the cursor; Ctrl+Alt+B hides or shows every notch.
use crate::core::Core;
use crate::{display, notch, util};
use blobi_core::{json, Router, Value};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
};

/// Setting, key and label; the position is the hotkey id and the index into `Core::hotkeys`.
/// Virtual keys: 0x20 is Space, letters are their ASCII codes.
const KEYS: [(&str, u32, &str); 2] = [
    ("keyboardShortcut", 0x20, "Ctrl + Alt + Space"),
    ("notchHideShortcut", b'B' as u32, "Ctrl + Alt + B"),
];

/// `(display id, label)` of the notch on the display under the cursor, else of the first one.
pub fn notch_at_cursor(core: &Core) -> Option<(String, String)> {
    let here = util::cursor()
        .and_then(|(x, y)| display::at_pixel(&core.displays.lock(), x, y).map(|d| d.id.clone()));
    let mut notches = core.notches();
    let at = notches
        .iter()
        .position(|(id, _)| Some(id) == here.as_ref())
        .unwrap_or(0);
    (!notches.is_empty()).then(|| notches.swap_remove(at))
}

/// Follows the settings. UI thread only: hotkeys belong to the thread of their window.
pub fn apply(core: &Arc<Core>, hwnd: HWND) {
    if core.sandbox {
        return;
    }
    let settings = core.settings();
    for (i, (setting, key, _)) in KEYS.iter().enumerate() {
        let want = settings.get(*setting) != Some(&Value::Bool(false));
        if want == core.hotkeys[i].load(Ordering::Relaxed) {
            continue;
        }
        // SAFETY: `hwnd` is this thread's own window. Registering fails when another app holds the keys.
        let active = unsafe {
            if want {
                let modifiers = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
                RegisterHotKey(Some(hwnd), i as i32, modifiers, *key).is_ok()
            } else {
                let _ = UnregisterHotKey(Some(hwnd), i as i32);
                false
            }
        };
        core.hotkeys[i].store(active, Ordering::Relaxed);
    }
}

pub fn stop(core: &Core, hwnd: HWND) {
    for (i, active) in core.hotkeys.iter().enumerate() {
        if active.swap(false, Ordering::Relaxed) {
            // SAFETY: registered for this window on this thread.
            unsafe {
                let _ = UnregisterHotKey(Some(hwnd), i as i32);
            }
        }
    }
}

pub fn on_hotkey(core: &Arc<Core>, id: usize) {
    if id != 0 {
        notch::toggle_hidden(core);
        return;
    }
    if let Some((id, label)) = notch_at_cursor(core) {
        if core.notch.lock().is_visible(&id) {
            core.out.emit(Some(&label), "notch:toggle", vec![]);
        }
    }
}

/// For Settings: `active` is false when another app already holds the keys.
fn state(core: &Core) -> Value {
    let active = |i: usize| core.hotkeys[i].load(Ordering::Relaxed);
    json!({
        "label": KEYS[0].2, "active": active(0),
        "hideNotchLabel": KEYS[1].2, "hideNotchActive": active(1),
    })
}

pub fn register(r: &mut Router, core: &Arc<Core>) {
    let core = core.clone();
    r.handle("shortcut:state", move |_c, _a| {
        let core = core.clone();
        async move {
            // Behind any settings change still waiting for the UI thread, so that what is asked
            // right after saving is already the new state.
            let (tx, rx) = tokio::sync::oneshot::channel();
            core.on_ui(move |_| {
                let _ = tx.send(());
            });
            let _ = tokio::time::timeout(Duration::from_secs(1), rx).await;
            Ok(state(&core))
        }
    });
}
