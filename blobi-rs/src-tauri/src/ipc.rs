//! The two Tauri commands behind `window.bridge`, plus the core channels.
use blobi_core::{arg, Args, Caller, Router, SharedHost, Store};
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::WebviewWindow;

pub struct IpcState {
    pub router: Arc<Router>,
}

#[tauri::command]
pub async fn ipc(
    window: WebviewWindow,
    state: tauri::State<'_, IpcState>,
    channel: String,
    args: Args,
) -> Result<Value, String> {
    state.router.dispatch(&channel, Caller { window: window.label().to_string() }, args).await
}

/// `ipcRenderer.send`: no reply wanted; unknown channels are only logged.
#[tauri::command]
pub async fn ipc_send(window: WebviewWindow, state: tauri::State<'_, IpcState>, channel: String, args: Args) -> Result<(), String> {
    if let Err(e) = state.router.dispatch(&channel, Caller { window: window.label().to_string() }, args).await {
        eprintln!("[ipc] send {channel}: {e}");
    }
    Ok(())
}

pub fn register_core(r: &mut Router, host: SharedHost, store: Arc<Store>) {
    let s = store.clone();
    r.handle_sync("store:get", move |_c, a| {
        let key: String = arg(&a, 0).ok_or("store:get needs a key")?;
        Ok(s.get(&key))
    });
    // main/ipc/store.ts: persist, then tell every *other* window; settings changes
    // also re-apply the shell (display sync, fullscreen, shortcut, text scale,
    // content protection) via the "settings:changed" hook owned by the shell module.
    r.handle_sync("store:set", move |c, a| {
        let key: String = arg(&a, 0).ok_or("store:set needs a key")?;
        let value: Value = a.get(1).cloned().unwrap_or(Value::Null);
        if store.set(&key, value.clone()) {
            host.emit_except(&c.window, "store:changed", vec![json!(key), value]);
            if key == "settings" {
                crate::shell::on_settings_changed();
            }
        }
        Ok(json!(true))
    });
}
