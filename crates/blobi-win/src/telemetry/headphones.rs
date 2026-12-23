//! A pair of headphones that just connected (`renderer/hooks/useHeadphones.ts`), told to every
//! window as `headphones:connected` with the model's name. Windows says when an output comes or
//! goes, so nothing is polled.
use blobi_core::{json, SharedHost};
use parking_lot::Mutex;
use std::collections::HashSet;
use std::sync::OnceLock;
use windows::core::{implement, PCWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CoCreateInstance, CoIncrementMTAUsage, CLSCTX_ALL, STGM_READ};

/// Outputs that are worn name themselves this way.
const WORN: [&str; 10] = [
    "headphone",
    "headset",
    "airpods",
    "buds",
    "earphone",
    "earbud",
    "hands-free",
    "wh-",
    "wf-",
    "headphones",
];

fn worn(label: &str) -> bool {
    let label = label.to_lowercase();
    WORN.iter().any(|w| label.contains(w))
}

/// "Headphones (WH-1000XM4 Hands-Free AG Audio)" → "WH-1000XM4": the model, not the role.
fn tidy(label: &str) -> String {
    let inner = label
        .split_once('(')
        .and_then(|(_, rest)| rest.split_once(')'))
        .map(|(model, _)| model)
        .filter(|m| !m.is_empty());
    let model = inner.map(|m| {
        let end = m.to_ascii_lowercase().find("hands-free").unwrap_or(m.len());
        m[..end].trim()
    });
    model.filter(|m| !m.is_empty()).unwrap_or(label).to_string()
}

#[implement(IMMNotificationClient)]
struct Listener {
    host: SharedHost,
    devices: IMMDeviceEnumerator,
    /// The outputs that are there now.
    known: Mutex<HashSet<String>>,
}

/// Everything that keeps the notifications coming.
struct Kept(
    IMMDeviceEnumerator,
    #[allow(dead_code)] IMMNotificationClient,
);
// SAFETY: both objects are free-threaded; the listener's own state is behind a lock.
unsafe impl Send for Kept {}
unsafe impl Sync for Kept {}
static KEPT: OnceLock<Kept> = OnceLock::new();

impl Listener_Impl {
    fn look(&self, id: &PCWSTR, there: bool) {
        // SAFETY: Windows passes a NUL-terminated string that is good for the call.
        let Ok(name) = (unsafe { id.to_string() }) else {
            return;
        };
        if !there {
            self.known.lock().remove(&name);
            return;
        }
        // SAFETY: COM calls on live objects.
        let label = unsafe {
            let Ok(device) = self.devices.GetDevice(*id) else {
                return;
            };
            if !is_output(&device) || !self.known.lock().insert(name) {
                return;
            }
            device
                .OpenPropertyStore(STGM_READ)
                .and_then(|s| s.GetValue(&PKEY_Device_FriendlyName))
                .map(|v| v.to_string())
                .unwrap_or_default()
        };
        if worn(&label) {
            self.host
                .emit_all("headphones:connected", vec![json!(tidy(&label))]);
        }
    }
}

fn is_output(device: &IMMDevice) -> bool {
    use windows::core::Interface;
    // SAFETY: COM calls on a live device.
    device
        .cast::<IMMEndpoint>()
        .and_then(|e| unsafe { e.GetDataFlow() })
        .is_ok_and(|f| f == eRender)
}

impl IMMNotificationClient_Impl for Listener_Impl {
    fn OnDeviceStateChanged(&self, id: &PCWSTR, state: DEVICE_STATE) -> windows::core::Result<()> {
        self.look(id, state == DEVICE_STATE_ACTIVE);
        Ok(())
    }
    // A device that is added is told of again when it becomes active.
    fn OnDeviceAdded(&self, _id: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, id: &PCWSTR) -> windows::core::Result<()> {
        self.look(id, false);
        Ok(())
    }
    fn OnDefaultDeviceChanged(
        &self,
        _flow: EDataFlow,
        _role: ERole,
        _id: &PCWSTR,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnPropertyValueChanged(
        &self,
        _id: &PCWSTR,
        _key: &PROPERTYKEY,
    ) -> windows::core::Result<()> {
        Ok(())
    }
}

/// What is plugged in already is not news.
fn active_outputs(devices: &IMMDeviceEnumerator) -> windows::core::Result<HashSet<String>> {
    let mut all = HashSet::new();
    // SAFETY: COM calls on live objects; each id is copied and then freed once.
    unsafe {
        let list = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for i in 0..list.GetCount()? {
            let id = list.Item(i)?.GetId()?;
            all.extend(id.to_string().ok());
            windows::Win32::System::Com::CoTaskMemFree(Some(id.0 as *const _));
        }
    }
    Ok(all)
}

pub fn start(host: SharedHost) {
    if KEPT.get().is_some() {
        return;
    }
    super::win::com_mta();
    // SAFETY: the client is kept for as long as the process runs, as is COM's shared apartment.
    let made = unsafe {
        let _ = CoIncrementMTAUsage();
        CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).and_then(
            |devices| {
                let known = Mutex::new(active_outputs(&devices)?);
                let client: IMMNotificationClient = Listener {
                    host,
                    devices: devices.clone(),
                    known,
                }
                .into();
                devices.RegisterEndpointNotificationCallback(&client)?;
                Ok(Kept(devices, client))
            },
        )
    };
    match made {
        Ok(kept) => drop(KEPT.set(kept)),
        Err(e) => eprintln!("[headphones] {e}"),
    }
}

/// Before the windows it tells go away.
pub fn stop() {
    if let Some(Kept(devices, client)) = KEPT.get() {
        // SAFETY: both are alive; a client that is not registered any more only fails.
        let _ = unsafe { devices.UnregisterEndpointNotificationCallback(client) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(tidy("Headphones (WH-1000XM4)"), "WH-1000XM4");
        assert_eq!(
            tidy("Headset (WH-1000XM4 Hands-Free AG Audio)"),
            "WH-1000XM4"
        );
        assert_eq!(tidy("AirPods"), "AirPods");
        assert_eq!(tidy("Headset (Hands-Free)"), "Headset (Hands-Free)");
        assert!(worn("Galaxy Buds2") && worn("Headset (X)"));
        assert!(!worn("Speakers (Realtek High Definition Audio)"));
    }

    #[test]
    fn outputs_can_be_listed() {
        super::super::win::com_mta();
        // SAFETY: plain COM creation.
        let devices: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.unwrap();
        active_outputs(&devices).unwrap();
    }
}
