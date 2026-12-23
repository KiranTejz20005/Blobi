//! Port of `main/companionWindow.ts`: the floating desktop companions and their `companion:*`
//! channels. The data lives in `companion_store` (desktop-companions.json).
use tauri::Manager;
use super::companion_store::Companion;
use super::{sh, win};
use blobi_core::{arg, json, Args, Router, Value};
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};
use tauri::{LogicalSize, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

const COMPACT: (f64, f64) = (170.0, 190.0);
const EXPANDED: (f64, f64) = (340.0, 500.0);

fn label_of(id: &str) -> String {
    format!("companion-{id}")
}

fn window_of(id: &str) -> Option<WebviewWindow> {
    sh().app.get_webview_window(&label_of(id))
}

fn to_value<T: Serialize>(v: T) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

/// Where a companion with no usable position starts: near the bottom-right of the primary work area.
pub fn default_position(work_w: f64, work_h: f64, scale: f64) -> (f64, f64) {
    ((work_w - 200.0 * scale).round(), (work_h - 220.0 * scale).round())
}

/// Whether a window origin is on (or just above/left of) one of the displays `(x, y, w, h)`.
pub fn on_a_display(x: f64, y: f64, displays: &[(i32, i32, u32, u32)]) -> bool {
    displays.iter().any(|&(bx, by, bw, bh)| x >= bx as f64 - 50.0 && x <= (bx + bw as i32) as f64 && y >= by as f64 - 50.0 && y <= (by + bh as i32) as f64)
}

pub fn broadcast_update(id: &str, updated: Option<Companion>) {
    let item = updated.or_else(|| sh().companions.get(id));
    let v = to_value(item);
    sh().host.emit_all("companion:updated", vec![json!({ "id": id, "companion": v.clone() })]);
    sh().host.emit_all(&format!("companion:updated:{id}"), vec![v]);
}

pub fn open(id: &str, target: Option<(f64, f64)>) -> tauri::Result<WebviewWindow> {
    let s = sh();
    if let Some(w) = window_of(id) {
        if let Some((x, y)) = target {
            let _ = w.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
        }
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(w);
    }

    // Make sure the companion exists in the store.
    let companion = s.companions.get(id).or_else(|| {
        if id == "primary" {
            s.companions.all();
            s.companions.get("primary")
        } else {
            Some(s.companions.create(Some(id.to_string()), None, None, None, None))
        }
    });

    let mons = super::display::monitors();
    let primary = mons.iter().find(|m| m.primary).or(mons.first());
    let (work_w, work_h, scale) = primary.map(|m| (m.work.2 as f64, m.work.3 as f64, m.scale)).unwrap_or((1920.0, 1080.0, 1.0));
    let fallback = default_position(work_w, work_h, scale);

    let (mut x, mut y) = (companion.as_ref().map(|c| c.x).unwrap_or(fallback.0), companion.as_ref().map(|c| c.y).unwrap_or(fallback.1));
    if let Some((tx, ty)) = target {
        x = tx.round();
        y = ty.round();
    }
    let rects: Vec<_> = mons.iter().map(|m| (m.pos.0, m.pos.1, m.size.0, m.size.1)).collect();
    if !on_a_display(x, y, &rects) {
        (x, y) = fallback;
    }

    s.companions.update_position(id, x, y);
    s.companions.set_docked(id, false);

    let query = format!("desktop-companion/?id={}", urlencode(id));
    let owned = id.to_string();
    let w = WebviewWindowBuilder::new(&s.app, label_of(id), WebviewUrl::App(query.into()))
        .title("Blobi Companion")
        .inner_size(COMPACT.0, COMPACT.1)
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .on_navigation(|url| matches!(url.host_str(), Some("localhost") | Some("tauri.localhost") | Some("127.0.0.1")) || url.scheme() == "tauri")
        .build()?;
    let _ = w.set_position(PhysicalPosition::new(x as i32, y as i32));
    if let Some(h) = win::hwnd(&w) {
        win::make_tool_window(h);
        win::assert_topmost(h);
    }
    w.on_window_event(move |event| match event {
        WindowEvent::Moved(p) => sh().companions.update_position(&owned, p.x as f64, p.y as f64),
        WindowEvent::Destroyed => {
            ignore_state().lock().remove(&label_of(&owned));
            sh().companions.set_docked(&owned, true);
            broadcast_update(&owned, None);
        }
        _ => {}
    });
    Ok(w)
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

pub fn close(id: &str) {
    if let Some(w) = window_of(id) {
        let _ = w.close();
    }
    sh().companions.set_docked(id, true);
    broadcast_update(id, None);
}

fn resize(id: &str, expanded: bool) {
    let Some(w) = window_of(id) else { return };
    let cur = w.outer_position().ok();
    let (cw, ch) = if expanded { EXPANDED } else { COMPACT };
    let _ = w.set_size(LogicalSize::new(cw, ch));
    if let Some(p) = cur {
        let _ = w.set_position(p);
    }
}

// --- click-through -------------------------------------------------------------------------
// Electron's setIgnoreMouseEvents(true, { forward: true }) keeps delivering mouse moves to the
// page while the window ignores clicks, which is how the page notices the pointer coming back
// over the companion. Tauri's equivalent delivers nothing, so while a companion window ignores
// the mouse, a parked thread watches the cursor: once it moves inside the window the window takes
// the mouse again, and the page (which sees the move) decides, exactly as before, whether to
// ignore it once more.

struct Ignoring {
    cursor: (i32, i32),
}

fn ignore_state() -> &'static Mutex<HashMap<String, Ignoring>> {
    static S: LazyLock<Mutex<HashMap<String, Ignoring>>> = LazyLock::new(Default::default);
    &S
}

static WATCHER: OnceLock<std::thread::Thread> = OnceLock::new();

fn ensure_watcher() -> &'static std::thread::Thread {
    WATCHER.get_or_init(|| {
        let handle = std::thread::Builder::new()
            .name("companion-hit-test".into())
            .spawn(|| loop {
                let labels: Vec<String> = ignore_state().lock().keys().cloned().collect();
                if labels.is_empty() {
                    std::thread::park();
                    continue;
                }
                if let Some(now) = win::cursor_pos() {
                    for label in labels {
                        let Some(w) = sh().app.get_webview_window(&label) else { continue };
                        let Some(h) = win::hwnd(&w) else { continue };
                        let Some(r) = win::window_rect(h) else { continue };
                        let moved = ignore_state().lock().get(&label).is_some_and(|i| i.cursor != now);
                        let inside = now.0 >= r.left && now.0 < r.right && now.1 >= r.top && now.1 < r.bottom;
                        if moved && inside {
                            ignore_state().lock().remove(&label);
                            let _ = w.set_ignore_cursor_events(false);
                        }
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(40));
            })
            .expect("companion hit-test thread");
        handle.thread().clone()
    })
}

fn set_ignore(label: &str, ignore: bool) {
    let Some(w) = sh().app.get_webview_window(label) else { return };
    let _ = w.set_ignore_cursor_events(ignore);
    if ignore {
        let cursor = win::cursor_pos().unwrap_or((0, 0));
        ignore_state().lock().insert(label.to_string(), Ignoring { cursor });
        ensure_watcher().unpark();
    } else {
        ignore_state().lock().remove(label);
    }
}

fn id_arg(a: &Args, i: usize) -> String {
    arg::<String>(a, i).unwrap_or_else(|| "primary".into())
}

pub fn register(r: &mut Router) {
    r.handle_sync("companion:is-desktop", |_c, a| Ok(json!(window_of(&id_arg(&a, 0)).is_some())));
    r.handle_sync("companion:get-all", |_c, _a| Ok(to_value(sh().companions.all())));
    r.handle_sync("companion:get", |_c, a| Ok(to_value(sh().companions.get(&id_arg(&a, 0)))));

    r.handle_sync("companion:spawn", |_c, a| {
        let p = a.first().cloned().unwrap_or(Value::Null);
        let text = |k: &str| p.get(k).and_then(|v| v.as_str()).map(str::to_string);
        let num = |k: &str| p.get(k).and_then(|v| v.as_f64());
        let id = match text("id").filter(|s| !s.is_empty()) {
            Some(id) => id,
            None => sh().companions.create(text("name"), text("avatar"), None, num("x"), num("y")).id,
        };
        let target = num("x").zip(num("y"));
        open(&id, target).map_err(|e| e.to_string())?;
        Ok(json!(id))
    });

    r.handle_sync("companion:toggle-desktop", |_c, a| {
        let id = id_arg(&a, 1);
        if window_of(&id).is_some() {
            close(&id);
            Ok(json!(false))
        } else {
            open(&id, None).map_err(|e| e.to_string())?;
            Ok(json!(true))
        }
    });

    r.handle_sync("companion:close", |_c, a| {
        close(&id_arg(&a, 0));
        Ok(json!(true))
    });

    r.handle_sync("companion:fly-home", |_c, a| {
        let id = id_arg(&a, 0);
        close(&id);
        sh().host.emit_all("companion:returned-home", vec![json!(id)]);
        Ok(json!(true))
    });

    r.handle_sync("companion:resize", |_c, a| {
        let id = id_arg(&a, 0);
        resize(&id, arg::<String>(&a, 1).as_deref() == Some("expanded"));
        Ok(json!(true))
    });

    r.handle_sync("companion:update-position", |_c, a| {
        let id = id_arg(&a, 0);
        let (x, y) = (arg::<f64>(&a, 1).unwrap_or(0.0), arg::<f64>(&a, 2).unwrap_or(0.0));
        sh().companions.update_position(&id, x, y);
        if let Some(w) = window_of(&id) {
            let _ = w.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
        }
        Ok(json!(true))
    });

    r.handle_sync("companion:update-avatar", |_c, a| {
        let id = id_arg(&a, 0);
        let updated = sh().companions.update_avatar(&id, arg::<String>(&a, 1).unwrap_or_default(), arg::<String>(&a, 2));
        broadcast_update(&id, updated.clone());
        Ok(to_value(updated))
    });

    r.handle_sync("companion:add-task", |_c, a| {
        let id = id_arg(&a, 0);
        let task = sh().companions.add_task(&id, &arg::<String>(&a, 1).unwrap_or_default(), arg::<String>(&a, 2));
        broadcast_update(&id, None);
        Ok(to_value(task))
    });
    r.handle_sync("companion:toggle-task", |_c, a| {
        let id = id_arg(&a, 0);
        let task = sh().companions.toggle_task(&id, &arg::<String>(&a, 1).unwrap_or_default());
        broadcast_update(&id, None);
        Ok(to_value(task))
    });
    r.handle_sync("companion:delete-task", |_c, a| {
        let id = id_arg(&a, 0);
        let ok = sh().companions.delete_task(&id, &arg::<String>(&a, 1).unwrap_or_default());
        broadcast_update(&id, None);
        Ok(json!(ok))
    });
    r.handle_sync("companion:add-comment", |_c, a| {
        let id = id_arg(&a, 0);
        let c = sh().companions.add_comment(&id, &arg::<String>(&a, 1).unwrap_or_default(), arg::<bool>(&a, 2).unwrap_or(false));
        broadcast_update(&id, None);
        Ok(to_value(c))
    });
    r.handle_sync("companion:delete-comment", |_c, a| {
        let id = id_arg(&a, 0);
        let ok = sh().companions.delete_comment(&id, &arg::<String>(&a, 1).unwrap_or_default());
        broadcast_update(&id, None);
        Ok(json!(ok))
    });
    r.handle_sync("companion:pin-comment", |_c, a| {
        let id = id_arg(&a, 0);
        let c = sh().companions.pin_comment(&id, arg::<String>(&a, 1).as_deref());
        broadcast_update(&id, None);
        Ok(to_value(c))
    });

    r.handle_sync("companion:delete", |_c, a| {
        let id = id_arg(&a, 0);
        close(&id);
        let ok = sh().companions.delete(&id);
        sh().host.emit_all("companion:deleted", vec![json!(id)]);
        Ok(json!(ok))
    });

    // `send`: (ignore, forward = true) from the companion's own page.
    r.handle_sync("companion:set-ignore-mouse-events", |c, a| {
        if c.window.starts_with("companion-") {
            set_ignore(&c.window, arg::<bool>(&a, 0).unwrap_or(false));
        }
        Ok(Value::Null)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_is_bottom_right_of_the_work_area() {
        assert_eq!(default_position(1920.0, 1040.0, 1.0), (1720.0, 820.0));
        assert_eq!(default_position(2880.0, 1560.0, 1.5), (2580.0, 1230.0));
    }

    #[test]
    fn position_must_be_on_a_display_with_a_small_margin() {
        let d = [(0, 0, 1920, 1080), (1920, 0, 1920, 1080)];
        assert!(on_a_display(100.0, 100.0, &d));
        assert!(on_a_display(-50.0, -50.0, &d));
        assert!(on_a_display(2500.0, 500.0, &d));
        assert!(!on_a_display(-51.0, 0.0, &d));
        assert!(!on_a_display(4000.0, 0.0, &d));
    }

    #[test]
    fn ids_are_url_safe_in_the_query() {
        assert_eq!(urlencode("comp_1_ab"), "comp_1_ab");
        assert_eq!(urlencode("a b&c"), "a%20b%26c");
    }
}
