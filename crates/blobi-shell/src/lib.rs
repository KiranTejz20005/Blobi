//! Blobi without its windows: everything `main/` did in Electron apart from showing pages, for a
//! native UI to sit on.
//!
//! The UI makes and paints windows and tests pointer hits; the shell says which windows there are
//! ([`ShellEvent`]) and answers the channels Electron's pages used ([`Shell::invoke`]).
//!
//! ```no_run
//! # use blobi_shell::*; use std::sync::Arc;
//! if !single_instance() {
//!     return;
//! }
//! let options = Options { data_dir: blobi_core::paths::user_data_dir(), sandbox: false };
//! let shell = Shell::start(options, Arc::new(|event| { /* post it to the UI thread */ })).unwrap();
//! // ... the message loop, until ShellEvent::Quit ...
//! shell.shutdown();
//! ```
//!
//! The program that uses this crate needs a manifest with Common Controls 6, or it does not start;
//! `build.rs` here shows the linker arguments.
mod app;
mod autostart;
mod companion;
mod companion_store;
mod core;
mod dialogs;
mod display;
mod events;
mod foreground;
mod here;
mod hotkeys;
mod instance;
mod notch;
mod services;
mod textscale;
mod tray;
mod update_schedule;
mod updater;
mod util;
mod window;

pub use events::{
    NotchPlace, RectPx, ShellEvent, COMPANION_COMPACT, COMPANION_EXPANDED, STRIP_HEIGHT,
};
pub use instance::{quit_other, single_instance};

/// Takes Blobi's hooks out of Claude Code's and Cursor's settings. False when one could not be
/// changed.
pub fn unhook() -> bool {
    use blobi_services::agents::setup;
    setup::disconnect();
    setup::last_error().is_none()
}

use crate::core::Core;
use blobi_core::{Caller, Router, Store, Value};
use std::future::{poll_fn, Future};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;
use tokio::runtime::Runtime;
use tokio::sync::mpsc;
use windows::core::w;
use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

pub struct Options {
    /// `blobi_core::paths::user_data_dir()` for the real app.
    pub data_dir: PathBuf,
    /// The shell changes nothing outside `data_dir` by itself and asks for no consent: no autostart
    /// entry, hooks for Claude or Cursor, hotkeys, tray icon, servers or updates. Readings about the
    /// PC still work, and so do channels that act on it because the user said so: `volume:set`,
    /// `clipboard:clear`, `notifications:clear` and the like are as real as in the app.
    pub sandbox: bool,
}

type Reply = Box<dyn FnOnce(Result<Value, String>) + Send>;

/// Answers exactly once: with an error when the handler panicked or Blobi shut down first.
struct Answer(Option<Reply>);

impl Answer {
    fn give(mut self, result: Result<Value, String>) {
        if let Some(reply) = self.0.take() {
            reply(result);
        }
    }
}

impl Drop for Answer {
    fn drop(&mut self) {
        if let Some(reply) = self.0.take() {
            reply(Err("the call ended without an answer".into()));
        }
    }
}

struct Call {
    window: String,
    channel: String,
    args: Vec<Value>,
    answer: Answer,
}

pub struct Shell {
    core: Arc<Core>,
    updater: Arc<updater::Updater>,
    calls: mpsc::UnboundedSender<Call>,
    /// None once stopped.
    runtime: Option<Runtime>,
}

impl Shell {
    /// Call on the UI thread, which must run an ordinary Win32 message loop afterwards. Can succeed
    /// once per process: the services behind it are process-wide.
    ///
    /// `sink` gets the events in order, one at a time, from any thread. The first ones (the notches)
    /// arrive before this returns. It should hand them on and return.
    pub fn start(
        options: Options,
        sink: Arc<dyn Fn(ShellEvent) + Send + Sync>,
    ) -> Result<Shell, String> {
        static STARTED: AtomicBool = AtomicBool::new(false);
        let Options { data_dir, sandbox } = options;
        if sandbox {
            prepare_sandbox(&data_dir)?;
        }
        std::fs::create_dir_all(&data_dir)
            .map_err(|e| format!("{} cannot be used: {e}", data_dir.display()))?;
        if STARTED.swap(true, Ordering::SeqCst) {
            return Err("the shell has already been started in this process".into());
        }
        // A handful of timers and small requests. The stacks are address space, not memory, until
        // they are used.
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .max_blocking_threads(8)
            .thread_stack_size(1024 * 1024)
            .thread_name("blobi")
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;

        if !sandbox {
            // The identity Electron used: taskbar grouping and notifications.
            // SAFETY: a static NUL-terminated string.
            let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(w!("com.devezio.desknotch")) };
        }
        let store = Arc::new(Store::open_in(data_dir.clone()));
        let (dev, store_build) = (util::is_dev_build(), util::is_store_build());
        let core = Arc::new(Core::new(data_dir, sandbox, dev, store_build, store, sink));
        let hwnd = window::create(&core)?;
        textscale::start(&core, hwnd);
        // The notches first, everything else after.
        app::apply_settings(&core);
        tray::create(&core, hwnd);

