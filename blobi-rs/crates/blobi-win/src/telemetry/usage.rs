//! `ipc/usage.ts`: CPU, memory and GPU load for the Right now card's Usage page.
//!
//! * CPU: busy share between samples from `GetSystemTimes` (same idle/total maths as
//!   Node's `os.cpus()`), sampled every 2 s once asked for, history of 30 points.
//! * Memory: `1 - available/total` (`GlobalMemoryStatusEx`, as `os.freemem()`).
//! * GPU: PDH `\GPU Engine(*)\Utilization Percentage`, summed per engine type, the
//!   busiest type wins, capped at 100. Sampled only while the page keeps asking and
//!   stopped 6 s after it stops (`Lazy`).
use super::Lazy;
use blobi_core::{Router, SharedHost, Store, Value};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
    PDH_MORE_DATA,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub cpu: f64,
    pub memory: f64,
    pub gpu: Option<f64>,
    pub cpu_history: Vec<f64>,
}

/// How long after the last ask the GPU sampler is kept: the page polls every 2 s.
const IDLE_MS: u64 = 6000;
const HISTORY_POINTS: usize = 30;
const SAMPLE_MS: u64 = 2000;

static GPU_LAZY: Lazy = Lazy::new();
static GPU: Mutex<Option<f64>> = Mutex::new(None);
static CPU: OnceLock<Mutex<CpuState>> = OnceLock::new();
static CPU_TIMER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Default)]
struct CpuState {
    last: Option<(u64, u64)>, // (idle, total)
    history: Vec<f64>,
}

fn ft(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

/// (idle, total) cumulative system times. Kernel time includes idle.
fn system_times() -> (u64, u64) {
    let (mut i, mut k, mut u) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    unsafe {
        let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
    }
    (ft(i), ft(k) + ft(u))
}

/// Busy share between two (idle, total) readings.
pub fn busy_share(before: (u64, u64), now: (u64, u64)) -> f64 {
    let total = now.1.saturating_sub(before.1);
    let idle = now.0.saturating_sub(before.0);
    if total > 0 {
        (1.0 - idle as f64 / total as f64).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// `[...history.slice(1 - POINTS), value]`
pub fn push_history(history: &mut Vec<f64>, value: f64) {
    let keep = HISTORY_POINTS - 1;
    if history.len() > keep {
        let drop = history.len() - keep;
        history.drain(..drop);
    }
    history.push(value);
}

fn cpu_state() -> &'static Mutex<CpuState> {
    CPU.get_or_init(|| {
        Mutex::new(CpuState {
            last: Some(system_times()),
            history: Vec::new(),
        })
    })
}

fn sample_cpu() {
    let mut s = cpu_state().lock().unwrap();
    let now = system_times();
    let share = s.last.map(|b| busy_share(b, now)).unwrap_or(0.0);
    s.last = Some(now);
    push_history(&mut s.history, share);
}

fn memory_share() -> f64 {
    let mut m = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe {
        if GlobalMemoryStatusEx(&mut m).is_ok() && m.ullTotalPhys > 0 {
            return 1.0 - m.ullAvailPhys as f64 / m.ullTotalPhys as f64;
        }
    }
    0.0
}

/// Engine type of a GPU Engine instance name: `..._engtype_3D` -> `3D`.
pub fn engine_type(instance: &str) -> Option<&str> {
    let at = instance.find("engtype_")? + "engtype_".len();
    let rest = &instance[at..];
    let end = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    if end == 0 {
        None
    } else {
        Some(&rest[..end])
    }
}

/// Busiest engine type's summed utilization, rounded to 0.1, capped at 100.
pub fn busiest_engine(samples: &[(String, f64)]) -> f64 {
    let mut by: HashMap<&str, f64> = HashMap::new();
    for (name, v) in samples {
        if let Some(t) = engine_type(name) {
            *by.entry(t).or_default() += *v;
        }
    }
    let max = by.values().cloned().fold(0.0_f64, f64::max);
    ((max * 10.0).round() / 10.0).min(100.0)
}

fn read_gpu_samples(counter: PDH_HCOUNTER) -> Option<Vec<(String, f64)>> {
    unsafe {
        let mut bytes = 0u32;
        let mut count = 0u32;
        let rc =
            PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, None);
        if rc != PDH_MORE_DATA || bytes == 0 {
            return None;
        }
        // u64 backing keeps the buffer 8-aligned for the item structs.
        let mut buf = vec![0u64; (bytes as usize).div_ceil(8)];
        let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        let rc = PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut bytes,
            &mut count,
            Some(items),
        );
        if rc != 0 {
            return None;
        }
        let mut out = Vec::with_capacity(count as usize);
        for i in 0..count as usize {
            let it = &*items.add(i);
            if it.FmtValue.CStatus == 0 || it.FmtValue.CStatus == 0x00000001 {
                out.push((
                    it.szName.to_string().unwrap_or_default(),
                    it.FmtValue.Anonymous.doubleValue,
                ));
            }
        }
        Some(out)
    }
}

