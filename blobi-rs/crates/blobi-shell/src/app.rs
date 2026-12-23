//! The store, app, settings, photo and Glass channels (ipc/store.ts, ipc/settings.ts, ipc/photo.ts,
//! settingsWindow.ts, the glass half of ipc/system.ts).
use crate::core::Core;
use crate::events::ShellEvent;
use crate::{autostart, dialogs, display, foreground, hotkeys, notch, util, window};
use base64::Engine;
use blobi_core::{arg, json, Router, Value};
use std::sync::Arc;

const SETTINGS: &str = "settings";

/// Applies the settings to everything outside the windows. UI thread only.
pub fn apply_settings(core: &Arc<Core>) {
    display::sync(core);
    foreground::configure(core);
    apply_capture(core);
    if let Some(hwnd) = window::hwnd(core) {
        hotkeys::apply(core, hwnd);
    }
    autostart::follow_settings(core);
}

/// "Hide in screenshots" covers every window; Glass covers only its own notch, which has to be left
/// out of what it captures from behind itself.
fn apply_capture(core: &Core) {
    let hide = hides_from_capture(core);
    {
        let mut last = core.capture.lock();
        if last.replace(hide) == Some(hide) {
            return;
        }
        core.out.push(ShellEvent::CaptureExcluded(hide));
        if !hide {
            for window in core.glass.lock().iter() {
                let window = window.clone();
                core.out.push(ShellEvent::WindowCaptureExcluded {
                    window,
                    excluded: true,
                });
            }
        }
    }
    core.out.flush();
}

fn hides_from_capture(core: &Core) -> bool {
    core.settings().get("hideInScreenshots") == Some(&Value::Bool(true))
}

/// Whether a window made now has to be left out of screenshots.
pub fn capture_excluded(core: &Core, window: &str) -> bool {
    hides_from_capture(core) || core.glass.lock().contains(window)
}

pub fn open_settings(core: &Core, section: Option<String>) {
    core.open.lock().insert(SETTINGS.into());
    core.out.send(ShellEvent::OpenSettings { section });
}

/// Blobi was started a second time: show the notch, even one the user had hidden.
pub fn show(core: &Arc<Core>) {
    if notch::is_hidden(core) {
        notch::set_hidden(core, false);
    }
}

fn data_url(extension: &str, bytes: &[u8]) -> String {
    let extension = extension.to_lowercase();
    let mime = if extension == "jpg" {
        "jpeg"
    } else {
        &extension
    };
    let data = base64::engine::general_purpose::STANDARD.encode(bytes);
    format!("data:image/{mime};base64,{data}")
}

/// Saves `value` and tells every window but the caller. A window that took an announced value saves
/// it straight back; stopping at an equal one is what keeps that from going round forever.
fn store_set(core: &Core, caller: &str, key: String, value: Value) {
    if !core.store.set(&key, value) {
        return;
    }
    // Read back: the store keeps its own `notchHidden` and the like over a window's older copy, and
    // leaves the GitHub token out.
    let value = core.store.get(&key);
    let is_settings = key == SETTINGS;
    core.out.send(ShellEvent::Emit {
        window: None,
        except: Some(caller.into()),
        channel: "store:changed".into(),
        args: vec![json!(key), value],
    });
    if is_settings {
        core.on_ui(apply_settings);
    }
}

