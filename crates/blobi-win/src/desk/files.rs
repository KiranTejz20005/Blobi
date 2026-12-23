//! Files for the desk's strip (`main/ipc/files.ts`): details and icons for any path,
//! Windows' recent-files list, open / reveal, and native drag-out. Icons and thumbnails
//! come from `IShellItemImageFactory` (see `shellimg`).
use super::shellimg;
use super::winutil::{blocking, pcwstr, wide};
use blobi_core::{json, Router, SharedHost, Store, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::{COLORREF, POINT, SIZE};
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONEAREST};
use windows::Win32::Storage::FileSystem::WIN32_FIND_DATAW;
use windows::Win32::System::Com::{
    CoCreateInstance, CoTaskMemFree, IDataObject, IPersistFile, CLSCTX_INPROC_SERVER,
    DVASPECT_CONTENT, FORMATETC, STGMEDIUM, STGMEDIUM_0, STGM_READ, TYMED_HGLOBAL,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::{
    OleInitialize, OleUninitialize, CF_UNICODETEXT, DROPEFFECT_COPY, DROPEFFECT_LINK,
    DROPEFFECT_MOVE,
};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    BHID_DataObject, CLSID_DragDropHelper, IDragSourceHelper, IShellLinkW, SHCreateDataObject,
    SHCreateShellItemArrayFromIDLists, SHDoDragDrop, SHOpenFolderAndSelectItems,
    SHParseDisplayName, ShellExecuteW, ShellLink, SHDRAGIMAGE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetCursorPos, GetWindowThreadProcessId, WindowFromPoint, GA_ROOT, SW_SHOWNORMAL,
};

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
    let thumb = if is_dir {
        None
    } else {
        shellimg::thumbnail(file)
    };
    let name = Path::new(file)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| file.to_string());
    Some(json!({ "path": file, "name": name, "isDir": is_dir, "icon": icon, "thumb": thumb }))
}

fn recent_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|h| h.join("AppData").join("Roaming")))
        .unwrap_or_default();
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
    let Ok(read) = std::fs::read_dir(recent_dir()) else {
        return vec![];
    };
    let mut entries: Vec<(PathBuf, std::time::SystemTime)> = read
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .to_lowercase()
                .ends_with(".lnk")
        })
        .filter_map(|e| Some((e.path(), e.metadata().ok()?.modified().ok()?)))
        .collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1));
    let mut items: Vec<Value> = Vec::new();
    for (lnk, _) in entries {
        if items.len() >= limit {
            break;
        }
        let Some(target) = shortcut_target(&lnk) else {
            continue;
        };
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
    let r = unsafe {
        ShellExecuteW(
            None,
            pcwstr(&verb),
            pcwstr(&w),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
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
        (
            (p.x as f64 / scale).round() as i32,
            (p.y as f64 / scale).round() as i32,
        )
    }
}

/// Shares the input state of the thread that got the mouse press while it lives. The drag
/// loop reads the button and takes the capture through its own thread's input state, and
/// this thread never saw the press.
struct SharedInput(Vec<u32>);

impl SharedInput {
    fn with_thread_under_cursor() -> SharedInput {
        // SAFETY: plain queries by value; attaching is undone in `drop`.
        unsafe {
            let own = GetCurrentThreadId();
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let hit = WindowFromPoint(p);
            // A web view's inner window belongs to another thread than the window around it.
            let mut threads = vec![
                GetWindowThreadProcessId(hit, None),
                GetWindowThreadProcessId(GetAncestor(hit, GA_ROOT), None),
            ];
            threads.dedup();
            threads.retain(|t| *t != 0 && *t != own && AttachThreadInput(own, *t, true).as_bool());
            SharedInput(threads)
        }
    }
}

impl Drop for SharedInput {
    fn drop(&mut self) {
        for t in &self.0 {
            // SAFETY: attached in `with_thread_under_cursor` by this same thread.
            let _ = unsafe { AttachThreadInput(GetCurrentThreadId(), *t, false) };
        }
    }
}

/// Runs the system's drag loop for a piece of text, as a page's own drag does.
pub fn drag_text(text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // SAFETY: as in `drag`; the block is as long as what is copied into it, and the data object owns
    // it once it has taken it.
    unsafe {
        let ole = OleInitialize(None).is_ok();
        if let Ok(data) = SHCreateDataObject::<_, IDataObject>(None, None, None) {
            let block = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2).ok().filter(|h| {
                let p = GlobalLock(*h) as *mut u16;
                if p.is_null() {
                    return false;
                }
                std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
                let _ = GlobalUnlock(*h);
                true
            });
            let format = FORMATETC {
                cfFormat: CF_UNICODETEXT.0,
                ptd: std::ptr::null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as u32,
            };
            let medium = block.map(|h| STGMEDIUM {
                tymed: TYMED_HGLOBAL.0 as u32,
                u: STGMEDIUM_0 { hGlobal: h },
                pUnkForRelease: std::mem::ManuallyDrop::new(None),
            });
            if medium.is_some_and(|m| data.SetData(&format, &m, true).is_ok()) {
                let _input = SharedInput::with_thread_under_cursor();
                let _ = SHDoDragDrop(None, &data, None, DROPEFFECT_COPY);
            }
            drop(data);
        }
        if ole {
            OleUninitialize();
        }
    }
}

