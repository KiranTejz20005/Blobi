use blobi_core::Host;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

pub struct AppHost {
    app: AppHandle,
}

impl AppHost {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl Host for AppHost {
    fn emit_all(&self, channel: &str, args: Vec<Value>) {
        let _ = self.app.emit(channel, args);
    }
    fn emit_to(&self, window: &str, channel: &str, args: Vec<Value>) {
        let _ = self.app.emit_to(window, channel, args);
    }
    fn emit_except(&self, window: &str, channel: &str, args: Vec<Value>) {
        for label in self.windows() {
            if label != window {
                let _ = self.app.emit_to(label.as_str(), channel, args.clone());
            }
        }
    }
    fn windows(&self) -> Vec<String> {
        self.app.webview_windows().keys().cloned().collect()
    }
}
