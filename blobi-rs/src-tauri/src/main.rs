#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod host;
mod ipc;
mod shell;
mod wiring;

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

/// WebView2 runs one browser for every window, so these must be set once, before the first window.
/// Software compositing instead of a GPU process (about 100 MB less; the notch is a small
/// transparent page, so the CPU cost is a few percent only while it animates), and the network and
/// audio helpers run inside the browser process instead of as separate processes.
const WEBVIEW_ARGS: &str = "--disable-gpu --enable-features=NetworkServiceInProcess2 \
--disable-features=AudioServiceOutOfProcess,Translate,msSmartScreenProtection,OptimizationHints,MediaRouter \
--renderer-process-limit=1 --disable-background-networking --disable-component-update --disable-sync --no-pings \
--disable-breakpad --disable-client-side-phishing-detection --disable-default-apps --disable-domain-reliability";

/// Tauri's default runtime starts one worker per core (16 threads on a big desktop) for what is a
/// handful of timers and small requests. Two workers and a small bounded blocking pool are plenty,
/// and every thread not started is its stack and allocator arena not paid for.
fn limit_async_runtime() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(8)
        .thread_stack_size(1024 * 1024)
        .thread_name("blobi-async")
        .enable_all()
        .build();
    if let Ok(rt) = rt {
        tauri::async_runtime::set(rt.handle().clone());
        // Lives until the process ends.
        std::mem::forget(rt);
    }
}

fn main() {
    // A value the user set (for example to turn the GPU back on) wins.
    if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
        std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", WEBVIEW_ARGS);
    }
    limit_async_runtime();
    tauri::Builder::default()
        // A second launch only brings the notches back (main.ts 'second-instance').
        .plugin(tauri_plugin_single_instance::init(|_app, _args, _cwd| shell::visibility::apply()))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![ipc::ipc, ipc::ipc_send])
        .setup(|app| {
            unsafe {
                let _ = windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(windows::core::w!("com.devezio.desknotch"));
            }
            let host: SharedHost = Arc::new(host::AppHost::new(app.handle().clone()));
            let store = Arc::new(Store::open(host.as_ref()));
            shell::init(app.handle().clone(), host.clone(), store.clone());
            let router = build_router(host.clone(), store.clone());
            app.manage(ipc::IpcState { router: Arc::new(router) });
            app.manage(store);
            // The servers need a tokio runtime; Tauri's async runtime provides it.
            tauri::async_runtime::block_on(async { wiring::start() });
            shell::start(app.handle(), host)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Blobi")
        .run(|app, event| match event {
            // Sleeping the notch closes every window; only an explicit exit(code) ends the app.
            tauri::RunEvent::ExitRequested { api, code, .. } => {
                if code.is_none() {
                    api.prevent_exit();
                }
            }
            // Whatever way the app ends (quit, updater restart, session end), settings reach the disk.
            tauri::RunEvent::Exit => {
                if let Some(store) = app.try_state::<Arc<Store>>() {
                    store.flush();
                }
            }
            _ => {}
        });
}
