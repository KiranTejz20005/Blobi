//! Screen brightness through WMI (`root\wmi`: `WmiMonitorBrightness`,
//! `WmiMonitorBrightnessMethods`), in-process via COM (no PowerShell). Laptop panels
//! only; elsewhere the reads give `None`, as in the TS.
//! Used by `brightness:get/set` (devtools) and the activity service.
use windows::core::{w, BSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeSecurity, CoSetProxyBlanket, CLSCTX_INPROC_SERVER, EOAC_NONE,
    RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::{VariantClear, VARIANT, VT_I4, VT_UI1};
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY,
    WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_INFINITE,
};

/// 0..=100 of a 0..1 level, as `Math.round(clamp * 100)`.
pub fn percent_of(level: f64) -> u32 {
    (level.clamp(0.0, 1.0) * 100.0).round() as u32
}

fn connect_ns(ns: &str) -> Option<IWbemServices> {
    super::win::com_mta();
    // SAFETY: COM is initialised on this thread; the calls only borrow their arguments.
    unsafe {
        // Security may already be set by the process; "too late" is fine.
        let _ = CoInitializeSecurity(
            None,
            -1,
            None,
            None,
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
            None,
        );
        let locator: IWbemLocator =
            CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
        let svc = locator
            .ConnectServer(
                &BSTR::from(ns),
                &BSTR::new(),
                &BSTR::new(),
                &BSTR::new(),
                0,
                &BSTR::new(),
                None,
            )
            .ok()?;
        CoSetProxyBlanket(
            &svc,
            RPC_C_AUTHN_WINNT,
            RPC_C_AUTHZ_NONE,
            None,
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )
        .ok()?;
        Some(svc)
    }
}

