//! `ipc/network.ts`: bytes per second in and out, summed over the real adapters.
//! Channel: `network:get` -> `{down, up}` or `null` until the first rate is known.
//! Source: `GetIfTable2` octet counters (what the "Network Interface" counters read),
//! without loopback, filter and virtual rows, which repeat the same traffic. Sampled once a second only while the widget keeps asking and
//! stopped 6 s after it stops (`Lazy`).
use super::Lazy;
use blobi_core::{json, Router, SharedHost, Store, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;

const IDLE_MS: u64 = 6000;
const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
/// Bits of `MIB_IF_ROW2::InterfaceAndOperStatusFlags`.
const HARDWARE_INTERFACE: u8 = 1;
const FILTER_INTERFACE: u8 = 2;

static LAZY: Lazy = Lazy::new();
static READING: Mutex<Option<(i64, i64)>> = Mutex::new(None);

/// One row of the interface table, as far as counting needs it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Adapter {
    luid: u64,
    loopback: bool,
    /// A filter driver's row: it repeats the counters of the adapter it sits on.
    filter: bool,
    hardware: bool,
    up: bool,
    octets: (u64, u64),
}

/// (in, out) octets by adapter.
type Counters = HashMap<u64, (u64, u64)>;

/// The adapters to count. Traffic over a VPN or a virtual switch also passes a real
/// adapter, so only hardware counts; where none is up, whatever else there is.
fn pick(rows: &[Adapter]) -> Counters {
    let real: Vec<&Adapter> = rows.iter().filter(|r| !r.loopback && !r.filter).collect();
    let hardware = real.iter().any(|r| r.hardware && r.up);
    real.iter()
        .filter(|r| r.hardware || !hardware)
        .map(|r| (r.luid, r.octets))
        .collect()
}

fn adapters() -> Option<Vec<Adapter>> {
    // SAFETY: GetIfTable2 allocates the table and sets `NumEntries` to the rows that
    // follow it; it is read only before FreeMibTable. `Value` is the plain u64 view of
    // the LUID union.
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return None;
        }
        let n = (*table).NumEntries as usize;
        let out = std::slice::from_raw_parts((*table).Table.as_ptr(), n)
            .iter()
            .map(|r| {
                let flags = r.InterfaceAndOperStatusFlags._bitfield;
                Adapter {
                    luid: r.InterfaceLuid.Value,
                    loopback: r.Type == IF_TYPE_SOFTWARE_LOOPBACK,
                    hardware: flags & HARDWARE_INTERFACE != 0,
                    filter: flags & FILTER_INTERFACE != 0,
                    up: r.OperStatus == IfOperStatusUp,
                    octets: (r.InOctets, r.OutOctets),
                }
            })
            .collect();
        FreeMibTable(table as *const _);
        Some(out)
    }
}

fn counters() -> Option<Counters> {
    adapters().map(|rows| pick(&rows))
}

/// What passed between two readings. An adapter seen in only one of them says nothing
/// yet: its counter runs since it was plugged in.
fn passed(before: &Counters, now: &Counters) -> (u64, u64) {
    let mut sum = (0u64, 0u64);
    for (luid, (i, o)) in now {
        if let Some((pi, po)) = before.get(luid) {
            sum.0 = sum.0.saturating_add(i.saturating_sub(*pi));
            sum.1 = sum.1.saturating_add(o.saturating_sub(*po));
        }
    }
    sum
}

fn rate(bytes: u64, secs: f64) -> i64 {
    if secs <= 0.0 {
        return 0;
    }
    (bytes as f64 / secs).round() as i64
}

fn worker() {
    let mut last = counters().map(|c| (c, Instant::now()));
    while LAZY.wanted() {
        LAZY.nap(Duration::from_millis(1000));
        if !LAZY.wanted() {
            break;
        }
        let now = counters().map(|c| (c, Instant::now()));
        if let (Some((before, then)), Some((after, at))) = (&last, &now) {
            let secs = at.duration_since(*then).as_secs_f64();
            let (down, up) = passed(before, after);
            *READING.lock().unwrap() = Some((rate(down, secs), rate(up, secs)));
        }
        last = now;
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

    fn row(luid: u64, octets: u64) -> Adapter {
        Adapter {
            luid,
            loopback: false,
            filter: false,
            hardware: true,
            up: true,
            octets: (octets, octets / 10),
        }
    }

    #[test]
    fn rate_is_bytes_per_second() {
        assert_eq!(rate(2000, 2.0), 1000);
        assert_eq!(rate(10, 0.0), 0);
    }

    #[test]
    fn filter_and_virtual_rows_do_not_repeat_the_adapter() {
        let rows = [
            row(1, 1000),
            Adapter {
                filter: true,
                hardware: false,
                ..row(2, 1000)
            },
            Adapter {
                filter: true,
                ..row(3, 1000)
            },
            Adapter {
                hardware: false,
                ..row(4, 900)
            }, // a VPN over adapter 1
            Adapter {
                loopback: true,
                hardware: false,
                ..row(5, 50)
            },
            row(6, 70),
        ];
        assert_eq!(pick(&rows), HashMap::from([(1, (1000, 100)), (6, (70, 7))]));
    }

    #[test]
    fn without_hardware_the_virtual_adapters_count() {
        let rows = [
            Adapter {
                up: false,
                ..row(1, 5)
            },
            Adapter {
                hardware: false,
                ..row(2, 40)
            },
            Adapter {
                filter: true,
                ..row(3, 40)
            },
        ];
        assert_eq!(pick(&rows), HashMap::from([(1, (5, 0)), (2, (40, 4))]));
    }

    #[test]
    fn only_adapters_in_both_readings_count() {
        let before = HashMap::from([(1, (100, 10)), (2, (500, 50)), (4, (9, 9))]);
        let now = HashMap::from([(1, (160, 15)), (2, (3, 1)), (3, (1_000_000, 1_000_000))]);
        assert_eq!(passed(&before, &now), (60, 5));
    }

    #[test]
    fn counters_are_readable() {
        assert!(counters().is_some());
    }
}