/// Puts the file's thumbnail under the pointer, as `startDrag({icon})` did.
fn set_drag_image(data: &IDataObject, file: &str) -> Option<()> {
    let bmp = shellimg::drag_bitmap(file)?;
    let (cx, cy) = bmp.size()?;
    // SAFETY: COM is initialised on this thread; on success the helper owns the bitmap.
    unsafe {
        let helper: IDragSourceHelper =
            CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok()?;
        let image = SHDRAGIMAGE {
            sizeDragImage: SIZE { cx, cy },
            ptOffset: POINT::default(),
            hbmpDragImage: bmp.handle(),
            crColorKey: COLORREF(0xFFFF_FFFF), // CLR_NONE
        };
        helper.InitializeFromBitmap(&image, data).ok()?;
        let _ = bmp.into_handle();
    }
    Some(())
}

/// Runs the system drag loop for real files; returns when the drag ends. Blocks, so off the
/// UI thread; called there it works too.
pub fn drag(files: &[String]) -> Value {
    // SAFETY: OLE is initialised here and let go at the end; every item list is freed once,
    // after its last use, and the COM objects are dropped before OleUninitialize.
    unsafe {
        let ole = OleInitialize(None).is_ok();
        let mut pidls: Vec<*mut ITEMIDLIST> = Vec::new();
        for f in files {
            let w = wide(f);
            let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
            if SHParseDisplayName(pcwstr(&w), None, &mut pidl, 0, None).is_ok() {
                pidls.push(pidl);
            }
        }
        let mut began = std::time::Instant::now();
        if !pidls.is_empty() {
            let raw: Vec<*const ITEMIDLIST> =
                pidls.iter().map(|p| *p as *const ITEMIDLIST).collect();
            let data = SHCreateShellItemArrayFromIDLists(&raw)
                .and_then(|arr| arr.BindToHandler::<_, IDataObject>(None, &BHID_DataObject));
            if let Ok(data) = data {
                let _ = set_drag_image(&data, &files[0]);
                let _input = SharedInput::with_thread_under_cursor();
                began = std::time::Instant::now();
                let _ = SHDoDragDrop(
                    None,
                    &data,
                    None,
                    DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK,
                );
            }
        }
        for p in pidls {
            CoTaskMemFree(Some(p as *const _));
        }
        if ole {
            OleUninitialize();
        }
        let (x, y) = cursor_dip();
        json!({ "at": { "x": x, "y": y }, "blocked": began.elapsed().as_millis() > 120 })
    }
}

pub fn register(r: &mut Router, _host: SharedHost, _store: Arc<Store>) {
    r.handle("files:describe", |_c, a| async move {
        let paths: Vec<String> = a
            .first()
            .and_then(Value::as_array)
            .map(|v| v.iter().filter_map(is_path).collect())
            .unwrap_or_default();
        let items = blocking(move || paths.iter().filter_map(|p| describe(p)).collect::<Vec<_>>())
            .await
            .unwrap_or_default();
        Ok(Value::Array(items))
    });
    r.handle("files:recent", |_c, _a| async move {
        Ok(Value::Array(
            blocking(|| recent(12)).await.unwrap_or_default(),
        ))
    });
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
    r.handle("text:drag", |_c, a| async move {
        if let Some(text) = a.first().and_then(Value::as_str).filter(|t| !t.is_empty()) {
            let text = text.to_string();
            let _ = blocking(move || drag_text(&text)).await;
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
        let files: Vec<String> = which
            .iter()
            .filter_map(is_path)
            .filter(|f| Path::new(f).exists())
            .collect();
        if files.is_empty() {
            return Ok(Value::Null);
        }
        Ok(blocking(move || drag(&files)).await.unwrap_or(Value::Null))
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
        assert!(d["icon"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,"));
        assert!(describe("C:\\definitely\\not\\here.txt").is_none());
    }
}
