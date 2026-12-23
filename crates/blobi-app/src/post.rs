//! What reaches the UI thread from others: the shell's events, answers to calls, pictures. They
//! wait in a queue, and a message wakes the thread to look.
use blobi_shell::ShellEvent;
use blobi_ui::gfx::{Driving, Pixels};
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_POST: u32 = WM_APP + 1;

pub enum Post {
    Shell(ShellEvent),
    /// The answer to a call a page made.
    Reply {
        window: String,
        ticket: u64,
        value: Value,
    },
    /// The graphics card is ready to be drawn with, or cannot be.
    Card(Option<Driving>),
    /// The screen behind a window.
    Behind {
        window: String,
        picture: Pixels,
    },
    /// The next picture of the glow.
    Glow(Pixels),
}

#[derive(Clone, Default)]
pub struct Mailbox(Arc<Inner>);
#[derive(Default)]
struct Inner {
    queue: Mutex<VecDeque<Post>>,
    hwnd: AtomicIsize,
}

impl Mailbox {
    /// The window to wake. Until there is one, things just wait.
    pub fn attach(&self, hwnd: HWND) {
        self.0.hwnd.store(hwnd.0 as isize, Ordering::Release);
    }
    pub fn put(&self, post: Post) {
        self.0.queue.lock().unwrap().push_back(post);
        self.wake();
    }
    pub fn wake(&self) {
        let h = self.0.hwnd.load(Ordering::Acquire);
        if h != 0 {
            // SAFETY: plain values; posting to a window that is gone only fails.
            let _ = unsafe { PostMessageW(Some(HWND(h as *mut _)), WM_POST, WPARAM(0), LPARAM(0)) };
        }
    }
    pub fn take(&self) -> VecDeque<Post> {
        std::mem::take(&mut *self.0.queue.lock().unwrap())
    }
}
