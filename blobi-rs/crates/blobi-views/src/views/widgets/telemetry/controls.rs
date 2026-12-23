//! Bars that read or change something in Windows: network speed, volume, brightness, quick toggles.
use super::WidgetData;
use crate::data::{poll, read};
use crate::kit::*;
use blobi_ui::ui::*;
use serde::Deserialize;
use serde_json::json;

#[derive(Clone, Copy, Deserialize)]
struct Speed {
    /// Bytes a second.
    down: f64,
    up: f64,
}

/// Bytes a second as a short figure: 1.2 MB/s.
fn rate(bytes: f64) -> String {
    if bytes >= 1e6 {
        format!("{} MB/s", js::fixed(bytes / 1e6, if bytes >= 1e7 { 0 } else { 1 }))
    } else if bytes >= 1e3 {
        format!("{} KB/s", js::round(bytes / 1e3))
    } else {
        format!("{} B/s", js::round(bytes))
    }
}

/// Download and upload speed. A failed read answers nothing, just as one that is not ready does.
pub fn network(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("NetworkBar");
    let now = poll::<Speed>(cx, "network:get", Some(2.0)).get();
    // The original asks for a tinted circle behind the arrow, but in a way CSS does not understand,
    // so it has none.
    let cell = |arrow: &str, label: &str, bytes: Option<f64>, color: &str| {
        div("flex min-w-0 flex-1 items-center gap-2").child(span("grid h-[28px] w-[28px] shrink-0 place-items-center rounded-full").css(format!("color:{color}")).child(icon_stroke(arrow, 14.0, 2.6))).child(
            div("min-w-0")
                .child(div("text-[10.5px] leading-none text-white/50").child(label))
                .child(div("mt-1 truncate text-[14px] font-semibold leading-none tabular-nums text-white").child(bytes.map_or("Loading…".into(), rate))),
        )
    };
    bar(cx, div("flex h-full items-center gap-3 px-1").child(cell("ArrowDown", "Download", now.map(|n| n.down), "var(--color-ios-blue)")).child(cell("ArrowUp", "Upload", now.map(|n| n.up), "var(--color-ios-green)")))
}

fn figure(level: Option<f64>) -> Node {
    span("w-[34px] shrink-0 text-right text-[13px] font-semibold tabular-nums text-white/80").child(level.map_or("–".into(), |l| format!("{}%", js::round(l * 100.0))))
}

#[derive(Clone, Copy, Deserialize)]
struct Volume {
    /// 0 to 1.
    level: f64,
    muted: bool,
}

/// The speakers' volume and mute. The slider moves as you drag and is written when you let go.
pub fn volume(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("VolumeBar");
    let volume = poll::<Volume>(cx, "volume:get", None);
    let drag = cx.state(|| None::<f64>);
    let now = volume.get();
    let muted = now.is_some_and(|v| v.muted);
    let level = drag.get().or(now.map(|v| v.level)).unwrap_or(0.0);
    let glyph = if muted || level == 0.0 {
        "VolumeX"
    } else if level < 0.5 {
        "Volume1"
    } else {
        "Volume2"
    };
    let toggle = {
        let (volume, app) = (volume.clone(), cx.app());
        move || {
            let volume = volume.clone();
            app.ask("volume:mute", vec![json!(!muted)], move |v| {
                if let Some(v) = read(&v) {
                    volume.put(Some(v));
                }
            });
        }
    };
    let change = {
        let drag = drag.clone();
        move |v| drag.set(Some(v))
    };
    let commit = {
        let app = cx.app();
        move |v: f64| {
            let (volume, drag) = (volume.clone(), drag.clone());
            app.ask("volume:set", vec![json!(v)], move |v| {
                if let Some(v) = read(&v) {
                    volume.put(Some(v));
                }
                drag.set(None);
            });
        }
    };
    bar(
        cx,
        div("flex h-full items-center gap-2.5 pl-1")
            .stop_clicks()
            .child(round(Round::new(if muted { "Unmute" } else { "Mute" }).size(28.0).tone(Tone::Dark).disabled(now.is_none()), toggle, icon_stroke(glyph, 14.0, 2.2)))
            .child(slider(cx, Slider::new("Volume", level).disabled(now.is_none()), change, commit))
            .child(figure(now.map(|_| level))),
    )
}

/// The panel's brightness, where Windows exposes it (laptop screens). Written when you let go.
pub fn brightness(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("BrightnessBar");
    // None until it answers; then None within for a screen that cannot be dimmed.
    let level = cx.state(|| None::<Option<f64>>);
    let drag = cx.state(|| None::<f64>);
    cx.effect((), {
        let (level, app) = (level.clone(), cx.app());
        move || app.ask("brightness:get", Vec::new(), move |v| level.set(Some(v.as_f64())))
    });
    let known = level.get();
    let row = div("flex h-full items-center gap-2.5 pl-1").stop_clicks().child(icon_stroke("Sun", 16.0, 2.0).class("shrink-0 text-white/60"));
    if known == Some(None) {
        return bar(cx, row.child(span("text-[12px] text-white/55").child("This screen can’t be dimmed from Windows.")));
    }
    let known = known.flatten();
    let shown = drag.get().or(known).unwrap_or(0.0);
    let change = {
        let drag = drag.clone();
        move |v| drag.set(Some(v))
    };
    // The original writes the value of the drag before this one, so its first arrow key did nothing.
    let commit = {
        let app = cx.app();
        move |v: f64| {
            let level = level.clone();
            app.ask("brightness:set", vec![json!(v)], move |v| {
                if let Some(v) = v.as_f64() {
                    level.set(Some(Some(v)));
                }
            });
            drag.set(None);
        }
    };
    bar(cx, row.child(slider(cx, Slider::new("Brightness", shown).disabled(known.is_none()).icon(icon_stroke("Sun", 12.0, 2.4)), change, commit)).child(figure(known.map(|_| shown))))
}

