//! Port of `main/updater.ts` on tauri-plugin-updater (`update:get`, `update:check`, `update:state`).
//!
//! Same behavior: a check a minute after launch and every six hours, an update downloads in the
//! background, and once downloaded it installs by itself when the PC has been left alone for a
//! minute (so the notch never restarts under someone's hand). A dev run never checks, and the
//! Microsoft Store build leaves updating to the Store.
//!
//! Not ported: electron-updater's "also install when the app quits".
use super::{sh, win};
use blobi_core::{json, Router, Value};
use parking_lot::Mutex;
use std::time::Duration;
use tauri_plugin_updater::{Update, UpdaterExt};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

/// How often a running app looks again.
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// How long the PC must go without mouse or keyboard before a downloaded update installs.
const AWAY_SECONDS: u64 = 60;

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Plain(&'static str),
    Downloading { next: String, percent: u32 },
    Ready { next: String },
}

pub fn state_json(state: &State, version: &str) -> Value {
    match state {
        State::Plain(status) => json!({ "status": status, "version": version }),
        State::Downloading { next, percent } => json!({ "status": "downloading", "version": version, "next": next, "percent": percent }),
        State::Ready { next } => json!({ "status": "ready", "version": version, "next": next }),
    }
}

/// Seconds since the last input, given the tick count now and at the last input (both wrap at 49 days).
pub fn idle_seconds(now_tick: u32, last_input_tick: u32) -> u64 {
    (now_tick.wrapping_sub(last_input_tick) / 1000) as u64
}

fn system_idle_seconds() -> u64 {
    let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        if GetLastInputInfo(&mut info).as_bool() {
            idle_seconds(GetTickCount(), info.dwTime)
        } else {
            0
        }
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static PENDING: Mutex<Option<(Update, Vec<u8>)>> = Mutex::new(None);

fn version() -> String {
    sh().app.package_info().version.to_string()
}

fn current() -> State {
    STATE.lock().clone().unwrap_or(State::Plain("idle"))
}

fn publish(next: State) {
    *STATE.lock() = Some(next.clone());
    sh().host.emit_all("update:state", vec![state_json(&next, &version())]);
}

fn disabled() -> bool {
    tauri::is_dev() || win::is_store_package()
}

async fn check_once() {
    if disabled() {
        return;
    }
    publish(State::Plain("checking"));
    let result: Result<(), tauri_plugin_updater::Error> = async {
        let updater = sh().app.updater()?;
        match updater.check().await? {
            None => publish(State::Plain("none")),
            Some(update) => {
                let next = update.version.clone();
                publish(State::Downloading { next: next.clone(), percent: 0 });
                let mut got: u64 = 0;
                let bytes = update
                    .download(
                        |chunk, total| {
                            got += chunk as u64;
                            if let Some(total) = total.filter(|t| *t > 0) {
                                let percent = ((got as f64 / total as f64) * 100.0).round() as u32;
                                if current() != (State::Downloading { next: next.clone(), percent }) {
                                    publish(State::Downloading { next: next.clone(), percent });
                                }
                            }
                        },
                        || {},
                    )
                    .await?;
                *PENDING.lock() = Some((update, bytes));
                publish(State::Ready { next });
                watch_idle();
            }
        }
        Ok(())
    }
    .await;
    if result.is_err() {
        publish(State::Plain("error"));
    }
}

/// Downloaded: installs on its own once nobody is using the PC. No button to press.
fn watch_idle() {
    static WATCHING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if WATCHING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async {
        loop {
            tokio::time::sleep(Duration::from_secs(15)).await;
            if system_idle_seconds() < AWAY_SECONDS {
                continue;
            }
            let pending = PENDING.lock().take();
            if let Some((update, bytes)) = pending {
                // Runs the installer, which restarts the app.
                if update.install(bytes).is_err() {
                    publish(State::Plain("error"));
                }
            }
            WATCHING.store(false, std::sync::atomic::Ordering::SeqCst);
            break;
        }
    });
}

pub fn register(r: &mut Router) {
    r.handle_sync("update:get", |_c, _a| Ok(state_json(&current(), &version())));
    // Not awaited: the renderer follows progress through `update:state`.
    r.handle_sync("update:check", |_c, _a| {
        tauri::async_runtime::spawn(check_once());
        Ok(Value::Null)
    });
}

pub fn start() {
    *STATE.lock() = Some(State::Plain(if win::is_store_package() {
        "store"
    } else if tauri::is_dev() {
        "dev"
    } else {
        "idle"
    }));
    if disabled() {
        return;
    }
    // Not at launch, with everything else starting: a minute in, then every six hours.
    tauri::async_runtime::spawn(async {
        tokio::time::sleep(Duration::from_secs(60)).await;
        loop {
            check_once().await;
            tokio::time::sleep(EVERY).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_payloads_match_the_electron_shapes() {
        assert_eq!(state_json(&State::Plain("dev"), "1.2.0"), json!({ "status": "dev", "version": "1.2.0" }));
        assert_eq!(
            state_json(&State::Downloading { next: "1.3.0".into(), percent: 40 }, "1.2.0"),
            json!({ "status": "downloading", "version": "1.2.0", "next": "1.3.0", "percent": 40 })
        );
        assert_eq!(state_json(&State::Ready { next: "1.3.0".into() }, "1.2.0"), json!({ "status": "ready", "version": "1.2.0", "next": "1.3.0" }));
    }

    #[test]
    fn idle_seconds_survive_tick_wraparound() {
        assert_eq!(idle_seconds(90_000, 30_000), 60);
        assert_eq!(idle_seconds(5_000, u32::MAX - 54_999), 60);
    }
}
