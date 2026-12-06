//! Port of `main/fullscreen.ts`: hide the notch for a fullscreen window, tuck it away from a
//! browser's tabs, and inset its icons from a title bar's right-hand buttons.
//!
//! The persistent PowerShell + C# poller (300ms, ~80 MB) is replaced by `SetWinEventHook`:
//! EVENT_SYSTEM_FOREGROUND for the foreground window changing, and EVENT_OBJECT_LOCATIONCHANGE
//! scoped to the foreground window's thread for F11 / video fullscreen (a window that goes
//! fullscreen without changing foreground). Nothing runs while nothing changes.
use tauri::Manager;
use super::{current_settings, display, sh, visibility, win};
use blobi_core::Value;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::LazyLock;
use windows::Win32::Foundation::{CloseHandle, HWND, WPARAM, LPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Browsers, by process name: their tabs and address bar sit right under the notch.
pub const BROWSERS: &[&str] = &["chrome", "msedge", "firefox", "brave", "opera", "vivaldi"];
/// Apps whose title-bar controls sit under our top-right menu strip (browsers + common IDEs).
pub const RESERVE_RIGHT_CHROME: &[&str] =
    &["chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "cursor", "code", "electron", "windowsterminal", "applicationframehost"];

/// l, t, r, b in device pixels.
pub type Edges = [i32; 4];

#[derive(Clone, Debug, PartialEq)]
pub struct Fg {
    pub fullscreen: bool,
    pub monitor: Edges,
    pub exe: String,
}

impl Fg {
    /// Nothing in front on any monitor: every notch shown and untucked.
    pub fn none() -> Self {
        Fg { fullscreen: false, monitor: [0; 4], exe: String::new() }
    }
}

/// Fullscreen is F11 or a video's fullscreen: the window exactly covers the monitor and is NOT
/// maximized. A maximized window can cover it too (auto-hide taskbar, or its 8px border
/// overshooting the work area), which is why `zoomed` is checked, not just the rect.
pub fn is_fullscreen(window: Edges, monitor: Edges, shell: bool, zoomed: bool) -> bool {
    !shell && !zoomed && window[0] <= monitor[0] + 2 && window[1] <= monitor[1] + 2 && window[2] >= monitor[2] - 2 && window[3] >= monitor[3] - 2
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opts {
    pub hide_on_fullscreen: bool,
    pub tuck_for_browsers: bool,
    pub avoid_controls: bool,
}

pub fn opts_from(settings: &serde_json::Map<String, Value>) -> Opts {
    Opts {
        hide_on_fullscreen: settings.get("hideOnFullscreen") != Some(&Value::Bool(false)),
        tuck_for_browsers: settings.get("tuckForBrowsers") == Some(&Value::Bool(true)),
        avoid_controls: settings.get("menuBarAvoidControls") != Some(&Value::Bool(false)),
    }
}

impl Opts {
    /// No setting needs the watcher.
    pub fn idle(&self) -> bool {
        !self.hide_on_fullscreen && !self.tuck_for_browsers && !self.avoid_controls
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decision {
    pub hide: bool,
    pub tuck: bool,
    pub reserve: bool,
}

/// What one notch does for the foreground window. `display` is its display's bounds; only the
/// notch on the foreground window's monitor reacts to it.
pub fn decide(o: &Opts, fg: &Fg, display: Option<Edges>) -> Decision {
    let on_display = display.is_some_and(|d| fg.monitor[0] < d[2] && fg.monitor[2] > d[0] && fg.monitor[1] < d[3] && fg.monitor[3] > d[1]);
    let exe = fg.exe.to_lowercase();
    let hide = o.hide_on_fullscreen && fg.fullscreen && on_display;
    Decision {
        hide,
        tuck: o.tuck_for_browsers && BROWSERS.contains(&exe.as_str()) && on_display && !hide,
        reserve: o.avoid_controls && on_display && !hide && RESERVE_RIGHT_CHROME.contains(&exe.as_str()),
    }
}

static LAST: Mutex<Option<Fg>> = Mutex::new(None);
static TUCKED: LazyLock<Mutex<HashMap<String, bool>>> = LazyLock::new(Default::default);
static RESERVE: LazyLock<Mutex<HashMap<String, bool>>> = LazyLock::new(Default::default);
static WATCH_TID: AtomicU32 = AtomicU32::new(0);
static LOCATION_HOOK: AtomicIsize = AtomicIsize::new(0);

/// Whether this notch is tucked right now, for a renderer that just loaded.
pub fn is_tucked(label: &str) -> bool {
    TUCKED.lock().get(label).copied().unwrap_or(false)
}

/// Whether the menu bar should inset from the right edge (browser / IDE window controls).
pub fn should_reserve_chrome(label: &str) -> bool {
    RESERVE.lock().get(label).copied().unwrap_or(false)
}

fn apply(fg: &Fg) {
    let s = sh();
    let o = opts_from(&current_settings());
    let mons = display::monitors();
    // The native pill (shown while the notch sleeps) steps aside for a fullscreen app too.
    for m in &mons {
        let b = [m.pos.0, m.pos.1, m.pos.0 + m.size.0 as i32, m.pos.1 + m.size.1 as i32];
        super::native::set_covered(&m.id, decide(&o, fg, Some(b)).hide);
    }
    for (display_id, label) in display::notches() {
        let Some(w) = s.app.get_webview_window(&label) else { continue };
        let Some(h) = win::hwnd(&w) else { continue };
        let bounds = mons
            .iter()
            .find(|m| m.id == display_id)
            .map(|m| [m.pos.0, m.pos.1, m.pos.0 + m.size.0 as i32, m.pos.1 + m.size.1 as i32]);
        let d = decide(&o, fg, bounds);

        let visible = win::is_visible(h);
        if d.hide && visible {
            let _ = w.hide();
        } else if !d.hide && !visible && !visibility::is_hidden() {
            // Back from a fullscreen app (never over a notch the user hid themselves).
            win::show_inactive(&w);
            win::assert_topmost(h);
            win::make_tool_window(h);
        }

        if is_tucked(&label) != d.tuck {
            TUCKED.lock().insert(label.clone(), d.tuck);
            s.host.emit_to(&label, "notch:tucked", vec![Value::Bool(d.tuck)]);
        }
        if should_reserve_chrome(&label) != d.reserve {
            RESERVE.lock().insert(label.clone(), d.reserve);
            s.host.emit_to(&label, "notch:reserve-chrome", vec![Value::Bool(d.reserve)]);
        }
    }
}

fn handle(fg: Fg) {
    *LAST.lock() = Some(fg.clone());
    apply(&fg);
}

/// Starts the watcher when a setting needs it and stops it when none does.
pub fn check_and_apply() {
    let o = opts_from(&current_settings());
    if o.idle() {
        stop_watch();
        // Nothing in front on any monitor: every notch shown and untucked.
        handle(Fg::none());
        return;
    }
    start_watch();
    let last = LAST.lock().clone();
    if let Some(fg) = last {
        apply(&fg);
    }
}

/// Its first reading waits a moment so the notch paints first.
pub fn start_after_paint() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(2));
        check_and_apply();
    });
}

fn exe_stem(hwnd: HWND) -> String {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(process);
        if !ok {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        std::path::Path::new(&path).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default()
    }
}

fn text_of(f: impl FnOnce(&mut [u16]) -> i32) -> String {
    let mut buf = [0u16; 256];
    let n = f(&mut buf).max(0) as usize;
    String::from_utf16_lossy(&buf[..n.min(buf.len())])
}

/// `None` is "self": Blobi is in front (hovered or clicked), keep everything as it was.
fn query_foreground() -> Option<Fg> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return Some(Fg::none());
        }
        let class = text_of(|b| GetClassNameW(hwnd, b));
        let shell = matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd");
        let title = text_of(|b| GetWindowTextW(hwnd, b));
        if title.starts_with("Blobi") || title.starts_with("NotchForYou") {
            return None;
        }
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
            return Some(Fg::none());
        }
        let m = mi.rcMonitor;
        let monitor = [m.left, m.top, m.right, m.bottom];
        let fullscreen = win::window_rect(hwnd)
            .map(|r| is_fullscreen([r.left, r.top, r.right, r.bottom], monitor, shell, IsZoomed(hwnd).as_bool()))
            .unwrap_or(false);
        Some(Fg { fullscreen, monitor, exe: exe_stem(hwnd) })
    }
}

