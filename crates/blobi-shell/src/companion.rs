//! The floating desktop companions (companionWindow.ts). Their data is in `companion_store`, with
//! positions in DIPs as Electron wrote them; events carry physical pixels.
use crate::companion_store::Companion;
use crate::core::Core;
use crate::display::{self, Display};
use crate::events::{ShellEvent, COMPANION_COMPACT};
use blobi_core::{arg, json, Args, Router, Value};
use serde::Serialize;
use std::sync::Arc;

const PREFIX: &str = "companion-";

fn label(id: &str) -> String {
    format!("{PREFIX}{id}")
}

fn is_open(core: &Core, id: &str) -> bool {
    core.open.lock().contains(&label(id))
}

fn to_value<T: Serialize>(v: T) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

fn broadcast(core: &Core, id: &str, updated: Option<Companion>) {
    let companion = to_value(updated.or_else(|| core.companions.get(id)));
    core.out.emit(
        None,
        "companion:updated",
        vec![json!({ "id": id, "companion": companion })],
    );
    core.out
        .emit(None, &format!("companion:updated:{id}"), vec![companion]);
}

/// Where a companion opens: `wanted` when that is on a display (or just above or left of one), else
/// near the bottom-right corner of the primary work area.
fn place(displays: &[Display], wanted: (f64, f64)) -> (f64, f64) {
    let (x, y) = wanted;
    let on = |d: &Display| {
        let b = d.dip;
        x >= b.x - 50.0 && x <= b.x + b.width && y >= b.y - 50.0 && y <= b.y + b.height
    };
    if displays.is_empty() || displays.iter().any(on) {
        return wanted;
    }
    let work = displays
        .iter()
        .find(|d| d.primary)
        .unwrap_or(&displays[0])
        .dip_work;
    ((work.width - 200.0).round(), (work.height - 220.0).round())
}

fn open(core: &Core, id: &str, target: Option<(f64, f64)>) {
    let target = target.map(|(x, y)| (x.round(), y.round()));
    let window = label(id);
    let was_open = !core.open.lock().insert(window.clone());
    let stored = core.companions.get(id).or_else(|| {
        // Electron: an unknown id opens all the same, under a new companion of that name.
        (id != "primary").then(|| {
            core.companions
                .create(Some(id.to_string()), None, None, None, None)
        })
    });
    let at = target
        .or(stored.as_ref().map(|c| (c.x, c.y)))
        .unwrap_or((200.0, 200.0));
    let displays = core.displays.lock().clone();
    let (x, y) = if was_open { at } else { place(&displays, at) };
    if !was_open || target.is_some() {
        core.companions.update_position(id, x, y);
    }
    core.companions.set_docked(id, false);

    let (px, py, scale) = display::to_pixels(&displays, x, y);
    let size = |v: f64| (v * scale).round() as i32;
    core.out.send(ShellEvent::CompanionOpen(json!({
        "id": id,
        "window": window,
        "x": px,
        "y": py,
        "width": size(COMPANION_COMPACT.0),
        "height": size(COMPANION_COMPACT.1),
        "scale": scale,
        "companion": core.companions.get(id).or(stored),
    })));
}

/// The displays changed: every open companion goes where it belongs, on one there still is.
pub fn settle(core: &Core, displays: &[Display]) {
    let open: Vec<String> = core.open.lock().iter().cloned().collect();
    for id in open.iter().filter_map(|w| w.strip_prefix(PREFIX)) {
        let Some(c) = core.companions.get(id) else {
            continue;
        };
        let (x, y) = place(displays, (c.x, c.y));
        if (x, y) != (c.x, c.y) {
            core.companions.update_position(id, x, y);
        }
        let (x, y, _) = display::to_pixels(displays, x, y);
        core.out.push(ShellEvent::CompanionMove {
            id: id.into(),
            x,
            y,
        });
    }
    core.out.flush();
}

fn close(core: &Core, id: &str) {
    core.glass.lock().remove(&label(id));
    if core.open.lock().remove(&label(id)) {
        core.out.send(ShellEvent::CompanionClose(id.into()));
    }
    core.companions.set_docked(id, true);
    broadcast(core, id, None);
}

/// The UI closed a window by itself.
pub fn window_closed(core: &Core, window: &str) {
    core.glass.lock().remove(window);
    // Not open any more when the shell asked for it: then `close` has done the rest.
    if core.open.lock().remove(window) {
        if let Some(id) = window.strip_prefix(PREFIX) {
            core.companions.set_docked(id, true);
            broadcast(core, id, None);
        }
    }
}

/// The user dragged a companion to this physical position.
pub fn moved(core: &Core, id: &str, x: i32, y: i32) {
    let (x, y) = display::to_dips(&core.displays.lock(), x, y);
    core.companions.update_position(id, x, y);
}

fn id_at(a: &Args, i: usize) -> String {
    arg(a, i).unwrap_or_else(|| "primary".into())
}

fn text_at(a: &Args, i: usize) -> String {
    arg(a, i).unwrap_or_default()
}