/// Connections that light up when on. Windows has no switch for them, so a press opens the right
/// settings page.
pub fn toggles(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("TogglesBar");
    let wifi = d.wifi.as_ref().map_or("Wi-Fi settings".into(), |w| format!("Wi-Fi: {}", w.name));
    let bluetooth = if d.bluetooth.is_empty() { "Bluetooth settings".into() } else { format!("Bluetooth: {} connected", d.bluetooth.len()) };
    let items = [
        ("wifi", wifi, "#0A84FF", d.wifi.is_some(), icon_stroke("Wifi", 17.0, 2.2)),
        ("bluetooth", bluetooth, "#0A84FF", !d.bluetooth.is_empty(), icon_stroke("Bluetooth", 17.0, 2.2)),
        ("focus", "Focus settings".into(), "#FF9500", true, icon_stroke("Moon", 16.0, 2.2).attr("fill", "currentColor")),
        ("snip", "Screenshot".into(), "#34C759", true, icon_stroke("Crop", 16.0, 2.2)),
        ("lock", "Lock PC".into(), "#8E8E93", false, icon_stroke("Lock", 16.0, 2.2)),
    ];
    bar(
        cx,
        div("flex h-full items-center justify-around").children(items.map(|(id, label, color, on, glyph)| {
            let app = cx.app();
            button("grid h-[40px] w-[40px] place-items-center rounded-full transition-[background-color,border-color,box-shadow,color,transform] duration-150 ease-out")
                .class(if on { "text-white border border-white/20 shadow-[0_2px_10px_rgba(0,0,0,0.35)]" } else { "bg-white/[0.08] hover:bg-white/[0.14] text-white/55 hover:text-white border border-white/[0.06]" })
                .css(if on { format!("background-color:{color}") } else { String::new() })
                .key(id)
                .label(label.clone())
                .title(label)
                .while_tap(pose().scale(0.96))
                .transition(press())
                .on_click(move |ev| {
                    ev.stop();
                    control(&app, id);
                })
                .child(glyph)
        })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use blobi_ui::gfx::Gfx;
    use serde_json::Value;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// Answers the reads, and keeps what it is asked to change.
    #[derive(Default)]
    struct Pc {
        answers: RefCell<Vec<(u64, Value)>>,
        asked: RefCell<Vec<String>>,
    }
    impl Bridge for Pc {
        fn invoke(&self, channel: &str, args: Vec<Value>, ticket: u64) {
            let answer = match channel {
                "volume:get" | "volume:mute" => json!({ "level": 0.4, "muted": args.first() == Some(&json!(true)) }),
                "volume:set" => json!({ "level": args[0], "muted": false }),
                "brightness:get" => json!(0.5),
                "brightness:set" => args[0].clone(),
                _ => Value::Null,
            };
            if !args.is_empty() && !channel.starts_with("store:") {
                self.asked.borrow_mut().push(format!("{channel} {}", args[0]));
            }
            self.answers.borrow_mut().push((ticket, answer));
        }
        fn send(&self, _: &str, _: Value) {}
    }

    /// One widget, what it is asked to do, and then what it has asked of Windows and what it says.
    fn used(widget: &'static str, act: impl Fn(&mut Page)) -> (Vec<String>, String) {
        let pc = Rc::new(Pc::default());
        let mut p = Page::new(Gfx::new().unwrap(), pc.clone(), Rc::new(SystemClock), move |cx| crate::views::widgets::alone(cx, widget, None));
        p.resize(282.0, 62.0);
        let mut now = 0.0;
        let mut settle = |p: &mut Page| {
            for _ in 0..30 {
                for (ticket, answer) in pc.answers.take() {
                    p.reply(ticket, answer);
                }
                now += 0.1;
                p.step(now);
            }
        };
        settle(&mut p);
        act(&mut p);
        settle(&mut p);
        (pc.asked.take(), p.lines().into_iter().map(|l| l.0).collect())
    }

    #[test]
    fn the_bars_change_what_they_show() {
        // The slider is so many tabs along.
        let louder = |tabs: usize| {
            move |p: &mut Page| {
                for key in vec!["Tab"; tabs].into_iter().chain(["ArrowRight"]) {
                    p.key(key, false, Mods::default());
                }
            }
        };
        assert_eq!(used("volume", louder(2)), (vec!["volume:set 0.45".into()], "45%".into()));
        assert_eq!(used("brightness", louder(1)), (vec!["brightness:set 0.55".into()], "55%".into()));
        assert_eq!(used("volume", |p| assert!(p.press("Mute"))).0, ["volume:mute true"]);
        assert_eq!(used("toggles", |p| assert!(p.press("Lock PC"))).0, [r#"system:control "lock""#]);
    }

    #[test]
    fn speeds_are_short() {
        assert_eq!([5_400_000.0, 12_600_000.0, 820_000.0, 12.4].map(rate), ["5.4 MB/s", "13 MB/s", "820 KB/s", "12 B/s"]);
    }
}
