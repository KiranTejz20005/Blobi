//! Port of `main/ipc/settings.ts`, `main/ipc/photo.ts` and the glass channels of `main/ipc/system.ts`.
use tauri::Manager;
use super::{sh, win};
use base64::Engine;
use blobi_core::{arg, json, Router, Value};
use tauri_plugin_dialog::DialogExt;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
use winreg::RegKey;

/// The Electron build's Run value name (its AppUserModelId), so an upgrade keeps the user's choice.
const RUN_NAME: &str = "com.devezio.desknotch";
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const APPROVED_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";

pub fn run_value(exe: &str) -> String {
    format!("\"{exe}\"")
}

/// StartupApproved's first byte: even (02, 06) is enabled, odd (03, 07) is disabled in Task Manager.
pub fn approved_enabled(first_byte: Option<u8>) -> bool {
    first_byte.map(|b| b & 1 == 0).unwrap_or(true)
}

fn start_on_boot_enabled() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let present = hkcu.open_subkey_with_flags(RUN_KEY, KEY_READ).and_then(|k| k.get_value::<String, _>(RUN_NAME)).is_ok();
    if !present {
        return false;
    }
    let first = hkcu
        .open_subkey_with_flags(APPROVED_KEY, KEY_READ)
        .and_then(|k| k.get_raw_value(RUN_NAME))
        .ok()
        .and_then(|v| v.bytes.first().copied());
    approved_enabled(first)
}

fn set_start_on_boot(enabled: bool) {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok((run, _)) = hkcu.create_subkey_with_flags(RUN_KEY, KEY_READ | KEY_WRITE) else { return };
    if enabled {
        if let Ok(exe) = std::env::current_exe() {
            let _ = run.set_value(RUN_NAME, &run_value(&exe.to_string_lossy()));
        }
        // Clear a "disabled" mark left by Task Manager so the choice takes effect.
        if let Ok(approved) = hkcu.open_subkey_with_flags(APPROVED_KEY, KEY_WRITE) {
            let _ = approved.delete_value(RUN_NAME);
        }
    } else {
        let _ = run.delete_value(RUN_NAME);
    }
}

