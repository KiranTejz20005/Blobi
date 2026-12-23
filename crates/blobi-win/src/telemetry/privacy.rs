//! `ipc/privacy.ts`: mic/camera in use, Wi-Fi, connected Bluetooth devices.
//! Channel `privacy:get`, event `privacy:state`.
//!
//! * Mic/camera: CapabilityAccessManager ConsentStore, a key with
//!   `LastUsedTimeStop == 0 && LastUsedTimeStart > 0` is live. The watcher waits on
//!   `RegNotifyChangeKeyValue` (no 1.5 s polling), re-reading only when it fires.
//! * Wi-Fi: WLAN API current connection (SSID + signal quality), refreshed ~10 s.
//! * Bluetooth: SetupAPI Bluetooth-class devices, connected + battery properties
//!   (the same PnP properties the PowerShell read), refreshed ~30 s.
//! The watcher starts on the first `privacy:get` and runs for the app's life, as
//! the TS did (the closed notch's dots must stay live); it sleeps in the kernel.
use blobi_core::{Router, SharedHost, Store, Value};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use winreg::enums::{HKEY_CURRENT_USER, KEY_NOTIFY, KEY_READ};
use winreg::RegKey;

use windows::core::GUID;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
    SetupDiGetDevicePropertyW, DIGCF_PRESENT, SP_DEVINFO_DATA,
};
use windows::Win32::Devices::Properties::DEVPROPTYPE;
use windows::Win32::Foundation::{CloseHandle, DEVPROPKEY, HANDLE, WAIT_OBJECT_0};
use windows::Win32::NetworkManagement::WiFi::{
    wlan_interface_state_connected, wlan_intf_opcode_current_connection, WlanCloseHandle,
    WlanEnumInterfaces, WlanFreeMemory, WlanOpenHandle, WlanQueryInterface,
    WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO_LIST,
};
use windows::Win32::System::Registry::{
    RegNotifyChangeKeyValue, HKEY, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct BluetoothDevice {
    pub name: String,
    pub battery: Option<f64>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Wifi {
    pub name: String,
    pub signal: f64,
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct PrivacyState {
    pub mic: bool,
    pub camera: bool,
    pub mic_apps: Vec<String>,
    pub camera_apps: Vec<String>,
    pub wifi: Option<Wifi>,
    pub bluetooth: Vec<BluetoothDevice>,
}

const BASE: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore";

/// A ConsentStore key's name as an app name:
/// `C:#Program Files#Zoom#bin#Zoom.exe` -> `Zoom`,
/// `Microsoft.WindowsCamera_8wekyb3d8bbwe` -> `Windows Camera`.
pub fn app_name(key: &str) -> String {
    let leaf = key.rsplit('#').next().unwrap_or(key);
    let split = leaf.len().saturating_sub(4);
    if split > 0
        && leaf
            .get(split..)
            .is_some_and(|end| end.eq_ignore_ascii_case(".exe"))
    {
        let stem = &leaf[..split];
        let mut c = stem.chars();
        return match c.next() {
            Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            None => String::new(),
        };
    }
    let family = leaf.split('_').next().unwrap_or(leaf);
    let last = family.rsplit('.').next().unwrap_or(family);
    // insert a space between a lower-case letter and a following capital
    let mut out = String::new();
    let mut prev: Option<char> = None;
    for ch in last.chars() {
        if let Some(p) = prev {
            if p.is_ascii_lowercase() && ch.is_ascii_uppercase() {
                out.push(' ');
            }
        }
        out.push(ch);
        prev = Some(ch);
    }
    out
}

/// The keys as the Start menu names them ("WhatsApp"), else as read off the key.
fn named(keys: &[String], start_menu: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for k in keys {
        let n = start_menu(k).unwrap_or_else(|| app_name(k));
        if !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

/// Unique leaf names of keys under `key` that are live (Stop == 0, Start > 0), recursive.
fn live_under(key: &RegKey, out: &mut Vec<String>) {
    for name in key.enum_keys().flatten() {
        if let Ok(sub) = key.open_subkey_with_flags(&name, KEY_READ) {
            let stop: Option<u64> = sub.get_value("LastUsedTimeStop").ok();
            let start: Option<u64> = sub.get_value("LastUsedTimeStart").ok();
            if stop == Some(0) && start.map(|s| s > 0).unwrap_or(false) && !out.contains(&name) {
                out.push(name.clone());
            }
            live_under(&sub, out);
        }
    }
}

fn live(device: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(format!("{BASE}\\{device}"), KEY_READ)
    {
        live_under(&k, &mut out);
    }
    out
}

fn wifi() -> Option<Wifi> {
    unsafe {
        let mut ver = 0u32;
        let mut h = HANDLE::default();
        if WlanOpenHandle(2, None, &mut ver, &mut h) != 0 {
            return None;
        }
        let mut result = None;
        let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if WlanEnumInterfaces(h, None, &mut list) == 0 && !list.is_null() {
            let n = (*list).dwNumberOfItems as usize;
            let items = std::slice::from_raw_parts((*list).InterfaceInfo.as_ptr(), n);
            for info in items {
                if info.isState != wlan_interface_state_connected {
                    continue;
                }
                let mut size = 0u32;
                let mut data: *mut core::ffi::c_void = std::ptr::null_mut();
                if WlanQueryInterface(
                    h,
                    &info.InterfaceGuid,
                    wlan_intf_opcode_current_connection,
                    None,
                    &mut size,
                    &mut data,
                    None,
                ) == 0
                    && !data.is_null()
                {
                    let a = &*(data as *const WLAN_CONNECTION_ATTRIBUTES);
                    let ssid = &a.wlanAssociationAttributes.dot11Ssid;
                    let len = (ssid.uSSIDLength as usize).min(32);
                    let name = String::from_utf8_lossy(&ssid.ucSSID[..len]).to_string();
                    result = Some(Wifi {
                        name,
                        signal: a.wlanAssociationAttributes.wlanSignalQuality as f64,
                    });
                    WlanFreeMemory(data);
                    break;
                }
            }
            WlanFreeMemory(list as *const _);
        }
        WlanCloseHandle(h, None);
        result
    }
}

const BT_CLASS: GUID = GUID::from_u128(0xe0cbf06c_cd8b_4647_bb8a_263b43f0f974);
const KEY_FRIENDLY: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};
const KEY_CONNECTED: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x83da6326_97a6_4088_9453_a1923f573b29),
    pid: 15,
};
const KEY_BATTERY: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5),
    pid: 2,
};