pub fn register(r: &mut Router, core: &Arc<Core>) {
    /// Registers a handler that gets the core, the companion id in argument 0, and the arguments.
    macro_rules! on {
        ($channel:literal, |$core:ident, $id:ident, $a:ident| $body:expr) => {{
            let core = core.clone();
            r.handle_sync($channel, move |_caller, $a| {
                let ($core, $id) = (&core, &id_at(&$a, 0));
                Ok($body)
            });
        }};
    }

    on!("companion:is-desktop", |c, id, a| json!(is_open(c, id)));
    on!("companion:get-all", |c, _id, a| to_value(
        c.companions.all()
    ));
    on!("companion:get", |c, id, a| to_value(c.companions.get(id)));
    on!("companion:close", |c, id, a| {
        close(c, id);
        json!(true)
    });
    on!("companion:fly-home", |c, id, a| {
        close(c, id);
        c.out.emit(None, "companion:returned-home", vec![json!(id)]);
        json!(true)
    });
    on!("companion:delete", |c, id, a| {
        close(c, id);
        let deleted = c.companions.delete(id);
        c.out.emit(None, "companion:deleted", vec![json!(id)]);
        json!(deleted)
    });
    on!("companion:resize", |c, id, a| {
        if is_open(c, id) {
            let expanded = text_at(&a, 1) == "expanded";
            c.out.send(ShellEvent::CompanionResize {
                id: id.clone(),
                expanded,
            });
        }
        json!(true)
    });
    on!("companion:update-position", |c, id, a| {
        if let (Some(x), Some(y)) = (arg::<f64>(&a, 1), arg::<f64>(&a, 2)) {
            c.companions.update_position(id, x, y);
            if is_open(c, id) {
                let (x, y, _) = display::to_pixels(&c.displays.lock(), x.round(), y.round());
                c.out.push(ShellEvent::CompanionMove {
                    id: id.clone(),
                    x,
                    y,
                });
                c.out.flush();
            }
        }
        json!(true)
    });
    on!("companion:update-avatar", |c, id, a| {
        let updated = c.companions.update_avatar(id, text_at(&a, 1), arg(&a, 2));
        broadcast(c, id, updated.clone());
        to_value(updated)
    });

    /// Same, for one that changes the companion and tells every window.
    macro_rules! change {
        ($channel:literal, |$core:ident, $id:ident, $a:ident| $body:expr) => {
            on!($channel, |$core, $id, $a| {
                let result = to_value($body);
                broadcast($core, $id, None);
                result
            })
        };
    }
    change!("companion:add-task", |c, id, a| c.companions.add_task(
        id,
        &text_at(&a, 1),
        arg(&a, 2)
    ));
    change!("companion:toggle-task", |c, id, a| c
        .companions
        .toggle_task(id, &text_at(&a, 1)));
    change!("companion:delete-task", |c, id, a| c
        .companions
        .delete_task(id, &text_at(&a, 1)));
    change!("companion:add-comment", |c, id, a| {
        c.companions
            .add_comment(id, &text_at(&a, 1), arg(&a, 2).unwrap_or(false))
    });
    change!("companion:delete-comment", |c, id, a| {
        c.companions.delete_comment(id, &text_at(&a, 1))
    });
    change!("companion:pin-comment", |c, id, a| {
        c.companions
            .pin_comment(id, arg::<String>(&a, 1).as_deref())
    });

    // The two that do not start with the id.
    let c = core.clone();
    r.handle_sync("companion:spawn", move |_c, a| {
        let p = a.first().cloned().unwrap_or(Value::Null);
        let text = |k: &str| p.get(k).and_then(Value::as_str).map(str::to_string);
        let (x, y) = (
            p.get("x").and_then(Value::as_f64),
            p.get("y").and_then(Value::as_f64),
        );
        let id = match text("id").filter(|s| !s.is_empty()) {
            Some(id) => id,
            None => {
                c.companions
                    .create(text("name"), text("avatar"), None, x, y)
                    .id
            }
        };
        open(&c, &id, x.zip(y));
        Ok(json!(id))
    });
    // Argument 0 was the development server's port.
    let c = core.clone();
    r.handle_sync("companion:toggle-desktop", move |_c, a| {
        let id = id_at(&a, 1);
        let opened = !is_open(&c, &id);
        if opened {
            open(&c, &id, None);
        } else {
            close(&c, &id);
        }
        Ok(json!(opened))
    });
    let c = core.clone();
    r.handle_sync("companion:set-ignore-mouse-events", move |caller, a| {
        let ignore = arg(&a, 0).unwrap_or(false);
        c.out.send(ShellEvent::IgnoreMouse {
            window: caller.window,
            ignore,
        });
        Ok(Value::Null)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::Dip;
    use crate::events::RectPx;

    fn display(x: f64, primary: bool) -> Display {
        let dip = Dip {
            x,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        };
        Display {
            id: x.to_string(),
            electron_id: None,
            name: None,
            bounds: RectPx::default(),
            work: RectPx::default(),
            scale: 1.0,
            primary,
            dip,
            dip_work: Dip {
                height: 1040.0,
                ..dip
            },
        }
    }

    #[test]
    fn a_position_off_every_display_falls_back_to_the_primary_corner() {
        let d = [display(0.0, true), display(1920.0, false)];
        for kept in [(100.0, 100.0), (-50.0, -50.0), (2500.0, 500.0)] {
            assert_eq!(place(&d, kept), kept);
        }
        for lost in [(-51.0, 0.0), (4000.0, 0.0), (0.0, 1100.0)] {
            assert_eq!(place(&d, lost), (1720.0, 820.0));
        }
        // No display known (a locked session): leave it where it was.
        assert_eq!(place(&[], (9000.0, 0.0)), (9000.0, 0.0));
    }
}
