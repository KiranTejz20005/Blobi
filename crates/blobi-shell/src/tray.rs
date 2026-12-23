//! The tray icon (tray.ts). The menu is built when it opens, so only the tooltip has to follow the
//! hidden state.
use crate::core::Core;
use crate::events::ShellEvent;
use crate::{notch, window};
use std::cell::Cell;
use std::sync::Arc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NIM_SETVERSION, NIN_SELECT, NOTIFYICONDATAW, NOTIFYICON_VERSION_4,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, DestroyIcon, DestroyMenu,
    GetSystemMetrics, PostMessageW, SetForegroundWindow, TrackPopupMenu, HICON, LR_DEFAULTCOLOR,
    MF_SEPARATOR, MF_STRING, SM_CXSMICON, SM_MENUDROPALIGNMENT, TPM_LEFTALIGN, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTALIGN, TPM_RIGHTBUTTON, WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_NULL,
};

/// The 16, 24, 32 and 48 pixel images of installer/icon.ico.
const ICON: &[u8] = include_bytes!("../assets/tray.ico");
const ID: u32 = 1;
/// NIN_SELECT with the "by keyboard" bit.
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

const TOGGLE: usize = 1;
const SETTINGS: usize = 2;
const QUIT: usize = 3;

thread_local! {
    static SHOWN: Cell<Option<HICON>> = const { Cell::new(None) };
}

/// The image in an .ico file for `size` pixels: the smallest that is large enough, else the largest.
fn image_for(ico: &[u8], size: u32) -> Option<&[u8]> {
    let u16_at = |i: usize| Some(u16::from_le_bytes(ico.get(i..i + 2)?.try_into().ok()?));
    let u32_at = |i: usize| Some(u32::from_le_bytes(ico.get(i..i + 4)?.try_into().ok()?) as usize);
    let (_, length, offset) = (0..u16_at(4)? as usize)
        .filter_map(|i| {
            let entry = 6 + i * 16;
            // A width of 0 means 256.
            let width = match *ico.get(entry)? {
                0 => 256,
                w => w as u32,
            };
            Some((width, u32_at(entry + 8)?, u32_at(entry + 12)?))
        })
        .min_by_key(|(width, _, _)| {
            if *width >= size {
                *width
            } else {
                10_000 - *width
            }
        })?;
    ico.get(offset..offset.checked_add(length)?)
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: ID,
        ..Default::default()
    }
}

fn set_tooltip(data: &mut NOTIFYICONDATAW, hidden: bool) {
    let state = if hidden { "hidden" } else { "visible" };
    let tip = format!("Blobi \u{2014} notch {state}");
    for (to, from) in data.szTip.iter_mut().zip(tip.encode_utf16().chain(Some(0))) {
        *to = from;
    }
    data.uFlags |= NIF_TIP | NIF_SHOWTIP;
}

fn add(core: &Core, hwnd: HWND, icon: HICON) {
    let mut d = data(hwnd);
    d.uFlags = NIF_ICON | NIF_MESSAGE;
    d.uCallbackMessage = window::WM_TRAY;
    d.hIcon = icon;
    set_tooltip(&mut d, notch::is_hidden(core));
    d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    // SAFETY: `d` is complete, and the icon lives until `destroy`.
    unsafe {
        // Fails when Explorer is not up yet, at sign-in: TaskbarCreated then follows.
        if Shell_NotifyIconW(NIM_ADD, &d).as_bool() {
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &d);
        }
    }
}

pub fn create(core: &Arc<Core>, hwnd: HWND) {
    if core.sandbox || SHOWN.get().is_some() {
        return;
    }
    // SAFETY: no preconditions.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) };
    let Some(image) = image_for(ICON, size as u32) else {
        return;
    };
    // SAFETY: `image` is one icon image; 0x00030000 is the only format version there is.
    match unsafe { CreateIconFromResourceEx(image, true, 0x0003_0000, size, size, LR_DEFAULTCOLOR) }
    {
        Ok(icon) => {
            SHOWN.set(Some(icon));
            add(core, hwnd, icon);
        }
        Err(e) => eprintln!("[tray] no icon: {e}"),
    }
}

/// Explorer restarted: the icon went with the old taskbar.
pub fn on_taskbar_created(core: &Arc<Core>, hwnd: HWND) {
    if let Some(icon) = SHOWN.get() {
        add(core, hwnd, icon);
    }
}

pub fn update_tooltip(core: &Arc<Core>) {
    if SHOWN.get().is_none() {
        return;
    }
    let Some(hwnd) = window::hwnd(core) else {
        return;
    };
    let mut d = data(hwnd);
    set_tooltip(&mut d, notch::is_hidden(core));
    // SAFETY: `d` is complete for the flags it sets.
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &d);
    }
}

pub fn destroy(hwnd: HWND) {
    if let Some(icon) = SHOWN.take() {
        // SAFETY: the taskbar drops its copy first; the icon was made here and is freed once.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
            let _ = DestroyIcon(icon);
        }
    }
}

/// The icon's message, version 4: what happened is in the low half of lParam, where in wParam.
pub fn on_message(core: &Arc<Core>, hwnd: HWND, wparam: WPARAM, lparam: LPARAM) {
    let event = lparam.0 as u32 & 0xffff;
    if event == WM_LBUTTONDBLCLK {
        notch::toggle_hidden(core);
    } else if event == WM_CONTEXTMENU || event == NIN_KEYSELECT {
        let (x, y) = (
            wparam.0 as u16 as i16 as i32,
            (wparam.0 >> 16) as u16 as i16 as i32,
        );
        match menu(hwnd, x, y, notch::is_hidden(core)) {
            TOGGLE => {
                notch::toggle_hidden(core);
            }
            SETTINGS => crate::app::open_settings(core, None),
            QUIT => core.out.send(ShellEvent::Quit),
            _ => {}
        }
    }
}

/// Shows the menu and returns the item chosen, 0 for none.
fn menu(hwnd: HWND, x: i32, y: i32, hidden: bool) -> usize {
    // SAFETY: the strings are static, and the menu is destroyed before returning. The menu runs its
    // own message loop; nothing is borrowed or locked across it.
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return 0;
        };
        let toggle = if hidden {
            w!("Show notch")
        } else {
            w!("Hide notch")
        };
        let _ = AppendMenuW(menu, MF_STRING, TOGGLE, toggle);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, SETTINGS, w!("Settings\u{2026}"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, QUIT, w!("Quit Blobi"));
        let side = match GetSystemMetrics(SM_MENUDROPALIGNMENT) {
            0 => TPM_LEFTALIGN,
            _ => TPM_RIGHTALIGN,
        };
        // Without the foreground the menu would not close on a click elsewhere, and without the
        // empty message afterwards it could close at once the next time (both documented).
        let _ = SetForegroundWindow(hwnd);
        let flags = side | TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY;
        let chosen = TrackPopupMenu(menu, flags, x, y, None, hwnd, None);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        chosen.0 as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_icon_image_for_the_scale() {
        let width = |size| {
            let png = image_for(ICON, size).unwrap();
            assert_eq!(&png[1..4], b"PNG");
            u32::from_be_bytes(png[16..20].try_into().unwrap())
        };
        assert_eq!(
            [16, 20, 24, 32, 40, 200].map(width),
            [16, 24, 24, 32, 48, 48]
        );
        assert!(image_for(&ICON[..20], 16).is_none());
    }
}