fn evaluate() {
    let Some(fg) = query_foreground() else { return };
    if LAST.lock().as_ref() == Some(&fg) {
        return;
    }
    handle(fg);
}

unsafe extern "system" fn on_event(_hook: HWINEVENTHOOK, event: u32, hwnd: HWND, id_object: i32, _child: i32, _thread: u32, _time: u32) {
    if event == EVENT_SYSTEM_FOREGROUND {
        retarget_location_hook(hwnd);
        evaluate();
    } else if event == EVENT_OBJECT_LOCATIONCHANGE && id_object == OBJID_WINDOW.0 && hwnd == GetForegroundWindow() {
        evaluate();
    }
}

/// Location changes are only listened to for the foreground window's own thread.
fn retarget_location_hook(fg: HWND) {
    unsafe {
        let old = LOCATION_HOOK.swap(0, Ordering::SeqCst);
        if old != 0 {
            let _ = UnhookWinEvent(HWINEVENTHOOK(old as *mut _));
        }
        if fg.0.is_null() {
            return;
        }
        let tid = GetWindowThreadProcessId(fg, None);
        let h = SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(on_event), 0, tid, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        LOCATION_HOOK.store(h.0 as isize, Ordering::SeqCst);
    }
}

pub fn start_watch() {
    if WATCH_TID.load(Ordering::SeqCst) != 0 {
        return;
    }
    // Claimed before the thread runs, so two callers cannot both start one.
    WATCH_TID.store(u32::MAX, Ordering::SeqCst);
    let spawned = std::thread::Builder::new().name("fullscreen-watch".into()).spawn(|| unsafe {
        WATCH_TID.store(GetCurrentThreadId(), Ordering::SeqCst);
        let fg_hook = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(on_event), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        retarget_location_hook(GetForegroundWindow());
        // The state of whatever is in front right now.
        evaluate();
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = UnhookWinEvent(fg_hook);
        let old = LOCATION_HOOK.swap(0, Ordering::SeqCst);
        if old != 0 {
            let _ = UnhookWinEvent(HWINEVENTHOOK(old as *mut _));
        }
    });
    if spawned.is_err() {
        WATCH_TID.store(0, Ordering::SeqCst);
    }
}

