//! Apps for the desk (`main/ipc/apps.ts`): the most used (Windows' own UserAssist tally,
//! read with `winreg`), every installed app (the shell's AppsFolder, enumerated through
//! COM) and launching. Names and icons come from the shell; no PowerShell, no C#.
//! Nothing is prefetched: the first ask does the work, then it is cached for 30 minutes.
use super::shellimg;
use super::winutil::{blocking, blocking_sync, from_wide, pcwstr, wide};
use blobi_core::{json, Router, SharedHost, Store, Value};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, SHGetKnownFolderItem,
    ShellExecuteW, KF_FLAG_DEFAULT, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

const USER_ASSIST: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\UserAssist\\{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}\\Count";
const COUNT: usize = 12;
const FRESH: Duration = Duration::from_secs(30 * 60);

#[derive(Clone, Debug)]
pub struct TopApp {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
}

impl TopApp {
    fn json(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "icon": self.icon })
    }
}

/// Not apps anyone would open from here: the shell, the lock screen, ourselves.
/// (`^(UEME_|\{)|com\.devezio\.desknotch|Microsoft\.LockApp|Microsoft\.Windows\.(Explorer|Shell|StartMenu)|DevToolsApp|explorer\.exe$`, case-insensitive)
pub fn skip(id: &str) -> bool {
    let l = id.to_lowercase();
    l.starts_with("ueme_")
        || l.starts_with('{')
        || [
            "com.devezio.desknotch",
            "microsoft.lockapp",
            "microsoft.windows.explorer",
            "microsoft.windows.shell",
            "microsoft.windows.startmenu",
            "devtoolsapp",
        ]
        .iter()
        .any(|s| l.contains(s))
        || l.ends_with("explorer.exe")
}

pub fn rot13(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'a'..='z' => (((c as u8 - b'a' + 13) % 26) + b'a') as char,
            'A'..='Z' => (((c as u8 - b'A' + 13) % 26) + b'A') as char,
            _ => c,
        })
        .collect()
}

/// UserAssist rows (rot13 name, data) -> ids by focus time, most first. Focus time is the
/// u32 at byte 12; under a minute and the skipped ids are left out.
pub fn rank_usage(rows: &[(String, Vec<u8>)]) -> Vec<String> {
    let mut out: Vec<(String, u32)> = Vec::new();
    for (name, data) in rows {
        if data.len() < 16 {
            continue;
        }
        let id = rot13(name);
        let focus = u32::from_le_bytes([data[12], data[13], data[14], data[15]]);
        if focus > 60_000 && !skip(&id) {
            out.push((id, focus));
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1));
    out.into_iter().map(|(id, _)| id).collect()
}

/// Every app in the tally, by time in focus, most first.
fn usage() -> Vec<String> {
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(USER_ASSIST) else {
        return vec![];
    };
    let rows: Vec<(String, Vec<u8>)> = key
        .enum_values()
        .filter_map(|v| v.ok())
        .filter(|(_, v)| matches!(v.vtype, winreg::enums::RegType::REG_BINARY))
        .map(|(name, v)| (name, v.bytes.to_vec()))
        .collect();
    rank_usage(&rows)
}

unsafe fn display(item: &IShellItem, kind: windows::Win32::UI::Shell::SIGDN) -> Option<String> {
    let p = item.GetDisplayName(kind).ok()?;
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as *const _));
    s
}

/// Everything in `shell:AppsFolder`: (id, name). COM must be initialised.
fn enumerate() -> Vec<(String, String)> {
    unsafe {
        let Ok(folder) =
            SHGetKnownFolderItem::<IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)
        else {
            return vec![];
        };
        let Ok(en) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else {
            return vec![];
        };
        let mut out = Vec::new();
        loop {
            let mut item = [None::<IShellItem>];
            let mut got = 0u32;
            if en.Next(&mut item, Some(&mut got)).is_err() || got == 0 {
                break;
            }
            let Some(item) = item[0].take() else { break };
            let id = display(&item, SIGDN_PARENTRELATIVEPARSING).unwrap_or_default();
            let name = display(&item, SIGDN_NORMALDISPLAY).unwrap_or_default();
            out.push((id, name));
        }
        out
    }
}

/// Names that are really uninstallers, help files or web links are not apps to pin.
pub fn pinnable(id: &str, name: &str) -> bool {
    if id.is_empty() || name.is_empty() {
        return false;
    }
    let l = name.to_lowercase();
    let bad = ["uninstall", "readme", "help", "website", "documentation"]
        .iter()
        .any(|w| l.contains(w));
    let lid = id.to_lowercase();
    !bad && !(lid.starts_with("http:") || lid.starts_with("https:"))
}

