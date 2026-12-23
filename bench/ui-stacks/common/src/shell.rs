//! Minimal Win32 shell shared by the candidates that own their window: a
//! click-through, no-activate, topmost popup and an UpdateLayeredWindow surface.
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::time::Duration;
use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        _ => DefWindowProcW(h, m, w, l),
    }
}

pub fn dpi_aware() {
    use windows_sys::Win32::UI::HiDpi::*;
    // SAFETY: documented process-wide call, made before any window exists.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// Hidden window at the shared position. `composition` drops the redirection
/// surface so a DirectComposition tree supplies all of the pixels.
pub fn create_window(composition: bool) -> HWND {
    let (x, y) = crate::window_pos();
    let class: Vec<u16> = "blobi-ui-bench\0".encode_utf16().collect();
    let title: Vec<u16> = "blobi ui bench\0".encode_utf16().collect();
    let mut ex = WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_LAYERED;
    if composition {
        ex |= WS_EX_NOREDIRECTIONBITMAP;
    }
    // SAFETY: strings are NUL-terminated and outlive the calls; the class is
    // registered first (a repeat registration fails harmlessly).
    unsafe {
        let inst = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = inst;
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            ex, class.as_ptr(), title.as_ptr(), WS_POPUP,
            x, y, crate::WIN_W as i32, crate::WIN_H as i32,
            null_mut(), null_mut(), inst, null(),
        );
        assert!(!h.is_null(), "CreateWindowExW");
        if composition {
            SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
        }
        h
    }
}

pub fn show(h: HWND) {
    // SAFETY: h is a window of this thread.
    unsafe {
        SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}
pub fn hide(h: HWND) {
    // SAFETY: as above.
    unsafe { ShowWindow(h, SW_HIDE) };
}

/// Drain messages, then sleep until `d` passes or a message/handle arrives.
pub fn pump(d: Duration, handles: &[HANDLE]) {
    // SAFETY: m is a valid MSG; handles stay alive for the call.
    unsafe {
        if !d.is_zero() || !handles.is_empty() {
            let ms = if handles.is_empty() { d.as_millis() as u32 + 1 } else { 1000 };
            MsgWaitForMultipleObjectsEx(handles.len() as u32, handles.as_ptr(), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
        let mut m: MSG = std::mem::zeroed();
        while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

/// Block until DWM's next composition pass.
pub fn vsync() {
    // SAFETY: no preconditions.
    unsafe { DwmFlush() };
}

/// A premultiplied BGRA DIB plus the memory DC it is selected into.
pub struct Ulw {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    pub w: i32,
    pub h: i32,
}

impl Ulw {
    pub fn new(w: i32, h: i32) -> Ulw {
        // SAFETY: bi describes a top-down 32-bit DIB; every handle is checked
        // or freed in Drop.
        unsafe {
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = w;
            bi.bmiHeader.biHeight = -h;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            let dc = CreateCompatibleDC(null_mut());
            let mut bits: *mut c_void = null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bmp.is_null() && !bits.is_null(), "CreateDIBSection");
            let old = SelectObject(dc, bmp);
            Ulw { dc, bmp, old, bits: bits as *mut u8, w, h }
        }
    }
    pub fn pixels(&mut self) -> &mut [u8] {
        // SAFETY: the DIB holds w*h*4 bytes and lives as long as self. GdiFlush
        // completes batched GDI writes first.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize)
        }
    }
    /// Show the whole surface with its top-left at window offset (dx, 0).
    pub fn present(&self, hwnd: HWND, dx: i32) {
        let (x, y) = crate::window_pos();
        let dst = POINT { x: x + dx, y };
        let src = POINT { x: 0, y: 0 };
        let size = SIZE { cx: self.w, cy: self.h };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: all pointers are to live locals, hwnd is layered.
        let ok = unsafe { UpdateLayeredWindow(hwnd, null_mut(), &dst, &size, self.dc, &src, 0, &blend, ULW_ALPHA) };
        assert!(ok != 0, "UpdateLayeredWindow");
    }
}

impl Drop for Ulw {
    fn drop(&mut self) {
        // SAFETY: handles came from new() and are released once.
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

/// Give a toolkit-created window the same styles as `create_window`.
/// OpenGL windows must pass `layered = false`: with WS_EX_LAYERED they stayed
/// invisible on the test machine (NVIDIA 621.47), attributes set or not. They
/// are then not click-through, only no-activate.
pub fn harden(hwnd: HWND, layered: bool) {
    // SAFETY: hwnd is a live window of this process.
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let mut add = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        if layered {
            add |= WS_EX_TRANSPARENT | WS_EX_LAYERED;
        }
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | add as isize);
        if layered {
            SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
        }
    }
}
