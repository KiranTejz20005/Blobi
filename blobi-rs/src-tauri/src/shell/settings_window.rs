//! Port of `main/settingsWindow.ts`: created on demand and destroyed on close, so it costs
//! nothing (no WebView2 renderer) while Settings is not open.
use tauri::Manager;
use super::sh;
use blobi_core::{json, Router};
use tauri::webview::Color;
use tauri::{AppHandle, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const LABEL: &str = "settings";

pub fn open(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    if let Some(w) = app.get_webview_window(LABEL) {
        if w.is_minimized().unwrap_or(false) {
            let _ = w.unminimize();
        }
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(w);
    }
    // Native caption buttons stand in for Electron's titleBarOverlay (WebView2 has no overlay);
    // dark theme keeps them from standing out against #0c0c0e.
    let w = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("settings/".into()))
        .title("Blobi Settings")
        .inner_size(940.0, 700.0)
        .min_inner_size(760.0, 560.0)
        .center()
        .theme(Some(Theme::Dark))
        .background_color(Color(0x0c, 0x0c, 0x0e, 0xff))
        .on_navigation(|url| matches!(url.host_str(), Some("localhost") | Some("tauri.localhost") | Some("127.0.0.1")) || url.scheme() == "tauri")
        .build()?;
    let _ = w.set_focus();
    Ok(w)
}

pub fn is_open() -> bool {
    sh().app.get_webview_window(LABEL).is_some()
}

pub fn register(r: &mut Router) {
    r.handle_sync("settings:open", |_c, _a| {
        let _ = open(&sh().app);
        Ok(json!(true))
    });
    r.handle_sync("settings:close", |_c, _a| {
        if let Some(w) = sh().app.get_webview_window(LABEL) {
            let _ = w.close();
        }
        Ok(json!(true))
    });
}
