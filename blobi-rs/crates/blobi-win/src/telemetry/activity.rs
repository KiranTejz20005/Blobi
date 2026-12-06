//! `ipc/activity.ts` + `ipc/activityScript.ts`: the `activity:event` stream.
//!
//! `{kind:'brightness',level}`, `{kind:'recording',app}`, `{kind:'build',name}`,
//! `{kind:'notification',app,title,body}`, `{kind:'download',name,state,bytes}`.
//!
//! One thread ticks every 1.5 s like the PowerShell loop, but with a ToolHelp
//! snapshot instead of `Get-Process`, in-process WinRT for toasts, and WMI only when
//! it can matter (brightness only if the first read found a panel; node command lines
//! only when a `node.exe` exists). The Downloads folder is watched with `notify`
//! (ReadDirectoryChangesW), no polling until a partial file appears.
use super::notifications::push_notification;
use blobi_core::{json, Router, SharedHost, Store, Value};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use windows::core::HSTRING;
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, TRUE};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindow, GetWindowThreadProcessId, IsWindowVisible, GW_OWNER};
use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
use windows::UI::Notifications::NotificationKinds;

const RECORDERS: [&str; 12] = [
    "ScreenToGif", "obs64", "obs32", "ShareX", "CamtasiaStudio", "CamRecorder", "Bandicam", "Action", "Captura", "FlashBack",
    "GeForceExperience", "RadeonSoftware",
];
const BUILDERS: [&str; 9] = ["msbuild", "devenv", "cargo", "rustc", "cmake", "ninja", "gradlew", "gradle", "javac"];

/// What one tick saw.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tick {
    pub brightness: Option<u32>,
    pub recording: Option<String>,
    pub build: Option<String>,
    pub notifications: Vec<(String, String, String)>,
}

/// Turns ticks into events: only changes are emitted; the first brightness is the
/// starting state, not a change.
#[derive(Default)]
pub struct Tracker {
    brightness: Option<u32>,
    recording: Option<String>,
    build: Option<String>,
}

impl Tracker {
    pub fn update(&mut self, t: Tick) -> Vec<Value> {
        let mut ev = Vec::new();
        if let Some(b) = t.brightness {
            if Some(b) != self.brightness {
                if self.brightness.is_some() {
                    ev.push(json!({ "kind": "brightness", "level": b as f64 / 100.0 }));
                }
                self.brightness = Some(b);
            }
        }
        if t.recording != self.recording {
            self.recording = t.recording.clone();
            ev.push(json!({ "kind": "recording", "app": t.recording }));
        }
        if t.build != self.build {
            self.build = t.build.clone();
            ev.push(json!({ "kind": "build", "name": t.build }));
        }
        for (app, title, body) in t.notifications {
            ev.push(json!({ "kind": "notification", "app": app, "title": title, "body": body }));
        }
        ev
    }
}

/// Friendly build name for a native builder process.
pub fn build_name(process: &str) -> String {
    let p = process.to_lowercase();
    if p.contains("cargo") || p.contains("rustc") {
        "Cargo Project".into()
    } else if p.contains("msbuild") || p.contains("dotnet") {
        "Solution Build".into()
    } else if p.contains("cmake") || p.contains("ninja") {
        "CMake Build".into()
    } else if p.contains("gradle") {
        "Gradle Build".into()
    } else {
        process.to_string()
    }
}

fn re_skip() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?i)(\bdev\b|\.next[\\/]dev|nextron|patch-nextron|kill-port|simulate-agent|turbopack|clean:port)").unwrap())
}
fn re_build() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?i)\b(next\s+build|vite\s+build|webpack\s+build|run\s+build|tsc\s+--build|electron-builder\s+(build|--))\b").unwrap())
}

/// Name of the project build a node command line stands for, if it is one.
pub fn node_build(cmd: &str) -> Option<&'static str> {
    if cmd.is_empty() || re_skip().is_match(cmd) || !re_build().is_match(cmd) {
        return None;
    }
    let l = cmd.to_lowercase();
    let has = |re: &str| Regex::new(re).unwrap().is_match(&l);
    Some(if has(r"next\s+build") {
        "Next.js App"
    } else if has(r"vite\s+build") {
        "Vite App"
    } else if l.contains("electron-builder") {
        "Desktop Package"
    } else {
        "Project Build"
    })
}

