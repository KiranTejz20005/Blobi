//! Screen time (`main/ipc/screentime.ts`). Every 5 s the foreground app and the time
//! since the last input are sampled in-process (no PowerShell). Time counts while the
//! PC is in use: not idle for three minutes, locked, or asleep. Window titles are
//! never read.
use super::screentime_store::{Day, Legacy, ScreenTimeFile, ScreenTimeStore};
use super::shellimg;
use super::winutil::{blocking, day_key, day_key_offset, local_now, now_ms, Local};
use blobi_core::{json, Router, SharedHost, Store, Value};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

pub const TICK_MS: u64 = 5000;
/// No input for this long and the PC counts as unattended.
pub const IDLE_MS: u64 = 3 * 60 * 1000;
/// A tick can credit at most this much, so waking from sleep never counts the night.
pub const MAX_CREDIT_MS: u64 = 2 * TICK_MS;
/// How often what was counted is written to disk.
pub const SAVE_EVERY: Duration = Duration::from_secs(30);

/// Processes that mean the PC is locked or the screen is not being used.
const AWAY: [&str; 3] = ["lockapp", "logonui", "idle"];

/// Well-known process names, as people say them.
pub fn friendly(raw: &str) -> String {
    let lower = raw.to_lowercase();
    let name = if lower.ends_with(".root") {
        &raw[..raw.len() - 5]
    } else if lower.ends_with(".exe") {
        &raw[..raw.len() - 4]
    } else {
        raw
    };
    let mapped = match name.to_lowercase().as_str() {
        "chrome" => Some("Chrome"),
        "msedge" => Some("Edge"),
        "firefox" => Some("Firefox"),
        "code" => Some("VS Code"),
        "cursor" => Some("Cursor"),
        "explorer" => Some("File Explorer"),
        "windowsterminal" => Some("Terminal"),
        "powershell" => Some("PowerShell"),
        "slack" => Some("Slack"),
        "discord" => Some("Discord"),
        "spotify" => Some("Spotify"),
        "teams" => Some("Teams"),
        "winword" => Some("Word"),
        "excel" => Some("Excel"),
        "powerpnt" => Some("PowerPoint"),
        "notepad" => Some("Notepad"),
        "claude" => Some("Claude"),
        _ => None,
    };
    if let Some(m) = mapped {
        return m.to_string();
    }
    let mut chars = name.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

#[derive(Default)]
pub struct Acct {
    pub last_tick: u64,
    pub dirty: bool,
}

/// One sample. Sets `acct.dirty` when time was credited.
pub fn credit(
    file: &mut ScreenTimeFile,
    acct: &mut Acct,
    now: u64,
    idle_ms: u64,
    name: &str,
    path: &str,
    local: Local,
) {
    let elapsed = if acct.last_tick != 0 {
        now.saturating_sub(acct.last_tick).min(MAX_CREDIT_MS)
    } else {
        TICK_MS
    };
    acct.last_tick = now;
    if idle_ms >= IDLE_MS || name.is_empty() || AWAY.contains(&name.to_lowercase().as_str()) {
        return;
    }
    let key = day_key(local.year, local.month, local.day);
    let day = file.days.entry(key).or_default();
    day.total += elapsed;
    let app = friendly(name);
    *day.apps.entry(app.clone()).or_insert(0) += elapsed;
    let hours = day.hours.get_or_insert_with(|| vec![0; 24]);
    if hours.len() < 24 {
        hours.resize(24, 0);
    }
    hours[local.hour.min(23)] += elapsed;
    // Remember where the app is, once, for its icon.
    if !path.is_empty() && !file.apps.contains_key(&app) {
        file.apps.insert(app, path.to_string());
    }
    acct.dirty = true;
}

fn sorted_apps(day: Option<&Day>) -> Vec<(String, u64)> {
    let mut apps: Vec<(String, u64)> = day
        .map(|d| d.apps.iter().map(|(k, v)| (k.clone(), *v)).collect())
        .unwrap_or_default();
    apps.sort_by(|a, b| b.1.cmp(&a.1));
    apps
}

fn name_ms(apps: &[(String, u64)]) -> Vec<Value> {
    apps.iter()
        .map(|(n, ms)| json!({"name": n, "ms": ms}))
        .collect()
}

/// `screentime:report`.
pub fn report(file: &ScreenTimeFile, today: Local, tracking: bool) -> Value {
    let week: Vec<(String, u64)> = (0..7)
        .map(|i| {
            let date = day_key_offset(today, -(6 - i as i64));
            let ms = file.days.get(&date).map(|d| d.total).unwrap_or(0);
            (date, ms)
        })
        .collect();
    let mut apps = sorted_apps(file.days.get(&day_key(today.year, today.month, today.day)));
    apps.truncate(6);
    // The week's busiest app, across all seven days.
    let mut totals: Vec<(String, u64)> = Vec::new();
    for (date, _) in &week {
        if let Some(d) = file.days.get(date) {
            for (name, ms) in &d.apps {
                match totals.iter_mut().find(|t| &t.0 == name) {
                    Some(t) => t.1 += ms,
                    None => totals.push((name.clone(), *ms)),
                }
            }
        }
    }
    let mut top: Option<&(String, u64)> = None;
    for t in &totals {
        if top.is_none_or(|b| t.1 > b.1) {
            top = Some(t);
        }
    }
    json!({
        "week": week.iter().map(|(d, ms)| json!({"date": d, "ms": ms})).collect::<Vec<_>>(),
        "apps": name_ms(&apps),
        "weekTop": top.map(|(n, ms)| json!({"name": n, "ms": ms})).unwrap_or(Value::Null),
        "tracking": tracking,
    })
}

fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
}

