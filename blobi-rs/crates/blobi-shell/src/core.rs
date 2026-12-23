//! The state every module shares, and its `Host` side towards the service crates.
use crate::companion_store::CompanionStore;
use crate::display::Display;
use crate::events::{NotchPlace, Outbox, ShellEvent, Sink};
use crate::notch::{Change, NotchState};
use crate::window;
use blobi_core::{Host, Store, Value};
use parking_lot::Mutex;
use serde_json::{json, Map};
use std::collections::{BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64};
use std::sync::Arc;

pub type UiTask = Box<dyn FnOnce(&Arc<Core>) + Send>;

pub struct Core {
    pub sandbox: bool,
    /// A build that is not installed: no autostart entry, no updates.
    pub dev: bool,
    /// The Microsoft Store build: Windows handles autostart and updates.
    pub store_build: bool,
    pub data_dir: PathBuf,
    pub store: Arc<Store>,
    pub companions: CompanionStore,
    pub out: Outbox,
    pub notch: Mutex<NotchState>,
    pub displays: Mutex<Vec<Display>>,
    pub places: Mutex<Vec<NotchPlace>>,
    /// Labels of the open Settings and companion windows.
    pub open: Mutex<BTreeSet<String>>,
    /// Windows whose Glass backdrop is on.
    pub glass: Mutex<BTreeSet<String>>,
    /// Last `CaptureExcluded` sent.
    pub capture: Mutex<Option<bool>>,
    /// `startOnBoot` as last applied.
    pub start_on_boot: Mutex<Option<bool>>,
    /// Windows' text scale and the last zoom sent, as f64 bits (0 = none sent).
    pub text_scale: AtomicU64,
    pub zoom: AtomicU64,
    /// Which shortcuts are registered: notch, hide.
    pub hotkeys: [AtomicBool; 2],
    /// The hidden window, 0 before it exists and after shutdown.
    pub hwnd: AtomicIsize,
    pub tasks: Mutex<VecDeque<UiTask>>,
}

impl Core {
    pub fn new(
        data_dir: PathBuf,
        sandbox: bool,
        dev: bool,
        store_build: bool,
        store: Arc<Store>,
        sink: Sink,
    ) -> Self {
        let settings = store
            .get("settings")
            .as_object()
            .cloned()
            .unwrap_or_default();
        let hidden = settings.get("notchHidden") == Some(&Value::Bool(true));
        Self {
            sandbox,
            dev,
            store_build,
            companions: CompanionStore::new(data_dir.clone()),
            data_dir,
            store,
            out: Outbox::new(sink),
            notch: Mutex::new(NotchState::new(
                hidden,
                crate::foreground::opts_from(&settings),
            )),
            displays: Mutex::default(),
            places: Mutex::default(),
            open: Mutex::default(),
            glass: Mutex::default(),
            capture: Mutex::default(),
            start_on_boot: Mutex::default(),
            text_scale: AtomicU64::new(1f64.to_bits()),
            zoom: AtomicU64::new(0),
            hotkeys: Default::default(),
            hwnd: AtomicIsize::new(0),
            tasks: Mutex::default(),
        }
    }

    pub fn settings(&self) -> Map<String, Value> {
        self.store
            .get("settings")
            .as_object()
            .cloned()
            .unwrap_or_default()
    }

    /// Runs `f` on the UI thread, at its next message. Dropped when the shell is shutting down.
    pub fn on_ui(&self, f: impl FnOnce(&Arc<Core>) + Send + 'static) {
        self.tasks.lock().push_back(Box::new(f));
        window::wake(self);
    }

    /// Changes the notch state and tells the windows what that changed for them.
    pub fn with_notch<R>(&self, f: impl FnOnce(&mut NotchState) -> (R, Vec<Change>)) -> R {
        let result = {
            let mut state = self.notch.lock();
            let (result, changes) = f(&mut state);
            for change in changes {
                self.out.push(match change {
                    Change::Visible(id, visible) => ShellEvent::NotchVisible { id, visible },
                    Change::Tucked(id, on) => to_notch(&id, "notch:tucked", on),
                });
            }
            result
        };
        self.out.flush();
        result
    }

    /// `(display id, label)` of every notch.
    pub fn notches(&self) -> Vec<(String, String)> {
        self.places
            .lock()
            .iter()
            .map(|p| (p.id.clone(), p.window.clone()))
            .collect()
    }

    pub fn emit_to_notches(&self, channel: &str, args: Vec<Value>) {
        for (_, label) in self.notches() {
            self.out.emit(Some(&label), channel, args.clone());
        }
    }
}

fn to_notch(id: &str, channel: &str, on: bool) -> ShellEvent {
    ShellEvent::Emit {
        window: Some(notch_label(id)),
        except: None,
        channel: channel.into(),
        args: vec![json!(on)],
    }
}

pub fn notch_label(display_id: &str) -> String {
    format!("notch-{display_id}")
}

pub struct ShellHost(pub Arc<Core>);

impl Host for ShellHost {
    fn emit_all(&self, channel: &str, args: Vec<Value>) {
        self.0.out.emit(None, channel, args);
    }

    fn emit_to(&self, window: &str, channel: &str, args: Vec<Value>) {
        if channel == "flow:toggle" {
            // blobi-win knows no display geometry and picks the first notch; Electron toggled the
            // one on the display under the cursor.
            let at_cursor = crate::hotkeys::notch_at_cursor(&self.0).map(|(_, label)| label);
            return self
                .0
                .out
                .emit(Some(at_cursor.as_deref().unwrap_or(window)), channel, args);
        }
        self.0.out.emit(Some(window), channel, args);
    }

    fn emit_except(&self, window: &str, channel: &str, args: Vec<Value>) {
        self.0.out.send(ShellEvent::Emit {
            window: None,
            except: Some(window.into()),
            channel: channel.into(),
            args,
        });
    }

    fn windows(&self) -> Vec<String> {
        let mut labels: Vec<String> = self.0.notches().into_iter().map(|(_, l)| l).collect();
        labels.extend(self.0.open.lock().iter().cloned());
        labels
    }

    fn user_data_dir(&self) -> PathBuf {
        self.0.data_dir.clone()
    }
}
