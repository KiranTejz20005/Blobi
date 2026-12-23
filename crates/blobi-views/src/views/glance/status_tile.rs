//! What is happening right now, and how hard the machine is working (`StatusTile.tsx`).
use crate::data::system::{usage, Battery, Privacy};
use crate::kit::js::{num, round as whole};
use crate::kit::*;
use blobi_ui::ui::*;
use std::f32::consts::TAU;

pub const STATUS_WIDTH: f32 = 186.0;

/// The card's two faces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatusPage {
    #[default]
    Now,
    Usage,
}

const MIC: &str = "#FF9500";
const CAMERA: &str = "#34C759";
const LOW: &str = "#FF453A";
const LOW_LEVEL: f64 = 0.2;
/// Charging is the system green; a battery that is simply fine stays white.
const CHARGING: &str = "#30D158";
const PLAIN: &str = "rgba(255, 255, 255, 0.85)";

fn lively() -> Trans {
    spring(420.0, 32.0)
}

/// Whether there is anything to say about right now: the microphone, the camera or a battery.
pub fn has_right_now(privacy: &Privacy, battery: &Battery) -> bool {
    !privacy.mic_apps.is_empty() || !privacy.camera_apps.is_empty() || battery.supported
}

fn row(cx: &Cx, key: &'static str, glyph: &str, color: &str, name: &str, note: &'static str) -> Node {
    div("flex h-[28px] min-w-0 items-center gap-2 px-0.5")
        .key(key)
        .layout()
        .initial(pose().opacity(0).scale(0.95).y(4))
        .animate(pose().opacity(1).scale(1).y(0))
        .exit(pose().opacity(0).scale(0.9).x(8))
        .transition(lively())
        .child(span("grid h-[22px] w-[22px] shrink-0 place-items-center transition-transform").css(format!("color:{color}")).child(icon_stroke(glyph, 15.0, 2.2)))
        .child(scrolling_text(&cx.scope(key), name, "min-w-0 flex-1 text-[12px] font-medium leading-none text-white/90", 28.0, 2.0))
        .child(span("shrink-0 text-[11px] text-white/50").child(note))
}

/// The microphone, the camera and the battery.
fn now_page(cx: &Cx, privacy: &Privacy, battery: &Battery) -> Node {
    let cx = &cx.scope("NowPage");
    let low = !battery.charging && battery.level <= LOW_LEVEL;
    let (glyph, color, note) = match (battery.charging, low) {
        (true, _) => ("BatteryCharging", CHARGING, "Charging"),
        (_, true) => ("BatteryLow", LOW, "Low"),
        _ => (if battery.level < 0.6 { "BatteryMedium" } else { "BatteryFull" }, PLAIN, "Battery"),
    };
    div("flex flex-col gap-1.5 pt-0.5").child(
        presence(Leave::Sync)
            .skip_first()
            .child((!privacy.mic_apps.is_empty()).then(|| row(cx, "mic", "Mic", MIC, &privacy.mic_apps.join(", "), "Mic")))
            .child((!privacy.camera_apps.is_empty()).then(|| row(cx, "camera", "Camera", CAMERA, &privacy.camera_apps.join(", "), "Camera")))
            .child(battery.supported.then(|| row(cx, "battery", glyph, color, &format!("{}%", num(whole(battery.level * 100.0))), note))),
    )
}

const RINGS: f32 = 64.0;
const STROKE: f32 = 5.0;

