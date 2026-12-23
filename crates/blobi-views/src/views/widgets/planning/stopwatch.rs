//! The Clock app's stopwatch: green Start or red Stop, Lap or Reset, hundredths, and laps.
use super::WidgetData;
use crate::data::planner::{stopwatch_face, stopwatch_text};
use crate::kit::widgets::{span as units, SizeKey, MEDIUM};
use crate::kit::*;
use blobi_ui::ui::*;

#[derive(Clone, Copy)]
enum Face {
    Green,
    Red,
    Grey,
}

/// A soft tinted circle, as the Clock app's controls are.
fn clock_round(cx: &Cx, name: &'static str, face: Face, size: f32, disabled: bool, on_press: impl Fn() + 'static, glyph: Node) -> Node {
    let face = match face {
        Face::Green => "bg-[color-mix(in_srgb,var(--color-ios-green)_22%,transparent)] text-[var(--color-ios-green)]",
        Face::Red => "bg-[color-mix(in_srgb,var(--color-ios-red)_22%,transparent)] text-[var(--color-ios-red)]",
        Face::Grey => "bg-white/[0.12] text-white",
    };
    let b = button(format!("grid shrink-0 place-items-center rounded-full transition-[background-color,transform,opacity] duration-150 ease-out disabled:opacity-35 {face}"))
        .label(name)
        .title(name)
        .disabled(disabled)
        .transition(press())
        .css(format!("width:{size}px;height:{size}px"))
        .on_click(move |ev| {
            ev.stop();
            on_press();
        })
        .child(glyph);
    if cx.calm() {
        b
    } else {
        b.while_tap(pose().scale(0.96))
    }
}

fn digits(ms: f64, size: SizeKey) -> Node {
    let (main, frac) = stopwatch_face(ms);
    let (whole, part) = match size {
        SizeKey::L => ("text-[44px] tracking-[-0.04em]", "text-[34px]"),
        SizeKey::B => ("text-[22px] tracking-[-0.02em]", "text-[18px]"),
        _ => ("text-[34px] tracking-[-0.035em]", "text-[26px]"),
    };
    span(format!("flex items-baseline font-semibold tabular-nums leading-none text-white {whole}")).child(span("").child(main)).child(span(format!("{part} font-semibold text-white/55")).child(frac))
}

pub fn stopwatch(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("StopwatchBar");
    let size = widget_size(cx, SizeKey::M);
    let calm = cx.calm();
    let watch = &d.stopwatch;
    let running = watch.running();
    if running {
        let app = cx.app();
        // About as fast as hundredths can be read.
        cx.scope("running").interval((), 0.032, move || app.refresh());
    }
    let ms = watch.elapsed();
    let laps = watch.laps();
    let bar_size = size == SizeKey::B;

    let filled = |name: &str| icon_stroke(name, if bar_size { 14.0 } else { 18.0 }, 0.0).attr("fill", "currentColor");
    let toggle = {
        let w = watch.clone();
        move || w.toggle()
    };
    let big = if bar_size { 34.0 } else { 46.0 };
    let primary = if running { clock_round(cx, "Stop", Face::Red, big, false, toggle, filled("Pause")) } else { clock_round(cx, "Start", Face::Green, big, false, toggle, filled("Play").class("ml-0.5")) };
    let small = if bar_size { 30.0 } else { 40.0 };
    let glyph = |name: &str| icon_stroke(name, if bar_size { 12.0 } else { 14.0 }, 2.2);
    let w = watch.clone();
    let secondary = if running { clock_round(cx, "Lap", Face::Grey, small, false, move || w.lap(), glyph("Flag")) } else { clock_round(cx, "Reset", Face::Grey, small, ms == 0.0, move || w.reset(), glyph("RotateCcw")) };

    if bar_size {
        let label = if laps.is_empty() { "Stopwatch".into() } else { format!("Lap {}", laps.len() + running as usize) };
        return bar(
            cx,
            div("flex h-full items-center justify-between gap-2 pl-1")
                .child(div("min-w-0").child(span("block text-[10.5px] font-medium leading-none tracking-[0.02em] text-white/55").child(label)).child(div("mt-1").child(digits(ms, SizeKey::B))))
                .child(div("flex items-center gap-2").child(secondary).child(primary)),
        );
    }

    let under = |class: &str, text: &'static str| span(format!("text-[10px] font-medium {class}")).child(text);
    let t = tile(MEDIUM).class("!p-2.5");
    let t = if size == SizeKey::L { t.height(units(4)) } else { t };
    t.view(
        cx,
        div("flex h-full flex-col")
            .stop_clicks()
            .child(
                div("flex items-baseline justify-between")
                    .child(title("var(--color-ios-orange)", "Stopwatch"))
                    .child((!laps.is_empty()).then(|| span("text-[11px] font-medium tabular-nums text-white/50").child(laps.len().to_string()).child(" lap").child((laps.len() != 1).then_some("s")))),
            )
            .child(
                div(format!("flex {} items-end justify-between gap-3", if size == SizeKey::L { "mt-1" } else { "my-auto" })).child(digits(ms, size)).child(
                    div("flex shrink-0 items-center gap-2.5")
                        .child(div("flex flex-col items-center gap-1").child(secondary).child(under("text-white/45", if running { "Lap" } else { "Reset" })))
                        .child(div("flex flex-col items-center gap-1").child(primary).child(if running { under("text-[var(--color-ios-red)]", "Stop") } else { under("text-[var(--color-ios-green)]", "Start") })),
                ),
            )
            .child((size == SizeKey::L).then(|| lap_rows(&laps, running.then_some(ms), calm))),
    )
}

/// The laps, newest first, the one under way on top; the best is green and the worst red.
fn lap_rows(laps: &[f64], running: Option<f64>, calm: bool) -> Node {
    let best = laps.iter().copied().reduce(f64::min);
    let worst = laps.iter().copied().reduce(f64::max).filter(|_| laps.len() > 1);
    let enters = |n: Node| {
        let n = n.animate(pose().opacity(1).y(0));
        if calm {
            n.no_initial()
        } else {
            n.initial(pose().opacity(0).y(-6))
        }
    };
    let row = |n: usize, line: &str, tint: &str, ms: f64| {
        enters(
            div(format!("flex items-baseline justify-between border-b py-[5px] text-[12px] tabular-nums {line}"))
                .child(span("text-white/55").child("Lap ").child(n.to_string()))
                .child(span(format!("font-medium {tint}")).child(stopwatch_text(ms))),
        )
    };
    let current =
        running.map(|ms| row(laps.len() + 1, "border-white/[0.08]", "text-white", ms - laps.iter().sum::<f64>()).key("current").exit(if calm { pose().opacity(0) } else { pose().opacity(0).y(-8).with(tween(0.15)) }));
    div("mt-1 min-h-0 flex-1 overflow-y-auto overscroll-contain [scrollbar-width:none]")
        .child(presence(Leave::Sync).skip_first().child(current).children(laps.iter().enumerate().map(|(i, &lap)| {
            let n = laps.len() - i;
            let tint = if Some(lap) == best {
                "text-[var(--color-ios-green)]"
            } else if Some(lap) == worst {
                "text-[var(--color-ios-red)]"
            } else {
                "text-white"
            };
            row(n, "border-white/[0.06] last:border-0", tint, lap).key(format!("{n}-{lap}"))
        })))
        .child((laps.is_empty() && running.is_none()).then(|| p("pt-2 text-center text-[11.5px] leading-snug text-white/45 text-pretty").child("Laps show up here when you mark one.")))
}
