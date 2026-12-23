//! Which view each window shows, and the buttons Windows would have drawn on Settings.
use crate::win::Kind;
use blobi_ui::ui::*;
use blobi_views::views;
use serde_json::Value;

/// Asked of the window itself, never of the shell.
pub const MINIMIZE: &str = "window:minimize";
pub const MAXIMIZE: &str = "window:maximize";
pub const CLOSE: &str = "window:close";
/// Sent to the page when it is maximised or no longer is.
pub const MAXIMIZED: &str = "window:maximized";

/// `titleBarOverlay`: 38 pixels high, `#0c0c0e` with symbols in `#e5e5ea`.
const HIGH: f32 = 38.0;
const WIDE: f32 = 46.0;

pub fn view(kind: &Kind) -> Box<dyn Fn(&Cx) -> Node> {
    match kind {
        Kind::Notch(_) => Box::new(views::notch::page),
        Kind::Settings => Box::new(|cx| div("relative w-full h-full").child(views::settings::page(cx)).child(caption(cx))),
        Kind::Companion(id) => {
            let id = id.clone();
            Box::new(move |cx| views::companion::desktop(cx, &id))
        }
    }
}

/// The three buttons as Electron draws them over a page.
fn caption(cx: &Cx) -> Node {
    let cx = &cx.scope("caption");
    let full = cx.state(|| false);
    cx.on(MAXIMIZED, {
        let full = full.clone();
        move |v| full.set(v[0] == true)
    });
    let line = |d: &str| svg("").view(0.0, 0.0, 10.0, 10.0).size(10.0, 10.0).child(shape::path().attr("d", d).attr("fill", "none").attr("stroke", "currentColor").attr("stroke-width", "1"));
    let button = |key: &'static str, label: &'static str, channel: &'static str, d: &str| {
        let cx = &cx.scope(key);
        let (over, app) = (cx.state(|| false), cx.app());
        let close = key == "close";
        let on = over.get();
        let back = match (on, close) {
            (false, _) => "#0c0c0e",
            (true, true) => "#e81123",
            (true, false) => "#242426",
        };
        let ink = if on && close { "#ffffff" } else { "#e5e5ea" };
        div("flex items-center justify-center")
            .css(format!("width:{WIDE}px;height:{HIGH}px;background:{back};color:{ink}"))
            .label(label)
            .on_enter({
                let over = over.clone();
                move |_| over.set(true)
            })
            .on_leave(move |_| over.set(false))
            .on_click(move |_| app.send(channel, Value::Null))
            .child(line(d))
    };
    let square = if full.get() { "M0.5 2.5 H7.5 V9.5 H0.5 Z M2.5 2.5 V0.5 H9.5 V7.5 H7.5" } else { "M0.5 0.5 H9.5 V9.5 H0.5 Z" };
    div("absolute top-0 right-0 flex").child(button("minimize", "Minimize", MINIMIZE, "M0 5.5 H10")).child(button("maximize", if full.get() { "Restore" } else { "Maximize" }, MAXIMIZE, square)).child(button(
        "close",
        "Close",
        CLOSE,
        "M0 0 L10 10 M10 0 L0 10",
    ))
}
