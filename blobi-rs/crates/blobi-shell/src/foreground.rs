//! What is in front (fullscreen.ts): hides the notch for a fullscreen window and tucks it away from
//! a browser's tabs.
//!
//! Two `SetWinEventHook` hooks on the UI thread, no polling: the foreground window changing, and the
//! foreground window's own thread moving or resizing a window, which is how F11 and a video's
//! fullscreen show up without the foreground changing.
use crate::core::Core;
use crate::events::RectPx;
use crate::util::from_wide;
use crate::window;
use blobi_core::Value;
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsZoomed,
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_FOREGROUND, OBJID_WINDOW, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS,
};

/// Browsers, by process name: their tabs and address bar sit right under the notch.
const BROWSERS: &[&str] = &["chrome", "msedge", "firefox", "brave", "opera", "vivaldi"];
/// The window in front.
#[derive(Clone, Debug, PartialEq)]
pub struct Fg {
    pub fullscreen: bool,
    pub monitor: RectPx,
    /// Process name, lower case, without ".exe".
    pub exe: String,
}

impl Fg {
    /// Nothing in front on any display: every notch shown and untucked.
    pub fn none() -> Self {
        Fg {
            fullscreen: false,
            monitor: RectPx::default(),
            exe: String::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opts {
    pub hide_on_fullscreen: bool,
    pub tuck_for_browsers: bool,
}

pub fn opts_from(settings: &serde_json::Map<String, Value>) -> Opts {
    let is = |key: &str, value: bool| settings.get(key) == Some(&Value::Bool(value));
    Opts {
        hide_on_fullscreen: !is("hideOnFullscreen", false),
        tuck_for_browsers: is("tuckForBrowsers", true),
    }
}

impl Opts {
    /// No setting needs the hooks.
    fn idle(&self) -> bool {
        !self.hide_on_fullscreen && !self.tuck_for_browsers
    }
}

/// F11 or a video's fullscreen: the window covers the display and is NOT maximized. A maximized one
/// can cover it too (auto-hidden taskbar, or its border reaching past the work area).
fn is_fullscreen(window: RectPx, monitor: RectPx, desktop: bool, zoomed: bool) -> bool {
    !desktop
        && !zoomed
        && window.x <= monitor.x + 2
        && window.y <= monitor.y + 2
        && window.right() >= monitor.right() - 2
        && window.bottom() >= monitor.bottom() - 2
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decision {
    pub hide: bool,
    pub tuck: bool,
}

/// What a notch on `display` does for the window in front. Only the one on that window's display
/// reacts to it.
pub fn decide(o: &Opts, fg: &Fg, display: RectPx) -> Decision {
    let m = fg.monitor;
    let here = m.x < display.right()
        && m.right() > display.x
        && m.y < display.bottom()
        && m.bottom() > display.y;
    let browser = BROWSERS.contains(&fg.exe.as_str());
    let hide = o.hide_on_fullscreen && fg.fullscreen && here;
    Decision {
        hide,
        tuck: o.tuck_for_browsers && browser && here && !hide,
    }
}

/// What does not change while the same window stays in front, so that a window being dragged costs
/// a rectangle comparison per move and not a process lookup.
struct Front {
    hwnd: HWND,
    /// One of Blobi's own windows.
    own: bool,
    /// The desktop or a taskbar.
    desktop: bool,
    exe: String,
    /// What was last reported for it.
    last: Option<Fg>,
}

#[derive(Default)]
struct Hooks {
    foreground: Cell<HWINEVENTHOOK>,
    location: Cell<HWINEVENTHOOK>,
    front: RefCell<Option<Front>>,
}

thread_local! {
    static HOOKS: Hooks = Hooks::default();
}

fn unhook(slot: &Cell<HWINEVENTHOOK>) {
    let hook = slot.take();
    if !hook.is_invalid() {
        // SAFETY: set by SetWinEventHook on this thread, and taken out of its slot.
        unsafe {
            let _ = UnhookWinEvent(hook);
        }
    }
}

/// Follows the settings: hooks while one of them needs it, nothing otherwise. UI thread only.
pub fn configure(core: &Arc<Core>) {
    let opts = opts_from(&core.settings());
    if opts.idle() {
        stop();
        core.with_notch(|s| ((), s.set_foreground(Fg::none())));
    }
    core.with_notch(|s| ((), s.set_opts(opts)));
    if !opts.idle() && HOOKS.with(|h| h.foreground.get().is_invalid()) {
        // SAFETY: a callback without a module is allowed for out-of-context hooks.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(on_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        if hook.is_invalid() {
            eprintln!("[foreground] the window watch could not start");
        }
        HOOKS.with(|h| h.foreground.set(hook));
        recheck(core);
    }
}

pub fn stop() {
    HOOKS.with(|h| {
        unhook(&h.foreground);
        unhook(&h.location);
        h.front.take();
    });
}

/// Looks again from scratch: after waking up, or when the displays changed.
pub fn recheck(core: &Arc<Core>) {
    if HOOKS.with(|h| h.foreground.get().is_invalid()) {
        return;
    }
    // SAFETY: no preconditions.
    let hwnd = unsafe { GetForegroundWindow() };
    look_at(hwnd);
    evaluate(core);
}

unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    let Some(core) = window::core() else { return };
    if event == EVENT_SYSTEM_FOREGROUND {
        look_at(hwnd);
        evaluate(&core);
    } else if object == OBJID_WINDOW.0
        && HOOKS.with(|h| h.front.borrow().as_ref().is_some_and(|f| f.hwnd == hwnd))
    {
        evaluate(&core);
    }
}

/// `hwnd` is in front now: identify it, and listen for its thread's windows moving.
fn look_at(hwnd: HWND) {
    let mut pid = 0u32;
    // SAFETY: a stale or null handle gives thread 0; `pid` is valid for writing.
    let thread = unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    HOOKS.with(|h| {
        unhook(&h.location);
        if thread == 0 {
            h.front.replace(None);
            return;
        }
        // SAFETY: no preconditions.
        let own = pid == unsafe { GetCurrentProcessId() };
        if !own {
            // SAFETY: as for the foreground hook.
            h.location.set(unsafe {
                SetWinEventHook(
                    EVENT_OBJECT_LOCATIONCHANGE,
                    EVENT_OBJECT_LOCATIONCHANGE,
                    None,
                    Some(on_event),
                    0,
                    thread,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                )
            });
        }
        let mut class = [0u16; 64];
        // SAFETY: the buffer's length goes with it.
        unsafe { GetClassNameW(hwnd, &mut class) };
        let desktop = [
            "Progman",
            "WorkerW",
            "Shell_TrayWnd",
            "Shell_SecondaryTrayWnd",
        ]
        .contains(&from_wide(&class).as_str());
        let exe = if own {
            String::new()
        } else {
            process_name(pid)
        };
        h.front.replace(Some(Front {
            hwnd,
            own,
            desktop,
            exe,
            last: None,
        }));
    });
}

fn process_name(pid: u32) -> String {
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    // SAFETY: the handle is closed before returning, and `len` states the buffer's length.
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let path = PWSTR(buf.as_mut_ptr());
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, path, &mut len).is_ok();
        let _ = CloseHandle(process);
        if !ok {
            return String::new();
        }
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    let stem = std::path::Path::new(&path).file_stem();
    stem.map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// Reports the window in front when something about it changed.
fn evaluate(core: &Arc<Core>) {
    let news = HOOKS.with(|h| {
        let mut front = h.front.borrow_mut();
        let Some(f) = front.as_mut() else {
            return Some(Fg::none());
        };
        if f.own {
            // Blobi itself, hovered or clicked: everything stays as it was.
            return None;
        }
        let now = measure(f);
        if f.last.as_ref() == Some(&now) {
            return None;
        }
        f.last = Some(now.clone());
        Some(now)
    });
    if let Some(fg) = news {
        core.with_notch(|s| ((), s.set_foreground(fg)));
    }
}

fn measure(f: &Front) -> Fg {
    let px = |r: RECT| RectPx {
        x: r.left,
        y: r.top,
        width: r.right - r.left,
        height: r.bottom - r.top,
    };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let mut rect = RECT::default();
    // SAFETY: a window that is gone makes these fail, not misbehave; the outputs are valid, and
    // the DPI context (real pixels on every display) only concerns this thread and is put back.
    let (on_monitor, has_rect, zoomed) = unsafe {
        let old = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let monitor = MonitorFromWindow(f.hwnd, MONITOR_DEFAULTTONEAREST);
        let result = (
            GetMonitorInfoW(monitor, &mut info).as_bool(),
            GetWindowRect(f.hwnd, &mut rect).is_ok(),
            IsZoomed(f.hwnd).as_bool(),
        );
        SetThreadDpiAwarenessContext(old);
        result
    };
    if !on_monitor {
        return Fg::none();
    }
    let monitor = px(info.rcMonitor);
    Fg {
        fullscreen: has_rect && is_fullscreen(px(rect), monitor, f.desktop, zoomed),
        monitor,
        exe: f.exe.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const MON: RectPx = RectPx {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };

    fn opts(v: Value) -> Opts {
        opts_from(v.as_object().unwrap())
    }

    fn fg(fullscreen: bool, exe: &str) -> Fg {
        Fg {
            fullscreen,
            monitor: MON,
            exe: exe.into(),
        }
    }

    #[test]
    fn fullscreen_covers_the_display_and_is_neither_maximized_nor_the_desktop() {
        let px = |x, y, width, height| RectPx {
            x,
            y,
            width,
            height,
        };
        assert!(is_fullscreen(MON, MON, false, false));
        assert!(is_fullscreen(px(-1, -1, 1922, 1082), MON, false, false));
        assert!(!is_fullscreen(MON, MON, false, true));
        assert!(!is_fullscreen(MON, MON, true, false));
        assert!(!is_fullscreen(px(0, 0, 1920, 1040), MON, false, false));
    }

    #[test]
    fn by_default_only_fullscreen_hides_it() {
        let o = opts(json!({}));
        assert!(decide(&o, &fg(true, "vlc"), MON).hide);
        let nothing = Decision {
            hide: false,
            tuck: false,
        };
        assert_eq!(decide(&o, &fg(false, "vlc"), MON), nothing);
        assert_eq!(decide(&o, &Fg::none(), MON), nothing);
        assert_eq!(
            decide(&o, &fg(true, "chrome"), RectPx { x: 1920, ..MON }),
            nothing
        );
    }

    #[test]
    fn hooks_are_needed_unless_every_setting_is_off() {
        assert!(opts(json!({ "hideOnFullscreen": false })).idle());
        assert!(!opts(json!({})).idle());
        assert!(!opts(json!({
            "hideOnFullscreen": false, "tuckForBrowsers": true
        }))
        .idle());
    }
}
