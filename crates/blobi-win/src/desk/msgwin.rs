//! One hidden window on one thread receives every Windows event the desk services
//! need: clipboard changes (`AddClipboardFormatListener`), the Flow hotkey
//! (`RegisterHotKey`), session lock and suspend. Nothing polls.
use super::winutil::{pcwstr, wide};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::AddClipboardFormatListener;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
    TranslateMessage, MSG, WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSW,
};

const WM_HOTKEY: u32 = 0x0312;
const WM_CLIPBOARDUPDATE: u32 = 0x031D;
const WM_WTSSESSION_CHANGE: u32 = 0x02B1;
const WM_POWERBROADCAST: u32 = 0x0218;
const WTS_SESSION_LOCK: usize = 7;
const PBT_APMSUSPEND: usize = 4;

type Cb = Box<dyn Fn() + Send + Sync>;

pub struct Hooks {
    pub clipboard: Cb,
    pub hotkey: Cb,
    /// Before the PC locks or sleeps.
    pub away: Cb,
}

static HOOKS: OnceLock<Hooks> = OnceLock::new();
static HOTKEY_OK: AtomicBool = AtomicBool::new(false);

/// Whether Ctrl+Shift+Space was registered.
pub fn hotkey_registered() -> bool {
    HOTKEY_OK.load(Ordering::Relaxed)
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if let Some(h) = HOOKS.get() {
        match msg {
            WM_CLIPBOARDUPDATE => (h.clipboard)(),
            WM_HOTKEY => (h.hotkey)(),
            WM_WTSSESSION_CHANGE if wp.0 == WTS_SESSION_LOCK => (h.away)(),
            WM_POWERBROADCAST if wp.0 == PBT_APMSUSPEND => (h.away)(),
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

/// Starts the window thread (once) and waits briefly for the hotkey result.
pub fn start(hooks: Hooks) {
    if HOOKS.set(hooks).is_err() {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let spawned = std::thread::Builder::new()
        .name("desk-msgwin".into())
        .stack_size(256 * 1024)
        .spawn(move || unsafe {
            let class = wide("BlobiDeskMsgWin");
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: hinst.into(),
                lpszClassName: pcwstr(&class),
                ..Default::default()
            };
            RegisterClassW(&wc);
            let title = wide("");
            // A hidden, never-shown top-level window (message-only windows get no broadcasts).
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                pcwstr(&class),
                pcwstr(&title),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                None,
                None,
                Some(hinst.into()),
                None,
            );
            let Ok(hwnd) = hwnd else {
                let _ = tx.send(());
                return;
            };
            let _ = AddClipboardFormatListener(hwnd);
            let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
            let ok = RegisterHotKey(
                Some(hwnd),
                1,
                MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                VK_SPACE.0 as u32,
            )
            .is_ok();
            HOTKEY_OK.store(ok, Ordering::Relaxed);
            let _ = tx.send(());
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
    if spawned.is_ok() {
        let _ = rx.recv_timeout(std::time::Duration::from_secs(2));
    }
}
