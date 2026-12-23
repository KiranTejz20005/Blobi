//! Hints: Windows' own tooltip, shown where the pointer rests on something that has one.
use blobi_ui::ui::Tip;
use windows::core::{w, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const DELAY: f64 = 0.5;

pub struct Tips {
    hwnd: HWND,
    now: Option<(isize, Tip)>,
    due: Option<f64>,
}

impl Tips {
    pub fn new() -> Tips {
        Tips { hwnd: HWND::default(), now: None, due: None }
    }
    fn tool(text: &mut [u16]) -> TTTOOLINFOW {
        TTTOOLINFOW { cbSize: size_of::<TTTOOLINFOW>() as u32, uFlags: TTF_TRACK | TTF_ABSOLUTE, lpszText: PWSTR(text.as_mut_ptr()), ..Default::default() }
    }
    fn hide(&mut self) {
        if !self.hwnd.is_invalid() {
            let mut none = [0u16];
            // SAFETY: the tool is read during the call.
            unsafe { SendMessageW(self.hwnd, TTM_TRACKACTIVATE, Some(WPARAM(0)), Some(LPARAM(&Self::tool(&mut none) as *const _ as isize))) };
        }
    }
    /// What the pointer rests on in this window now.
    pub fn set(&mut self, window: HWND, tip: Option<Tip>, now: f64) {
        let window = window.0 as isize;
        if tip.is_none() && self.now.as_ref().is_some_and(|n| n.0 != window) {
            return;
        }
        let tip = tip.map(|t| (window, t));
        if tip != self.now {
            if self.now.is_some() && self.due.is_none() {
                self.hide();
            }
            self.due = tip.is_some().then_some(now + DELAY);
            self.now = tip;
        }
    }
    /// Shows it when its time has come, and says when to ask again.
    pub fn turn(&mut self, now: f64) -> Option<f64> {
        let due = self.due?;
        if now < due {
            return Some(due);
        }
        self.due = None;
        let (_, tip) = self.now.as_ref()?;
        let mut text: Vec<u16> = tip.text.encode_utf16().chain([0]).collect();
        // SAFETY: a standard control; the text and the tool outlive the calls, which copy them.
        unsafe {
            if self.hwnd.is_invalid() {
                let made = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE, TOOLTIPS_CLASSW, w!(""), WS_POPUP | WINDOW_STYLE(TTS_NOPREFIX | TTS_ALWAYSTIP), 0, 0, 0, 0, None, None, None, None);
                self.hwnd = made.ok()?;
                SendMessageW(self.hwnd, TTM_ADDTOOLW, None, Some(LPARAM(&Self::tool(&mut text) as *const _ as isize)));
                SendMessageW(self.hwnd, TTM_SETMAXTIPWIDTH, None, Some(LPARAM(400)));
            }
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let tool = Self::tool(&mut text);
            let tool = Some(LPARAM(&tool as *const _ as isize));
            SendMessageW(self.hwnd, TTM_UPDATETIPTEXTW, None, tool);
            SendMessageW(self.hwnd, TTM_TRACKPOSITION, None, Some(LPARAM(((p.y + 20) as isize) << 16 | (p.x as isize & 0xffff))));
            SendMessageW(self.hwnd, TTM_TRACKACTIVATE, Some(WPARAM(1)), tool);
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        None
    }
}