        let updater = updater::Updater::new(&core);
        updater::start(runtime.handle(), &core, &updater);
        let (calls, inbox) = mpsc::unbounded_channel();
        runtime.spawn(serve(core.clone(), updater.clone(), inbox));
        Ok(Shell {
            core,
            updater,
            calls,
            runtime: Some(runtime),
        })
    }

    /// Runs a channel handler off the UI thread; `reply` is called from a worker thread. Calls start
    /// in the order they are made, as they did in Electron, so two saves of the same key cannot
    /// swap places.
    pub fn invoke(&self, window: &str, channel: &str, args: Vec<Value>, reply: Reply) {
        let call = Call {
            window: window.into(),
            channel: channel.into(),
            args,
            answer: Answer(Some(reply)),
        };
        if let Err(mpsc::error::SendError(call)) = self.calls.send(call) {
            call.answer.give(Err("Blobi is shutting down".into()));
        }
    }

    /// The `bridge.send` counterpart: no reply; a failure is only logged.
    pub fn send(&self, window: &str, channel: &str, value: Value) {
        let name = channel.to_string();
        let log = move |result: Result<Value, String>| {
            if let Err(e) = result {
                eprintln!("[shell] {name}: {e}");
            }
        };
        self.invoke(window, channel, vec![value], Box::new(log));
    }

    pub fn store(&self) -> Arc<Store> {
        self.core.store.clone()
    }

    /// Tell the shell when the user closes Settings or a companion, with its window label. Not
    /// needed for one the shell asked to close.
    pub fn window_closed(&self, window: &str) {
        companion::window_closed(&self.core, window);
    }

    /// Saves where a companion was dragged to, in physical pixels. Call it when the drag ends: every
    /// call writes the file.
    pub fn companion_moved(&self, id: &str, x: i32, y: i32) {
        companion::moved(&self.core, id, x, y);
    }

    /// A physical place on the desktop in the pixels pages and stored positions use.
    pub fn to_dips(&self, x: i32, y: i32) -> (f64, f64) {
        display::to_dips(&self.core.displays.lock(), x, y)
    }

    /// Whether a window made now has to be left out of screenshots.
    pub fn capture_excluded(&self, window: &str) -> bool {
        app::capture_excluded(&self.core, window)
    }

    /// For WM_DPICHANGED on a UI window. The shell's own window sees every other display change.
    pub fn displays_changed(&self) {
        window::displays_changed(&self.core);
    }

    /// Stops the tunnel, servers and child processes, and flushes the store. Call it on the UI
    /// thread, after the message loop.
    pub fn shutdown(mut self) {
        self.stop();
    }

    fn stop(&mut self) {
        let Some(runtime) = self.runtime.take() else {
            return;
        };
        window::stop(&self.core);
        services::stop(&self.core);
        // Ends what still runs. The tunnel's process is killed when the task that owns it goes.
        runtime.shutdown_timeout(Duration::from_secs(2));
        // A handler may have saved something until just now.
        self.core.store.flush();
        self.updater.install_on_quit();
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Keeps a sandbox away from the real data, in both directions.
fn prepare_sandbox(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{} cannot be used: {e}", dir.display()))?;
    let same = |other: PathBuf| match (dir.canonicalize(), other.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if same(blobi_core::paths::user_data_dir()) || same(blobi_core::paths::legacy_data_dir()) {
        return Err("a sandbox needs a data folder of its own, not the app's".into());
    }
    Ok(())
}

/// Starts the services, then answers calls in order.
async fn serve(
    core: Arc<Core>,
    updater: Arc<updater::Updater>,
    mut inbox: mpsc::UnboundedReceiver<Call>,
) {
    let starting = core.clone();
    let started = tokio::task::spawn_blocking(move || services::start(&starting, &updater)).await;
    let router: Arc<Router> = match started {
        Ok(router) => Arc::new(router),
        Err(e) => {
            eprintln!("[shell] the services did not start: {e}");
            return;
        }
    };
    while let Some(Call {
        window,
        channel,
        args,
        answer,
    }) = inbox.recv().await
    {
        if core.sandbox {
            if let Some(result) = services::sandbox_reply(&core.store, &channel, &args) {
                answer.give(result);
                continue;
            }
        }
        let router = router.clone();
        let mut handling =
            Box::pin(async move { router.dispatch(&channel, Caller { window }, args).await });
        // Up to its first wait here, in order; the rest on its own. In a debug build a
        // handler that panics fails its own call and no other; a release ends, and leaves a report.
        let first = poll_fn(|cx| {
            let poll = AssertUnwindSafe(|| handling.as_mut().poll(cx));
            Poll::Ready(catch_unwind(poll))
        });
        match first.await {
            Ok(Poll::Ready(result)) => answer.give(result),
            Ok(Poll::Pending) => {
                tokio::spawn(async move { answer.give(handling.await) });
            }
            Err(_) => answer.give(Err("the handler failed".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_is_answered_once_even_when_dropped() {
        let (tx, rx) = std::sync::mpsc::channel();
        let answer = |tx: &std::sync::mpsc::Sender<_>| {
            let tx = tx.clone();
            Answer(Some(Box::new(move |r| tx.send(r).unwrap())))
        };
        answer(&tx).give(Ok(Value::Null));
        assert_eq!(rx.try_recv(), Ok(Ok(Value::Null)));
        assert!(rx.try_recv().is_err());
        drop(answer(&tx));
        assert!(rx.try_recv().unwrap().is_err());
    }
}
