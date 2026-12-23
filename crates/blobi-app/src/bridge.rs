//! A page's calls, on their way to the shell and back.
use crate::post::{Mailbox, Post};
use blobi_shell::Shell;
use blobi_ui::ui;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::{Rc, Weak};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

/// What a page does that the app has to know of as well.
pub enum Aside {
    /// It saved the settings. The shell tells every window but the one that did.
    Settings(Value),
    /// Something for its own window to do, by label.
    Window(String, String),
    /// What this window holds with the mouse is taken over by Windows.
    LetGo(String),
}

pub struct Bridge {
    pub window: String,
    /// Not held on to: a page must not keep the shell from ending.
    pub shell: Weak<Shell>,
    pub mail: Mailbox,
    pub asides: Rc<RefCell<Vec<Aside>>>,
}

impl ui::Bridge for Bridge {
    fn invoke(&self, channel: &str, args: Vec<Value>, ticket: u64) {
        if channel == "store:set" && args.first().is_some_and(|k| k == "settings") {
            self.asides.borrow_mut().push(Aside::Settings(args.get(1).cloned().unwrap_or_default()));
        }
        // From here on the mouse belongs to Windows' own drag.
        if matches!(channel, "files:drag" | "text:drag") {
            self.asides.borrow_mut().push(Aside::LetGo(self.window.clone()));
        }
        let Some(shell) = self.shell.upgrade() else { return };
        let (mail, window, name) = (self.mail.clone(), self.window.clone(), channel.to_string());
        shell.invoke(
            &self.window,
            channel,
            args,
            Box::new(move |result| {
                let mut value = result.unwrap_or_else(|e| {
                    eprintln!("[app] {name}: {e}");
                    Value::Null
                });
                // Where files were let go is asked for in the window's own coordinates: in the
                // screen's pixels here, turned into the page's when it arrives.
                if name == "files:drag" && !value.is_null() {
                    let mut p = POINT::default();
                    // SAFETY: a live out pointer.
                    let _ = unsafe { GetCursorPos(&mut p) };
                    value["screen"] = json!([p.x, p.y]);
                }
                mail.put(Post::Reply { window, ticket, value });
            }),
        );
    }
    fn send(&self, channel: &str, value: Value) {
        if channel.starts_with("window:") {
            return self.asides.borrow_mut().push(Aside::Window(self.window.clone(), channel.into()));
        }
        if let Some(s) = self.shell.upgrade() {
            s.send(&self.window, channel, value);
        }
    }
}
