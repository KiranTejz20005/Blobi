//! The clipboard, for text fields and copy buttons.
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::CF_UNICODETEXT;

/// Another program may have it open for a moment.
fn open(owner: HWND) -> bool {
    for n in 0..5 {
        // SAFETY: a window of this thread.
        if unsafe { OpenClipboard(Some(owner)) }.is_ok() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(n * 5));
    }
    false
}

pub fn write(owner: HWND, text: &str) {
    if !open(owner) {
        return;
    }
    let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // SAFETY: the block is as long as what is copied into it; the clipboard owns it once it is set.
    unsafe {
        let _ = EmptyClipboard();
        if let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2) {
            let p = GlobalLock(h) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(text.as_ptr(), p, text.len());
                let _ = GlobalUnlock(h);
                let _ = SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(h.0)));
            }
        }
        let _ = CloseClipboard();
    }
}

pub fn read(owner: HWND) -> String {
    if !open(owner) {
        return String::new();
    }
    // SAFETY: read within its size while the clipboard is open.
    unsafe {
        let text = GetClipboardData(CF_UNICODETEXT.0 as u32).ok().and_then(|h| {
            let h = HGLOBAL(h.0);
            let p = GlobalLock(h) as *const u16;
            if p.is_null() {
                return None;
            }
            let all = std::slice::from_raw_parts(p, GlobalSize(h) / 2);
            let s = String::from_utf16_lossy(all.split(|c| *c == 0).next().unwrap_or_default());
            let _ = GlobalUnlock(h);
            Some(s)
        });
        let _ = CloseClipboard();
        text.unwrap_or_default()
    }
}
