//! Port of `main/tray.ts`.
use super::{settings_window, visibility};
use parking_lot::Mutex;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::AppHandle;

static TRAY: Mutex<Option<TrayIcon>> = Mutex::new(None);

fn menu(app: &AppHandle, hidden: bool) -> tauri::Result<Menu<tauri::Wry>> {
    let toggle = MenuItem::with_id(app, "toggle", if hidden { "Show notch" } else { "Hide notch" }, true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings\u{2026}", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Blobi", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    Menu::with_items(app, &[&toggle, &sep, &settings, &sep2, &quit])
}

fn tooltip(hidden: bool) -> &'static str {
    if hidden {
        "Blobi \u{2014} notch hidden"
    } else {
        "Blobi \u{2014} notch visible"
    }
}

pub fn update_menu() {
    let guard = TRAY.lock();
    let Some(tray) = guard.as_ref() else { return };
    let hidden = visibility::is_hidden();
    let _ = tray.set_tooltip(Some(tooltip(hidden)));
    if let Ok(m) = menu(&super::sh().app, hidden) {
        let _ = tray.set_menu(Some(m));
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    if TRAY.lock().is_some() {
        return Ok(());
    }
    let hidden = visibility::is_hidden();
    let icon = Image::from_bytes(include_bytes!("../../icons/icon.png"))?;
    let tray = TrayIconBuilder::with_id("blobi")
        .icon(icon)
        .tooltip(tooltip(hidden))
        .menu(&menu(app, hidden)?)
        // Windows shows the menu on right click only, as Electron's Tray did.
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "toggle" => {
                visibility::toggle_hidden();
            }
            "settings" => {
                let _ = settings_window::open(app);
            }
            "quit" => super::app_ipc::quit(),
            _ => {}
        })
        .on_tray_icon_event(|_tray, event| {
            if let TrayIconEvent::DoubleClick { .. } = event {
                visibility::toggle_hidden();
            }
        })
        .build(app)?;
    *TRAY.lock() = Some(tray);
    Ok(())
}

pub fn destroy() {
    *TRAY.lock() = None;
}
