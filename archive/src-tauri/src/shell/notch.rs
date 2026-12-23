//! Port of the notch half of `main/main.ts`: the strip window per display, the `notch:*` channels
//! and the cursor hit test that makes the full-width strip click-through except over the notch.
use tauri::Manager;
use super::{display, fullscreen, sh, textscale, visibility, win, NotchEntry, Rect};
use blobi_core::{arg, json, Router, Value};
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::{PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};
use windows::Win32::Foundation::HWND;

/// Whether the page point is inside any reported rectangle (edges included).
pub fn hit(rects: &[Rect], x: f64, y: f64) -> bool {
    rects.iter().any(|r| x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height)
}

/// Screen pixel -> page coordinates: the page is zoomed by the text size, the screen is not, and
/// device pixels are `scale` per CSS pixel.
pub fn to_page(cursor: (i32, i32), origin: (i32, i32), scale: f64, zoom: f64) -> (f64, f64) {
    let d = scale * zoom;
    ((cursor.0 - origin.0) as f64 / d, (cursor.1 - origin.1) as f64 / d)
}

/// The notch ("Blobi" title: fullscreen.rs knows its own windows by it).
pub fn create(display_id: &str, x: i32, y: i32, width: u32, height: u32) -> Option<NotchEntry> {
    let s = sh();
    let label = format!("notch-{}", s.next_label.fetch_add(1, Ordering::SeqCst));
    let window = WebviewWindowBuilder::new(&s.app, &label, WebviewUrl::App("home/".into()))
        .title("Blobi")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .focused(false)
        // The notch only ever shows its own pages; a link, a form or window.open never leaves them.
        .on_navigation(|url| matches!(url.host_str(), Some("localhost") | Some("tauri.localhost") | Some("127.0.0.1")) || url.scheme() == "tauri")
        .on_page_load(|_w, payload| {
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished) {
                textscale::apply();
                super::native::webview_ready();
            }
        })
        .build()
        .map_err(|e| eprintln!("[notch] could not create window: {e}"))
        .ok()?;
    let hwnd = win::hwnd(&window)?;
    win::make_tool_window(hwnd);
    win::assert_topmost(hwnd);
    let _ = window.set_size(PhysicalSize::new(width, height));
    let _ = window.set_position(PhysicalPosition::new(x, y));
    // Click-through until the hit test finds the cursor over the notch.
    let _ = window.set_ignore_cursor_events(true);
    display::watch_window(hwnd);
    // A notch made later (a display plugged in) honours Hide in screenshots too.
    super::app_ipc::apply_content_protection();
    Some(NotchEntry { display_id: display_id.to_string(), label, hwnd: hwnd.0 as isize })
}

fn window_hwnd(label: &str) -> Option<HWND> {
    sh().app.get_webview_window(label).and_then(|w| win::hwnd(&w))
}

/// Focus handling shared by `notch:pinned` and `notch:keyboard`.
fn focus_or_blur(label: &str, take: bool) {
    let Some(h) = window_hwnd(label) else { return };
    if take {
        if let Some(w) = sh().app.get_webview_window(label) {
            let _ = w.set_focus();
        }
    } else {
        win::deactivate(h);
    }
    // Focus can put a window back on the taskbar; keep it off.
    win::make_tool_window(h);
}

