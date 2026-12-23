//! The Calculator widget; its sums are in `kit/calculator.rs`.
use super::super::WidgetData;
use crate::kit::calculator::{Calc, Op};
use crate::kit::widgets::MEDIUM;
use crate::kit::*;
use blobi_ui::ui::*;

const NUM: &str = "bg-[#333333] hover:bg-[#3d3d3d] active:bg-[#505050] text-white border border-white/[0.04]";
const FN: &str = "bg-[#A5A5A5] hover:bg-[#b8b8b8] active:bg-[#d4d4d2] text-black font-semibold";
const OP: &str = "bg-[#FF9F0A] hover:bg-[#f39c12] active:bg-[#cc7a00] text-white font-medium";
/// The operator waiting for its other number.
const LIT: &str = "bg-white text-[#FF9F0A] font-bold shadow-sm";
const EQ: &str = "bg-[#FF9F0A] hover:bg-[#f39c12] active:bg-[#cc7a00] text-white font-semibold";

fn key(calc: &State<Calc>, face: &'static str, tone: &str, class: &str, then: impl Fn(Calc) -> Calc + 'static) -> Node {
    let calc = calc.clone();
    button(format!("h-[24px] rounded-full text-[13px] font-medium transition-colors {tone} {class}"))
        .key(face)
        .label(match face {
            "÷" => "divide",
            "×" => "multiply",
            "−" => "minus",
            f => f,
        })
        .while_tap(pose().scale(0.92))
        .transition(press())
        .on_click(move |ev| {
            ev.stop();
            calc.set(then(calc.get()));
        })
        .child(face)
}

pub fn calculator(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("CalculatorWidget");
    let calc = cx.state(Calc::default);
    let now = calc.get();
    let clear = now.display == "0" && now.stored.is_none();
    // Shrinks a long number to fit rather than cutting it off.
    let size = match now.display.chars().count() {
        9.. => 17,
        7.. => 21,
        _ => 26,
    };
    let digit = |d: &'static str, class: &str| key(&calc, d, NUM, class, move |c| d.chars().fold(c, Calc::digit));
    let op = |o: Op| key(&calc, o.sign(), if now.op == Some(o) && now.fresh { LIT } else { OP }, "", move |c| c.op(o));
    tile(MEDIUM).view(
        cx,
        div("flex h-full gap-2")
            .stop_clicks()
            .child(
                div("flex w-[84px] shrink-0 flex-col")
                    .child(span("mt-auto truncate text-right font-light leading-none text-white").css(format!("font-size:{size}px")).child(&now.display))
                    .child(div("mt-2 grid grid-cols-2 gap-1.5").child(digit("0", "col-span-1")).child(digit(".", "")).child(key(&calc, "=", EQ, "col-span-2", Calc::equals))),
            )
            .child(
                div("grid min-w-0 flex-1 grid-cols-4 content-between gap-1.5")
                    .child(key(&calc, if clear { "AC" } else { "C" }, FN, "", |_| Calc::default()).key("clear"))
                    .child(key(&calc, "±", FN, "", Calc::negate))
                    .child(key(&calc, "%", FN, "", Calc::percent))
                    .child(op(Op::Divide))
                    .children(["7", "8", "9"].map(|d| digit(d, "")))
                    .child(op(Op::Multiply))
                    .children(["4", "5", "6"].map(|d| digit(d, "")))
                    .child(op(Op::Subtract))
                    .children(["1", "2", "3"].map(|d| digit(d, "")))
                    .child(op(Op::Add)),
            ),
    )
}