/// Names the PowerShell filtered out: `-notmatch 'Enumerator|Radio|Adapter|...'`.
pub fn is_infrastructure(name: &str) -> bool {
    [
        "Enumerator",
        "Radio",
        "Adapter",
        "Transport",
        "Service",
        "Protocol",
        "RFCOMM",
        "Generic",
        "Avrcp",
        "Wireless Bluetooth",
    ]
    .iter()
    .any(|w| name.to_lowercase().contains(&w.to_lowercase()))
}

unsafe fn prop(
    set: windows::Win32::Devices::DeviceAndDriverInstallation::HDEVINFO,
    dev: &SP_DEVINFO_DATA,
    key: &DEVPROPKEY,
    buf: &mut [u8],
) -> bool {
    let mut ty = DEVPROPTYPE(0);
    SetupDiGetDevicePropertyW(set, dev, key, &mut ty, Some(buf), None, 0).is_ok()
}

fn bluetooth() -> Vec<BluetoothDevice> {
    let mut out: Vec<BluetoothDevice> = Vec::new();
    unsafe {
        let Ok(set) = SetupDiGetClassDevsW(
            Some(&BT_CLASS),
            windows::core::PCWSTR::null(),
            None,
            DIGCF_PRESENT,
        ) else {
            return out;
        };
        let mut i = 0;
        loop {
            let mut dev = SP_DEVINFO_DATA {
                cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInfo(set, i, &mut dev).is_err() {
                break;
            }
            i += 1;
            let mut name_buf = [0u8; 512];
            if !prop(set, &dev, &KEY_FRIENDLY, &mut name_buf) {
                continue;
            }
            let wide: Vec<u16> = name_buf
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .take_while(|&c| c != 0)
                .collect();
            let name = String::from_utf16_lossy(&wide);
            if name.is_empty() || is_infrastructure(&name) {
                continue;
            }
            let mut c = [0u8; 4];
            if !prop(set, &dev, &KEY_CONNECTED, &mut c) || c[0] == 0 {
                continue;
            }
            let mut b = [0u8; 4];
            let battery = prop(set, &dev, &KEY_BATTERY, &mut b).then(|| b[0] as f64);
            if !out.iter().any(|d| d.name == name && d.battery == battery) {
                out.push(BluetoothDevice { name, battery });
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    out
}

/// Raw reading: app keys still unnamed.
#[derive(Clone, Debug, PartialEq, Default)]
struct Raw {
    mic: Vec<String>,
    cam: Vec<String>,
    wifi: Option<Wifi>,
    bt: Vec<BluetoothDevice>,
}

fn to_state(raw: &Raw, start_menu: &dyn Fn(&str) -> Option<String>) -> PrivacyState {
    PrivacyState {
        mic: !raw.mic.is_empty(),
        camera: !raw.cam.is_empty(),
        mic_apps: named(&raw.mic, start_menu),
        camera_apps: named(&raw.cam, start_menu),
        wifi: raw.wifi.clone(),
        bluetooth: raw.bt.clone(),
    }
}

static STATE: Mutex<Option<PrivacyState>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);
static HOST: OnceLock<SharedHost> = OnceLock::new();

fn watcher() {
    // The Start menu names come from the shell, which wants COM on this thread.
    let _com = crate::desk::winutil::Com::init();
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(BASE, KEY_NOTIFY | KEY_READ)
        .ok();
    // SAFETY: plain call; the handle is closed at the end of this function.
    let event = unsafe { CreateEventW(None, false, false, None) }.ok();
    let (wifi_every, bt_every) = (Duration::from_secs(10), Duration::from_secs(30));
    let (mut wifi_at, mut bt_at): (Option<Instant>, Option<Instant>) = (None, None);
    let (mut wifi_v, mut bt_v) = (None, Vec::new());
    let mut last: Option<Raw> = None;
    // Whether a registration is still waiting to fire. One is enough: asking again
    // before it has fired only piles them up.
    let mut armed = false;
    let left = |at: Option<Instant>, every: Duration| {
        at.map_or(Duration::ZERO, |at| every.saturating_sub(at.elapsed()))
    };
    loop {
        // Before reading, so a change right after the reading is not missed.
        if let (false, Some(k), Some(ev)) = (armed, &key, event) {
            let what = REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET;
            // SAFETY: `key` and `ev` live until the end of this function; the key is open with KEY_NOTIFY.
            armed = unsafe {
                RegNotifyChangeKeyValue(HKEY(k.raw_handle() as *mut _), true, what, Some(ev), true)
            }
            .is_ok();
        }
        if left(wifi_at, wifi_every).is_zero() {
            wifi_v = wifi();
            wifi_at = Some(Instant::now());
        }
        if left(bt_at, bt_every).is_zero() {
            bt_v = bluetooth();
            bt_at = Some(Instant::now());
        }
        let raw = Raw {
            mic: live("microphone"),
            cam: live("webcam"),
            wifi: wifi_v.clone(),
            bt: bt_v.clone(),
        };
        if last.as_ref() != Some(&raw) {
            let state = to_state(&raw, &crate::desk::apps::name_of);
            *STATE.lock().unwrap() = Some(state.clone());
            if let Some(h) = HOST.get() {
                h.emit_all(
                    "privacy:state",
                    vec![serde_json::to_value(&state).unwrap_or(Value::Null)],
                );
            }
            if last.is_none() {
                // Fetch the names ahead, so the first dot does not wait for them.
                crate::desk::apps::warm_names();
            }
            last = Some(raw);
        }
        // Sleep until the consent store changes or the next Wi-Fi/Bluetooth refresh is due.
        let due = left(wifi_at, wifi_every)
            .min(left(bt_at, bt_every))
            .max(Duration::from_millis(500));
        match event {
            Some(ev) if armed => {
                // SAFETY: `ev` is open until the end of this function.
                if unsafe { WaitForSingleObject(ev, due.as_millis() as u32) } == WAIT_OBJECT_0 {
                    armed = false;
                    // Windows writes several values per use; let them settle.
                    std::thread::sleep(Duration::from_millis(150));
                }
            }
            _ => std::thread::sleep(due.min(Duration::from_millis(1500))),
        }
        if !RUNNING.load(Ordering::Acquire) {
            break;
        }
    }
    if let Some(ev) = event {
        // SAFETY: opened above and used nowhere else.
        unsafe {
            let _ = CloseHandle(ev);
        }
    }
}

fn start() {
    if RUNNING.swap(true, Ordering::AcqRel) {
        return;
    }
    // The Start menu enumeration runs shell code on this thread: leave it the usual stack.
    let spawned = std::thread::Builder::new()
        .name("privacy".into())
        .spawn(watcher);
    if spawned.is_err() {
        RUNNING.store(false, Ordering::Release);
    }
}

pub fn stop() {
    RUNNING.store(false, Ordering::Release);
}

pub fn register(r: &mut Router, host: SharedHost, _store: Arc<Store>) {
    let _ = HOST.set(host);
    // The first ask starts the watcher; the answer after that comes as events.
    r.handle_sync("privacy:get", |_c, _a| {
        start();
        let s = STATE.lock().unwrap().clone().unwrap_or_default();
        Ok(serde_json::to_value(s).unwrap_or(Value::Null))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_names_from_keys() {
        assert_eq!(app_name("C:#Program Files#Zoom#bin#Zoom.exe"), "Zoom");
        assert_eq!(app_name("C:#x#brave.exe"), "Brave");
        assert_eq!(app_name("C:#x#\u{5fae}\u{4fe1}ab"), "\u{5fae}\u{4fe1}ab"); // four bytes from the end is inside a letter
        assert_eq!(app_name(".exe"), "exe");
        assert_eq!(
            app_name("Microsoft.WindowsCamera_8wekyb3d8bbwe"),
            "Windows Camera"
        );
    }

    #[test]
    fn names_are_unique() {
        let keys = vec!["a#Zoom.exe".to_string(), "b#zoom.exe".to_string()];
        assert_eq!(named(&keys, &|_| None), vec!["Zoom".to_string()]);
    }

    #[test]
    fn start_menu_names_come_first() {
        let keys = vec![
            "5319275A.WhatsAppDesktop_cv1g1gvanyjgm".to_string(),
            "C:#x#brave.exe".to_string(),
        ];
        let menu = |k: &str| k.starts_with("5319275A").then(|| "WhatsApp".to_string());
        assert_eq!(
            named(&keys, &menu),
            vec!["WhatsApp".to_string(), "Brave".to_string()]
        );
    }

    #[test]
    fn bluetooth_filter() {
        assert!(is_infrastructure("Microsoft Bluetooth Enumerator"));
        assert!(is_infrastructure("Intel Wireless Bluetooth"));
        assert!(!is_infrastructure("WH-1000XM4"));
    }

    #[test]
    fn state_shape() {
        let raw = Raw {
            mic: vec!["x#Teams.exe".into()],
            ..Default::default()
        };
        let v = serde_json::to_value(to_state(&raw, &|_| None)).unwrap();
        assert_eq!(v["mic"], true);
        assert_eq!(v["camera"], false);
        assert_eq!(v["micApps"][0], "Teams");
        assert!(v["wifi"].is_null());
        assert!(v["bluetooth"].as_array().unwrap().is_empty());
    }

    #[test]
    fn live_reads_do_not_panic() {
        let _ = live("microphone");
        let _ = wifi();
        let _ = bluetooth();
    }
}
