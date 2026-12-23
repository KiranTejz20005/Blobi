//! System telemetry: usage, network, battery, volume, devtools (cursor, downloads,
//! brightness), privacy, activity, system, notification history.
//!
//! Port of `main/ipc/{usage,network,battery,volume,devtools,privacy,activity,system,
//! notifications}.ts` and `main/services/notificationHistory.ts`. Channel names and
//! payloads are identical; no PowerShell is spawned anywhere.
//!
//! Memory rule (the point of the port): every sampler is started by the first request
//! and stopped when nobody asks any more (`Lazy`), exactly like `usage.ts`/`volume.ts`.
//! Where Windows has a change notification (registry, WLAN, power, WMI, directory,
//! WinRT) it is used instead of polling.
use blobi_core::{Router, SharedHost, Store};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

pub mod activity;
pub mod battery;
pub mod brightness;
pub mod devtools;
pub mod headphones;
pub mod network;
pub mod notifications;
pub mod privacy;
pub mod system;
pub mod usage;
pub mod volume;

pub fn register(r: &mut Router, host: SharedHost, store: Arc<Store>) {
    notifications::register(r, host.clone(), store.clone());
    usage::register(r, host.clone(), store.clone());
    network::register(r, host.clone(), store.clone());
    battery::register(r, host.clone(), store.clone());
    volume::register(r, host.clone(), store.clone());
    devtools::register(r, host.clone(), store.clone());
    privacy::register(r, host.clone(), store.clone());
    activity::register(r, host.clone(), store.clone());
    headphones::start(host.clone());
    system::register(r, host, store);
}

/// COM for a thread that has none yet.
pub(crate) fn win_com() {
    win::com_mta();
}

fn mono_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// A sampler that runs only while somebody keeps asking for it: each `touch` extends
/// the deadline by `idle_ms`; the worker (one OS thread, small stack) loops while
/// `wanted()` and the thread ends when the deadline passes. The next `touch` starts
/// it again.
pub struct Lazy {
    until: AtomicU64,
    running: AtomicBool,
}

impl Lazy {
    pub const fn new() -> Self {
        Lazy {
            until: AtomicU64::new(0),
            running: AtomicBool::new(false),
        }
    }

    pub fn wanted(&self) -> bool {
        mono_ms() < self.until.load(Ordering::Relaxed)
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }

    /// Mark the service as wanted for `idle_ms` more and start `worker` if it is not running.
    /// `worker` must return once `wanted()` is false.
    pub fn touch(&'static self, idle_ms: u64, worker: fn()) {
        self.until.store(mono_ms() + idle_ms, Ordering::Relaxed);
        self.ensure(worker);
    }

    fn ensure(&'static self, worker: fn()) {
        if self
            .running
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        let spawned = std::thread::Builder::new()
            .stack_size(512 * 1024)
            .spawn(move || loop {
                worker();
                self.running.store(false, Ordering::Release);
                // Asked again between the last check and now: take the thread back.
                if !self.wanted()
                    || self
                        .running
                        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                        .is_err()
                {
                    break;
                }
            });
        if spawned.is_err() {
            self.running.store(false, Ordering::Release);
        }
    }

    /// Sleep up to `d`, in slices, returning early once no longer wanted.
    pub fn nap(&self, d: Duration) {
        let end = Instant::now() + d;
        while self.wanted() {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            std::thread::sleep(left.min(Duration::from_millis(250)));
        }
    }
}

impl Default for Lazy {
    fn default() -> Self {
        Self::new()
    }
}

/// Milliseconds since the Unix epoch, like `Date.now()`.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// `encodeURIComponent`.
pub fn encode_uri_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'!'
            | b'~'
            | b'*'
            | b'\''
            | b'('
            | b')' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub(crate) mod win {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    /// `shell.openExternal`.
    pub fn open_external(url: &str) {
        let url = HSTRING::from(url);
        unsafe {
            ShellExecuteW(
                None,
                windows::core::w!("open"),
                &url,
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }

    pub fn com_mta() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
    }

    pub fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn encode_uri_component_matches_js() {
        assert_eq!(
            encode_uri_component("rust lang & more/é"),
            "rust%20lang%20%26%20more%2F%C3%A9"
        );
        assert_eq!(
            encode_uri_component("a-b_c.d!e~f*g'h(i)"),
            "a-b_c.d!e~f*g'h(i)"
        );
    }

    #[test]
    fn lazy_starts_on_touch_and_stops_when_idle() {
        static L: Lazy = Lazy::new();
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        fn worker() {
            RUNS.fetch_add(1, Ordering::SeqCst);
            while L.wanted() {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        assert!(!L.is_running());
        L.touch(60, worker);
        L.touch(60, worker); // second ask does not start a second worker
        std::thread::sleep(Duration::from_millis(30));
        assert!(L.is_running());
        std::thread::sleep(Duration::from_millis(200));
        assert!(!L.is_running());
        assert_eq!(RUNS.load(Ordering::SeqCst), 1);
        L.touch(40, worker);
        std::thread::sleep(Duration::from_millis(20));
        assert!(L.is_running());
        std::thread::sleep(Duration::from_millis(200));
        assert!(!L.is_running());
        assert_eq!(RUNS.load(Ordering::SeqCst), 2);
    }
}
