//! `powerMonitor.on('resume')`: revalidate the license when the PC wakes from sleep.

use super::license::LicenseService;
use std::sync::Arc;
use tokio::runtime::Handle;

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::c_void;
    use std::sync::OnceLock;
    type Callback = unsafe extern "system" fn(*const c_void, u32, *const c_void) -> u32;

    #[repr(C)]
    struct SubscribeParameters {
        callback: Option<Callback>,
        context: *mut c_void,
    }

    #[link(name = "powrprof")]
    extern "system" {
        fn PowerRegisterSuspendResumeNotification(
            flags: u32,
            recipient: *mut c_void,
            handle: *mut *mut c_void,
        ) -> u32;
    }

    const DEVICE_NOTIFY_CALLBACK: u32 = 2;
    /// PBT_APMRESUMEAUTOMATIC
    const RESUME_AUTOMATIC: u32 = 0x12;

    static TARGET: OnceLock<(Handle, Arc<LicenseService>)> = OnceLock::new();

    unsafe extern "system" fn callback(
        _ctx: *const c_void,
        kind: u32,
        _setting: *const c_void,
    ) -> u32 {
        if kind == RESUME_AUTOMATIC {
            if let Some((handle, svc)) = TARGET.get() {
                let svc = svc.clone();
                handle.spawn(async move {
                    let _ = svc.revalidate().await;
                });
            }
        }
        0
    }

    pub fn on_resume(handle: Handle, svc: Arc<LicenseService>) {
        if TARGET.set((handle, svc)).is_err() {
            return;
        }
        // The parameters must outlive the registration: leak them (one per process).
        let params = Box::leak(Box::new(SubscribeParameters {
            callback: Some(callback),
            context: std::ptr::null_mut(),
        }));
        let mut registration: *mut c_void = std::ptr::null_mut();
        // SAFETY: `params` is leaked, so the callback and its parameters stay valid for as long as the
        // registration, which is never undone; `registration` is a valid place for the handle.
        let rc = unsafe {
            PowerRegisterSuspendResumeNotification(
                DEVICE_NOTIFY_CALLBACK,
                params as *mut _ as *mut c_void,
                &mut registration,
            )
        };
        if rc != 0 {
            eprintln!("[license] resume notification unavailable: {}", rc);
        }
    }
}

#[cfg(windows)]
pub fn on_resume(handle: Handle, svc: Arc<LicenseService>) {
    win::on_resume(handle, svc)
}

#[cfg(not(windows))]
pub fn on_resume(_handle: Handle, _svc: Arc<LicenseService>) {}