/// `screentime:day`.
pub fn day_detail(file: &ScreenTimeFile, date: &str) -> Value {
    if !valid_date(date) {
        return Value::Null;
    }
    let day = file.days.get(date);
    json!({
        "date": date,
        "total": day.map(|d| d.total).unwrap_or(0),
        "apps": name_ms(&sorted_apps(day)),
        "hours": day.and_then(|d| d.hours.clone()).map(|h| json!(h)).unwrap_or(Value::Null),
    })
}

struct Shared {
    store: Arc<Store>,
    data: Mutex<ScreenTimeStore>,
    acct: Mutex<Acct>,
    icons: Mutex<HashMap<String, Option<String>>>,
}

static SHARED: OnceLock<Arc<Shared>> = OnceLock::new();

impl Shared {
    fn enabled(&self) -> bool {
        self.store
            .get("settings")
            .get("trackScreenTime")
            .is_none_or(|v| v != &Value::Bool(false))
    }

    fn save(&self) {
        let mut a = self.acct.lock();
        if !a.dirty {
            return;
        }
        a.dirty = false;
        drop(a);
        self.data.lock().persist();
    }
}

/// Given to the shared message window: save before lock/suspend.
#[derive(Clone)]
pub struct Handle(Arc<Shared>);

impl Handle {
    pub fn save(&self) {
        self.0.save();
    }
}

/// Today's total, in ms.
pub fn screen_time_today() -> u64 {
    SHARED.get().map_or(0, |s| {
        let t = local_now();
        s.data
            .lock()
            .data
            .days
            .get(&day_key(t.year, t.month, t.day))
            .map(|d| d.total)
            .unwrap_or(0)
    })
}

/// Flush at quit (the Electron `stopScreenTime`).
pub fn stop_screen_time() {
    if let Some(s) = SHARED.get() {
        s.save();
    }
}

fn process_name_from_snapshot(pid: u32) -> String {
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return String::new();
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = String::new();
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                if entry.th32ProcessID == pid {
                    found = super::winutil::from_wide(&entry.szExeFile);
                    break;
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        found
            .strip_suffix(".exe")
            .map(str::to_string)
            .unwrap_or(found)
    }
}

/// (idle ms, process name, exe path) of the foreground app.
fn sample() -> (u64, String, String) {
    unsafe {
        let mut lii = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        let idle = if GetLastInputInfo(&mut lii).as_bool() {
            GetTickCount().wrapping_sub(lii.dwTime) as u64
        } else {
            0
        };
        let hwnd = GetForegroundWindow();
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return (idle, String::new(), String::new());
        }
        let mut path = String::new();
        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = vec![0u16; 1024];
            let mut len = buf.len() as u32;
            if QueryFullProcessImageNameW(
                h,
                PROCESS_NAME_WIN32,
                windows::core::PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok()
            {
                path = String::from_utf16_lossy(&buf[..len as usize]);
            }
            let _ = CloseHandle(h);
        }
        let name = if path.is_empty() {
            process_name_from_snapshot(pid)
        } else {
            std::path::Path::new(&path)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default()
        };
        (idle, name, path)
    }
}