pub fn data_url(extension: &str, bytes: &[u8]) -> String {
    let ext = extension.to_lowercase();
    let mime = if ext == "jpg" { "jpeg" } else { ext.as_str() };
    format!("data:image/{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// Closes Blobi until the user opens it again.
pub fn quit() {
    super::stop();
    sh().app.exit(0);
}

/// Leaves the notch out of screenshots and screen sharing (WDA_EXCLUDEFROMCAPTURE): always under
/// Glass, which needs to capture what is behind it, and whenever the Hide in screenshots setting
/// is on. Called when either changes and when a notch window is made.
pub fn apply_content_protection() {
    let s = sh();
    let hide = super::current_settings().get("hideInScreenshots") == Some(&Value::Bool(true));
    let glass = s.glass_on.lock().clone();
    for (label, w) in s.app.webview_windows() {
        if let Some(h) = win::hwnd(&w) {
            win::set_capture_excluded(h, hide || glass.contains(&label));
        }
    }
}

pub fn register(r: &mut Router) {
    // A dev run is a dev server plus an unpackaged exe: registered at login it would launch
    // without its server. So only the installed app registers, and a dev run clears any entry an
    // earlier dev run left behind.
    if tauri::is_dev() {
        set_start_on_boot(false);
    }

    r.handle_sync("app:is-store", |_c, _a| Ok(json!(win::is_store_package())));
    // A fixed address, not one from the page: the renderer can only open these.
    r.handle_sync("app:open-repo", |_c, _a| {
        win::open_external("https://github.com/KiranTejz20005/NotchForYou");
        Ok(Value::Null)
    });
    r.handle_sync("app:open-support", |_c, _a| {
        win::open_external("https://github.com/sponsors/KiranTejz20005");
        Ok(Value::Null)
    });
    // The Store build's switch: Windows' own Startup apps page, where its task is.
    r.handle_sync("settings:open-startup", |_c, _a| {
        win::open_external("ms-settings:startupapps");
        Ok(Value::Null)
    });
    r.handle_sync("settings:start-on-boot", |_c, a| {
        if tauri::is_dev() || win::is_store_package() {
            return Ok(json!(false));
        }
        if let Some(Value::Bool(enabled)) = a.first() {
            set_start_on_boot(*enabled);
        }
        Ok(json!(start_on_boot_enabled()))
    });
    r.handle_sync("app:quit", |_c, _a| {
        quit();
        Ok(Value::Null)
    });
    super::shortcut::register(r);

    // Save and load a layout file: the settings as JSON, through the system's own file dialogs.
    r.handle("settings:export", |_c, a| async move {
        let Some(text) = arg::<String>(&a, 0) else { return Ok(json!(false)) };
        let picked = sh()
            .app
            .dialog()
            .file()
            .set_title("Export layout")
            .set_file_name("Blobi layout.json")
            .add_filter("Layout", &["json"])
            .blocking_save_file();
        let Some(path) = picked.and_then(|p| p.into_path().ok()) else { return Ok(json!(false)) };
        std::fs::write(path, text).map_err(|e| e.to_string())?;
        Ok(json!(true))
    });
    r.handle("settings:import", |_c, _a| async move {
        let picked = sh().app.dialog().file().set_title("Import layout").add_filter("Layout", &["json"]).blocking_pick_file();
        let Some(path) = picked.and_then(|p| p.into_path().ok()) else { return Ok(Value::Null) };
        let parsed = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
        Ok(match parsed {
            Some(v @ Value::Object(_)) => v,
            _ => Value::Null,
        })
    });

    // Opens a picker and returns the chosen image as a data URL, or null if dismissed. Reading
    // happens here because the renderer has no filesystem access.
    r.handle("photo:pick", |_c, _a| async move {
        let picked = sh().app.dialog().file().add_filter("Images", &["png", "jpg", "jpeg", "gif", "webp"]).blocking_pick_file();
        let Some(path) = picked.and_then(|p| p.into_path().ok()) else { return Ok(Value::Null) };
        let ext = path.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
        match std::fs::read(&path) {
            Ok(bytes) => {
                let url = data_url(&ext, &bytes);
                sh().store.set("photo", json!(url));
                sh().host.emit_all("store:changed", vec![json!("photo"), json!(url)]);
                Ok(json!(url))
            }
            Err(e) => {
                eprintln!("[photo] could not read image: {e}");
                Ok(Value::Null)
            }
        }
    });

    // Glass: the notch shows a live, blurred view of what is behind it. Windows is asked to leave
    // this window out of screen capture, so capturing the screen returns what is underneath the
    // notch rather than the notch itself.
    r.handle_sync("glass:protect", |c, a| {
        {
            let mut glass = sh().glass_on.lock();
            if arg::<bool>(&a, 0) == Some(true) {
                glass.insert(c.window);
            } else {
                glass.remove(&c.window);
            }
        }
        apply_content_protection();
        Ok(Value::Null)
    });
    // Electron hands the renderer a desktopCapturer source id for getUserMedia; WebView2 has no
    // such constraint, so there is no source and Backdrop falls back to its non-live look.
    r.handle_sync("glass:source", |_c, _a| Ok(Value::Null));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_value_is_the_quoted_path() {
        assert_eq!(run_value("C:\\Apps\\Blobi\\Blobi.exe"), "\"C:\\Apps\\Blobi\\Blobi.exe\"");
    }

    #[test]
    fn startup_approved_parity_bit() {
        assert!(approved_enabled(Some(0x02)));
        assert!(approved_enabled(Some(0x06)));
        assert!(!approved_enabled(Some(0x03)));
        assert!(!approved_enabled(Some(0x07)));
        assert!(approved_enabled(None));
    }

    #[test]
    fn photo_data_url_maps_jpg_to_jpeg() {
        assert_eq!(data_url("JPG", b"hi"), "data:image/jpeg;base64,aGk=");
        assert_eq!(data_url("png", b"hi"), "data:image/png;base64,aGk=");
    }
}
