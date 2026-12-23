//! Flow push-to-talk dictation (`main/ipc/flow.ts`): paste into the active window with
//! a synthesised Ctrl+V, and the Ctrl+Shift+Space toggle (registered on the shared
//! message window).
use super::clipboard::write_text;
use blobi_core::{json, Router, SharedHost, Store, Value};
use parking_lot::Mutex;
use std::sync::Arc;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    VIRTUAL_KEY, VK_CONTROL,
};

const FLOW_ACCELERATOR: &str = "Control+Shift+Space";

struct Shared {
    host: SharedHost,
    state: Mutex<Value>,
}

#[derive(Clone)]
pub struct Handle(Arc<Shared>);

fn notch_windows(host: &SharedHost) -> Vec<String> {
    let mut v: Vec<String> = host
        .windows()
        .into_iter()
        .filter(|w| w.starts_with("notch-"))
        .collect();
    v.sort();
    v
}

impl Handle {
    /// The hotkey fired. Electron picked the notch on the display nearest the cursor;
    /// window labels carry no display geometry here, so the first notch gets it.
    pub fn on_hotkey(&self) {
        if let Some(w) = notch_windows(&self.0.host).first() {
            self.0.host.emit_to(w, "flow:toggle", vec![]);
        }
    }
}

fn key(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Ctrl+V into whatever has focus.
pub fn send_ctrl_v() {
    let v = VIRTUAL_KEY(b'V' as u16);
    let inputs = [
        key(VK_CONTROL, KEYBD_EVENT_FLAGS(0)),
        key(v, KEYBD_EVENT_FLAGS(0)),
        key(v, KEYEVENTF_KEYUP),
        key(VK_CONTROL, KEYEVENTF_KEYUP),
    ];
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

pub fn register(r: &mut Router, host: SharedHost, _store: Arc<Store>) -> Handle {
    let shared = Arc::new(Shared {
        host,
        state: Mutex::new(json!({ "active": false, "phase": "idle", "text": "" })),
    });

    r.handle_sync("flow:paste", |_c, a| {
        let text = match a.first().and_then(Value::as_str) {
            Some(t) if !t.trim().is_empty() => t.to_string(),
            _ => return Ok(json!({ "success": false, "error": "Empty text" })),
        };
        // `autoPaste = true`: only an explicit false/0/"" turns it off.
        let auto = match a.get(1) {
            None | Some(Value::Null) => true,
            Some(Value::Bool(b)) => *b,
            Some(Value::Number(n)) => n.as_f64() != Some(0.0),
            Some(Value::String(s)) => !s.is_empty(),
            Some(_) => true,
        };
        match write_text(&text) {
            Ok(()) => {
                if auto {
                    // Delay slightly so focus returns to the target window.
                    let _ = std::thread::Builder::new().spawn(|| {
                        std::thread::sleep(std::time::Duration::from_millis(120));
                        send_ctrl_v();
                    });
                }
                Ok(json!({ "success": true }))
            }
            Err(e) => Ok(json!({ "success": false, "error": e })),
        }
    });

    let h = shared.host.clone();
    r.handle_sync("flow:start", move |c, _a| {
        super::speech::start(h.clone(), c.window);
        Ok(Value::Null)
    });
    r.handle_sync("flow:stop", |_c, _a| {
        super::speech::stop();
        Ok(Value::Null)
    });

    r.handle_sync("flow:copy", |_c, a| {
        match a.first().and_then(Value::as_str) {
            Some(t) => {
                let _ = write_text(t);
                Ok(json!({ "success": true }))
            }
            None => Ok(json!({ "success": false })),
        }
    });

    let s = shared.clone();
    r.handle_sync("flow:get-state", move |_c, _a| {
        Ok(json!({ "state": *s.state.lock(), "shortcut": FLOW_ACCELERATOR, "registered": super::msgwin::hotkey_registered() }))
    });

    let s = shared.clone();
    r.handle_sync("flow:set-state", move |_c, a| {
        let next = a.first().cloned().unwrap_or(Value::Null);
        *s.state.lock() = next.clone();
        for w in notch_windows(&s.host) {
            s.host.emit_to(&w, "flow:state-changed", vec![next.clone()]);
        }
        Ok(json!({ "success": true }))
    });

    Handle(shared)
}
