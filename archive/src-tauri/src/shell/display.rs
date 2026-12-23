//! Port of `main/display.ts` + `main/ipc/display.ts`: one notch per target display, kept in step
//! with the displays as they are plugged, unplugged and resized.
//!
//! Electron's `screen` events are replaced by the window messages behind them: a subclass on each
//! notch window sees WM_DISPLAYCHANGE (added/removed/resolution), WM_DPICHANGED and the work-area
//! change (taskbar moved), and schedules one debounced sync. No polling.
use tauri::Manager;
use super::{current_settings, notch, sh, visibility, win, NotchEntry, STRIP_HEIGHT};
use blobi_core::{json, Router, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Monitor, PhysicalPosition, PhysicalSize};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{EnumDisplayDevicesW, DISPLAY_DEVICEW};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{SPI_SETWORKAREA, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_SETTINGCHANGE};

#[derive(Clone, Debug, PartialEq)]
pub struct MonitorInfo {
    pub id: String,
    pub label: String,
    pub pos: (i32, i32),
    pub size: (u32, u32),
    pub work: (i32, i32, u32, u32),
    pub scale: f64,
    pub primary: bool,
}

/// A stable id for a display from its device name ("\\.\DISPLAY1"); FNV-1a, shown as a decimal string.
pub fn display_id(device_name: &str) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for b in device_name.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h.to_string()
}

fn friendly_name(device: &str) -> Option<String> {
    let wide: Vec<u16> = device.encode_utf16().chain(std::iter::once(0)).collect();
    let mut dd = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
    let ok = unsafe { EnumDisplayDevicesW(PCWSTR(wide.as_ptr()), 0, &mut dd, 0) }.as_bool();
    if !ok {
        return None;
    }
    let len = dd.DeviceString.iter().position(|c| *c == 0).unwrap_or(dd.DeviceString.len());
    let s = String::from_utf16_lossy(&dd.DeviceString[..len]);
    (!s.trim().is_empty()).then_some(s)
}

fn from_tauri(m: &Monitor, primary: bool) -> MonitorInfo {
    let device = m.name().cloned().unwrap_or_default();
    let w = m.work_area();
    MonitorInfo {
        id: display_id(&device),
        label: friendly_name(&device).unwrap_or_default(),
        pos: (m.position().x, m.position().y),
        size: (m.size().width, m.size().height),
        work: (w.position.x, w.position.y, w.size.width, w.size.height),
        scale: m.scale_factor(),
        primary,
    }
}

pub fn monitors() -> Vec<MonitorInfo> {
    let app = &sh().app;
    let primary = app.primary_monitor().ok().flatten();
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let is_primary = primary.as_ref().is_some_and(|p| p.position() == m.position() && p.size() == m.size());
            from_tauri(m, is_primary)
        })
        .collect()
}

/// Which displays get a notch: every one for 'all', else the chosen one (the primary when it is
/// unset or unplugged). Returns indexes into `ids`.
pub fn resolve_targets(selected: &str, ids: &[String], primary: usize) -> Vec<usize> {
    if selected == "all" {
        return (0..ids.len()).collect();
    }
    vec![ids.iter().position(|i| i == selected).unwrap_or(primary)]
}

pub fn display_infos() -> Value {
    let list: Vec<Value> = monitors()
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let name = if m.label.is_empty() { format!("Display {}", i + 1) } else { m.label.clone() };
            let (w, h) = ((m.size.0 as f64 / m.scale).round() as i64, (m.size.1 as f64 / m.scale).round() as i64);
            let res = format!("{w}\u{d7}{h}");
            let label = if m.primary { format!("{name} (Primary - {res})") } else { format!("{name} ({res})") };
            let dip = |v: f64| (v / m.scale).round() as i64;
            json!({
                "id": m.id,
                "label": label,
                "bounds": { "x": dip(m.pos.0 as f64), "y": dip(m.pos.1 as f64), "width": w, "height": h },
                "workArea": { "x": dip(m.work.0 as f64), "y": dip(m.work.1 as f64), "width": dip(m.work.2 as f64), "height": dip(m.work.3 as f64) },
                "scaleFactor": m.scale,
                "isPrimary": m.primary,
            })
        })
        .collect();
    Value::Array(list)
}

pub fn register(r: &mut Router) {
    r.handle_sync("display:get-all", |_c, _a| Ok(display_infos()));
}

/// `[(display id, label)]` of the notches that still have a window.
pub fn notches() -> Vec<(String, String)> {
    let s = sh();
    s.notches
        .lock()
        .iter()
        .filter(|n| s.app.get_webview_window(&n.label).is_some())
        .map(|n| (n.display_id.clone(), n.label.clone()))
        .collect()
}

