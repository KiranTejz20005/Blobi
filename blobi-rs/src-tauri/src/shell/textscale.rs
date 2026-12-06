//! Port of `main/textScale.ts`. The notch is laid out in fixed pixels, so it scales as a whole (a
//! page zoom), as iOS's Display Zoom does. 'auto' follows Windows' Accessibility > Text size.
//!
//! The Electron build re-read the registry every 60s because "Windows sends no event"; the key
//! does change-notify, so this waits on RegNotifyChangeKeyValue instead.
use tauri::Manager;
use super::{current_settings, display, sh, win};
use std::sync::atomic::{AtomicU64, Ordering};
use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::Foundation::HWND;

const MAX: f64 = 1.5;
/// The widest the notch's views get before scaling; a narrow screen scales less so they still fit.
const WIDEST_VIEW: f64 = 1060.0;

fn level(name: &str) -> Option<f64> {
    match name {
        "default" => Some(1.0),
        "large" => Some(1.15),
        "larger" => Some(1.3),
        "largest" => Some(1.5),
        _ => None,
    }
}

/// The zoom for a notch `width_css` wide (before zoom): the chosen size, capped to fit the screen.
pub fn zoom_for(chosen: &str, windows_scale: f64, width_css: f64) -> f64 {
    let wanted = level(chosen).unwrap_or(windows_scale).min(MAX);
    let fit = width_css / WIDEST_VIEW;
    1f64.max(wanted.min(fit))
}

static WINDOWS_SCALE: AtomicU64 = AtomicU64::new(0x3FF0_0000_0000_0000); // 1.0

fn windows_scale() -> f64 {
    f64::from_bits(WINDOWS_SCALE.load(Ordering::SeqCst))
}

/// Windows' text scale, 1-2.25; the value is absent until it has been changed.
fn read_windows_scale() -> f64 {
    let mut data = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let rc = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Accessibility"), w!("TextScaleFactor"), RRF_RT_REG_DWORD, None, Some(&mut data as *mut u32 as *mut _), Some(&mut size))
    };
    if rc.0 == 0 {
        data as f64 / 100.0
    } else {
        1.0
    }
}

/// Sets each notch's zoom from the setting; called at load and on every settings save.
pub fn apply() {
    let s = sh();
    let settings = current_settings();
    let chosen = settings.get("textSize").and_then(|v| v.as_str()).unwrap_or("auto").to_string();
    for (_, label) in display::notches() {
        let Some(w) = s.app.get_webview_window(&label) else { continue };
        let Some(h) = win::hwnd(&w) else { continue };
        let Some(rect) = win::window_rect(h) else { continue };
        let width_css = (rect.right - rect.left) as f64 / win::scale_of(h);
        let zoom = zoom_for(&chosen, windows_scale(), width_css);
        let current = s.zoom.lock().get(&label).copied().unwrap_or(1.0);
        if current != zoom && w.set_zoom(zoom).is_ok() {
            s.zoom.lock().insert(label, zoom);
        }
    }
}

pub fn start() {
    WINDOWS_SCALE.store(read_windows_scale().to_bits(), Ordering::SeqCst);
    apply();
    let _ = std::thread::Builder::new().name("text-scale-watch".into()).spawn(|| unsafe {
        loop {
            let mut key = HKEY::default();
            let opened = RegOpenKeyExW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Accessibility"), None, KEY_NOTIFY | KEY_READ, &mut key);
            let event = CreateEventW(None, false, false, None);
            match (opened.0 == 0, event) {
                (true, Ok(event)) => {
                    loop {
                        if RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_LAST_SET, Some(event), true).0 != 0 {
                            break;
                        }
                        WaitForSingleObject(event, u32::MAX);
                        let scale = read_windows_scale();
                        if scale != windows_scale() {
                            WINDOWS_SCALE.store(scale.to_bits(), Ordering::SeqCst);
                            apply();
                        }
                    }
                    let _ = CloseHandle(HANDLE(event.0));
                    let _ = RegCloseKey(key);
                }
                (_, ev) => {
                    if let Ok(e) = ev {
                        let _ = CloseHandle(e);
                    }
                }
            }
            // The key was not there (or the watch broke): look again in a minute.
            std::thread::sleep(std::time::Duration::from_secs(60));
            let scale = read_windows_scale();
            if scale != windows_scale() {
                WINDOWS_SCALE.store(scale.to_bits(), Ordering::SeqCst);
                apply();
            }
        }
    });
}

#[allow(dead_code)]
fn _unused(_: HWND) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_levels_and_auto() {
        assert_eq!(zoom_for("default", 2.0, 5000.0), 1.0);
        assert_eq!(zoom_for("large", 1.0, 5000.0), 1.15);
        assert_eq!(zoom_for("largest", 1.0, 5000.0), 1.5);
        // auto follows Windows, capped at 1.5
        assert_eq!(zoom_for("auto", 1.25, 5000.0), 1.25);
        assert_eq!(zoom_for("auto", 2.25, 5000.0), 1.5);
    }

    #[test]
    fn narrow_screens_scale_less_but_never_below_one() {
        assert!((zoom_for("largest", 1.0, 1272.0) - 1.2).abs() < 1e-9);
        assert_eq!(zoom_for("largest", 1.0, 800.0), 1.0);
    }
}
