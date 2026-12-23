//! Windows' side of the windows. A window procedure only writes down what happened: the app looks
//! at it once Windows is done, so nothing it does can come back to it half way.
use crate::keys;
use crate::post::WM_POST;
use blobi_ui::css::Cursor;
use blobi_ui::ui::Button;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemServices::*;
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::GetSystemMetricsForDpi;
use windows::Win32::UI::Input::Ime::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::*;

/// What happened to a window. Places are pixels from its corner.
#[derive(Debug)]
pub enum Input {
    Move(i32, i32),
    Leave,
    Down(i32, i32, Button),
    Up(i32, i32, Button),
    /// Turns of the wheel, positive down and to the right.
    Wheel(i32, i32, f32, f32),
    /// Whatever was held with the mouse is let go.
    Lost,
    Key(String, bool),
    Text(String),
    Compose(String),
    Active(bool),
    Size(i32, i32),
    Scale(f32),
    /// A drag of the window by its caption ended.
    Moved,
    Close,
}

/// What Windows asks and cannot wait for, kept at hand by the app.
#[derive(Clone, Default)]
pub struct Hints {
    pub cursor: Cursor,
    /// Where an input method puts its list.
    pub caret: Option<RECT>,
    /// A window with a frame of its own: the smallest it gets, and the caption by which it is
    /// dragged, without the places in it that take clicks.
    pub framed: Option<Framed>,
}
#[derive(Clone, Default)]
pub struct Framed {
    pub least: (i32, i32),
    pub caption: i32,
    pub holes: Vec<RECT>,
}

thread_local! {
    static INPUTS: RefCell<VecDeque<(isize, Input)>> = const { RefCell::new(VecDeque::new()) };
    static HINTS: RefCell<HashMap<isize, Hints>> = RefCell::default();
    /// The message the main loop is handing out. Any other that comes in meanwhile is from a loop
    /// inside it: a window being dragged, a menu.
    static CURRENT: Cell<(isize, u32)> = const { Cell::new((0, 0)) };
    static TRACKED: Cell<isize> = const { Cell::new(0) };
    /// Half of a character that takes two messages.
    static HALF: Cell<u16> = const { Cell::new(0) };
}

pub fn inputs() -> VecDeque<(isize, Input)> {
    INPUTS.with_borrow_mut(std::mem::take)
}
fn put(h: HWND, input: Input) {
    INPUTS.with_borrow_mut(|q| q.push_back((h.0 as isize, input)));
}
pub fn hint(h: HWND, f: impl FnOnce(&mut Hints)) {
    HINTS.with_borrow_mut(|m| f(m.entry(h.0 as isize).or_default()));
}
fn hints(h: HWND) -> Hints {
    HINTS.with_borrow(|m| m.get(&(h.0 as isize)).cloned()).unwrap_or_default()
}

/// Hands out everything that is waiting. False when the program is to end.
pub fn pump() -> bool {
    let mut m = MSG::default();
    // SAFETY: a live message struct on the thread that owns the windows.
    unsafe {
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            if m.message == WM_QUIT {
                return false;
            }
            let _ = TranslateMessage(&m);
            CURRENT.set((m.hwnd.0 as isize, m.message));
            DispatchMessageW(&m);
        }
    }
    CURRENT.set((0, 0));
    true
}

#[derive(Clone, Copy, PartialEq)]
pub enum Class {
    /// Hears for the app, and is never shown.
    Main,
    /// Shows pictures and lets everything through.
    Glass,
    /// Shows nothing and takes the mouse, the keys and files dropped on it.
    Hand,
    Framed,
}

fn instance() -> HINSTANCE {
    // SAFETY: the running program's own module.
    unsafe { GetModuleHandleW(None) }.unwrap_or_default().into()
}

