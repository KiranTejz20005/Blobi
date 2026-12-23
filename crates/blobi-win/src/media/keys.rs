//! Port of `main/ipc/media.ts`: `media:key` (SendInput VK_MEDIA_*) and `media:focus`.

use blobi_core::{Router, Value};

pub const VK_PLAY_PAUSE: u16 = 0xB3;
pub const VK_NEXT: u16 = 0xB0;
pub const VK_PREVIOUS: u16 = 0xB1;
pub const VK_MUTE: u16 = 0xAD;
pub const VK_VOLUME_DOWN: u16 = 0xAE;
pub const VK_VOLUME_UP: u16 = 0xAF;

pub fn media_key_code(key: &str) -> Option<u16> {
    Some(match key {
        "play-pause" => VK_PLAY_PAUSE,
        "next" => VK_NEXT,
        "previous" => VK_PREVIOUS,
        "mute" => VK_MUTE,
        "volume-down" => VK_VOLUME_DOWN,
        "volume-up" => VK_VOLUME_UP,
        _ => return None,
    })
}

/// `/^[\w.!-]+$/` (ASCII `\w`).
pub fn valid_source_app_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '!' | '-'))
}

/// Tap a key: down then up, like `keybd_event(vk,0,0)` / `(vk,0,KEYEUP)`.
#[cfg(windows)]
pub fn press_key(vk: u16) {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let input = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [input(KEYBD_EVENT_FLAGS(0)), input(KEYEVENTF_KEYUP)];
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

#[cfg(not(windows))]
pub fn press_key(_vk: u16) {}

/// Brings the first visible, unowned top-level window of an exe forward, maximised.
/// Best effort, like the PowerShell it replaces.
#[cfg(windows)]
fn raise_exe(name: &str) {
    use windows::core::{BOOL, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::*;

    struct Ctx {
        name: String,
        found: Option<HWND>,
    }
    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        if !IsWindowVisible(hwnd).as_bool()
            || GetWindow(hwnd, GW_OWNER).is_ok_and(|w| !w.is_invalid())
        {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return BOOL(1);
        };
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok =
            QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
                .is_ok();
        let _ = CloseHandle(h);
        if ok {
            let path = String::from_utf16_lossy(&buf[..len as usize]);
            let stem = std::path::Path::new(&path)
                .file_stem()
                .map(|s| s.to_string_lossy().to_lowercase());
            if stem.as_deref() == Some(ctx.name.as_str()) {
                ctx.found = Some(hwnd);
                return BOOL(0);
            }
        }
        BOOL(1)
    }
    let mut ctx = Ctx {
        name: name.to_lowercase(),
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut ctx as *mut Ctx as isize));
        if let Some(h) = ctx.found {
            let _ = ShowWindow(h, SW_MAXIMIZE);
            let _ = SetForegroundWindow(h);
        }
    }
}

#[cfg(windows)]
fn open_aumid(id: &str) {
    use windows::core::{w, HSTRING};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let target = HSTRING::from(format!(r"shell:AppsFolder\{id}"));
    unsafe {
        ShellExecuteW(None, w!("open"), &target, None, None, SW_SHOWNORMAL);
    }
}

#[cfg(not(windows))]
fn raise_exe(_name: &str) {}
#[cfg(not(windows))]
fn open_aumid(_id: &str) {}

pub fn register(r: &mut Router) {
    r.handle_sync("media:key", |_c, args| {
        if let Some(code) = args
            .first()
            .and_then(Value::as_str)
            .and_then(media_key_code)
        {
            press_key(code);
        }
        Ok(Value::Null)
    });

    r.handle("media:focus", |_c, args| async move {
        let Some(id) = args.first().and_then(Value::as_str).map(str::to_string) else {
            return Ok(Value::Null);
        };
        if !valid_source_app_id(&id) {
            return Ok(Value::Null);
        }
        if id.contains('!') {
            // A Store app: the shell activates it by its AUMID.
            open_aumid(&id);
        } else {
            let name = if id.len() >= 4 && id[id.len() - 4..].eq_ignore_ascii_case(".exe") {
                id[..id.len() - 4].to_string()
            } else {
                id
            };
            let _ = tokio::task::spawn_blocking(move || raise_exe(&name)).await;
        }
        Ok(Value::Null)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_table() {
        assert_eq!(media_key_code("play-pause"), Some(0xB3));
        assert_eq!(media_key_code("next"), Some(0xB0));
        assert_eq!(media_key_code("previous"), Some(0xB1));
        assert_eq!(media_key_code("mute"), Some(0xAD));
        assert_eq!(media_key_code("volume-down"), Some(0xAE));
        assert_eq!(media_key_code("volume-up"), Some(0xAF));
        assert_eq!(media_key_code("bogus"), None);
    }

    #[test]
    fn aumid_validation() {
        assert!(valid_source_app_id("Spotify.exe"));
        assert!(valid_source_app_id(
            "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"
        ));
        assert!(!valid_source_app_id(""));
        assert!(!valid_source_app_id("a b"));
        assert!(!valid_source_app_id(r"a\b"));
        assert!(!valid_source_app_id("a&calc"));
    }
}