fn gpu_worker() {
    unsafe {
        let mut query = PDH_HQUERY::default();
        let mut counter = PDH_HCOUNTER::default();
        let ok = PdhOpenQueryW(PCWSTR::null(), 0, &mut query) == 0
            && PdhAddEnglishCounterW(
                query,
                w!("\\GPU Engine(*)\\Utilization Percentage"),
                0,
                &mut counter,
            ) == 0;
        if !ok {
            // The counter does not resolve: Get-Counter answered nothing, which the TS read as 0.
            if query != PDH_HQUERY::default() {
                PdhCloseQuery(query);
            }
            *GPU.lock().unwrap() = Some(0.0);
            while GPU_LAZY.wanted() {
                GPU_LAZY.nap(Duration::from_millis(500));
            }
            return;
        }
        PdhCollectQueryData(query);
        while GPU_LAZY.wanted() {
            GPU_LAZY.nap(Duration::from_millis(1000));
            if !GPU_LAZY.wanted() {
                break;
            }
            if PdhCollectQueryData(query) == 0 {
                let value = read_gpu_samples(counter)
                    .map(|s| busiest_engine(&s))
                    .unwrap_or(0.0);
                *GPU.lock().unwrap() = Some(value);
            }
        }
        PdhCloseQuery(query);
    }
}

fn start_cpu_timer() {
    if CPU_TIMER.swap(true, std::sync::atomic::Ordering::AcqRel) {
        return;
    }
    // Like the TS interval: once asked for, the CPU history keeps filling (a couple of
    // numbers every 2 s) so the graph still has its minute when the notch opens again.
    let _ = std::thread::Builder::new()
        .stack_size(128 * 1024)
        .spawn(|| loop {
            std::thread::sleep(Duration::from_millis(SAMPLE_MS));
            sample_cpu();
        });
}

pub fn get() -> Usage {
    GPU_LAZY.touch(IDLE_MS, gpu_worker);
    if !CPU_TIMER.load(std::sync::atomic::Ordering::Acquire) {
        sample_cpu();
        start_cpu_timer();
    }
    let history = cpu_state().lock().unwrap().history.clone();
    Usage {
        cpu: history.last().copied().unwrap_or(0.0),
        memory: memory_share(),
        gpu: *GPU.lock().unwrap(),
        cpu_history: history,
    }
}

pub fn register(r: &mut Router, _host: SharedHost, _store: Arc<Store>) {
    // The CPU baseline is taken now, so the first reading covers time since startup like os.cpus().
    let _ = cpu_state();
    r.handle_sync("usage:get", |_c, _a| {
        Ok(serde_json::to_value(get()).unwrap_or(Value::Null))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busy_share_is_one_minus_idle_over_total() {
        assert_eq!(busy_share((0, 0), (25, 100)), 0.75);
        assert_eq!(busy_share((10, 10), (10, 10)), 0.0);
    }

    #[test]
    fn history_keeps_30_points() {
        let mut h = Vec::new();
        for i in 0..45 {
            push_history(&mut h, i as f64);
        }
        assert_eq!(h.len(), 30);
        assert_eq!(h[0], 15.0);
        assert_eq!(*h.last().unwrap(), 44.0);
    }

    #[test]
    fn engine_type_and_busiest() {
        assert_eq!(
            engine_type("pid_12_luid_0x0_0x1_phys_0_eng_0_engtype_3D"),
            Some("3D")
        );
        assert_eq!(
            engine_type("pid_1_engtype_VideoDecode"),
            Some("VideoDecode")
        );
        assert_eq!(engine_type("nothing"), None);
        let s = vec![
            ("a_engtype_3D".to_string(), 60.0),
            ("b_engtype_3D".to_string(), 55.04),
            ("c_engtype_Copy".to_string(), 10.0),
        ];
        assert_eq!(busiest_engine(&s), 100.0);
        assert_eq!(busiest_engine(&[("x_engtype_Copy".into(), 12.34)]), 12.3);
        assert_eq!(busiest_engine(&[]), 0.0);
    }

    #[test]
    fn live_readings_are_sane() {
        let m = memory_share();
        assert!(m > 0.0 && m < 1.0);
    }
}
