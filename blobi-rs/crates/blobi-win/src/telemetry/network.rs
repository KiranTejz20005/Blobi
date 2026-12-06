//! `ipc/network.ts`: bytes per second in and out, summed over every adapter.
//! Channel: `network:get` -> `{down, up}` or `null` until the first rate is known.
//! Source: `GetIfTable2` octet counters (what the "Network Interface" counters read),
//! loopback excluded. Sampled once a second only while the widget keeps asking and
//! stopped 6 s after it stops (`Lazy`).
use super::Lazy;
use blobi_core::{json, Router, SharedHost, Store, Value};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};

const IDLE_MS: u64 = 6000;
const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;

static LAZY: Lazy = Lazy::new();
static READING: Mutex<Option<(i64, i64)>> = Mutex::new(None);

/// Total (in, out) octets over all non-loopback interfaces.
fn octets() -> Option<(u64, u64)> {
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return None;
        }
        let n = (*table).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), n);
        let (mut i, mut o) = (0u64, 0u64);
        for r in rows {
            if r.Type == IF_TYPE_SOFTWARE_LOOPBACK {
                continue;
            }
            i = i.wrapping_add(r.InOctets);
            o = o.wrapping_add(r.OutOctets);
        }
        FreeMibTable(table as *const _);
        Some((i, o))
    }
}

/// Bytes per second between two counter readings (a reset reads as 0).
pub fn rate(before: u64, now: u64, secs: f64) -> i64 {
    if secs <= 0.0 {
        return 0;
    }
    (now.saturating_sub(before) as f64 / secs).round() as i64
}

fn worker() {
    let mut last = octets().map(|c| (c, Instant::now()));
    while LAZY.wanted() {
        LAZY.nap(Duration::from_millis(1000));
        if !LAZY.wanted() {
            break;
        }
        if let (Some(((pi, po), at)), Some((ci, co))) = (last, octets()) {
            let secs = at.elapsed().as_secs_f64();
            *READING.lock().unwrap() = Some((rate(pi, ci, secs), rate(po, co, secs)));
            last = Some(((ci, co), Instant::now()));
        } else {
            last = octets().map(|c| (c, Instant::now()));
        }
    }
}

pub fn register(r: &mut Router, _host: SharedHost, _store: Arc<Store>) {
    r.handle_sync("network:get", |_c, _a| {
        LAZY.touch(IDLE_MS, worker);
        Ok(match *READING.lock().unwrap() {
            Some((down, up)) => json!({ "down": down, "up": up }),
            None => Value::Null,
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_is_bytes_per_second() {
        assert_eq!(rate(1000, 3000, 2.0), 1000);
        assert_eq!(rate(5, 4, 1.0), 0);
        assert_eq!(rate(0, 10, 0.0), 0);
    }

    #[test]
    fn counters_are_readable() {
        assert!(octets().is_some());
    }
}
