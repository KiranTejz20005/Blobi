#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod host;
mod ipc;
mod shell;

use blobi_core::{Router, SharedHost, Store};
use std::sync::Arc;
use tauri::Manager;

fn build_router(host: SharedHost, store: Arc<Store>) -> Router {
    let mut r = Router::new();
    // Core channels (store:*, window/shell side effects) live in this crate.
    ipc::register_core(&mut r, host.clone(), store.clone());
    shell::register(&mut r, host.clone(), store.clone());
    // One call per workstream crate.
    blobi_win::register(&mut r, host.clone(), store.clone());
    blobi_net::register(&mut r, host.clone(), store.clone());
    blobi_services::register(&mut r, host, store);
    r
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![ipc::ipc, ipc::ipc_send])
        .setup(|app| {
            let host: SharedHost = Arc::new(host::AppHost::new(app.handle().clone()));
            let store = Arc::new(Store::open(host.as_ref()));
            let router = build_router(host.clone(), store.clone());
            app.manage(ipc::IpcState { router: Arc::new(router) });
            app.manage(store);
            shell::start(app.handle(), host)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Blobi");
}
