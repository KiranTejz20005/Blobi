//! The whole shell, sandboxed, with a data folder of its own and this thread as the UI thread.
use blobi_shell::{Options, Shell, ShellEvent};
use serde_json::{json, Value};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE,
};

/// Runs the message loop until `rx` has something.
fn wait<T>(rx: &Receiver<T>, what: &str) -> T {
    let end = Instant::now() + Duration::from_secs(30);
    while Instant::now() < end {
        let mut msg = MSG::default();
        // SAFETY: `msg` is valid for writing, and the window procedures belong to this thread.
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if let Ok(v) = rx.recv_timeout(Duration::from_millis(5)) {
            return v;
        }
    }
    panic!("nothing came back for {what}");
}

struct Ui {
    shell: Shell,
    events: Receiver<ShellEvent>,
}

impl Ui {
    fn call(&self, window: &str, channel_name: &str, args: Value) -> Result<Value, String> {
        let (tx, rx) = channel();
        let Value::Array(args) = args else {
            panic!("arguments are a list")
        };
        let reply = Box::new(move |result| tx.send(result).unwrap());
        self.shell.invoke(window, channel_name, args, reply);
        wait(&rx, channel_name)
    }

    /// The next event `pick` accepts; others are dropped.
    fn event<T>(&self, what: &str, pick: impl Fn(ShellEvent) -> Option<T>) -> T {
        loop {
            if let Some(v) = pick(wait(&self.events, what)) {
                return v;
            }
        }
    }

    fn emitted(&self, name: &str) -> (Option<String>, Option<String>, Vec<Value>) {
        self.event(name, |e| match e {
            ShellEvent::Emit {
                window,
                except,
                channel,
                args,
            } if channel == name => Some((window, except, args)),
            _ => None,
        })
    }
}