/// (lower-case exe stem, original stem, pid) of every process.
fn processes() -> Vec<(String, String, u32)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                let name = String::from_utf16_lossy(&e.szExeFile[..len]);
                let stem = name.strip_suffix(".exe").or_else(|| name.strip_suffix(".EXE")).unwrap_or(&name).to_string();
                out.push((stem.to_lowercase(), stem, e.th32ProcessID));
                if Process32NextW(snap, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = windows::Win32::Foundation::CloseHandle(snap);
    }
    out
}

/// Pids owning a visible, unowned top-level window (what `MainWindowHandle != 0` means).
fn pids_with_windows() -> HashSet<u32> {
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let set = &mut *(lp.0 as *mut HashSet<u32>);
        if IsWindowVisible(hwnd).as_bool() && GetWindow(hwnd, GW_OWNER).is_err() {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            set.insert(pid);
        }
        TRUE
    }
    let mut set = HashSet::new();
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut set as *mut _ as isize));
    }
    set
}

fn detect(procs: &[(String, String, u32)]) -> (Option<String>, Option<String>) {
    let mut recording = None;
    let rec_names: Vec<String> = RECORDERS.iter().map(|r| r.to_lowercase()).collect();
    let candidates: Vec<&(String, String, u32)> = procs.iter().filter(|p| rec_names.contains(&p.0)).collect();
    if !candidates.is_empty() {
        let windowed = pids_with_windows();
        recording = candidates.iter().find(|p| p.0 == "screentogif" || windowed.contains(&p.2)).map(|p| p.1.clone());
    }
    let build = if let Some(b) = procs.iter().find(|p| BUILDERS.contains(&p.0.as_str())) {
        Some(build_name(&b.1))
    } else if procs.iter().any(|p| p.0 == "node") {
        super::brightness::command_lines("node.exe").iter().find_map(|c| node_build(c)).map(str::to_string)
    } else {
        None
    };
    (recording, build)
}

// ---- toasts ----

struct Toasts {
    listener: UserNotificationListener,
    seen: HashSet<u32>,
    primed: bool,
}

fn toasts_open() -> Option<Toasts> {
    let listener = UserNotificationListener::Current().ok()?;
    let status = listener.RequestAccessAsync().ok()?.join().ok()?;
    (status == UserNotificationListenerAccessStatus::Allowed).then_some(Toasts { listener, seen: HashSet::new(), primed: false })
}

fn toasts_poll(t: &mut Toasts) -> Vec<(String, String, String)> {
    let mut fresh = Vec::new();
    let Ok(op) = t.listener.GetNotificationsAsync(NotificationKinds::Toast) else { return fresh };
    let Ok(list) = op.join() else { return fresh };
    for n in list {
        let Ok(id) = n.Id() else { continue };
        if !t.seen.insert(id) || !t.primed {
            continue;
        }
        let app = n.AppInfo().and_then(|a| a.DisplayInfo()).and_then(|d| d.DisplayName()).map(|s| s.to_string()).unwrap_or_default();
        let mut texts: Vec<String> = Vec::new();
        if let Ok(binding) = n.Notification().and_then(|x| x.Visual()).and_then(|v| v.GetBinding(&HSTRING::from("ToastGeneric"))) {
            if let Ok(els) = binding.GetTextElements() {
                texts = els.into_iter().filter_map(|e| e.Text().ok()).map(|s| s.to_string()).collect();
            }
        }
        let title = texts.first().cloned().unwrap_or_default();
        let body = texts.iter().skip(1).cloned().collect::<Vec<_>>().join(" ");
        fresh.push((app, title, body));
    }
    t.primed = true;
    fresh
}

// ---- downloads ----

fn is_partial(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    [".crdownload", ".part", ".opdownload", ".download"].iter().any(|e| l.ends_with(e))
}

/// Chrome's stand-in name ("Unconfirmed 70278.crdownload") until the real one is known.
fn is_placeholder(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    match l.strip_prefix("unconfirmed ") {
        Some(rest) => {
            let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
            digits > 0 && rest[digits..].starts_with('.')
        }
        None => false,
    }
}

/// Name with the partial extension removed.
fn final_name(partial: &str) -> String {
    match partial.rfind('.') {
        Some(i) => partial[..i].to_string(),
        None => partial.to_string(),
    }
}