pub fn register(r: &mut Router) {
    r.handle_sync("notch:bounds", |c, a| {
        let list: Vec<Rect> = match a.first() {
            Some(Value::Array(items)) => items.iter().filter_map(|v| serde_json::from_value(v.clone()).ok()).collect(),
            Some(v) => serde_json::from_value::<Rect>(v.clone()).ok().into_iter().collect(),
            None => vec![],
        };
        sh().bounds.lock().insert(c.window, list);
        Ok(Value::Null)
    });

    // Only take keyboard focus when the notch is pinned open, so merely hovering it does not steal
    // focus from whatever the user was typing in.
    r.handle_sync("notch:pinned", |c, a| {
        super::native::set_pinned(arg::<bool>(&a, 0).unwrap_or(false));
        focus_or_blur(&c.window, arg::<bool>(&a, 0).unwrap_or(false));
        Ok(Value::Null)
    });
    // Opened from the keyboard: it has to take focus for Tab and Esc to reach it, and hand it back.
    r.handle_sync("notch:keyboard", |c, a| {
        focus_or_blur(&c.window, arg::<bool>(&a, 0).unwrap_or(false));
        Ok(Value::Null)
    });

    // A notch that just loaded asks whether it starts tucked behind a browser.
    r.handle_sync("notch:tucked", |c, _a| Ok(json!(fullscreen::is_tucked(&c.window))));
    r.handle_sync("notch:reserve-chrome", |c, _a| Ok(json!(fullscreen::should_reserve_chrome(&c.window))));

    r.handle_sync("notch:get-hidden", |_c, _a| Ok(json!(visibility::is_hidden())));
    r.handle_sync("notch:set-hidden", |_c, a| {
        if let Some(Value::Bool(h)) = a.first() {
            visibility::set_hidden(*h);
        }
        Ok(json!(visibility::is_hidden()))
    });
    r.handle_sync("notch:toggle-hidden", |_c, _a| Ok(json!(visibility::toggle_hidden())));

    r.handle_sync("notch:playback_session", |_c, a| {
        sh().host.emit_all("notch:playback_session", vec![a.first().cloned().unwrap_or(Value::Null)]);
        Ok(Value::Null)
    });
}

/// Set after a wake: the next tick re-sends the pointer even if it has not moved, because the page that
/// just loaded never saw it arrive.
pub static RESEND_CURSOR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 60ms is under the threshold where a click feels like it missed, and cheap enough to leave
/// running (a cursor read and a few comparisons per notch). It idles at a slower beat while every
/// notch is hidden.
pub fn start_hit_test() {
    std::thread::Builder::new()
        .name("notch-hit-test".into())
        .spawn(|| {
            let mut state: std::collections::HashMap<String, (bool, String)> = Default::default();
            loop {
                let any_visible = tick(&mut state);
                std::thread::sleep(Duration::from_millis(if any_visible { 60 } else { 250 }));
            }
        })
        .ok();
}

fn tick(state: &mut std::collections::HashMap<String, (bool, String)>) -> bool {
    let s = sh();
    let entries: Vec<(String, isize)> = s.notches.lock().iter().map(|n| (n.label.clone(), n.hwnd)).collect();
    state.retain(|k, _| entries.iter().any(|(l, _)| l == k));
    let Some(cursor) = win::cursor_pos() else { return true };
    let mut any_visible = false;
    for (label, raw) in entries {
        let h = HWND(raw as *mut _);
        if !win::is_visible(h) {
            continue;
        }
        any_visible = true;
        let Some(rect) = win::window_rect(h) else { continue };
        let zoom = s.zoom.lock().get(&label).copied().unwrap_or(1.0);
        let (px, py) = to_page(cursor, (rect.left, rect.top), win::scale_of(h), zoom);
        let inside = s.bounds.lock().get(&label).is_some_and(|r| hit(r, px, py));
        let entry = state.entry(label.clone()).or_insert((false, String::new()));

        // Where the pointer is, relative to the strip, whenever it moves: the notch decides whether
        // a pointer that left it has really gone. DOM events cannot tell it, since the window stops
        // taking the mouse past the edge.
        let at = format!("{px},{py}");
        if at != entry.1 || RESEND_CURSOR.load(Ordering::Relaxed) {
            entry.1 = at;
            s.host.emit_to(&label, "notch:cursor", vec![json!({ "x": px, "y": py })]);
        }
        if inside == entry.0 {
            continue;
        }
        entry.0 = inside;
        if let Some(w) = s.app.get_webview_window(&label) {
            let _ = w.set_ignore_cursor_events(!inside);
        }
    }
    any_visible
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_includes_edges_and_misses_outside() {
        let r = [Rect { x: 10.0, y: 0.0, width: 100.0, height: 30.0 }];
        assert!(hit(&r, 10.0, 0.0));
        assert!(hit(&r, 110.0, 30.0));
        assert!(!hit(&r, 110.1, 10.0));
        assert!(!hit(&[], 5.0, 5.0));
    }

    #[test]
    fn page_point_accounts_for_dpi_and_zoom() {
        // 150% display, 1.2 text zoom: 180 device px from the window's left is 100 css px.
        let (x, y) = to_page((1080, 360), (900, 0), 1.5, 1.2);
        assert!((x - 100.0).abs() < 1e-9 && (y - 200.0).abs() < 1e-9);
    }
}
