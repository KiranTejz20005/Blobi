//! When Blobi stops by a fault of its own: what happened goes to `crash.log`, and Windows starts it
//! again, unless it had only just started.
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use windows::Win32::System::Recovery::{RegisterApplicationRestart, RESTART_NO_PATCH, RESTART_NO_REBOOT};

/// A log larger than this starts over.
const FULL: u64 = 256 * 1024;

pub fn watch(data_dir: &Path, sandbox: bool) {
    let log = data_dir.join("crash.log");
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        usual(info);
        if std::fs::metadata(&log).is_ok_and(|m| m.len() > FULL) {
            let _ = std::fs::remove_file(&log);
        }
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&log) {
            let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let thread = std::thread::current().name().unwrap_or("?").to_string();
            let _ = writeln!(f, "{when} Blobi {} thread {thread}: {info}\n{}", env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture());
        }
    }));
    if !sandbox {
        // SAFETY: no command line; Windows itself refuses to restart what ran for less than a minute.
        let _ = unsafe { RegisterApplicationRestart(None, RESTART_NO_PATCH | RESTART_NO_REBOOT) };
    }
}