/// Active partial downloads: partial file name -> (final name, last size).
#[derive(Default)]
pub struct Downloads {
    active: HashMap<String, (String, i64)>,
}

impl Downloads {
    /// A file event in the folder; `true` when a new partial is tracked.
    pub fn saw(&mut self, file: &str) -> bool {
        if !is_partial(file) || is_placeholder(file) || self.active.contains_key(file) {
            return false;
        }
        self.active.insert(file.to_string(), (final_name(file), -1));
        true
    }

    /// Compare against the folder; emits size changes and completions.
    pub fn check(&mut self, size_of: &dyn Fn(&str) -> Option<u64>) -> Vec<Value> {
        let mut ev = Vec::new();
        let partials: Vec<String> = self.active.keys().cloned().collect();
        for p in partials {
            let (name, last) = self.active[&p].clone();
            match size_of(&p) {
                None => {
                    self.active.remove(&p);
                    // Gone because it finished (the final file exists), not cancelled.
                    if let Some(fin) = size_of(&name) {
                        ev.push(json!({ "kind": "download", "name": name, "state": "done", "bytes": fin }));
                    }
                }
                Some(size) if size as i64 != last => {
                    self.active.get_mut(&p).unwrap().1 = size as i64;
                    ev.push(json!({ "kind": "download", "name": name, "state": "active", "bytes": size }));
                }
                _ => {}
            }
        }
        ev
    }

    pub fn idle(&self) -> bool {
        self.active.is_empty()
    }
}

static HOST: OnceLock<SharedHost> = OnceLock::new();
static STOP: AtomicBool = AtomicBool::new(false);
static DL: Mutex<Option<Downloads>> = Mutex::new(None);
static DL_POLLING: AtomicBool = AtomicBool::new(false);

fn emit(ev: Value) {
    if ev["kind"] == "notification" {
        push_notification(ev["app"].as_str().unwrap_or(""), ev["title"].as_str().unwrap_or(""), ev["body"].as_str().unwrap_or(""));
    }
    if let Some(h) = HOST.get() {
        h.emit_all("activity:event", vec![ev]);
    }
}

fn check_downloads(dir: &Path) {
    let size = |n: &str| std::fs::metadata(dir.join(n)).ok().map(|m| m.len());
    let (events, idle) = {
        let mut g = DL.lock().unwrap();
        let d = g.get_or_insert_with(Downloads::default);
        let e = d.check(&size);
        (e, d.idle())
    };
    for e in events {
        emit(e);
    }
    if idle {
        DL_POLLING.store(false, Ordering::Release);
    }
}

fn on_download_file(dir: PathBuf, file: String) {
    let new = DL.lock().unwrap().get_or_insert_with(Downloads::default).saw(&file);
    if !new {
        return;
    }
    check_downloads(&dir);
    if !DL_POLLING.swap(true, Ordering::AcqRel) {
        let _ = std::thread::Builder::new().stack_size(128 * 1024).spawn(move || {
            while DL_POLLING.load(Ordering::Acquire) && !STOP.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(700));
                check_downloads(&dir);
            }
            DL_POLLING.store(false, Ordering::Release);
        });
    }
}