pub fn create(class: Class, title: PCWSTR, at: RECT) -> Result<HWND> {
    let name = if class == Class::Framed { w!("BlobiSettings") } else { w!("BlobiNotch") };
    let quiet = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
    let (ex, style) = match class {
        Class::Main => (WS_EX_TOOLWINDOW, WS_POPUP),
        Class::Glass => (quiet | WS_EX_LAYERED | WS_EX_TRANSPARENT, WS_POPUP),
        Class::Hand => (quiet, WS_POPUP),
        Class::Framed => (WS_EX_NOREDIRECTIONBITMAP, WS_OVERLAPPEDWINDOW),
    };
    // SAFETY: static strings and a procedure with the right signature; registering a class again
    // only fails.
    unsafe {
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance(), hIcon: LoadIconW(Some(instance()), PCWSTR(std::ptr::dangling::<u16>())).unwrap_or_default(), lpszClassName: name, ..Default::default() };
        RegisterClassW(&wc);
        let h = CreateWindowExW(ex, name, title, style, at.left, at.top, at.right - at.left, at.bottom - at.top, None, None, Some(instance()), None)?;
        if class == Class::Glass {
            SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA)?;
        }
        if class == Class::Framed {
            // Keeps the shadow and the rounded corners Windows gives its own windows.
            let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cyTopHeight: 1, ..Default::default() });
            SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)?;
        }
        Ok(h)
    }
}
/// How often a second the screen a window is on refreshes.
pub fn refresh(h: HWND) -> Option<f64> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    // SAFETY: live out pointers that know their own size; the name is the one Windows just filled in.
    let known =
        unsafe { GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY), &mut info.monitorInfo).as_bool() && EnumDisplaySettingsW(PCWSTR(info.szDevice.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode).as_bool() };
    // 0 and 1 stand for "whatever the hardware does".
    (known && mode.dmDisplayFrequency > 1).then_some(mode.dmDisplayFrequency as f64)
}
pub fn destroy(h: HWND) {
    // SAFETY: a window of this thread; destroying it twice only fails.
    let _ = unsafe { DestroyWindow(h) };
    HINTS.with_borrow_mut(|m| m.remove(&(h.0 as isize)));
}

/// The shape in which a window takes the mouse; it is not there anywhere else.
pub fn shape(h: HWND, rects: &[RECT]) {
    // SAFETY: the window owns the region once it is set; the pieces are deleted here.
    unsafe {
        let all = CreateRectRgn(0, 0, 0, 0);
        for r in rects {
            let one = CreateRectRgnIndirect(r);
            CombineRgn(Some(all), Some(all), Some(one), RGN_OR);
            let _ = DeleteObject(one.into());
        }
        SetWindowRgn(h, Some(all), false);
    }
}

fn point(lp: LPARAM) -> (i32, i32) {
    ((lp.0 & 0xffff) as i16 as i32, ((lp.0 >> 16) & 0xffff) as i16 as i32)
}
fn to_client(h: HWND, (x, y): (i32, i32)) -> (i32, i32) {
    let mut p = POINT { x, y };
    // SAFETY: a live out pointer.
    let _ = unsafe { ScreenToClient(h, &mut p) };
    (p.x, p.y)
}

pub fn cursor(c: Cursor) {
    let id = match c {
        Cursor::Default => IDC_ARROW,
        Cursor::Pointer => IDC_HAND,
        Cursor::Text => IDC_IBEAM,
        Cursor::Grab | Cursor::Grabbing => IDC_SIZEALL,
        Cursor::NotAllowed => IDC_NO,
    };
    // SAFETY: a cursor of the system's.
    unsafe { SetCursor(LoadCursorW(None, id).ok()) };
}

fn text_of(h: HWND, what: IME_COMPOSITION_STRING) -> String {
    // SAFETY: the buffer is as long as asked for, and the context is given back.
    unsafe {
        let c = ImmGetContext(h);
        let n = ImmGetCompositionStringW(c, what, None, 0).max(0) as usize;
        let mut s = vec![0u16; n / 2];
        ImmGetCompositionStringW(c, what, Some(s.as_mut_ptr().cast()), n as u32);
        let _ = ImmReleaseContext(h, c);
        String::from_utf16_lossy(&s)
    }
}
fn place_ime(h: HWND) {
    let Some(r) = hints(h).caret else { return };
    // SAFETY: as above.
    unsafe {
        let c = ImmGetContext(h);
        let form = CANDIDATEFORM { dwIndex: 0, dwStyle: CFS_EXCLUDE, ptCurrentPos: POINT { x: r.left, y: r.bottom }, rcArea: r };
        let _ = ImmSetCandidateWindow(c, &form);
        let _ = ImmReleaseContext(h, c);
    }
}

