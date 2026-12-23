//! Desk / data services: screen time, apps, files, clipboard history, Flow and
//! screenshots. Every channel name and payload matches the Electron IPC
//! (`main/ipc/{screentime,apps,files,clipboard,flow,screenshots}.ts`).
//!
//! Event driven: no polling except the 5 s screen-time sample (a thread asleep
//! between ticks); clipboard, hotkey, lock and suspend arrive as window
//! messages on one hidden window; screenshots through `notify`.
use blobi_core::{Router, SharedHost, Store};
use std::sync::Arc;

pub mod apps;
pub mod clipboard;
pub mod files;
pub mod flow;
pub mod msgwin;
pub mod screenshots;
pub mod screentime;
pub mod screentime_store;
pub mod shellimg;
pub mod speech;
pub mod winutil;

pub fn register(r: &mut Router, host: SharedHost, store: Arc<Store>) {
    apps::register(r, host.clone(), store.clone());
    files::register(r, host.clone(), store.clone());
    // Clipboard, Flow and screen time share one hidden message window.
    let clip = clipboard::register(r, host.clone(), store.clone());
    let flow = flow::register(r, host.clone(), store.clone());
    let st = screentime::register(r, host.clone(), store.clone());
    msgwin::start(msgwin::Hooks {
        clipboard: Box::new(move || clip.on_update()),
        hotkey: Box::new(move || flow.on_hotkey()),
        away: Box::new(move || st.save()),
    });
    screenshots::register(r, host, store);
}
