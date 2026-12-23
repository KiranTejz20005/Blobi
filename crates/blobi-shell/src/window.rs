//! One hidden window on the UI thread. It receives what Windows only tells windows: display and
//! taskbar changes, sleep, sign-out, hotkeys and the tray icon. Other threads reach the UI thread
//! through it.
use crate::core::Core;
use crate::{app, display, foreground, hotkeys, textscale, tray};
use std::cell::RefCell;
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, KillTimer, PostMessageW, RegisterClassW,
    RegisterWindowMessageW, SendMessageTimeoutW, SetTimer, PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND,
    SMTO_NORMAL, SPI_SETNONCLIENTMETRICS, SPI_SETWORKAREA, WINDOW_STYLE, WM_APP, WM_DISPLAYCHANGE,
    WM_DPICHANGED, WM_ENDSESSION, WM_HOTKEY, WM_POWERBROADCAST, WM_SETTINGCHANGE, WM_TIMER,
    WNDCLASSW, WS_EX_TOOLWINDOW,
};

const WM_TASKS: u32 = WM_APP + 1;
pub const WM_TRAY: u32 = WM_APP + 2;
pub const WM_TEXT_SCALE: u32 = WM_APP + 3;
const WM_STOP: u32 = WM_APP + 4;

const CLASS: PCWSTR = w!("BlobiShell");
/// Tells the instance started by the user from a sandboxed one.
pub const TITLE: PCWSTR = w!("Blobi shell");
const SANDBOX_TITLE: PCWSTR = w!("Blobi shell (sandbox)");

const SYNC_TIMER: usize = 1;
/// A display change sends a burst of messages; one look when it settles.
const SETTLE_MS: u32 = 300;

thread_local! {
    static CORE: RefCell<Option<Arc<Core>>> = const { RefCell::new(None) };
}

/// The shell of this thread, for callbacks that carry no context.
pub fn core() -> Option<Arc<Core>> {
    CORE.with_borrow(Clone::clone)
}

pub fn hwnd(core: &Core) -> Option<HWND> {
    match core.hwnd.load(Ordering::Acquire) {
        0 => None,
        h => Some(HWND(h as *mut _)),
    }
}

/// Explorer broadcasts this when it (re)creates the taskbar.
fn taskbar_created() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    // SAFETY: a static NUL-terminated string.
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

/// Sent by a second launch before it ends.
pub fn show_yourself() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    // SAFETY: a static NUL-terminated string.
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("BlobiShowYourself")) })
}

/// Sent by an installer, through `Blobi.exe --quit`, before it replaces the program.
pub fn quit_yourself() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    // SAFETY: a static NUL-terminated string.
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("BlobiQuitYourself")) })
}

/// The running instance's window, if it has one yet.
pub fn find_other() -> Option<HWND> {
    // SAFETY: static NUL-terminated strings.
    unsafe { windows::Win32::UI::WindowsAndMessaging::FindWindowW(CLASS, TITLE) }.ok()
}

pub fn create(core: &Arc<Core>) -> Result<HWND, String> {
    let title = if core.sandbox { SANDBOX_TITLE } else { TITLE };
    // SAFETY: the class and title are static strings and `proc` has the right signature. Registering
    // the class again only fails. The DPI context concerns this thread and is put back: the window
    // keeps it, and with it learns about the scale of a display changing.
    let hwnd = unsafe {
        let module = GetModuleHandleW(None).map_err(|e| e.to_string())?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: module.into(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassW(&class);
        let old = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // An ordinary window that is never shown: message-only ones get no broadcasts.
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            CLASS,
            title,
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(module.into()),
            None,
        );
        SetThreadDpiAwarenessContext(old);
        hwnd.map_err(|e| format!("the shell's window could not be made: {e}"))?
    };
    CORE.set(Some(core.clone()));
    core.hwnd.store(hwnd.0 as isize, Ordering::Release);
    // Tasks queued before there was a window.
    wake(core);
    Ok(hwnd)
}

/// Has the UI thread run the queued tasks.
pub fn wake(core: &Core) {
    if let Some(h) = hwnd(core) {
        // SAFETY: posting to a window that is gone only fails.
        unsafe {
            let _ = PostMessageW(Some(h), WM_TASKS, WPARAM(0), LPARAM(0));
        }
    }
}

/// Looks at the displays once things have settled. UI thread only.
fn schedule_sync(hwnd: HWND) {
    // SAFETY: this thread's own window; setting the timer again restarts it.
    unsafe { SetTimer(Some(hwnd), SYNC_TIMER, SETTLE_MS, None) };
}

pub fn displays_changed(core: &Core) {
    core.on_ui(|core| {
        if let Some(h) = hwnd(core) {
            schedule_sync(h);
        }
    });
}

/// Takes down everything tied to the UI thread; from another thread it waits for that one.
pub fn stop(core: &Core) {
    if let Some(h) = hwnd(core) {
        // SAFETY: plain values; sending to this thread's own window calls the procedure directly.
        unsafe { SendMessageTimeoutW(h, WM_STOP, WPARAM(0), LPARAM(0), SMTO_NORMAL, 3000, None) };
    }
}

fn run_tasks(core: &Arc<Core>) {
    loop {
        // One at a time: a task may queue another, or run a message loop of its own.
        let Some(task) = core.tasks.lock().pop_front() else {
            return;
        };
        task(core);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(core) = core() else {
        // SAFETY: the arguments as received.
        return unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
    };
    match msg {
        WM_TASKS => run_tasks(&core),
        WM_TRAY => tray::on_message(&core, hwnd, wp, lp),
        WM_TEXT_SCALE => textscale::on_change(&core, hwnd),
        WM_HOTKEY => hotkeys::on_hotkey(&core, wp.0),
        WM_DISPLAYCHANGE | WM_DPICHANGED => schedule_sync(hwnd),
        WM_SETTINGCHANGE
            if [SPI_SETWORKAREA.0, SPI_SETNONCLIENTMETRICS.0].contains(&(wp.0 as u32)) =>
        {
            schedule_sync(hwnd)
        }
        WM_TIMER if wp.0 == SYNC_TIMER => {
            // SAFETY: this window's own timer.
            unsafe {
                let _ = KillTimer(Some(hwnd), SYNC_TIMER);
            }
            display::sync(&core);
            foreground::recheck(&core);
        }
        WM_POWERBROADCAST if wp.0 as u32 == PBT_APMSUSPEND => core.store.flush(),
        WM_POWERBROADCAST if wp.0 as u32 == PBT_APMRESUMEAUTOMATIC => schedule_sync(hwnd),
        // Windows is ending the session and may end this process any time after this returns.
        WM_ENDSESSION if wp.0 != 0 => {
            blobi_win::desk::screentime::stop_screen_time();
            core.store.flush();
        }
        WM_STOP => {
            foreground::stop();
            textscale::stop();
            hotkeys::stop(&core, hwnd);
            tray::destroy(hwnd);
            core.hwnd.store(0, Ordering::Release);
            core.tasks.lock().clear();
            CORE.set(None);
            // SAFETY: this thread's own window, destroyed once: without CORE nothing gets here again.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
        _ if msg == taskbar_created() => tray::on_taskbar_created(&core, hwnd),
        _ if msg == show_yourself() => app::show(&core),
        _ if msg == quit_yourself() => core.out.send(crate::events::ShellEvent::Quit),
        // SAFETY: the arguments as received.
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(match msg {
        WM_POWERBROADCAST => 1,
        _ => 0,
    })
}