/// Puts a notch on each target display. A window whose display is still a target stays put; one
/// whose display is not is moved to a new target rather than rebuilt, so switching displays keeps
/// the notch's state. Extras close only after the new ones exist, so the app never has zero windows.
pub fn sync() {
    if super::native::asleep() {
        super::native::rebuild();
        notify_changed();
        return;
    }
    let s = sh();
    let mons = monitors();
    if mons.is_empty() {
        return;
    }
    let selected = current_settings().get("selectedDisplayId").and_then(|v| v.as_str()).filter(|v| !v.is_empty()).unwrap_or("primary").to_string();
    let ids: Vec<String> = mons.iter().map(|m| m.id.clone()).collect();
    let primary = mons.iter().position(|m| m.primary).unwrap_or(0);
    let targets = resolve_targets(&selected, &ids, primary);

    {
        let mut list = s.notches.lock();
        let target_ids: Vec<&String> = targets.iter().map(|i| &ids[*i]).collect();
        let mut spare: Vec<NotchEntry> = Vec::new();
        let mut kept = Vec::new();
        for n in list.drain(..) {
            if target_ids.contains(&&n.display_id) && s.app.get_webview_window(&n.label).is_some() {
                kept.push(n);
            } else {
                spare.push(n);
            }
        }
        *list = kept;

        for &i in &targets {
            let m = &mons[i];
            // The work area, not the whole screen: a taskbar on the top (or a side) takes its
            // strip, and the notch sits below it instead of over it.
            let (x, y, width) = (m.work.0, m.work.1, m.work.2);
            let height = (STRIP_HEIGHT as f64 * m.scale).round() as u32;
            let idx = match list.iter().position(|n| n.display_id == m.id) {
                Some(idx) => idx,
                None => {
                    let mut entry = spare.pop();
                    if let Some(e) = entry.as_mut() {
                        e.display_id = m.id.clone();
                    }
                    let entry = entry.or_else(|| notch::create(&m.id, x, y, width, height));
                    match entry {
                        Some(e) => {
                            list.push(e);
                            list.len() - 1
                        }
                        None => continue,
                    }
                }
            };
            let entry = &list[idx];
            if let Some(w) = s.app.get_webview_window(&entry.label) {
                let hwnd = HWND(entry.hwnd as *mut _);
                let differs = win::window_rect(hwnd)
                    .map(|r| r.left != x || r.top != y || (r.right - r.left) as u32 != width || (r.bottom - r.top) as u32 != height)
                    .unwrap_or(true);
                if differs {
                    let _ = w.set_size(PhysicalSize::new(width, height));
                    let _ = w.set_position(PhysicalPosition::new(x, y));
                }
            }
        }

        for n in spare {
            if let Some(w) = s.app.get_webview_window(&n.label) {
                let _ = w.destroy();
            }
            s.bounds.lock().remove(&n.label);
            s.zoom.lock().remove(&n.label);
        }
    }

    visibility::apply();
    notify_changed();
}

/// Safe from any thread: window creation happens on the event loop's own thread.
pub fn sync_async() {
    let _ = sh().app.run_on_main_thread(sync);
}

pub fn notify_changed() {
    let list = display_infos();
    for (_, label) in notches() {
        sh().host.emit_to(&label, "display:changed", vec![list.clone()]);
    }
}

static PENDING: AtomicBool = AtomicBool::new(false);

/// One sync per burst of display messages (a monitor change sends several).
pub fn schedule_sync() {
    if PENDING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(300));
        PENDING.store(false, Ordering::SeqCst);
        sync_async();
        super::textscale::apply();
    });
}

unsafe extern "system" fn subclass_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    let work_area = msg == WM_SETTINGCHANGE && wp.0 as u32 == SPI_SETWORKAREA.0;
    if msg == WM_DISPLAYCHANGE || msg == WM_DPICHANGED || work_area {
        schedule_sync();
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

/// Listen for display changes on this window (`screen.on('display-added' | ...)`).
pub fn watch_window(hwnd: HWND) {
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(subclass_proc), 0x626c_6f62, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn all_gets_every_display() {
        assert_eq!(resolve_targets("all", &ids(&["a", "b", "c"]), 0), vec![0, 1, 2]);
    }

    #[test]
    fn chosen_display_or_primary_when_unplugged() {
        let d = ids(&["a", "b"]);
        assert_eq!(resolve_targets("b", &d, 0), vec![1]);
        assert_eq!(resolve_targets("gone", &d, 1), vec![1]);
        assert_eq!(resolve_targets("primary", &d, 0), vec![0]);
    }

    #[test]
    fn display_ids_are_stable_and_distinct() {
        assert_eq!(display_id("\\\\.\\DISPLAY1"), display_id("\\\\.\\DISPLAY1"));
        assert_ne!(display_id("\\\\.\\DISPLAY1"), display_id("\\\\.\\DISPLAY2"));
    }
}
