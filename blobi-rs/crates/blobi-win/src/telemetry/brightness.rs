//! Screen brightness through WMI (`root\wmi`: `WmiMonitorBrightness`,
//! `WmiMonitorBrightnessMethods`), in-process via COM (no PowerShell). Laptop panels
//! only; elsewhere the reads give `None`, as in the TS.
//! Used by `brightness:get/set` (devtools) and the activity service.
use windows::core::{w, BSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeSecurity, CoSetProxyBlanket, CLSCTX_INPROC_SERVER, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL,
    RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::{VariantClear, VARIANT, VT_I4, VT_UI1};
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_INFINITE,
};

/// 0..=100 of a 0..1 level, as `Math.round(clamp * 100)`.
pub fn percent_of(level: f64) -> u32 {
    (level.clamp(0.0, 1.0) * 100.0).round() as u32
}

fn connect_ns(ns: &str) -> Option<IWbemServices> {
    super::win::com_mta();
    unsafe {
        // Security may already be set by the process; "too late" is fine.
        let _ = CoInitializeSecurity(None, -1, None, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE, None);
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
        let svc = locator.ConnectServer(&BSTR::from(ns), &BSTR::new(), &BSTR::new(), &BSTR::new(), 0, &BSTR::new(), None).ok()?;
        CoSetProxyBlanket(&svc, RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE).ok()?;
        Some(svc)
    }
}

fn first(svc: &IWbemServices, query: &str) -> Option<IWbemClassObject> {
    unsafe {
        let e = svc
            .ExecQuery(&BSTR::from("WQL"), &BSTR::from(query), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None)
            .ok()?;
        let mut objs: [Option<IWbemClassObject>; 1] = [None];
        let mut got = 0u32;
        let _ = e.Next(WBEM_INFINITE, &mut objs, &mut got);
        if got == 0 {
            return None;
        }
        objs[0].take()
    }
}

/// Current brightness in percent, `None` when the machine has no WMI-controlled panel.
pub fn get_percent() -> Option<u32> {
    let svc = connect_ns("ROOT\\WMI")?;
    let obj = first(&svc, "SELECT CurrentBrightness FROM WmiMonitorBrightness")?;
    unsafe {
        let mut v = VARIANT::default();
        obj.Get(w!("CurrentBrightness"), 0, &mut v, None, None).ok()?;
        let inner = &v.Anonymous.Anonymous;
        let out = if inner.vt == VT_UI1 {
            Some(inner.Anonymous.bVal as u32)
        } else if inner.vt == VT_I4 {
            Some(inner.Anonymous.lVal as u32)
        } else {
            None
        };
        let _ = VariantClear(&mut v);
        out
    }
}

/// `WmiSetBrightness(Timeout=1, Brightness=percent)`; failures are swallowed like the TS.
pub fn set_percent(percent: u32) {
    let Some(svc) = connect_ns("ROOT\\WMI") else { return };
    let Some(target) = first(&svc, "SELECT * FROM WmiMonitorBrightnessMethods") else { return };
    unsafe {
        let mut path = VARIANT::default();
        if target.Get(w!("__PATH"), 0, &mut path, None, None).is_err() {
            return;
        }
        let path_str = match BSTR::try_from(&path) {
            Ok(b) => b,
            Err(_) => return,
        };
        let mut class: Option<IWbemClassObject> = None;
        if svc.GetObject(&BSTR::from("WmiMonitorBrightnessMethods"), Default::default(), None, Some(&mut class), None).is_err() {
            return;
        }
        let Some(class) = class else { return };
        let mut in_sig: Option<IWbemClassObject> = None;
        if class.GetMethod(w!("WmiSetBrightness"), 0, &mut in_sig, std::ptr::null_mut()).is_err() {
            return;
        }
        let Some(in_sig) = in_sig else { return };
        let Ok(params) = in_sig.SpawnInstance(0) else { return };
        let timeout = VARIANT::from(1i32);
        let bright = VARIANT::from(percent as i32);
        let _ = params.Put(w!("Timeout"), 0, &timeout, 0);
        let _ = params.Put(w!("Brightness"), 0, &bright, 0);
        let _ = svc.ExecMethod(&path_str, &BSTR::from("WmiSetBrightness"), Default::default(), None, &params, None, None);
        let _ = VariantClear(&mut path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_rounds_and_clamps() {
        assert_eq!(percent_of(0.456), 46);
        assert_eq!(percent_of(2.0), 100);
        assert_eq!(percent_of(-1.0), 0);
    }

    #[test]
    fn read_does_not_panic() {
        let _ = get_percent();
    }
}

/// Command lines of every running `name` process (WMI `Win32_Process`, root\cimv2).
pub fn command_lines(name: &str) -> Vec<String> {
    let Some(svc) = connect_ns("ROOT\\CIMV2") else { return vec![] };
    let mut out = Vec::new();
    unsafe {
        let q = format!("SELECT CommandLine FROM Win32_Process WHERE Name='{}'", name.replace('\'', ""));
        let Ok(e) = svc.ExecQuery(&BSTR::from("WQL"), &BSTR::from(q), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None) else { return out };
        loop {
            let mut objs: [Option<IWbemClassObject>; 1] = [None];
            let mut got = 0u32;
            let _ = e.Next(WBEM_INFINITE, &mut objs, &mut got);
            let Some(o) = objs[0].take() else { break };
            let mut v = VARIANT::default();
            if o.Get(w!("CommandLine"), 0, &mut v, None, None).is_ok() {
                if let Ok(b) = BSTR::try_from(&v) {
                    out.push(b.to_string());
                }
            }
            let _ = VariantClear(&mut v);
        }
    }
    out
}
