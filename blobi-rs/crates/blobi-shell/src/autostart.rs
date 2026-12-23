//! Starting with Windows (ipc/settings.ts): the same Run value Electron wrote, so an upgrade
//! replaces that entry and does not add a second one.
use crate::core::Core;
use blobi_core::Value;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};
use winreg::RegKey;

/// Electron names the value after its AppUserModelID.
const NAME: &str = "com.devezio.desknotch";
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const APPROVED: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";

/// Only an installed app registers itself: a development build would start without its place, and
/// the Store build has a startup task of its own.
fn allowed(core: &Core) -> bool {
    !core.sandbox && !core.dev && !core.store_build
}

fn command(exe: &str) -> String {
    format!("\"{exe}\"")
}

/// Task Manager's switch: an even first byte (02, 06) is on, an odd one (03, 07) off, none is on.
fn approved(value: Option<&[u8]>) -> bool {
    value.and_then(|v| v.first()).is_none_or(|b| b & 1 == 0)
}

/// `(the Run entry, whether Task Manager lets it run)`.
fn read() -> (Option<String>, bool) {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let run = user.open_subkey_with_flags(RUN, KEY_READ);
    let entry = run.and_then(|k| k.get_value::<String, _>(NAME)).ok();
    let switch = user.open_subkey_with_flags(APPROVED, KEY_READ);
    let switch = switch.and_then(|k| k.get_raw_value(NAME)).ok();
    (entry, approved(switch.as_ref().map(|v| &v.bytes[..])))
}

fn write(enabled: bool) -> std::io::Result<()> {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let (run, _) = user.create_subkey_with_flags(RUN, KEY_SET_VALUE)?;
    if enabled {
        let exe = std::env::current_exe()?;
        return run.set_value(NAME, &command(&exe.to_string_lossy()));
    }
    match run.delete_value(NAME) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// `settings:start-on-boot`: sets it when asked to, and returns whether Blobi starts with Windows.
pub fn set(core: &Core, enabled: Option<bool>) -> Result<bool, String> {
    if !allowed(core) {
        return Ok(false);
    }
    if let Some(enabled) = enabled {
        write(enabled).map_err(|e| e.to_string())?;
        if enabled {
            // Asked for here, so an older "Disabled" from Task Manager no longer counts.
            let user = RegKey::predef(HKEY_CURRENT_USER);
            if let Ok(switch) = user.open_subkey_with_flags(APPROVED, KEY_SET_VALUE) {
                let _ = switch.delete_value(NAME);
            }
        }
    }
    let (entry, approved) = read();
    Ok(entry.is_some() && approved)
}

/// What the notch page did on loading and on every settings save: makes Windows agree with
/// `settings.startOnBoot`, on unless switched off. At launch it only corrects the entry, so a
/// "Disabled" set in Task Manager stands; Electron switched that back on at every start.
pub fn follow_settings(core: &Core) {
    if !allowed(core) {
        return;
    }
    let want = core.settings().get("startOnBoot") != Some(&Value::Bool(false));
    let result = match core.start_on_boot.lock().replace(want) {
        Some(before) if before == want => return,
        Some(_) => set(core, Some(want)).map(|_| ()),
        None => write(want).map_err(|e| e.to_string()),
    };
    if let Err(e) = result {
        eprintln!("[autostart] {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_is_quoted() {
        assert_eq!(
            command("C:\\My Apps\\Blobi.exe"),
            "\"C:\\My Apps\\Blobi.exe\""
        );
    }

    #[test]
    fn task_managers_switch() {
        for (bytes, on) in [(2u8, true), (6, true), (3, false), (7, false)] {
            assert_eq!(approved(Some(&[bytes, 0, 0])), on);
        }
        assert!(approved(None) && approved(Some(&[])));
    }
}