pub fn register(r: &mut Router, core: &Arc<Core>) {
    let c = core.clone();
    r.handle_sync("store:get", move |_c, a| {
        let key: String = arg(&a, 0).ok_or("store:get needs a key")?;
        Ok(c.store.get(&key))
    });
    let c = core.clone();
    r.handle_sync("store:set", move |caller, a| {
        let key: String = arg(&a, 0).ok_or("store:set needs a key")?;
        store_set(
            &c,
            &caller.window,
            key,
            a.get(1).cloned().unwrap_or(Value::Null),
        );
        Ok(json!(true))
    });

    let c = core.clone();
    r.handle_sync("app:is-store", move |_c, _a| Ok(json!(c.store_build)));
    // Fixed addresses: the UI can open these and nothing else.
    for (channel, address) in [
        (
            "app:open-repo",
            "https://github.com/KiranTejz20005/NotchForYou",
        ),
        (
            "app:open-support",
            "https://github.com/sponsors/KiranTejz20005",
        ),
        ("settings:open-startup", "ms-settings:startupapps"),
    ] {
        r.handle_sync(channel, move |_c, _a| {
            util::open(address, "").map(|()| Value::Null)
        });
    }
    let c = core.clone();
    r.handle_sync("app:quit", move |_c, _a| {
        c.out.send(ShellEvent::Quit);
        Ok(Value::Null)
    });

    let c = core.clone();
    r.handle_sync("settings:open", move |_c, a| {
        open_settings(&c, arg(&a, 0));
        Ok(json!(true))
    });
    let c = core.clone();
    r.handle_sync("settings:close", move |_c, _a| {
        if c.open.lock().remove(SETTINGS) {
            c.out.send(ShellEvent::CloseSettings);
        }
        Ok(json!(true))
    });
    let c = core.clone();
    r.handle_sync("settings:start-on-boot", move |_c, a| {
        autostart::set(&c, a.first().and_then(Value::as_bool)).map(Value::Bool)
    });
    r.handle("settings:export", |_c, a| async move {
        let Some(Value::String(text)) = a.first() else {
            return Ok(json!(false));
        };
        let picked = dialogs::save_file("Export layout", "Blobi layout.json", "Layout", "json");
        let Some(path) = picked.await else {
            return Ok(json!(false));
        };
        std::fs::write(path, text).map_err(|e| e.to_string())?;
        Ok(json!(true))
    });
    r.handle("settings:import", |_c, _a| async move {
        let picked = dialogs::open_file("Import layout", "Layout", &["json"]).await;
        let text = picked.and_then(|path| std::fs::read_to_string(path).ok());
        let parsed = text.and_then(|t| serde_json::from_str::<Value>(&t).ok());
        Ok(parsed.filter(Value::is_object).unwrap_or(Value::Null))
    });

    let c = core.clone();
    r.handle("photo:pick", move |_c, _a| {
        let c = c.clone();
        async move {
            let kinds = ["png", "jpg", "jpeg", "gif", "webp"];
            let Some(path) = dialogs::open_file("", "Images", &kinds).await else {
                return Ok(Value::Null);
            };
            let bytes = match std::fs::read(&path) {
                Ok(bytes) => bytes,
                Err(e) => {
                    eprintln!("[photo] could not read image: {e}");
                    return Ok(Value::Null);
                }
            };
            let extension = path.extension().unwrap_or_default().to_string_lossy();
            let url = json!(data_url(&extension, &bytes));
            c.store.set("photo", url.clone());
            c.out
                .emit(None, "store:changed", vec![json!("photo"), url.clone()]);
            Ok(url)
        }
    });

    let c = core.clone();
    r.handle_sync("glass:protect", move |caller, a| {
        let on = a.first() == Some(&Value::Bool(true));
        let window = caller.window;
        let changed = {
            let mut glass = c.glass.lock();
            if on {
                glass.insert(window.clone())
            } else {
                glass.remove(&window)
            }
        };
        if changed {
            let excluded = on || hides_from_capture(&c);
            c.out
                .send(ShellEvent::WindowCaptureExcluded { window, excluded });
        }
        Ok(Value::Null)
    });
    r.handle_sync("glass:source", |_c, _a| {
        Err(
            "glass:source gave a web page something to stream. A native window captures its own \
             display (NotchPlace::bounds) with Windows.Graphics.Capture."
                .into(),
        )
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photo_data_urls() {
        assert_eq!(data_url("JPG", b"hi"), "data:image/jpeg;base64,aGk=");
        assert_eq!(data_url("png", b"hi"), "data:image/png;base64,aGk=");
    }
}