fn start_downloads() {
    use notify::{RecursiveMode, Watcher};
    let Some(dir) = super::devtools::downloads_dir() else { return };
    let d2 = dir.clone();
    let handler = move |res: notify::Result<notify::Event>| {
        if let Ok(ev) = res {
            for p in ev.paths {
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    on_download_file(d2.clone(), name.to_string());
                }
            }
        }
    };
    let Ok(mut watcher) = notify::recommended_watcher(handler) else { return };
    if watcher.watch(&dir, RecursiveMode::NonRecursive).is_err() {
        return;
    }
    // The watcher lives as long as this thread parks.
    let _ = std::thread::Builder::new().stack_size(128 * 1024).spawn(move || {
        let _keep = watcher;
        while !STOP.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

fn tick_loop() {
    super::win::com_mta();
    let mut tracker = Tracker::default();
    let mut toasts = toasts_open();
    // Brightness only exists on laptop panels: if the first read finds none, never ask again.
    let mut has_panel = true;
    while !STOP.load(Ordering::Acquire) {
        let brightness = if has_panel {
            let b = super::brightness::get_percent();
            has_panel = b.is_some();
            b
        } else {
            None
        };
        let (recording, build) = detect(&processes());
        let notifications = toasts.as_mut().map(toasts_poll).unwrap_or_default();
        for e in tracker.update(Tick { brightness, recording, build, notifications }) {
            emit(e);
        }
        std::thread::sleep(Duration::from_millis(1500));
    }
}

/// Starts the helper and the Downloads watch (called once from `register`).
pub fn start() {
    STOP.store(false, Ordering::Release);
    let _ = std::thread::Builder::new().stack_size(512 * 1024).spawn(tick_loop);
    start_downloads();
}

pub fn stop() {
    STOP.store(true, Ordering::Release);
}

pub fn register(_r: &mut Router, host: SharedHost, _store: Arc<Store>) {
    let _ = HOST.set(host);
    start();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracker_emits_changes_only_and_skips_first_brightness() {
        let mut t = Tracker::default();
        assert!(t.update(Tick { brightness: Some(50), ..Default::default() }).is_empty());
        assert!(t.update(Tick { brightness: Some(50), ..Default::default() }).is_empty());
        let e = t.update(Tick { brightness: Some(60), recording: Some("obs64".into()), ..Default::default() });
        assert_eq!(e[0], json!({"kind":"brightness","level":0.6}));
        assert_eq!(e[1], json!({"kind":"recording","app":"obs64"}));
        let e = t.update(Tick { brightness: Some(60), recording: None, build: Some("Cargo Project".into()), ..Default::default() });
        assert_eq!(e[0], json!({"kind":"recording","app":null}));
        assert_eq!(e[1], json!({"kind":"build","name":"Cargo Project"}));
        let e = t.update(Tick { notifications: vec![("A".into(), "T".into(), "B".into())], ..Default::default() });
        assert_eq!(e.last().unwrap()["kind"], "notification");
    }

    #[test]
    fn build_names() {
        assert_eq!(build_name("rustc"), "Cargo Project");
        assert_eq!(build_name("MSBuild"), "Solution Build");
        assert_eq!(build_name("ninja"), "CMake Build");
        assert_eq!(build_name("gradlew"), "Gradle Build");
        assert_eq!(build_name("devenv"), "devenv");
    }

    #[test]
    fn node_command_lines() {
        assert_eq!(node_build("node next build"), Some("Next.js App"));
        assert_eq!(node_build("node vite build --mode x"), Some("Vite App"));
        assert_eq!(node_build("node electron-builder --win"), Some("Desktop Package"));
        assert_eq!(node_build("npm run build"), Some("Project Build"));
        assert_eq!(node_build("node next dev"), None);
        assert_eq!(node_build("node next build --turbopack"), None);
        assert_eq!(node_build("node server.js"), None);
    }

    #[test]
    fn partial_names() {
        assert!(is_partial("a.CRDOWNLOAD"));
        assert!(!is_partial("a.tmp"));
        assert!(is_placeholder("Unconfirmed 70278.crdownload"));
        assert!(!is_placeholder("Unconfirmed.crdownload"));
        assert_eq!(final_name("movie.mp4.crdownload"), "movie.mp4");
    }

    #[test]
    fn downloads_active_then_done_and_cancelled() {
        let mut d = Downloads::default();
        assert!(d.saw("f.zip.crdownload"));
        assert!(!d.saw("f.zip.crdownload"));
        assert!(!d.saw("Unconfirmed 1.crdownload"));
        let e = d.check(&|n| if n == "f.zip.crdownload" { Some(10) } else { None });
        assert_eq!(e, vec![json!({"kind":"download","name":"f.zip","state":"active","bytes":10})]);
        assert!(d.check(&|n| if n == "f.zip.crdownload" { Some(10) } else { None }).is_empty());
        let e = d.check(&|n| if n == "f.zip" { Some(99) } else { None });
        assert_eq!(e, vec![json!({"kind":"download","name":"f.zip","state":"done","bytes":99})]);
        assert!(d.idle());
        // cancelled: partial gone, no final file
        d.saw("g.part");
        assert!(d.check(&|_| None).is_empty());
        assert!(d.idle());
    }

    #[test]
    fn snapshot_sees_own_process() {
        assert!(!processes().is_empty());
    }
}
