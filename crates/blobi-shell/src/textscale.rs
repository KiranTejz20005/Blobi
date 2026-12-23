//! Text size (textScale.ts). The notch is laid out in fixed DIPs, so it scales as a whole. 'auto'
//! follows Windows' Accessibility > Text size, watched through a registry change notification.
use crate::core::Core;
use crate::window;
use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, WPARAM};
use windows::Win32::System::Registry::{
    RegCloseKey, RegGetValueW, RegNotifyChangeKeyValue, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER,
    KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME, REG_NOTIFY_FILTER,
    RRF_RT_REG_DWORD,
};
use windows::Win32::System::Threading::{
    CreateEventW, RegisterWaitForSingleObject, UnregisterWaitEx, INFINITE, WT_EXECUTEINWAITTHREAD,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

const MAX: f64 = 1.5;
/// The widest the notch's views get before scaling, in DIPs.
const WIDEST_VIEW: f64 = 1060.0;
const KEY: PCWSTR = w!("Software\\Microsoft\\Accessibility");
const PARENT: PCWSTR = w!("Software\\Microsoft");

/// The zoom for a notch `width` DIPs wide: the chosen size, capped to fit the screen.
pub fn zoom_for(chosen: &str, windows_scale: f64, width: f64) -> f64 {
    let wanted = match chosen {
        "default" => 1.0,
        "large" => 1.15,
        "larger" => 1.3,
        "largest" => 1.5,
        _ => windows_scale,
    };
    wanted.min(MAX).min(width / WIDEST_VIEW).max(1.0)
}

/// Windows' text scale, 1-2.25. The value does not exist until it has been changed once.
fn read() -> f64 {
    let mut percent = 0u32;
    let mut size = size_of::<u32>() as u32;
    let out = &mut percent as *mut u32 as *mut c_void;
    // SAFETY: a REG_DWORD fits the four bytes `size` states.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            KEY,
            w!("TextScaleFactor"),
            RRF_RT_REG_DWORD,
            None,
            Some(out),
            Some(&mut size),
        )
    };
    if result.is_ok() {
        percent as f64 / 100.0
    } else {
        1.0
    }
}

/// One watched key. `RegNotifyChangeKeyValue` signals the event, and the system's wait thread turns
/// that into a message for the UI thread.
struct Watch {
    key: HKEY,
    filter: REG_NOTIFY_FILTER,
    event: HANDLE,
    wait: HANDLE,
    /// Watching for the key to appear, not the key itself.
    parent: bool,
}

unsafe extern "system" fn changed(hwnd: *mut c_void, _timed_out: bool) {
    // SAFETY: posting to a window that is gone only fails.
    unsafe {
        let _ = PostMessageW(
            Some(HWND(hwnd)),
            window::WM_TEXT_SCALE,
            WPARAM(0),
            LPARAM(0),
        );
    }
}

impl Watch {
    fn open(hwnd: HWND) -> Option<Watch> {
        let own = Self::open_key(hwnd, KEY, REG_NOTIFY_CHANGE_LAST_SET, false);
        own.or_else(|| Self::open_key(hwnd, PARENT, REG_NOTIFY_CHANGE_NAME, true))
    }

    fn open_key(
        hwnd: HWND,
        path: PCWSTR,
        filter: REG_NOTIFY_FILTER,
        parent: bool,
    ) -> Option<Watch> {
        let mut watch = Watch {
            key: HKEY::default(),
            filter,
            event: HANDLE::default(),
            wait: HANDLE::default(),
            parent,
        };
        // SAFETY: the outputs are fields of `watch`, whose drop releases whatever was made; the
        // callback's context is a window handle, not memory.
        unsafe {
            RegOpenKeyExW(HKEY_CURRENT_USER, path, None, KEY_NOTIFY, &mut watch.key)
                .ok()
                .ok()?;
            watch.event = CreateEventW(None, false, false, None).ok()?;
            RegisterWaitForSingleObject(
                &mut watch.wait,
                watch.event,
                Some(changed),
                Some(hwnd.0 as *const c_void),
                INFINITE,
                WT_EXECUTEINWAITTHREAD,
            )
            .ok()?;
        }
        watch.arm().then_some(watch)
    }

    /// A notification fires once; ask for the next. False when the key is gone.
    fn arm(&self) -> bool {
        // SAFETY: key and event are open while `self` exists.
        unsafe { RegNotifyChangeKeyValue(self.key, false, self.filter, Some(self.event), true) }
            .is_ok()
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // SAFETY: the wait ends first (INVALID_HANDLE_VALUE waits for a running callback), so
        // nothing uses the event and key closed after it. Each is closed once, if it was opened.
        unsafe {
            if !self.wait.is_invalid() {
                let _ = UnregisterWaitEx(self.wait, Some(INVALID_HANDLE_VALUE));
            }
            if !self.key.is_invalid() {
                let _ = RegCloseKey(self.key);
            }
            if !self.event.is_invalid() {
                let _ = CloseHandle(self.event);
            }
        }
    }
}

thread_local! {
    static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
}

/// Reads the scale and starts watching it. UI thread only, like the rest here.
pub fn start(core: &Arc<Core>, hwnd: HWND) {
    WATCH.set(Watch::open(hwnd));
    if WATCH.with_borrow(Option::is_none) {
        eprintln!("[text scale] cannot be watched: changes apply at the next start");
    }
    core.text_scale.store(read().to_bits(), Ordering::Relaxed);
}

/// `WM_TEXT_SCALE`: the watched key changed.
pub fn on_change(core: &Arc<Core>, hwnd: HWND) {
    WATCH.with_borrow_mut(|slot| {
        // Armed again before reading, so a change in between is not missed. The parent is only
        // watched until the key exists.
        let keep = slot.as_ref().is_some_and(|w| w.arm() && !w.parent);
        if !keep {
            *slot = None;
            *slot = Watch::open(hwnd);
        }
    });
    let scale = read().to_bits();
    if core.text_scale.swap(scale, Ordering::Relaxed) != scale {
        crate::display::sync(core);
    }
}

pub fn stop() {
    WATCH.set(None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_sizes_and_auto() {
        for (chosen, windows, want) in [
            ("default", 2.0, 1.0),
            ("large", 1.0, 1.15),
            ("larger", 1.0, 1.3),
            ("largest", 1.0, 1.5),
            ("auto", 1.25, 1.25),
            ("auto", 2.25, 1.5),
            ("", 1.0, 1.0),
        ] {
            assert_eq!(
                zoom_for(chosen, windows, 5000.0),
                want,
                "{chosen} {windows}"
            );
        }
    }

    #[test]
    fn narrow_screens_scale_less_but_never_below_one() {
        assert_eq!(zoom_for("largest", 1.0, 1272.0), 1.2);
        assert_eq!(zoom_for("largest", 1.0, 800.0), 1.0);
    }
}
