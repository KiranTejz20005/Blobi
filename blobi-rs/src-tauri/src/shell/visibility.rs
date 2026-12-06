//! Port of `main/notchVisibility.ts`: show or hide every notch, remembered in settings.notchHidden.
use tauri::Manager;
use super::{display, sh, tray, win};
use blobi_core::Value;
use std::sync::atomic::Ordering;

pub fn is_hidden() -> bool {
    sh().hidden.load(Ordering::SeqCst)
}

fn broadcast(visible: bool) {
    for (_, label) in display::notches() {
        sh().host.emit_to(&label, "notch:visibility", vec![Value::Bool(visible)]);
    }
}

pub fn apply() {
    let hidden = is_hidden();
    for (_, label) in display::notches() {
        let Some(w) = sh().app.get_webview_window(&label) else { continue };
        if hidden {
            let _ = w.hide();
        } else {
            // Shown without taking the foreground from what the user is typing in.
            win::show_inactive(&w);
            if let Some(h) = win::hwnd(&w) {
                win::assert_topmost(h);
            }
        }
    }
    super::native::on_visibility_changed();
    tray::update_menu();
}

pub fn set_hidden(value: bool) {
    let s = sh();
    s.hidden.store(value, Ordering::SeqCst);
    // Persisted without a store:changed broadcast, as the Electron build did.
    let mut settings = super::current_settings();
    settings.insert("notchHidden".into(), Value::Bool(value));
    s.store.set("settings", Value::Object(settings));
    apply();
    broadcast(!value);
}

/// Toggles whether notch windows are shown; returns hidden after the toggle.
pub fn toggle_hidden() -> bool {
    set_hidden(!is_hidden());
    is_hidden()
}