pub fn stop_watch() {
    let tid = WATCH_TID.swap(0, Ordering::SeqCst);
    if tid != 0 && tid != u32::MAX {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const MON: Edges = [0, 0, 1920, 1080];

    #[test]
    fn fullscreen_needs_cover_not_maximized_not_shell() {
        assert!(is_fullscreen([0, 0, 1920, 1080], MON, false, false));
        assert!(is_fullscreen([-1, -1, 1921, 1081], MON, false, false));
        assert!(!is_fullscreen([0, 0, 1920, 1080], MON, false, true));
        assert!(!is_fullscreen([0, 0, 1920, 1080], MON, true, false));
        assert!(!is_fullscreen([0, 0, 1920, 1040], MON, false, false));
    }

    fn fg(fullscreen: bool, exe: &str) -> Fg {
        Fg { fullscreen, monitor: MON, exe: exe.into() }
    }

    #[test]
    fn defaults_hide_on_fullscreen_and_reserve_chrome() {
        let o = opts_from(&serde_json::Map::new());
        assert!(o.hide_on_fullscreen && !o.tuck_for_browsers && o.avoid_controls);
        assert!(decide(&o, &fg(true, "vlc"), Some(MON)).hide);
        assert!(!decide(&o, &fg(false, "vlc"), Some(MON)).hide);
        let d = decide(&o, &fg(false, "Code"), Some(MON));
        assert!(d.reserve && !d.tuck);
    }

    #[test]
    fn only_the_foreground_monitor_reacts() {
        let o = opts_from(&serde_json::Map::new());
        let other: Edges = [1920, 0, 3840, 1080];
        assert_eq!(decide(&o, &fg(true, "chrome"), Some(other)), Decision { hide: false, tuck: false, reserve: false });
        assert_eq!(decide(&o, &fg(true, "chrome"), None), Decision { hide: false, tuck: false, reserve: false });
    }

    #[test]
    fn tuck_for_browsers_unless_hidden() {
        let s = json!({ "tuckForBrowsers": true }).as_object().cloned().unwrap();
        let o = opts_from(&s);
        let d = decide(&o, &fg(false, "msedge"), Some(MON));
        assert!(d.tuck && d.reserve && !d.hide);
        // A fullscreen browser hides the notch rather than tucking it.
        let d = decide(&o, &fg(true, "msedge"), Some(MON));
        assert!(d.hide && !d.tuck && !d.reserve);
        assert!(!decide(&o, &fg(false, "notepad"), Some(MON)).tuck);
    }

    #[test]
    fn watcher_idle_only_when_every_setting_is_off() {
        let s = json!({ "hideOnFullscreen": false, "menuBarAvoidControls": false }).as_object().cloned().unwrap();
        assert!(opts_from(&s).idle());
        let s = json!({ "hideOnFullscreen": false, "menuBarAvoidControls": false, "tuckForBrowsers": true }).as_object().cloned().unwrap();
        assert!(!opts_from(&s).idle());
    }
}
