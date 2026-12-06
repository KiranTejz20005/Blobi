//! Files for the desk's strip (`main/ipc/files.ts`): details and icons for any path,
//! Windows' recent-files list, open / reveal, and native drag-out. Icons and thumbnails
//! come from `IShellItemImageFactory` (see `shellimg`).
use super::shellimg;
use super::winutil::{blocking, pcwstr, wide};
use blobi_core::{json, Router, SharedHost, Store, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONEAREST};
use windows::Win32::Storage::FileSystem::WIN32_FIND_DATAW;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, IDataObject, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
use windows::Win32::System::Ole::{OleInitialize, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{
    BHID_DataObject, IShellLinkW, SHCreateShellItemArrayFromIDLists, SHDoDragDrop, SHOpenFolderAndSelectItems, SHParseDisplayName,
    ShellExecuteW, ShellLink,
};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SW_SHOWNORMAL};

/// `isPath`: a non-empty absolute path.
pub fn is_path(v: &Value) -> Option<String> {
    let s = v.as_str()?;
    if !s.is_empty() && Path::new(s).is_absolute() {
        Some(s.to_string())
    } else {
        None
    }
}

fn describe(file: &str) -> Option<Value> {
    let meta = std::fs::metadata(file).ok()?;
    let is_dir = meta.is_dir();
    let icon = shellimg::file_icon(file);
    let thumb = if is_dir { None } else { shellimg::thumbnail(file) };
    let name = Path::new(file).file_name().map(|n| n.to_string_lossy().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| file.to_string());
    Some(json!({ "path": file, "name": name, "isDir": is_dir, "icon": icon, "thumb": thumb }))
}

fn recent_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).or_else(|| dirs::home_dir().map(|h| h.join("AppData").join("Roaming"))).unwrap_or_default();
    base.join("Microsoft").join("Windows").join("Recent")
}

/// Where a `.lnk` points (`shell.readShortcutLink(lnk).target`).
fn shortcut_target(lnk: &Path) -> Option<String> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        let w = wide(&lnk.to_string_lossy());
        file.Load(pcwstr(&w), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        let mut fd = WIN32_FIND_DATAW::default();
        link.GetPath(&mut buf, &mut fd, 4).ok()?; // SLGP_RAWPATH
        let s = super::winutil::from_wide(&buf);
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    }
}

/// What Windows itself lists as recent: the shortcuts in the Recent folder, newest first,
/// resolved to the files they point at. Folders and files that have moved are left out.
fn recent(limit: usize) -> Vec<Value> {
    let Ok(read) = std::fs::read_dir(recent_dir()) else { return vec![] };
    let mut entries: Vec<(PathBuf, std::time::SystemTime)> = read
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().to_lowercase().ends_with(".lnk"))
        .filter_map(|e| Some((e.path(), e.metadata().ok()?.modified().ok()?)))
        .collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1));
    let mut items: Vec<Value> = Vec::new();
    for (lnk, _) in entries {
        if items.len() >= limit {
            break;
        }
        let Some(target) = shortcut_target(&lnk) else { continue };
        if items.iter().any(|i| i["path"] == target) {
            continue;
        }
        if let Some(item) = describe(&target) {
            if item["isDir"] == Value::Bool(false) {
                items.push(item);
            }
        }
    }
    items
}

