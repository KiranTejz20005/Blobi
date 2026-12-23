//! `ipc/devtools.ts`: Cursor install/recent folders, the Downloads list and brightness.
//! Channels: `cursor:status`, `cursor:open`, `downloads:get`, `downloads:reveal`,
//! `brightness:get`, `brightness:set`.
use super::brightness;
use crate::desk::winutil::blocking;
use blobi_core::{json, Router, SharedHost, Store, Value};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{
    FOLDERID_Downloads, FileOpenDialog, IFileOpenDialog, IShellItem, SHGetKnownFolderPath,
    SHOpenFolderAndSelectItems, SHParseDisplayName, FOS_PICKFOLDERS, KF_FLAG_DEFAULT,
    SIGDN_FILESYSPATH,
};

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct DownloadFile {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub at: f64,
    pub active: bool,
}

/// `/\.(crdownload|part|tmp|download|partial)$/i`
pub fn in_progress(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    [".crdownload", ".part", ".tmp", ".download", ".partial"]
        .iter()
        .any(|e| l.ends_with(e))
}

fn cursor_exe() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    let p = Path::new(&local)
        .join("Programs")
        .join("cursor")
        .join("Cursor.exe");
    p.exists().then_some(p)
}

/// `file:///c%3A/Users/x` -> `c:\Users\x` (fileURLToPath).
pub fn file_uri_to_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix('/').unwrap_or(rest);
    let b = rest.as_bytes();
    let mut bytes = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = rest
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                bytes.push(v);
                i += 3;
                continue;
            }
        }
        bytes.push(b[i]);
        i += 1;
    }
    Some(String::from_utf8(bytes).ok()?.replace('/', "\\"))
}

fn cursor_recent() -> Vec<String> {
    let Some(appdata) = std::env::var_os("APPDATA") else {
        return vec![];
    };
    let file = Path::new(&appdata)
        .join("Cursor")
        .join("User")
        .join("globalStorage")
        .join("storage.json");
    let Ok(text) = std::fs::read_to_string(file) else {
        return vec![];
    };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return vec![];
    };
    let Some(ws) = v
        .pointer("/profileAssociations/workspaces")
        .and_then(|w| w.as_object())
    else {
        return vec![];
    };
    let paths: Vec<String> = ws
        .keys()
        .filter(|u| u.starts_with("file://"))
        .filter_map(|u| file_uri_to_path(u))
        .filter(|p| Path::new(p).exists())
        .collect();
    let start = paths.len().saturating_sub(6);
    paths[start..].iter().rev().cloned().collect()
}

pub fn downloads_dir() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

/// The six newest files, newest first.
pub fn downloads() -> Vec<DownloadFile> {
    let Some(dir) = downloads_dir() else {
        return vec![];
    };
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return vec![];
    };
    let mut files: Vec<DownloadFile> = rd
        .filter_map(|e| {
            let e = e.ok()?;
            let md = e.metadata().ok()?;
            if !md.is_file() {
                return None;
            }
            let name = e.file_name().to_string_lossy().to_string();
            let at = md
                .modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_secs_f64()
                * 1000.0;
            Some(DownloadFile {
                path: dir.join(&name).to_string_lossy().to_string(),
                active: in_progress(&name),
                name,
                size: md.len(),
                at,
            })
        })
        .collect();
    files.sort_by(|a, b| b.at.partial_cmp(&a.at).unwrap_or(std::cmp::Ordering::Equal));
    files.truncate(6);
    files
}

/// COM must be initialised on this thread (`blocking` does).
fn reveal(path: &str) {
    // SAFETY: the item list comes from SHParseDisplayName and is freed once, after its use.
    unsafe {
        let h = HSTRING::from(path);
        let mut pidl = std::ptr::null_mut();
        if SHParseDisplayName(&h, None, &mut pidl, 0, None).is_ok() && !pidl.is_null() {
            let _ = SHOpenFolderAndSelectItems(pidl, None, 0);
            CoTaskMemFree(Some(pidl as *const _));
        }
    }
}