fn tick(s: &Shared) {
    let (idle, name, path) = sample();
    let t = local_now();
    let mut data = s.data.lock();
    let mut acct = s.acct.lock();
    credit(
        &mut data.data,
        &mut acct,
        now_ms(),
        idle,
        name.trim(),
        path.trim(),
        t,
    );
}

pub fn register(r: &mut Router, host: SharedHost, store: Arc<Store>) -> Handle {
    // Loaded now, so a damaged file is found at start, not when first needed.
    let legacy = {
        let days = store.get("screenTime");
        if days.as_object().is_some_and(|m| !m.is_empty()) {
            let apps = store.get("screenTimeApps");
            let v =
                json!({ "days": days, "apps": if apps.is_object() { apps } else { json!({}) } });
            super::screentime_store::parse_file(&v.to_string()).map(|days| Legacy { days })
        } else {
            None
        }
    };
    let (data, migrated) = ScreenTimeStore::load(host.user_data_dir(), legacy);
    if migrated {
        store.set("screenTime", Value::Null);
        store.set("screenTimeApps", Value::Null);
    }
    let shared = Arc::new(Shared {
        store,
        data: Mutex::new(data),
        acct: Mutex::new(Acct::default()),
        icons: Mutex::new(HashMap::new()),
    });
    let _ = SHARED.set(shared.clone());

    // The sampler sleeps between ticks; while tracking is off it only wakes to look.
    {
        let s = shared.clone();
        let _ = std::thread::Builder::new()
            .name("screentime".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                let mut last_save = Instant::now();
                loop {
                    if s.enabled() {
                        tick(&s);
                        std::thread::sleep(Duration::from_millis(TICK_MS));
                    } else {
                        s.acct.lock().last_tick = 0;
                        std::thread::sleep(SAVE_EVERY);
                    }
                    if last_save.elapsed() >= SAVE_EVERY {
                        s.save();
                        last_save = Instant::now();
                    }
                }
            });
    }

    let s = shared.clone();
    r.handle_sync("screentime:get", move |_c, _a| {
        let t = local_now();
        let ms = s
            .data
            .lock()
            .data
            .days
            .get(&day_key(t.year, t.month, t.day))
            .map(|d| d.total)
            .unwrap_or(0);
        Ok(json!({ "installed": true, "ms": ms }))
    });
    let s = shared.clone();
    r.handle_sync("screentime:report", move |_c, _a| {
        Ok(report(&s.data.lock().data, local_now(), s.enabled()))
    });
    let s = shared.clone();
    r.handle_sync("screentime:day", move |_c, a| {
        Ok(match a.first().and_then(Value::as_str) {
            Some(date) => day_detail(&s.data.lock().data, date),
            None => Value::Null,
        })
    });
    let s = shared.clone();
    r.handle("screentime:icons", move |_c, a| {
        let s = s.clone();
        async move {
            let names: Vec<String> = a
                .first()
                .and_then(Value::as_array)
                .map(|v| {
                    v.iter()
                        .filter_map(|x| x.as_str().map(str::to_string))
                        .take(40)
                        .collect()
                })
                .unwrap_or_default();
            let mut out = serde_json::Map::new();
            let mut todo = Vec::new();
            for name in names {
                let cached = s.icons.lock().get(&name).cloned();
                match cached {
                    Some(c) => {
                        out.insert(name, c.map(Value::String).unwrap_or(Value::Null));
                    }
                    None => {
                        let path = s.data.lock().data.apps.get(&name).cloned();
                        todo.push((name, path));
                    }
                }
            }
            if !todo.is_empty() {
                let looked = blocking(move || {
                    todo.into_iter()
                        .map(|(n, p)| {
                            let u = p.and_then(|p| shellimg::file_icon(&p));
                            (n, u)
                        })
                        .collect::<Vec<_>>()
                })
                .await
                .unwrap_or_default();
                for (name, url) in looked {
                    s.icons.lock().insert(name.clone(), url.clone());
                    out.insert(name, url.map(Value::String).unwrap_or(Value::Null));
                }
            }
            Ok(Value::Object(out))
        }
    });
    let s = shared.clone();
    r.handle_sync("screentime:clear", move |_c, _a| {
        s.data.lock().clear();
        s.icons.lock().clear();
        s.acct.lock().dirty = false;
        Ok(Value::Null)
    });
    Handle(shared)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(h: usize) -> Local {
        Local {
            year: 2026,
            month: 5,
            day: 10,
            hour: h,
        }
    }

    #[test]
    fn friendly_names() {
        assert_eq!(friendly("chrome"), "Chrome");
        assert_eq!(friendly("MSEDGE.exe"), "Edge");
        assert_eq!(friendly("Code"), "VS Code");
        assert_eq!(friendly("figma"), "Figma");
        assert_eq!(friendly("foo.root"), "Foo");
        assert_eq!(friendly(""), "");
    }

    #[test]
    fn first_tick_credits_one_interval_then_elapsed_clamped() {
        let mut f = ScreenTimeFile::default();
        let mut a = Acct::default();
        credit(&mut f, &mut a, 1_000_000, 0, "chrome", "C:\\c.exe", at(9));
        assert_eq!(f.days["2026-05-10"].total, 5000);
        credit(
            &mut f,
            &mut a,
            1_005_200,
            0,
            "chrome",
            "C:\\other.exe",
            at(9),
        );
        assert_eq!(f.days["2026-05-10"].total, 10200);
        // Woke from a night of sleep: at most two ticks.
        credit(
            &mut f,
            &mut a,
            1_005_200 + 8 * 3_600_000,
            0,
            "chrome",
            "",
            at(9),
        );
        assert_eq!(f.days["2026-05-10"].total, 20200);
        let d = &f.days["2026-05-10"];
        assert_eq!(d.apps["Chrome"], 20200);
        assert_eq!(d.hours.as_ref().unwrap()[9], 20200);
        assert_eq!(d.hours.as_ref().unwrap().len(), 24);
        // The path is remembered once, the first one.
        assert_eq!(f.apps["Chrome"], "C:\\c.exe");
        assert!(a.dirty);
    }

    #[test]
    fn idle_locked_and_nameless_do_not_count_but_advance_the_clock() {
        let mut f = ScreenTimeFile::default();
        let mut a = Acct::default();
        credit(&mut f, &mut a, 10_000, IDLE_MS, "chrome", "", at(1));
        credit(&mut f, &mut a, 15_000, 0, "LockApp", "", at(1));
        credit(&mut f, &mut a, 20_000, 0, "LogonUI", "", at(1));
        credit(&mut f, &mut a, 25_000, 0, "", "", at(1));
        assert!(f.days.is_empty());
        assert!(!a.dirty);
        // The skipped ticks still moved last_tick, so this credits 5 s, not more.
        credit(&mut f, &mut a, 30_000, IDLE_MS - 1, "slack", "", at(1));
        assert_eq!(f.days["2026-05-10"].total, 5000);
    }

    #[test]
    fn report_week_and_top() {
        let mut f = ScreenTimeFile::default();
        let today = Local {
            year: 2026,
            month: 3,
            day: 2,
            hour: 0,
        };
        f.days.insert(
            "2026-03-02".into(),
            Day {
                total: 300,
                apps: [("A".to_string(), 100), ("B".to_string(), 200)].into(),
                hours: None,
            },
        );
        f.days.insert(
            "2026-02-28".into(),
            Day {
                total: 500,
                apps: [("A".to_string(), 500)].into(),
                hours: None,
            },
        );
        let r = report(&f, today, true);
        let week = r["week"].as_array().unwrap();
        assert_eq!(week.len(), 7);
        assert_eq!(week[0]["date"], "2026-02-24");
        assert_eq!(week[6]["date"], "2026-03-02");
        assert_eq!(week[4]["ms"], 500);
        assert_eq!(r["apps"][0]["name"], "B");
        assert_eq!(r["weekTop"], json!({"name": "A", "ms": 600}));
        assert_eq!(r["tracking"], true);
        assert_eq!(
            report(&ScreenTimeFile::default(), today, false)["weekTop"],
            Value::Null
        );
    }

    #[test]
    fn day_detail_validates_date() {
        let mut f = ScreenTimeFile::default();
        f.days.insert(
            "2026-03-02".into(),
            Day {
                total: 3,
                apps: [("A".to_string(), 3)].into(),
                hours: Some(vec![1; 24]),
            },
        );
        assert_eq!(day_detail(&f, "nope"), Value::Null);
        assert_eq!(day_detail(&f, "2026-3-2"), Value::Null);
        assert_eq!(day_detail(&f, "2026-03-02")["total"], 3);
        let empty = day_detail(&f, "2026-03-03");
        assert_eq!(empty["total"], 0);
        assert_eq!(empty["hours"], Value::Null);
    }
}
