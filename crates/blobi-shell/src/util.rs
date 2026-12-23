//! Small helpers shared by the modules.
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::POINT;
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SW_SHOWNORMAL};

/// NUL-terminated UTF-16.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn until_nul(buf: &[u16]) -> &[u16] {
    &buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())]
}

pub fn from_wide(buf: &[u16]) -> String {
    String::from_utf16_lossy(until_nul(buf))
}

pub fn wide_eq(a: &[u16], b: &[u16]) -> bool {
    until_nul(a) == until_nul(b)
}

pub fn cursor() -> Option<(i32, i32)> {
    let mut p = POINT::default();
    // SAFETY: `p` is valid for writing.
    unsafe { GetCursorPos(&mut p) }.ok().map(|_| (p.x, p.y))
}

/// Opens a fixed address or starts a program, as Explorer would.
pub fn open(target: &str, parameters: &str) -> Result<(), String> {
    let (target, parameters) = (wide(target), wide(parameters));
    // SAFETY: both strings are NUL-terminated and outlive the call.
    let code = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(target.as_ptr()),
            PCWSTR(parameters.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    }
    .0 as isize;
    if code > 32 {
        Ok(())
    } else {
        Err(format!("Windows could not open it (code {code})"))
    }
}

/// `process.windowsStore`: running from a package, as the Microsoft Store build does.
pub fn is_store_build() -> bool {
    const APPMODEL_ERROR_NO_PACKAGE: u32 = 15700;
    let mut len = 0u32;
    // SAFETY: a zero length with no buffer only asks for the size.
    unsafe { GetCurrentPackageFullName(&mut len, None) }.0 != APPMODEL_ERROR_NO_PACKAGE
}

/// Electron's `!app.isPackaged`: a debug build, or one still in Cargo's target folder.
pub fn is_dev_build() -> bool {
    cfg!(debug_assertions)
        || std::env::current_exe().is_ok_and(|exe| {
            // Cargo keeps `.cargo-lock` in target/<profile>, beside the exe or above deps/.
            exe.ancestors()
                .skip(1)
                .take(2)
                .any(|dir| dir.join(".cargo-lock").exists())
        })
}