/// The processor, the graphics and the memory: concentric rings in system colours, outermost first.
fn usage_page(cx: &Cx) -> Node {
    let cx = &cx.scope("UsagePage");
    let usage = usage(cx, true);
    let u = usage.as_ref();
    let readings = [("CPU", "#3B82F6", u.map(|u| u.cpu)), ("GPU", "#22C55E", u.and_then(|u| u.gpu).map(|g| g / 100.0)), ("Memory", "#F97316", u.map(|u| u.memory))];
    let ring = |index: usize, share: Option<f64>, color: &str| {
        let r = RINGS / 2.0 - STROKE / 2.0 - index as f32 * (STROKE + 2.5);
        let length = TAU * r;
        let circle = || shape::circle().attr("cx", RINGS / 2.0).attr("cy", RINGS / 2.0).attr("r", r).attr("fill", "none").attr("stroke-width", STROKE);
        group().key(index).child(circle().attr("stroke", "rgba(255,255,255,0.06)")).child(
            circle()
                .attr("stroke", color)
                .attr("stroke-linecap", "round")
                .attr("stroke-dasharray", length)
                .no_initial()
                .animate(pose().dash_offset(length * (1.0 - share.unwrap_or(0.0).clamp(0.0, 1.0) as f32)).opacity(if share.is_none() { 0.3 } else { 1.0 }))
                .transition(lively()),
        )
    };
    div("flex h-full items-center gap-2.5 px-0.5 pt-0.5")
        .child(
            div("relative grid place-items-center shrink-0")
                .child(svg("-rotate-90").view(0.0, 0.0, RINGS, RINGS).size(RINGS, RINGS).children(readings.iter().enumerate().map(|(i, (_, color, share))| ring(i, *share, color)))),
        )
        .child(div("flex min-w-0 flex-1 flex-col gap-[6px]").children(readings.iter().map(|(label, color, share)| {
            div("flex items-center gap-1.5")
                .key(*label)
                .child(span("h-[6px] w-[6px] shrink-0 rounded-full").css(format!("background:{color}")))
                .child(span("min-w-0 flex-1 truncate text-[11px] font-medium leading-none text-white/55").child(*label))
                .child(
                    span("shrink-0 text-[11px] font-semibold tabular-nums leading-none")
                        .css(format!("color:{}", if share.is_none() { "rgba(255,255,255,0.3)" } else { color }))
                        .child(share.map_or("—".into(), |s| format!("{}%", num(whole(s * 100.0))))),
                )
        })))
}

pub fn status_tile(cx: &Cx, privacy: &Privacy, battery: &Battery, page: StatusPage, on_page: impl Fn(StatusPage) + Clone + 'static) -> Node {
    let cx = &cx.scope("StatusTile");
    let some = has_right_now(privacy, battery);
    // With nothing going on there is only the other face.
    let face = if some { page } else { StatusPage::Usage };
    let dir = if face == StatusPage::Usage { 1.0 } else { -1.0 };
    let tab = |of: StatusPage, name: &'static str| {
        let (on, go) = (face == of, on_page.clone());
        button("relative z-10 h-[18px] flex-1 text-[11px] font-medium transition-colors")
            .class(if on { "text-white" } else { "text-white/50 hover:text-white/75" })
            .key(name)
            .pressed(on)
            .on_click(move |ev| {
                ev.stop();
                go(of);
            })
            .child(on.then(|| div("absolute inset-0 z-[-1] rounded-[6px] bg-[#636366] shadow-[0_1px_3px_rgba(0,0,0,0.35)]").shared("status-tab").transition(lively())))
            .child(name)
    };
    tile(STATUS_WIDTH).view(
        cx,
        div("flex h-full flex-col justify-between")
            .child(div("flex items-center justify-between gap-1 pb-1").child(if some {
                div("flex w-full rounded-[8px] bg-white/[0.08] p-[2px]").key("tabs").child(tab(StatusPage::Now, "Active")).child(tab(StatusPage::Usage, "Usage"))
            } else {
                tile_label("px-0.5", "System usage").key("label")
            }))
            .child(
                div("min-h-0 flex-1 overflow-hidden pt-0.5").child(
                    presence(Leave::Wait).skip_first().child(
                        div("h-full")
                            .key(if face == StatusPage::Now { "now" } else { "usage" })
                            .initial(pose().opacity(0).x(14.0 * dir))
                            .animate(pose().opacity(1).x(0))
                            .exit(pose().opacity(0).x(-14.0 * dir))
                            .transition(tween(0.16))
                            .child(if face == StatusPage::Now { now_page(cx, privacy, battery) } else { usage_page(cx) }),
                    ),
                ),
            ),
    )
}
