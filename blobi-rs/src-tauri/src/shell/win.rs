//! Thin Win32 helpers for the shell: window styles, capture exclusion, cursor, Store detection.
//! Everything is a direct API call; nothing here starts a child process.
use tauri::WebviewWindow;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn hwnd(window: &WebviewWindow) -> Option<HWND> {
    window.hwnd().ok()
}

fn ex_style(h: HWND) -> isize {
    unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) }
}

fn set_ex_style(h: HWND, style: isize) {
    unsafe {
        SetWindowLongPtrW(h, GWL_EXSTYLE, style);
        // The frame has to be told the style changed.
        let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
}

/// Electron's `type: 'toolbar'`: never listed on the taskbar or in Alt+Tab, even after taking focus.
pub fn make_tool_window(h: HWND) {
    let s = ex_style(h);
    let want = (s | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
    if want != s {
        set_ex_style(h, want);
    }
}

/// `showInactive`: visible again without taking the foreground from what the user is typing in.
/// Goes through Tauri/tao, not a raw ShowWindow: tao keeps its own "visible" flag and re-applies it
/// on every later size, position or click-through change, which silently re-hid a raw-shown window.
pub fn show_inactive(window: &WebviewWindow) {
    unsafe {
        let before = GetForegroundWindow();
        let _ = window.show();
        let now = GetForegroundWindow();
        // tao shows with SW_SHOW, which activates; give the foreground back.
        if !before.0.is_null() && now != before {
            let _ = SetForegroundWindow(before);
        }
    }
}

pub fn is_visible(h: HWND) -> bool {
    unsafe { IsWindowVisible(h).as_bool() }
}

/// `setAlwaysOnTop(true, 'screen-saver')` on Windows is HWND_TOPMOST.
pub fn assert_topmost(h: HWND) {
    unsafe {
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// `setContentProtection`: WDA_EXCLUDEFROMCAPTURE keeps the window out of screenshots and screen shares.
pub fn set_capture_excluded(h: HWND, excluded: bool) {
    unsafe {
        let _ = SetWindowDisplayAffinity(h, if excluded { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE });
    }
}

/// Electron's `BrowserWindow.blur()` on Windows: when this window is in front, hand the
/// foreground to the next visible window below it.
pub fn deactivate(h: HWND) {
    unsafe {
        let fg = GetForegroundWindow();
        if fg != h && GetAncestor(fg, GA_ROOT) != h {
            return;
        }
        let mut next = GetWindow(h, GW_HWNDNEXT).ok();
        while let Some(n) = next {
            if IsWindowVisible(n).as_bool() {
                let _ = SetForegroundWindow(n);
                return;
            }
            next = GetWindow(n, GW_HWNDNEXT).ok();
        }
    }
}

pub fn cursor_pos() -> Option<(i32, i32)> {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p).ok().map(|_| (p.x, p.y)) }
}

pub fn window_rect(h: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r).ok().map(|_| r) }
}

/// Device pixels per CSS pixel at zoom 1 (Electron's "DIP" scale factor).
pub fn scale_of(h: HWND) -> f64 {
    let dpi = unsafe { GetDpiForWindow(h) };
    if dpi == 0 {
        1.0
    } else {
        dpi as f64 / 96.0
    }
}

/// `shell.openExternal` for a fixed address or an `ms-settings:` style URI.
pub fn open_external(url: &str) {
    let wide: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        ShellExecuteW(None, w!("open"), PCWSTR(wide.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

/// `process.windowsStore`: true when running with package identity (the Microsoft Store build).
pub fn is_store_package() -> bool {
    const APPMODEL_ERROR_NO_PACKAGE: u32 = 15700;
    let mut len = 0u32;
    let rc = unsafe { GetCurrentPackageFullName(&mut len, None) };
    rc.0 != APPMODEL_ERROR_NO_PACKAGE
}