#[test]
fn a_sandboxed_shell_answers_like_electron() {
    let dir = std::env::temp_dir().join(format!("blobi-shell-test-{}", uuid::Uuid::new_v4()));

    // The app's own folder is refused before anything is written.
    let real = Options {
        data_dir: blobi_core::paths::user_data_dir(),
        sandbox: true,
    };
    if real.data_dir.exists() {
        assert!(Shell::start(real, Arc::new(|_| {})).is_err());
    }

    let (tx, events) = channel();
    let options = Options {
        data_dir: dir.clone(),
        sandbox: true,
    };
    let shell = Shell::start(options, Arc::new(move |e| drop(tx.send(e)))).unwrap();
    let ui = Ui { shell, events };

    // The notches are known when start returns.
    let places = ui.event("Notches", |e| match e {
        ShellEvent::Notches(places) => Some(places),
        _ => None,
    });
    assert!(!places.is_empty());
    assert!(places
        .iter()
        .all(|p| p.work_area.width > 0 && p.scale >= 1.0 && p.zoom >= 1.0));
    let notch = places[0].window.clone();
    assert_eq!(notch, format!("notch-{}", places[0].id));
    let displays = ui.call(&notch, "display:get-all", json!([])).unwrap();
    let ids: Vec<_> = displays
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["id"].clone())
        .collect();
    assert!(ids.contains(&json!(places[0].id)), "{displays}");
    assert_eq!(
        displays
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| d["isPrimary"] == true)
            .count(),
        1
    );

    // Settings: everyone but the window that saved hears about it, and only when it changed.
    let settings = json!({ "accent": "blue", "hideInScreenshots": true });
    let set = json!(["settings", settings]);
    assert_eq!(
        ui.call("settings", "store:set", set.clone()),
        Ok(json!(true))
    );
    let (window, except, args) = ui.emitted("store:changed");
    assert_eq!((window, except.as_deref()), (None, Some("settings")));
    assert_eq!(args, vec![json!("settings"), settings]);
    ui.event("CaptureExcluded", |e| {
        matches!(e, ShellEvent::CaptureExcluded(true)).then_some(())
    });
    assert!(ui.shell.capture_excluded("companion-new"));
    assert_eq!(ui.call(&notch, "store:set", set), Ok(json!(true)));

    // Hidden, and still hidden after another window saves settings it loaded earlier.
    assert_eq!(
        ui.call(&notch, "notch:toggle-hidden", json!([])),
        Ok(json!(true))
    );
    let (window, _, args) = ui.emitted("notch:visibility");
    assert_eq!((window, args), (Some(notch.clone()), vec![json!(false)]));
    let stale = json!(["settings", { "accent": "red", "notchHidden": false }]);
    ui.call("settings", "store:set", stale).unwrap();
    // Had the unchanged save above been announced, that one would come first here.
    assert_eq!(ui.emitted("store:changed").2[1]["accent"], "red");
    let saved = ui.call(&notch, "store:get", json!(["settings"])).unwrap();
    assert_eq!(
        (&saved["accent"], &saved["notchHidden"]),
        (&json!("red"), &json!(true))
    );
    assert_eq!(
        ui.call(&notch, "notch:set-hidden", json!([false])),
        Ok(json!(false))
    );

    // A companion from opening to being closed by the user.
    let at = json!([{ "name": "Testy", "x": 120, "y": 130 }]);
    let id = ui.call(&notch, "companion:spawn", at).unwrap();
    let id = id.as_str().unwrap();
    let opened = ui.event("CompanionOpen", |e| match e {
        ShellEvent::CompanionOpen(v) => Some(v),
        _ => None,
    });
    assert_eq!(
        (&opened["id"], &opened["companion"]["name"]),
        (&json!(id), &json!("Testy"))
    );
    assert_eq!(
        (&opened["companion"]["x"], &opened["companion"]["y"]),
        (&json!(120), &json!(130))
    );
    assert_eq!(
        ui.call(&notch, "companion:is-desktop", json!([id])),
        Ok(json!(true))
    );
    ui.shell
        .companion_moved(id, opened["x"].as_i64().unwrap() as i32, 0);
    ui.shell.window_closed(&format!("companion-{id}"));
    assert_eq!(
        ui.call(&notch, "companion:is-desktop", json!([id])),
        Ok(json!(false))
    );
    let kept = ui.call(&notch, "companion:get", json!([id])).unwrap();
    assert_eq!((&kept["isDocked"], &kept["x"]), (&json!(true), &json!(120)));

    // Readings work.
    assert!(ui.call(&notch, "battery:get", json!([])).is_ok());
    assert!(ui.call(&notch, "agents:get", json!([])).unwrap()["sessions"].is_array());

    // What a sandbox leaves alone.
    let shortcuts = ui.call("settings", "shortcut:state", json!([])).unwrap();
    assert_eq!(shortcuts["label"], "Ctrl + Alt + Space");
    assert_eq!(shortcuts["active"], false);
    assert_eq!(
        ui.call("settings", "settings:start-on-boot", json!([true])),
        Ok(json!(false))
    );
    assert_eq!(
        ui.call("settings", "update:get", json!([])).unwrap()["status"],
        "dev"
    );
    assert_eq!(ui.call("settings", "ai:limits", json!([])), Ok(json!([])));
    assert_eq!(
        ui.call("settings", "phone:get-info", json!([])).unwrap()["enabled"],
        false
    );
    for (name, args) in [
        ("phone:toggle", json!([true])),
        ("phone:toggle-global-sharing", json!([true])),
        ("agents:connect", json!([])),
        ("runner:start", json!([{}])),
        ("no:such-channel", json!([])),
    ] {
        assert!(ui.call("settings", name, args).is_err(), "{name}");
    }

    // One shell per process.
    let again = Options {
        data_dir: dir.clone(),
        sandbox: true,
    };
    assert!(Shell::start(again, Arc::new(|_| {})).is_err());

    // Everything is on disk after shutting down.
    ui.shell.shutdown();
    let file = std::fs::read_to_string(dir.join("desknotch-store.json")).unwrap();
    let file: Value = serde_json::from_str(&file).unwrap();
    assert_eq!(file["settings"]["accent"], "red");
    assert_eq!(file["settings"]["notchHidden"], false);
    std::fs::remove_dir_all(&dir).unwrap();
}
