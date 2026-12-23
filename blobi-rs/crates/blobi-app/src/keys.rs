//! Windows' keys under the names the views know them by, which are JavaScript's.
use blobi_ui::ui::Mods;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

fn held(key: VIRTUAL_KEY) -> bool {
    // SAFETY: no preconditions.
    unsafe { GetKeyState(key.0 as i32) < 0 }
}

pub fn mods() -> Mods {
    Mods { ctrl: held(VK_CONTROL), shift: held(VK_SHIFT), alt: held(VK_MENU), meta: held(VK_LWIN) || held(VK_RWIN) }
}

pub fn name(key: VIRTUAL_KEY, scan: u32) -> String {
    let named = match key {
        VK_RETURN => "Enter",
        VK_ESCAPE => "Escape",
        VK_TAB => "Tab",
        VK_BACK => "Backspace",
        VK_DELETE => "Delete",
        VK_INSERT => "Insert",
        VK_LEFT => "ArrowLeft",
        VK_RIGHT => "ArrowRight",
        VK_UP => "ArrowUp",
        VK_DOWN => "ArrowDown",
        VK_HOME => "Home",
        VK_END => "End",
        VK_PRIOR => "PageUp",
        VK_NEXT => "PageDown",
        VK_SPACE => " ",
        VK_CONTROL => "Control",
        VK_SHIFT => "Shift",
        VK_MENU => "Alt",
        VK_LWIN | VK_RWIN => "Meta",
        VK_CAPITAL => "CapsLock",
        VIRTUAL_KEY(0x70..=0x87) => return format!("F{}", key.0 - VK_F1.0 + 1),
        _ => "",
    };
    if !named.is_empty() {
        return named.into();
    }
    // The letter the key makes, with Ctrl and Alt left out of it as in a browser, but not AltGr.
    let mut state = [0u8; 256];
    // SAFETY: the buffers are as long as they are said to be. Flag 4: leaves accents under way alone.
    unsafe {
        if GetKeyboardState(&mut state).is_err() {
            return String::new();
        }
        if !(held(VK_CONTROL) && held(VK_MENU)) {
            for k in [VK_CONTROL, VK_LCONTROL, VK_RCONTROL, VK_MENU, VK_LMENU, VK_RMENU] {
                state[k.0 as usize] = 0;
            }
        }
        let mut out = [0u16; 8];
        let n = ToUnicodeEx(key.0 as u32, scan, &state, &mut out, 4, Some(GetKeyboardLayout(0)));
        String::from_utf16_lossy(&out[..n.max(0) as usize])
    }
}