fn first(svc: &IWbemServices, query: &str) -> Option<IWbemClassObject> {
    // SAFETY: `objs` has room for the one object asked for.
    unsafe {
        let e = svc
            .ExecQuery(
                &BSTR::from("WQL"),
                &BSTR::from(query),
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
            )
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

/// A WMI connection that stays open between questions: connecting costs far more than
/// asking. It belongs to the thread that opened it.
pub struct Wmi {
    namespace: &'static str,
    svc: Option<IWbemServices>,
}

impl Wmi {
    pub fn panel() -> Wmi {
        Wmi {
            namespace: "ROOT\\WMI",
            svc: None,
        }
    }

    pub fn processes() -> Wmi {
        Wmi {
            namespace: "ROOT\\CIMV2",
            svc: None,
        }
    }

    /// Asks `f`; a connection that no longer answers is dropped, so the next ask opens a new one.
    fn ask<T>(&mut self, f: impl FnOnce(&IWbemServices) -> Option<T>) -> Option<T> {
        if self.svc.is_none() {
            self.svc = connect_ns(self.namespace);
        }
        let out = f(self.svc.as_ref()?);
        if out.is_none() {
            self.svc = None;
        }
        out
    }

    /// Current brightness in percent, `None` when the machine has no WMI-controlled panel.
    pub fn percent(&mut self) -> Option<u32> {
        self.ask(percent)
    }

    /// `(pid, command line)` of every running `name` process; `None` when WMI does not answer.
    pub fn command_lines(&mut self, name: &str) -> Option<Vec<(u32, String)>> {
        self.ask(|svc| command_lines(svc, name))
    }
}

/// Current brightness in percent, `None` when the machine has no WMI-controlled panel.
pub fn get_percent() -> Option<u32> {
    Wmi::panel().percent()
}

fn number(v: &VARIANT) -> Option<u32> {
    // SAFETY: the union field read is the one `vt` names.
    unsafe {
        let inner = &v.Anonymous.Anonymous;
        if inner.vt == VT_UI1 {
            Some(inner.Anonymous.bVal as u32)
        } else if inner.vt == VT_I4 {
            Some(inner.Anonymous.lVal as u32)
        } else {
            None
        }
    }
}

fn percent(svc: &IWbemServices) -> Option<u32> {
    let obj = first(svc, "SELECT CurrentBrightness FROM WmiMonitorBrightness")?;
    // SAFETY: `v` is filled by Get and cleared once.
    unsafe {
        let mut v = VARIANT::default();
        obj.Get(w!("CurrentBrightness"), 0, &mut v, None, None)
            .ok()?;
        let out = number(&v);
        let _ = VariantClear(&mut v);
        out
    }
}

fn command_lines(svc: &IWbemServices, name: &str) -> Option<Vec<(u32, String)>> {
    let mut out = Vec::new();
    let q = format!(
        "SELECT ProcessId, CommandLine FROM Win32_Process WHERE Name='{}'",
        name.replace('\'', "")
    );
    // SAFETY: COM calls on this thread's apartment; every VARIANT is cleared once after use.
    unsafe {
        let e = svc
            .ExecQuery(
                &BSTR::from("WQL"),
                &BSTR::from(q),
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
            )
            .ok()?;
        loop {
            let mut objs: [Option<IWbemClassObject>; 1] = [None];
            let mut got = 0u32;
            let hr = e.Next(WBEM_INFINITE, &mut objs, &mut got);
            let Some(o) = objs[0].take() else {
                hr.ok().ok()?; // a failure, not the end of the list
                break;
            };
            let mut id = VARIANT::default();
            let mut line = VARIANT::default();
            let pid = o
                .Get(w!("ProcessId"), 0, &mut id, None, None)
                .ok()
                .and_then(|()| number(&id));
            if o.Get(w!("CommandLine"), 0, &mut line, None, None).is_ok() {
                if let (Some(pid), Ok(b)) = (pid, BSTR::try_from(&line)) {
                    out.push((pid, b.to_string()));
                }
            }
            let _ = VariantClear(&mut id);
            let _ = VariantClear(&mut line);
        }
    }
    Some(out)
}

/// `WmiSetBrightness(Timeout=1, Brightness=percent)`; failures are swallowed like the TS.
pub fn set_percent(percent: u32) {
    let Some(svc) = connect_ns("ROOT\\WMI") else {
        return;
    };
    let Some(target) = first(&svc, "SELECT * FROM WmiMonitorBrightnessMethods") else {
        return;
    };
    // SAFETY: COM calls on this thread's apartment; out parameters live through each call.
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
        if svc
            .GetObject(
                &BSTR::from("WmiMonitorBrightnessMethods"),
                Default::default(),
                None,
                Some(&mut class),
                None,
            )
            .is_err()
        {
            return;
        }
        let Some(class) = class else { return };
        let mut in_sig: Option<IWbemClassObject> = None;
        if class
            .GetMethod(w!("WmiSetBrightness"), 0, &mut in_sig, std::ptr::null_mut())
            .is_err()
        {
            return;
        }
        let Some(in_sig) = in_sig else { return };
        let Ok(params) = in_sig.SpawnInstance(0) else {
            return;
        };
        let timeout = VARIANT::from(1i32);
        let bright = VARIANT::from(percent as i32);
        let _ = params.Put(w!("Timeout"), 0, &timeout, 0);
        let _ = params.Put(w!("Brightness"), 0, &bright, 0);
        let _ = svc.ExecMethod(
            &path_str,
            &BSTR::from("WmiSetBrightness"),
            Default::default(),
            None,
            &params,
            None,
            None,
        );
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

    #[test]
    fn command_lines_carry_their_pid() {
        let exe = std::env::current_exe().unwrap();
        let name = exe.file_name().unwrap().to_string_lossy().to_string();
        let mut wmi = Wmi::processes();
        for _ in 0..2 {
            let lines = wmi.command_lines(&name).expect("WMI answers");
            assert!(lines
                .iter()
                .any(|(pid, line)| *pid == std::process::id() && !line.is_empty()));
        }
    }
}
