use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;

/// The shell, as services see it. Implemented by `blobi-shell`.
pub trait Host: Send + Sync + 'static {
    /// `webContents.send` to every window.
    fn emit_all(&self, channel: &str, args: Vec<Value>);
    /// ...to one window (by label).
    fn emit_to(&self, window: &str, channel: &str, args: Vec<Value>);
    /// ...to every window except `window` (used by `store:changed`).
    fn emit_except(&self, window: &str, channel: &str, args: Vec<Value>);
    /// Labels of the open windows.
    fn windows(&self) -> Vec<String>;
    /// `%APPDATA%\Blobi` (same folder the Electron build used).
    fn user_data_dir(&self) -> PathBuf {
        crate::paths::user_data_dir()
    }
}

pub type SharedHost = Arc<dyn Host>;
