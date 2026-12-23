//! Blobi for Windows.
//!
//! `blobi-shell` is everything behind the windows, `blobi-views` everything shown in them, and this
//! puts the two together: it makes the windows, passes on what the user does, and draws only when
//! something changed.
//!
//! `--quit` ends the Blobi that runs, for installers; the exit code is 1 when it would not.
//! `--unhook` takes Blobi's hooks out of Claude Code and Cursor, for the uninstaller.
//!
//! `--sandbox FOLDER` keeps the settings in FOLDER and leaves the rest of the PC alone. With it,
//! `--script FILE` runs the commands in FILE; see `script.rs`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
mod bridge;
mod clip;
mod crash;
mod drag;
mod films;
mod hwnd;
mod keys;
mod pages;
mod post;
mod script;
mod stage;
mod tip;
mod win;

use blobi_shell::{quit_other, single_instance, Options};
use windows::core::HSTRING;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.iter().any(|a| a == "--quit") {
        std::process::exit(!quit_other() as i32);
    }
    if args.iter().any(|a| a == "--unhook") {
        std::process::exit(!blobi_shell::unhook() as i32);
    }
    let after = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    let sandbox = after("--sandbox");
    let script = after("--script").filter(|_| sandbox.is_some()).map(|f| script::Script::read(f.as_ref()).expect("the script"));
    let options = Options { data_dir: sandbox.map_or_else(blobi_core::paths::user_data_dir, Into::into), sandbox: sandbox.is_some() };
    if !options.sandbox && !single_instance() {
        return;
    }
    crash::watch(&options.data_dir, options.sandbox);
    // SAFETY: first thing on this thread, which stays an OLE one until the program ends.
    let _ = unsafe { OleInitialize(None) };
    if let Err(e) = app::run(options, script) {
        let text = HSTRING::from(format!("Blobi could not start.\n\n{e}"));
        // SAFETY: strings that outlive the call.
        unsafe { MessageBoxW(None, &text, windows::core::w!("Blobi"), MB_ICONERROR) };
        std::process::exit(1);
    }
}