/// The "Open in Cursor" folder picker; `None` when cancelled. Needs a single-threaded
/// COM apartment of its own, which `blocking` gives it and tokio's shared threads do not.
fn pick_folder() -> Option<String> {
    // SAFETY: COM calls on this thread's apartment; the name is freed once, after copying.
    unsafe {
        let dlg: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dlg.SetTitle(&HSTRING::from("Open in Cursor")).ok()?;
        let opts = dlg.GetOptions().ok()?;
        dlg.SetOptions(opts | FOS_PICKFOLDERS).ok()?;
        dlg.Show(None).ok()?;
        let item: IShellItem = dlg.GetResult().ok()?;
        let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = PCWSTR(name.0).to_string().ok();
        CoTaskMemFree(Some(name.0 as *const _));
        s
    }
}

fn spawn_detached(exe: &Path, arg: &str) {
    use std::os::windows::process::CommandExt;
    const DETACHED: u32 = 0x0000_0008;
    const NO_WINDOW: u32 = 0x0800_0000;
    let _ = std::process::Command::new(exe)
        .arg(arg)
        .creation_flags(DETACHED | NO_WINDOW)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

pub fn register(r: &mut Router, _host: SharedHost, _store: Arc<Store>) {
    r.handle("cursor:status", |_c, _a| async {
        let v = tokio::task::spawn_blocking(
            || json!({ "installed": cursor_exe().is_some(), "recent": cursor_recent() }),
        )
        .await;
        Ok(v.unwrap_or(Value::Null))
    });
    r.handle("cursor:open", |_c, a| async move {
        let folder = match a.first() {
            Some(Value::String(s)) => Some(s.clone()),
            _ => None,
        };
        let ok = blocking(move || {
            let exe = cursor_exe()?;
            let target = match folder {
                Some(t) => t,
                None => pick_folder()?,
            };
            spawn_detached(&exe, &target);
            Some(())
        })
        .await
        .flatten()
        .is_some();
        Ok(json!(ok))
    });
    r.handle("downloads:get", |_c, _a| async {
        let v = tokio::task::spawn_blocking(downloads)
            .await
            .unwrap_or_default();
        Ok(serde_json::to_value(v).unwrap_or(Value::Null))
    });
    r.handle("downloads:reveal", |_c, a| async move {
        // Only a file that is in the list: the page cannot ask for any other path.
        if let Some(Value::String(p)) = a.first().cloned() {
            let _ = blocking(move || {
                if downloads().iter().any(|f| f.path == p) {
                    reveal(&p);
                }
            })
            .await;
        }
        Ok(Value::Null)
    });
    r.handle("brightness:get", |_c, _a| async {
        let p = tokio::task::spawn_blocking(brightness::get_percent)
            .await
            .ok()
            .flatten();
        Ok(p.map(|p| json!(p as f64 / 100.0)).unwrap_or(Value::Null))
    });
    r.handle("brightness:set", |_c, a| async move {
        let Some(level) = a.first().and_then(|v| v.as_f64()) else {
            return Ok(Value::Null);
        };
        let pct = brightness::percent_of(level);
        let _ = tokio::task::spawn_blocking(move || brightness::set_percent(pct)).await;
        Ok(json!(pct as f64 / 100.0))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_download_names() {
        assert!(in_progress("a.CRDOWNLOAD"));
        assert!(in_progress("x.part"));
        assert!(!in_progress("movie.mp4"));
    }

    #[test]
    fn file_uri() {
        assert_eq!(
            file_uri_to_path("file:///c%3A/Users/Kiran%20Teja/proj").unwrap(),
            "c:\\Users\\Kiran Teja\\proj"
        );
        assert!(file_uri_to_path("vscode-remote://x").is_none());
    }

    #[test]
    fn downloads_list_is_capped() {
        assert!(downloads().len() <= 6);
    }
}
