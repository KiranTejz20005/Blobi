//! What the shell tells the UI, and the queue that keeps it in order.
use parking_lot::Mutex;
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::Arc;

/// Height of a notch strip in DIPs: tall enough for the tallest view and its dock at the largest
/// text size (`STRIP_HEIGHT` in main.ts).
pub const STRIP_HEIGHT: f64 = 640.0;
/// Companion window sizes in DIPs.
pub const COMPANION_COMPACT: (f64, f64) = (170.0, 190.0);
pub const COMPANION_EXPANDED: (f64, f64) = (340.0, 500.0);

/// A rectangle in physical pixels of the virtual screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RectPx {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl RectPx {
    pub fn right(&self) -> i32 {
        self.x + self.width
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.height
    }
}

/// One notch strip: the top of `work_area`, `STRIP_HEIGHT * scale` pixels high.
#[derive(Clone, Debug, PartialEq)]
pub struct NotchPlace {
    /// Display id, as in `display:get-all` and `settings.selectedDisplayId`.
    pub id: String,
    /// `notch-<id>`: pass it as `window` to `Shell::invoke` / `Shell::send`.
    pub window: String,
    /// The display without the taskbar.
    pub work_area: RectPx,
    /// The whole display.
    pub bounds: RectPx,
    /// Physical pixels per DIP.
    pub scale: f64,
    pub primary: bool,
    /// Text-size zoom for this display: a narrow one scales less, so the views still fit.
    pub zoom: f64,
}

#[derive(Clone, Debug)]
pub enum ShellEvent {
    /// `webContents.send`. `window` None = every window, except `except` when that is set.
    Emit {
        window: Option<String>,
        except: Option<String>,
        channel: String,
        args: Vec<Value>,
    },
    /// The notch strips to show, one per chosen display. Replaces the previous list.
    Notches(Vec<NotchPlace>),
    /// Show or hide the notch on this display. Sent for every new notch right after `Notches`, then
    /// on every change. Show it without activating it.
    NotchVisible {
        id: String,
        visible: bool,
    },
    /// The text-size zoom that fits every display shown. `NotchPlace::zoom` has it per display.
    Zoom(f64),
    /// "Hide in screenshots" changed: applies to every window.
    CaptureExcluded(bool),
    /// Final state for one window, after `glass:protect` turned Glass on or off there.
    WindowCaptureExcluded {
        window: String,
        excluded: bool,
    },
    /// Open Settings, or bring it to the front.
    OpenSettings {
        section: Option<String>,
    },
    CloseSettings,
    /// Open a companion, or move, show and focus it when it is open already:
    /// `{ id, window, x, y, width, height, scale, companion }`. x/y/width/height are physical
    /// pixels; `companion` is the stored item, whose x/y are DIPs.
    CompanionOpen(Value),
    /// Close this companion's window (id, not window label).
    CompanionClose(String),
    /// Resize to `COMPANION_EXPANDED` or `COMPANION_COMPACT`, keeping the top-left corner.
    CompanionResize {
        id: String,
        expanded: bool,
    },
    /// `companion:update-position`: move it there (physical pixels).
    CompanionMove {
        id: String,
        x: i32,
        y: i32,
    },
    /// `companion:set-ignore-mouse-events`: whether clicks pass through the whole window.
    IgnoreMouse {
        window: String,
        ignore: bool,
    },
    /// Take the keyboard focus, or hand it back to the window below.
    TakeFocus {
        window: String,
        focus: bool,
    },
    /// The user (or an update about to install) asked Blobi to end: leave the message loop and
    /// call `Shell::shutdown`.
    Quit,
}

pub type Sink = Arc<dyn Fn(ShellEvent) + Send + Sync>;

/// Delivers events in the order they were pushed, one at a time, with no lock held while the sink
/// runs. Push while holding the lock of the state the event describes, then `flush` after
/// releasing it: two threads changing the same state can then never deliver in the wrong order.
pub struct Outbox {
    sink: Sink,
    queue: Mutex<(VecDeque<ShellEvent>, bool)>,
}

impl Outbox {
    pub fn new(sink: Sink) -> Self {
        Self {
            sink,
            queue: Mutex::new((VecDeque::new(), false)),
        }
    }

    pub fn push(&self, event: ShellEvent) {
        self.queue.lock().0.push_back(event);
    }

    pub fn flush(&self) {
        {
            let mut q = self.queue.lock();
            if q.1 {
                // Another call is delivering (or the sink called back in): it takes ours too.
                return;
            }
            q.1 = true;
        }
        loop {
            let next = {
                let mut q = self.queue.lock();
                let next = q.0.pop_front();
                if next.is_none() {
                    q.1 = false;
                }
                next
            };
            match next {
                Some(event) => (self.sink)(event),
                None => return,
            }
        }
    }

    pub fn send(&self, event: ShellEvent) {
        self.push(event);
        self.flush();
    }

    pub fn emit(&self, window: Option<&str>, channel: &str, args: Vec<Value>) {
        self.send(ShellEvent::Emit {
            window: window.map(str::to_string),
            except: None,
            channel: channel.to_string(),
            args,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;

    #[test]
    fn a_sink_that_sends_again_neither_deadlocks_nor_reorders() {
        static BOX: OnceLock<Outbox> = OnceLock::new();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        let outbox = BOX.get_or_init(|| {
            Outbox::new(Arc::new(move |e| {
                let ShellEvent::Zoom(z) = e else { return };
                log.lock().push(z);
                if z == 1.0 {
                    BOX.get().unwrap().send(ShellEvent::Zoom(3.0));
                }
            }))
        });
        outbox.push(ShellEvent::Zoom(1.0));
        outbox.push(ShellEvent::Zoom(2.0));
        outbox.flush();
        assert_eq!(*seen.lock(), vec![1.0, 2.0, 3.0]);
    }
}
