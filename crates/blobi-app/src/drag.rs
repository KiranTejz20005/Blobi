//! Files and text dragged onto a window from elsewhere.
use std::cell::RefCell;
use std::path::PathBuf;
use windows::core::{implement, Ref, Result};
use windows::Win32::Foundation::{HGLOBAL, HWND, POINT, POINTL};
use windows::Win32::System::Com::*;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::*;

#[implement(IDropTarget)]
struct Target {
    hwnd: HWND,
    /// Draws the picture the dragged thing brings along.
    helper: Option<IDropTargetHelper>,
    held: RefCell<(Vec<PathBuf>, String)>,
}

fn format(id: CLIPBOARD_FORMAT) -> FORMATETC {
    FORMATETC { cfFormat: id.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 }
}

fn read(data: &IDataObject) -> (Vec<PathBuf>, String) {
    let (mut files, mut text) = (Vec::new(), String::new());
    // SAFETY: each medium is read while it is held and released once; text is read within its size.
    unsafe {
        if let Ok(mut m) = data.GetData(&format(CF_HDROP)) {
            let drop = HDROP(m.u.hGlobal.0);
            for i in 0..DragQueryFileW(drop, u32::MAX, None) {
                let mut name = vec![0u16; DragQueryFileW(drop, i, None) as usize + 1];
                let n = DragQueryFileW(drop, i, Some(&mut name)) as usize;
                files.push(PathBuf::from(String::from_utf16_lossy(&name[..n])));
            }
            ReleaseStgMedium(&mut m);
        } else if let Ok(mut m) = data.GetData(&format(CF_UNICODETEXT)) {
            let h: HGLOBAL = m.u.hGlobal;
            let p = GlobalLock(h) as *const u16;
            if !p.is_null() {
                let all = std::slice::from_raw_parts(p, GlobalSize(h) / 2);
                text = String::from_utf16_lossy(all.split(|c| *c == 0).next().unwrap_or_default());
                let _ = GlobalUnlock(h);
            }
            ReleaseStgMedium(&mut m);
        }
    }
    (files, text)
}

/// Copying is all that is ever done with what is dropped here.
fn answer(effect: *mut DROPEFFECT, wanted: bool) {
    // SAFETY: OLE passes a live pointer to what the source allows.
    unsafe {
        if let Some(e) = effect.as_mut() {
            let any = if e.contains(DROPEFFECT_COPY) { DROPEFFECT_COPY } else { *e & DROPEFFECT_LINK };
            *e = if wanted { any } else { DROPEFFECT_NONE };
        }
    }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        *self.held.borrow_mut() = data.as_ref().map(read).unwrap_or_default();
        answer(effect, self.over(at));
        if let (Some(h), Some(d)) = (&self.helper, data.as_ref()) {
            // SAFETY: live arguments, as the helper asks for them.
            let _ = unsafe { h.DragEnter(self.hwnd, d, &POINT { x: at.x, y: at.y }, *effect) };
        }
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        answer(effect, self.over(at));
        if let Some(h) = &self.helper {
            // SAFETY: as above.
            let _ = unsafe { h.DragOver(&POINT { x: at.x, y: at.y }, *effect) };
        }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        self.held.take();
        if let Some(h) = &self.helper {
            // SAFETY: no arguments.
            let _ = unsafe { h.DragLeave() };
        }
        crate::app::dragged(self.hwnd, crate::app::Drag::Left);
        Ok(())
    }
    fn Drop(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        if let (Some(h), Some(d)) = (&self.helper, data.as_ref()) {
            // SAFETY: as above.
            let _ = unsafe { h.Drop(d, &POINT { x: at.x, y: at.y }, *effect) };
        }
        answer(effect, true);
        let (files, text) = self.held.take();
        crate::app::dragged(self.hwnd, crate::app::Drag::Dropped(at.x, at.y, files, text));
        Ok(())
    }
}

impl Target {
    fn over(&self, at: &POINTL) -> bool {
        let held = self.held.borrow();
        crate::app::dragged(self.hwnd, crate::app::Drag::Over(at.x, at.y, &held.0, &held.1))
    }
}

/// Windows forgets it when the window goes.
pub fn accept(hwnd: HWND) {
    // SAFETY: OLE is initialised on this thread, which owns the window.
    unsafe {
        let helper = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok();
        let target: IDropTarget = Target { hwnd, helper, held: RefCell::default() }.into();
        if let Err(e) = RegisterDragDrop(hwnd, &target) {
            eprintln!("[app] dropping files will not work: {e}");
        }
    }
}
pub fn refuse(hwnd: HWND) {
    // SAFETY: a window of this thread; one that never accepted only fails.
    let _ = unsafe { RevokeDragDrop(hwnd) };
}
