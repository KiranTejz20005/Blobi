//! Port of `main/shortcut.ts`: Ctrl+Alt+Space toggles the notch and Ctrl+Alt+H Control Center on
//! the display under the cursor; Ctrl+Alt+B hides or shows every notch.
use tauri::Manager;
use super::{current_settings, display, sh, visibility, win};
use blobi_core::{json, Router, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

const NOTCH_ACCEL: &str = "Control+Alt+Space";
const HUD_ACCEL: &str = "Control+Alt+H";
const HIDE_ACCEL: &str = "Control+Alt+B";

static NOTCH: AtomicBool = AtomicBool::new(false);
static HUD: AtomicBool = AtomicBool::new(false);
static HIDE: AtomicBool = AtomicBool::new(false);

/// The notch on the display under the cursor, else the first one: `(label, hwnd)`.
fn window_at_cursor() -> Option<String> {
    let notches = display::notches();
    let here = win::cursor_pos().and_then(|(x, y)| {
        display::monitors().into_iter().find(|m| x >= m.pos.0 && x < m.pos.0 + m.size.0 as i32 && y >= m.pos.1 && y < m.pos.1 + m.size.1 as i32).map(|m| m.id)
    });
    notches
        .iter()
        .find(|(id, _)| Some(id) == here.as_ref())
        .or_else(|| notches.first())
        .map(|(_, label)| label.clone())
}

fn send_if_visible(channel: &str) {
    if super::native::asleep() {
        // The notch is a native pill right now: start it, and send once its page is up.
        super::native::wake();
        let channel = channel.to_string();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(1800));
            send_if_visible(&channel);
        });
        return;
    }
    let Some(label) = window_at_cursor() else { return };
    let visible = sh().app.get_webview_window(&label).and_then(|w| win::hwnd(&w)).is_some_and(win::is_visible);
    if visible {
        sh().host.emit_to(&label, channel, vec![]);
    }
}

fn set(accel: &str, want: bool, flag: &AtomicBool, action: fn()) {
    if want == flag.load(Ordering::SeqCst) {
        return;
    }
    let gs = sh().app.global_shortcut();
    let Ok(shortcut) = accel.parse::<Shortcut>() else { return };
    if want {
        // Registration fails when another app already holds the keys.
        let ok = gs
            .on_shortcut(shortcut, move |_app, _sc, event| {
                if event.state == ShortcutState::Pressed {
                    action();
                }
            })
            .is_ok();
        flag.store(ok, Ordering::SeqCst);
    } else {
        let _ = gs.unregister(shortcut);
        flag.store(false, Ordering::SeqCst);
    }
}

/// Follows settings; called at start and whenever settings are saved.
pub fn apply() {
    let s = current_settings();
    let on = |k: &str| s.get(k) != Some(&Value::Bool(false));
    set(NOTCH_ACCEL, on("keyboardShortcut"), &NOTCH, || send_if_visible("notch:toggle"));
    set(HUD_ACCEL, on("controlCenterShortcut"), &HUD, || send_if_visible("notch:control-center-toggle"));
    set(HIDE_ACCEL, on("notchHideShortcut"), &HIDE, || {
        visibility::toggle_hidden();
    });
}

/// For Settings: `active` is false when another app already holds the keys.
pub fn state() -> Value {
    json!({
        "label": "Ctrl + Alt + Space",
        "active": NOTCH.load(Ordering::SeqCst),
        "controlCenterLabel": "Ctrl + Alt + H",
        "controlCenterActive": HUD.load(Ordering::SeqCst),
        "hideNotchLabel": "Ctrl + Alt + B",
        "hideNotchActive": HIDE.load(Ordering::SeqCst),
    })
}

pub fn stop() {
    let _ = sh().app.global_shortcut().unregister_all();
    NOTCH.store(false, Ordering::SeqCst);
    HUD.store(false, Ordering::SeqCst);
    HIDE.store(false, Ordering::SeqCst);
}

pub fn register(r: &mut Router) {
    r.handle_sync("shortcut:state", |_c, _a| Ok(state()));
}
