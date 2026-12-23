//! File dialogs and warnings. Each runs on a thread of its own: a dialog needs a COM apartment no
//! pool thread is sure to have, and stays open as long as the user likes.
use std::path::PathBuf;

/// `None` when the thread could not start.
async fn on_own_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let spawned = std::thread::Builder::new()
        .name("blobi-dialog".into())
        .spawn(move || {
            let _ = tx.send(f());
        });
    spawned.ok()?;
    rx.await.ok()
}

pub async fn open_file(title: &str, kind: &str, extensions: &[&str]) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new().add_filter(kind, extensions);
    if !title.is_empty() {
        dialog = dialog.set_title(title);
    }
    on_own_thread(move || dialog.pick_file()).await.flatten()
}

pub async fn save_file(title: &str, name: &str, kind: &str, extension: &str) -> Option<PathBuf> {
    let dialog = rfd::FileDialog::new()
        .set_title(title)
        .set_file_name(name)
        .add_filter(kind, &[extension]);
    on_own_thread(move || dialog.save_file()).await.flatten()
}

/// Blocks the calling thread; the phone service calls it from one meant for that.
pub fn pick_files(title: &str) -> Vec<PathBuf> {
    let dialog = rfd::FileDialog::new().set_title(title);
    let picked = std::thread::spawn(move || dialog.pick_files()).join();
    picked.ok().flatten().unwrap_or_default()
}

pub fn warn(title: &str, message: &str) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title(title)
        .set_description(message)
        .show();
}
