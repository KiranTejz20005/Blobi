//! One Blobi at a time: a named mutex, and a message to the one that runs.
use crate::window;
use std::sync::OnceLock;
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, LPARAM, WPARAM};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

const MUTEX: PCWSTR = w!("Local\\com.devezio.desknotch.instance");

/// Whether this process is the first to take the name. The handle is left open on purpose: Windows
/// releases the name when the process ends, however it ends.
fn claim(name: PCWSTR) -> bool {
    // SAFETY: `name` is NUL-terminated; the last error is read before anything else can set it.
    unsafe {
        let Ok(handle) = CreateMutexW(None, false, name) else {
            // Someone else's object holds the name: starting twice beats not starting at all.
            return true;
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            return false;
        }
        true
    }
}

/// False when another instance runs, which has then been told to show itself: end this one.
pub fn single_instance() -> bool {
    static FIRST: OnceLock<bool> = OnceLock::new();
    *FIRST.get_or_init(|| {
        if claim(MUTEX) {
            return true;
        }
        // The other one may still be starting and have no window yet.
        for _ in 0..20 {
            if let Some(other) = window::find_other() {
                // SAFETY: plain values; posting to a window that is gone only fails.
                unsafe {
                    let _ =
                        PostMessageW(Some(other), window::show_yourself(), WPARAM(0), LPARAM(0));
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        false
    })
}

/// Asks a running instance to quit, as from its menu, and waits until it has. False when it is still
/// there after ten seconds.
pub fn quit_other() -> bool {
    for _ in 0..100 {
        if claim(MUTEX) {
            return true;
        }
        if let Some(other) = window::find_other() {
            // SAFETY: plain values; posting to a window that is gone only fails.
            unsafe {
                let _ = PostMessageW(Some(other), window::quit_yourself(), WPARAM(0), LPARAM(0));
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_can_be_claimed_once() {
        let name = crate::util::wide(&format!("Local\\blobi-test-{}", uuid::Uuid::new_v4()));
        let name = PCWSTR(name.as_ptr());
        assert!(claim(name));
        assert!(!claim(name));
    }
}