/// FileDescription from the exe's version resource.
fn file_description(path: &str) -> Option<String> {
    unsafe {
        let w = wide(path);
        let size = GetFileVersionInfoSizeW(pcwstr(&w), None);
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        GetFileVersionInfoW(pcwstr(&w), None, size, buf.as_mut_ptr() as *mut _).ok()?;
        let mut p: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let tr = wide("\\VarFileInfo\\Translation");
        let mut langs: Vec<String> = Vec::new();
        if VerQueryValueW(buf.as_ptr() as *const _, pcwstr(&tr), &mut p, &mut len).as_bool()
            && len >= 4
        {
            let n = (len / 4) as usize;
            let words = std::slice::from_raw_parts(p as *const u16, n * 2);
            for i in 0..n {
                langs.push(format!("{:04x}{:04x}", words[i * 2], words[i * 2 + 1]));
            }
        }
        langs.push("040904b0".into());
        langs.push("040904e4".into());
        for l in langs {
            let q = wide(&format!("\\StringFileInfo\\{l}\\FileDescription"));
            let mut sp: *mut std::ffi::c_void = std::ptr::null_mut();
            let mut sl = 0u32;
            if VerQueryValueW(buf.as_ptr() as *const _, pcwstr(&q), &mut sp, &mut sl).as_bool()
                && sl > 0
            {
                let s = from_wide(std::slice::from_raw_parts(sp as *const u16, sl as usize));
                let s = s.trim().to_string();
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
        None
    }
}

/// Names and icons for app ids (AppUserModelIDs or exe paths), as Windows shows them.
fn describe(ids: &[String]) -> Vec<TopApp> {
    if ids.is_empty() {
        return vec![];
    }
    let names: HashMap<String, String> = enumerate().into_iter().collect();
    ids.iter()
        .filter_map(|id| {
            let is_path = Path::new(id).exists();
            let name = if let Some(n) = names.get(id).filter(|n| !n.is_empty()) {
                Some(n.clone())
            } else if is_path {
                file_description(id).or_else(|| {
                    Path::new(id)
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                })
            } else {
                None
            }?;
            let parsing = if is_path {
                id.clone()
            } else {
                format!("shell:AppsFolder\\{id}")
            };
            Some(TopApp {
                id: id.clone(),
                name,
                icon: shellimg::app_icon(&parsing),
            })
        })
        .collect()
}

#[derive(Default)]
struct State {
    top: Option<(Instant, Vec<TopApp>)>,
    known: HashMap<String, TopApp>,
    installed: Option<(Instant, Vec<(String, String)>)>,
}

fn state() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(Default::default)
}

/// Names and icons already looked up, by id: favourites ask again each time the desk opens.
fn describe_cached(ids: &[String]) -> Vec<TopApp> {
    let missing: Vec<String> = {
        let s = state().lock();
        ids.iter()
            .filter(|id| !s.known.contains_key(*id))
            .cloned()
            .collect()
    };
    if !missing.is_empty() {
        let found = describe(&missing);
        let mut s = state().lock();
        for a in found {
            s.known.insert(a.id.clone(), a);
        }
    }
    let s = state().lock();
    ids.iter()
        .filter_map(|id| s.known.get(id).cloned())
        .collect()
}

fn top_apps() -> Vec<TopApp> {
    if let Some((at, apps)) = &state().lock().top {
        if at.elapsed() < FRESH {
            return apps.clone();
        }
    }
    // A few spare, for ids that no longer resolve (uninstalled, moved).
    let ids: Vec<String> = usage().into_iter().take(COUNT + 5).collect();
    let mut apps = describe_cached(&ids);
    apps.truncate(COUNT);
    state().lock().top = Some((Instant::now(), apps.clone()));
    apps
}

fn all_apps() -> Vec<(String, String)> {
    if let Some((at, apps)) = &state().lock().installed {
        if at.elapsed() < FRESH {
            return apps.clone();
        }
    }
    let mut apps: Vec<(String, String)> = enumerate()
        .into_iter()
        .filter(|(id, name)| pinnable(id, name))
        .collect();
    apps.sort_by(|a, b| {
        a.1.to_lowercase()
            .cmp(&b.1.to_lowercase())
            .then(a.1.cmp(&b.1))
    });
    state().lock().installed = Some((Instant::now(), apps.clone()));
    apps
}

/// The Start menu's name for an app, given what ConsentStore calls it: a package family
/// ("5319275A.WhatsAppDesktop_cv1g1gvanyjgm", the id before the "!") or an exe path with
/// "#" for "\". Blocking; call from a worker thread.
pub fn name_of(key: &str) -> Option<String> {
    let apps = all_apps();
    let exe = key.replace('#', "\\").to_lowercase();
    let bare = exe
        .rsplit('\\')
        .next()
        .unwrap_or("")
        .trim_end_matches(".exe")
        .to_string();
    apps.iter()
        .find(|(id, _)| id.starts_with(&format!("{key}!")) || id.to_lowercase() == exe)
        .map(|(_, n)| n.clone())
        .or_else(|| {
            if bare.is_empty() {
                None
            } else {
                apps.iter()
                    .find(|(_, n)| n.to_lowercase() == bare)
                    .map(|(_, n)| n.clone())
            }
        })
}

/// Fetches the list ahead of the first lookup, so a name is never waited for.
pub fn warm_names() {
    let _ = blocking_sync(|| {
        all_apps();
    });
}

fn launch(id: &str) {
    let target = if Path::new(id).exists() {
        id.to_string()
    } else {
        format!("shell:AppsFolder\\{id}")
    };
    let w = wide(&target);
    let verb = wide("open");
    unsafe {
        ShellExecuteW(
            None,
            pcwstr(&verb),
            pcwstr(&w),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn register(r: &mut Router, _host: SharedHost, _store: Arc<Store>) {
    r.handle("apps:top", |_c, _a| async move {
        let apps = blocking(top_apps).await.unwrap_or_default();
        Ok(Value::Array(apps.iter().map(TopApp::json).collect()))
    });
    r.handle("apps:all", |_c, _a| async move {
        let apps = blocking(all_apps).await.unwrap_or_default();
        Ok(Value::Array(
            apps.iter()
                .map(|(id, name)| json!({ "id": id, "name": name }))
                .collect(),
        ))
    });
    r.handle("apps:describe", |_c, a| async move {
        let ids: Vec<String> = a
            .first()
            .and_then(Value::as_array)
            .map(|v| {
                v.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .take(24)
                    .collect()
            })
            .unwrap_or_default();
        let apps = blocking(move || describe_cached(&ids))
            .await
            .unwrap_or_default();
        Ok(Value::Array(apps.iter().map(TopApp::json).collect()))
    });
    // Only apps this side has listed (most used, or installed) can be launched:
    // nothing arbitrary from the page.
    r.handle("apps:launch", |_c, a| async move {
        let Some(id) = a.first().and_then(Value::as_str).map(str::to_string) else {
            return Ok(Value::Null);
        };
        let _ = blocking(move || {
            let in_top = state()
                .lock()
                .top
                .as_ref()
                .is_some_and(|(_, apps)| apps.iter().any(|x| x.id == id));
            if in_top || all_apps().iter().any(|(i, _)| *i == id) {
                launch(&id);
            }
        })
        .await;
        Ok(Value::Null)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rot13_round_trip() {
        assert_eq!(rot13("HRZR_PGYFRFFVBA"), "UEME_CTLSESSION");
        assert_eq!(
            rot13(&rot13("Microsoft.Windows.Explorer")),
            "Microsoft.Windows.Explorer"
        );
        assert_eq!(
            rot13("{S38OF3HH-N7SN-4SO6-N4N9-7OSNQ0N57S35}\\abgrcnq.rkr"),
            "{F38BS3UU-A7FA-4FB6-A4A9-7BFAD0A57F35}\\notepad.exe"
        );
    }

    fn row(name: &str, focus: u32) -> (String, Vec<u8>) {
        let mut d = vec![0u8; 72];
        d[12..16].copy_from_slice(&focus.to_le_bytes());
        (rot13(name), d)
    }

    #[test]
    fn usage_ranking_filters_and_sorts() {
        let rows = vec![
            row("Chrome", 100_000),
            row("Code.exe", 900_000),
            row("UEME_CTLSESSION", 5_000_000),
            row("{GUID}\\x.exe", 5_000_000),
            row("Microsoft.Windows.Explorer", 5_000_000),
            row("C:\\Windows\\explorer.exe", 5_000_000),
            row("Brief", 59_999),
            ("short".to_string(), vec![0u8; 8]),
        ];
        assert_eq!(rank_usage(&rows), vec!["Code.exe", "Chrome"]);
    }

    #[test]
    fn pinnable_filters_uninstallers_and_links() {
        assert!(pinnable("a!b", "Calculator"));
        assert!(!pinnable("a!b", "Uninstall Foo"));
        assert!(!pinnable("https://x", "Foo"));
        assert!(!pinnable("", "Foo"));
        assert!(!pinnable("a", "Foo Documentation"));
    }

    #[test]
    fn real_apps_folder_lists_something() {
        let _c = super::super::winutil::Com::init();
        let apps = enumerate();
        eprintln!(
            "{} apps; sample: {:?}",
            apps.len(),
            apps.iter().take(5).collect::<Vec<_>>()
        );
        assert!(!apps.is_empty());
    }
}