fn open_path(file: &str) -> String {
    let w = wide(file);
    let verb = wide("open");
    let r = unsafe { ShellExecuteW(None, pcwstr(&verb), pcwstr(&w), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    if r.0 as isize > 32 {
        String::new()
    } else {
        "Failed to open path".to_string()
    }
}

fn reveal(file: &str) {
    unsafe {
        let w = wide(file);
        let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
        if SHParseDisplayName(pcwstr(&w), None, &mut pidl, 0, None).is_ok() {
            let _ = SHOpenFolderAndSelectItems(pidl, None, 0);
            CoTaskMemFree(Some(pidl as *const _));
        }
    }
}

/// The cursor in DIPs, as Electron's `screen.getCursorScreenPoint()` reports it.
fn cursor_dip() -> (i32, i32) {
    unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let mon = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        let (mut dx, mut dy) = (96u32, 96u32);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let scale = if dx == 0 { 1.0 } else { dx as f64 / 96.0 };
        ((p.x as f64 / scale).round() as i32, (p.y as f64 / scale).round() as i32)
    }
}

/// Runs the system drag loop for real files; returns when the drag ends.
fn drag(files: &[String]) -> Option<Value> {
    unsafe {
        let _ = OleInitialize(None);
        let mut pidls: Vec<*mut ITEMIDLIST> = Vec::new();
        for f in files {
            let w = wide(f);
            let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
            if SHParseDisplayName(pcwstr(&w), None, &mut pidl, 0, None).is_ok() {
                pidls.push(pidl);
            }
        }
        let began = std::time::Instant::now();
        let mut ok = false;
        if !pidls.is_empty() {
            let raw: Vec<*const ITEMIDLIST> = pidls.iter().map(|p| *p as *const ITEMIDLIST).collect();
            if let Ok(arr) = SHCreateShellItemArrayFromIDLists(&raw) {
                if let Ok(data) = arr.BindToHandler::<_, IDataObject>(None, &BHID_DataObject) {
                    ok = SHDoDragDrop(None, &data, None, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK).is_ok();
                }
            }
        }
        for p in pidls {
            CoTaskMemFree(Some(p as *const _));
        }
        let _ = ok;
        let (x, y) = cursor_dip();
        Some(json!({ "at": { "x": x, "y": y }, "blocked": began.elapsed().as_millis() > 120 }))
    }
}

pub fn register(r: &mut Router, _host: SharedHost, _store: Arc<Store>) {
    r.handle("files:describe", |_c, a| async move {
        let paths: Vec<String> = a.first().and_then(Value::as_array).map(|v| v.iter().filter_map(is_path).collect()).unwrap_or_default();
        let items = blocking(move || paths.iter().filter_map(|p| describe(p)).collect::<Vec<_>>()).await.unwrap_or_default();
        Ok(Value::Array(items))
    });
    r.handle("files:recent", |_c, _a| async move { Ok(Value::Array(blocking(|| recent(12)).await.unwrap_or_default())) });
    r.handle("files:open", |_c, a| async move {
        Ok(match a.first().and_then(is_path) {
            Some(f) => json!(blocking(move || open_path(&f)).await.unwrap_or_default()),
            None => json!("not a path"),
        })
    });
    r.handle("files:reveal", |_c, a| async move {
        if let Some(f) = a.first().and_then(is_path) {
            let _ = blocking(move || reveal(&f)).await;
        }
        Ok(Value::Null)
    });
    // Dragging out: the renderer starts the gesture, the OS carries the real file. The
    // system's drag loop returns when the drag ends, so the reply says where the pointer
    // let go. One path, or several ("drag all" carries the whole shelf as one drag).
    r.handle("files:drag", |_c, a| async move {
        let first = a.first().cloned().unwrap_or(Value::Null);
        let which: Vec<Value> = match first {
            Value::Array(v) => v,
            other => vec![other],
        };
        let files: Vec<String> = which.iter().filter_map(is_path).filter(|f| Path::new(f).exists()).collect();
        if files.is_empty() {
            return Ok(Value::Null);
        }
        Ok(blocking(move || drag(&files)).await.flatten().unwrap_or(Value::Null))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_check() {
        assert!(is_path(&json!("C:\\a\\b.txt")).is_some());
        assert!(is_path(&json!("a\\b.txt")).is_none());
        assert!(is_path(&json!("")).is_none());
        assert!(is_path(&json!(5)).is_none());
    }

    #[test]
    fn describes_a_real_file() {
        let _c = super::super::winutil::Com::init();
        let d = describe("C:\\Windows\\System32\\notepad.exe").expect("exists");
        assert_eq!(d["name"], "notepad.exe");
        assert_eq!(d["isDir"], false);
        assert!(d["icon"].as_str().unwrap().starts_with("data:image/png;base64,"));
        assert!(describe("C:\\definitely\\not\\here.txt").is_none());
    }
}