fn button(msg: u32) -> Button {
    match msg {
        WM_RBUTTONDOWN | WM_RBUTTONUP => Button::Right,
        WM_MBUTTONDOWN | WM_MBUTTONUP => Button::Middle,
        _ => Button::Left,
    }
}

/// Where in a window with its own caption a point is: an edge to size it by, the caption, or inside.
fn frame_hit(h: HWND, f: &Framed, at: (i32, i32), def: LRESULT) -> LRESULT {
    // The sides and the bottom are still Windows' own.
    if def.0 != HTCLIENT as isize && def.0 != HTCAPTION as isize && def.0 != HTTOP as isize {
        return def;
    }
    let (x, y) = to_client(h, at);
    // SAFETY: plain queries about this window.
    let (zoomed, edge) = unsafe {
        let dpi = windows::Win32::UI::HiDpi::GetDpiForWindow(h);
        (IsZoomed(h).as_bool(), GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi))
    };
    let hole = f.holes.iter().any(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom);
    LRESULT(if !zoomed && y < edge && !hole {
        HTTOP
    } else if y < f.caption && !hole {
        HTCAPTION
    } else {
        HTCLIENT
    } as isize)
}

/// The frame without its caption: the window's own content reaches up to the top edge.
unsafe fn frame_size(h: HWND, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let p = &mut *(lp.0 as *mut NCCALCSIZE_PARAMS);
    let top = p.rgrc[0].top;
    let r = DefWindowProcW(h, WM_NCCALCSIZE, wp, lp);
    if r.0 != 0 {
        return r;
    }
    p.rgrc[0].top = top;
    if IsZoomed(h).as_bool() {
        // Maximised, a window hangs over the screen by its frame.
        let dpi = windows::Win32::UI::HiDpi::GetDpiForWindow(h);
        p.rgrc[0].top += GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
        // Room for a taskbar that hides itself to be called up by.
        let mut bar = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
        if SHAppBarMessage(ABM_GETSTATE, &mut bar) & ABS_AUTOHIDE as usize != 0 {
            p.rgrc[0].bottom -= 1;
        }
    }
    LRESULT(0)
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let framed = || HINTS.with_borrow(|m| m.get(&(h.0 as isize)).and_then(|h| h.framed.clone()));
    match msg {
        WM_POST | WM_TIMER => {
            // Handed out by the main loop: it looks for itself next. Otherwise some other loop has
            // the thread, and the app is kept going from in here.
            if CURRENT.get() != (h.0 as isize, msg) {
                if crate::app::turn_within() {
                    SetTimer(Some(h), 1, 10, None);
                }
            } else {
                let _ = KillTimer(Some(h), 1);
            }
            return LRESULT(0);
        }
        WM_ENTERSIZEMOVE | WM_ENTERMENULOOP => crate::app::wake(),
        WM_EXITSIZEMOVE => put(h, Input::Moved),
        WM_MOUSEMOVE => {
            if TRACKED.get() != h.0 as isize {
                TRACKED.set(h.0 as isize);
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
            }
            let (x, y) = point(lp);
            put(h, Input::Move(x, y));
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            TRACKED.set(0);
            put(h, Input::Leave);
            return LRESULT(0);
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            SetCapture(h);
            let (x, y) = point(lp);
            put(h, Input::Down(x, y, button(msg)));
            return LRESULT(0);
        }
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => {
            let (x, y) = point(lp);
            put(h, Input::Up(x, y, button(msg)));
            let others = MODIFIERKEYS_FLAGS(wp.0 as u32) & (MK_LBUTTON | MK_RBUTTON | MK_MBUTTON);
            if others.0 == 0 {
                let _ = ReleaseCapture();
            }
            return LRESULT(0);
        }
        // After a button came up this says nothing new.
        WM_CAPTURECHANGED => put(h, Input::Lost),
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let turns = ((wp.0 >> 16) & 0xffff) as i16 as f32 / WHEEL_DELTA as f32;
            let (x, y) = to_client(h, point(lp));
            put(h, if msg == WM_MOUSEWHEEL { Input::Wheel(x, y, 0.0, -turns) } else { Input::Wheel(x, y, turns, 0.0) });
            return LRESULT(0);
        }
        // Whether a click brings the keyboard along is for the app to say.
        WM_MOUSEACTIVATE if framed().is_none() => return LRESULT(MA_NOACTIVATE as isize),
        WM_SETCURSOR if (lp.0 & 0xffff) as u32 == HTCLIENT => {
            cursor(hints(h).cursor);
            return LRESULT(1);
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let key = VIRTUAL_KEY(wp.0 as u16);
            if key != VK_PROCESSKEY {
                put(h, Input::Key(keys::name(key, (lp.0 >> 16) as u32 & 0xff), lp.0 & (1 << 30) != 0));
            }
            if msg == WM_KEYDOWN {
                return LRESULT(0);
            }
        }
        WM_CHAR => {
            let c = wp.0 as u16;
            if (0xd800..0xdc00).contains(&c) {
                HALF.set(c);
            } else {
                let s = if (0xdc00..0xe000).contains(&c) { String::from_utf16_lossy(&[HALF.take(), c]) } else { String::from_utf16_lossy(&[c]) };
                if s.chars().all(|c| !c.is_control()) {
                    put(h, Input::Text(s));
                }
            }
            return LRESULT(0);
        }
        // The page shows the text being composed itself.
        WM_IME_SETCONTEXT => return DefWindowProcW(h, msg, wp, LPARAM(lp.0 & !(ISC_SHOWUICOMPOSITIONWINDOW as isize))),
        WM_IME_STARTCOMPOSITION => {
            place_ime(h);
            return LRESULT(0);
        }
        WM_IME_COMPOSITION => {
            if lp.0 as u32 & GCS_RESULTSTR.0 != 0 {
                put(h, Input::Compose(String::new()));
                put(h, Input::Text(text_of(h, GCS_RESULTSTR)));
            }
            if lp.0 as u32 & GCS_COMPSTR.0 != 0 {
                put(h, Input::Compose(text_of(h, GCS_COMPSTR)));
                place_ime(h);
            }
            return LRESULT(0);
        }
        WM_IME_ENDCOMPOSITION => {
            put(h, Input::Compose(String::new()));
            return LRESULT(0);
        }
        WM_ACTIVATE => {
            put(h, Input::Active(wp.0 & 0xffff != WA_INACTIVE as usize));
            if framed().is_none() {
                return LRESULT(0);
            }
        }
        WM_SIZE if wp.0 as u32 != SIZE_MINIMIZED => {
            let (w, hh) = point(lp);
            put(h, Input::Size(w, hh));
        }
        WM_DPICHANGED => {
            put(h, Input::Scale((wp.0 & 0xffff) as f32 / 96.0));
            if framed().is_some() {
                let r = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            return LRESULT(0);
        }
        WM_CLOSE => {
            put(h, Input::Close);
            return LRESULT(0);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_NCCALCSIZE if wp.0 != 0 && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 => return frame_size(h, wp, lp),
        WM_NCHITTEST => {
            if let Some(f) = framed() {
                return frame_hit(h, &f, point(lp), DefWindowProcW(h, msg, wp, lp));
            }
        }
        WM_GETMINMAXINFO => {
            if let Some(f) = framed() {
                (*(lp.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: f.least.0, y: f.least.1 };
                return LRESULT(0);
            }
        }
        WM_SETTINGCHANGE | WM_POWERBROADCAST => crate::app::note(msg, wp, lp),
        _ => {}
    }
    DefWindowProcW(h, msg, wp, lp)
}
