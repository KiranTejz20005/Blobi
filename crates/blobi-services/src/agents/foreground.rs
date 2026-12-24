//! What is in front, so that a session finishing says nothing when the window that already shows
//! it is the one the user is looking at (an idea from CatNotch).
//!
//! VS Code is never counted as showing it: Claude Code's panel there can be closed or hidden.

/// Terminals that Claude Code and the Codex CLI run in, by the exe's name in lower case.
const TERMINALS: [&str; 13] = [
    "windowsterminal",
    "wt",
    "cmd",
    "powershell",
    "pwsh",
    "conhost",
    "openconsole",
    "wezterm-gui",
    "alacritty",
    "mintty",
    "hyper",
    "tabby",
    "warp",
];

/// Whether `front` (the exe in front, lower case, no extension) already shows a session of `source`.
pub fn shows(source: &str, front: &str) -> bool {
    match source {
        "claude" => TERMINALS.contains(&front),
        "codex" => front == "codex" || TERMINALS.contains(&front),
        "cursor" => front == "cursor",
        "antigravity" => front == "antigravity",
        _ => false,
    }
}

/// The exe of the window in front, lower case and without ".exe".
#[cfg(windows)]
pub fn front_app() -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok =
            QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
                .is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        std::path::Path::new(&path)
            .file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
    }
}
#[cfg(not(windows))]
pub fn front_app() -> Option<String> {
    None
}

/// The system's own notification sound.
#[cfg(windows)]
pub fn chime() {
    use windows::Win32::System::Diagnostics::Debug::MessageBeep;
    use windows::Win32::UI::WindowsAndMessaging::MB_ICONASTERISK;
    unsafe {
        let _ = MessageBeep(MB_ICONASTERISK);
    }
}
#[cfg(not(windows))]
pub fn chime() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_that_shows_the_session_keeps_it_quiet() {
        assert!(shows("claude", "windowsterminal") && shows("claude", "pwsh"));
        assert!(!shows("claude", "code"), "VS Code's panel may be hidden");
        assert!(!shows("claude", "chrome"));
        assert!(shows("cursor", "cursor") && !shows("cursor", "windowsterminal"));
        assert!(shows("codex", "codex") && shows("antigravity", "antigravity"));
        assert!(!shows("antigravity", "cursor"));
    }
}
