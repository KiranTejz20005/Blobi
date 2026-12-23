//! `ipc/battery.ts`: `battery:get` and the `battery:state` event.
//!
//! State comes from `GetSystemPowerStatus` (no WMI, no PowerShell). The event fires
//! from a message-only window registered for the AC/DC power-source setting
//! (`RegisterPowerSettingNotification`), the Win32 behind Electron's
//! `powerMonitor` `on-ac`/`on-battery`. The listener starts on the first
//! `battery:get`, which the UI makes on load.
use blobi_core::{Router, SharedHost, Store, Value};
use serde::Serialize;
use std::sync::{Arc, Mutex, OnceLock};

use windows::core::{w, GUID};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{
    GetSystemPowerStatus, RegisterPowerSettingNotification, POWERBROADCAST_SETTING,
    SYSTEM_POWER_STATUS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
    TranslateMessage, HWND_MESSAGE, MSG, REGISTER_NOTIFICATION_FLAGS, WINDOW_EX_STYLE,
    WINDOW_STYLE, WNDCLASSW,
};

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct BatteryState {
    pub level: f64,
    pub charging: bool,
    pub supported: bool,
}

const WM_POWERBROADCAST: u32 = 0x0218;
const PBT_POWERSETTINGCHANGE: usize = 0x8013;
const DEVICE_NOTIFY_WINDOW_HANDLE: u32 = 0;
/// GUID_ACDC_POWER_SOURCE
const ACDC: GUID = GUID::from_u128(0x5D3E9A59_E9D5_4B00_A6BD_FF34FF516548);

/// The state from the raw status fields. `flag` bit 128 = no battery, 8 = charging;
/// `ac` 0 = on battery, 1 = AC, 255 = unknown; `percent` 255 = unknown.
pub fn state_from(ac: u8, flag: u8, percent: u8) -> BatteryState {
    if flag & 128 != 0 || flag == 255 {
        return BatteryState {
            level: 1.0,
            charging: true,
            supported: false,
        };
    }
    let on_battery = ac == 0;
    let level = if percent <= 100 {
        (percent as f64 / 100.0).clamp(0.0, 1.0)
    } else {
        1.0
    };
    BatteryState {
        level,
        charging: !on_battery || flag & 8 != 0,
        supported: true,
    }
}

pub fn query() -> BatteryState {
    let mut s = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut s) }.is_err() {
        return BatteryState {
            level: 1.0,
            charging: true,
            supported: false,
        };
    }
    state_from(s.ACLineStatus, s.BatteryFlag, s.BatteryLifePercent)
}

static HOST: OnceLock<SharedHost> = OnceLock::new();
static LAST: Mutex<Option<BatteryState>> = Mutex::new(None);
static LISTENER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn broadcast() {
    let state = query();
    let mut last = LAST.lock().unwrap();
    if *last == Some(state) {
        return; // the registration's own initial notification, or a no-op
    }
    *last = Some(state);
    if let Some(h) = HOST.get() {
        h.emit_all(
            "battery:state",
            vec![serde_json::to_value(state).unwrap_or(Value::Null)],
        );
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_POWERBROADCAST && wparam.0 == PBT_POWERSETTINGCHANGE && lparam.0 != 0 {
        let setting = &*(lparam.0 as *const POWERBROADCAST_SETTING);
        if setting.PowerSetting == ACDC {
            broadcast();
        }
        return LRESULT(1);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn start_listener() {
    if LISTENER.swap(true, std::sync::atomic::Ordering::AcqRel) {
        return;
    }
    let _ = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| unsafe {
            let Ok(module) = GetModuleHandleW(None) else {
                return;
            };
            let class = w!("BlobiPowerWatch");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: module.into(),
                lpszClassName: class,
                ..Default::default()
            };
            RegisterClassW(&wc);
            let Ok(hwnd) = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                w!(""),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(module.into()),
                None,
            ) else {
                return;
            };
            let _ = RegisterPowerSettingNotification(
                HANDLE(hwnd.0),
                &ACDC,
                REGISTER_NOTIFICATION_FLAGS(DEVICE_NOTIFY_WINDOW_HANDLE),
            );
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
}

pub fn register(r: &mut Router, host: SharedHost, _store: Arc<Store>) {
    let _ = HOST.set(host);
    r.handle_sync("battery:get", |_c, _a| {
        let state = query();
        *LAST.lock().unwrap() = Some(state);
        start_listener();
        Ok(serde_json::to_value(state).unwrap_or(Value::Null))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_battery_is_unsupported_desktop_default() {
        assert_eq!(
            state_from(1, 128, 255),
            BatteryState {
                level: 1.0,
                charging: true,
                supported: false
            }
        );
        assert!(!state_from(1, 255, 255).supported);
    }

    #[test]
    fn level_and_charging() {
        let s = state_from(0, 1, 42);
        assert_eq!((s.level, s.charging, s.supported), (0.42, false, true));
        assert!(state_from(1, 9, 80).charging);
        assert!(state_from(0, 8, 80).charging);
        assert_eq!(state_from(0, 1, 255).level, 1.0);
    }

    #[test]
    fn query_does_not_panic() {
        let _ = query();
    }
}
