//! The tip calculator: the bill, how much to add, and how many share it.
use super::super::WidgetData;
use crate::kit::time::money;
use crate::kit::widgets::{SizeKey, MEDIUM};
use crate::kit::*;
use blobi_ui::ui::*;

const TIPS: [u32; 4] = [15, 18, 20, 25];
const MOST_PEOPLE: u32 = 12;

/// `parseFloat` of what is left of the text without anything but digits and dots.
fn amount(bill: &str) -> f64 {
    let mut dots = 0;
    let number: String = bill
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .take_while(|c| {
            dots += (*c == '.') as u32;
            dots < 2
        })
        .collect();
    number.parse().unwrap_or(0.0)
}

pub fn tip(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("TipWidget");
    let size = widget_size(cx, SizeKey::M);
    let calm = cx.calm();
    let (bill, percent, split) = (cx.state(|| "48.50".to_string()), cx.state(|| 18u32), cx.state(|| 2u32));
    let (bill_now, percent_now, people) = (bill.get(), percent.get(), split.get());
    let amount = amount(&bill_now);
    let tip = amount * (percent_now as f64 / 100.0);
    let total = amount + tip;
    let each = total / people.max(1) as f64;
    let dollars = |n: f64| money(n, "USD", 2);

    if size == SizeKey::S {
        return tile(TILE).class("!p-2.5").view(
            cx,
            div("flex h-full flex-col")
                .stop_clicks()
                .child(title("var(--color-ios-green)", "Tip"))
                .child(rolling(cx, &dollars(each), "mt-auto text-[22px] font-semibold tracking-[-0.02em] text-white", ""))
                .child(span("mt-1 text-[11px] text-white/55").child(percent_now.to_string()).child("% · ").child(people.to_string()).child(" ").child(if people == 1 { "person" } else { "people" })),
        );
    }

    let step = |label: &'static str, sign: &'static str, off: bool, by: i32| {
        let split = split.clone();
        button("grid h-7 w-7 place-items-center rounded-full bg-white/[0.12] text-white disabled:opacity-35")
            .label(label)
            .while_tap(pose().scale(0.96))
            .transition(press())
            .disabled(off)
            .on_click(move |_| split.set(split.get().saturating_add_signed(by).clamp(1, MOST_PEOPLE)))
            .child(sign)
    };
    let field = cx.handle();
    let to_field = field.clone();
    tile(MEDIUM).class("!p-2.5").view(
        cx,
        div("flex h-full flex-col gap-1.5")
            .stop_clicks()
            .child(div("flex items-baseline justify-between").child(title("var(--color-ios-green)", "Tip calculator")).child(icon_stroke("Percent", 13.0, 2.2).class("text-[var(--color-ios-green)]")))
            .child(
                label("flex min-w-0 items-center gap-2").on_click(move |_| to_field.focus()).child(span("shrink-0 text-[11px] font-medium text-white/50").child("Bill")).child(
                    input(bill_now, "h-6 min-w-0 flex-1 rounded-[9px] border border-white/[0.08] bg-white/[0.08] px-2 text-[12.5px] font-semibold tabular-nums text-white outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)]")
                        .label("Bill amount")
                        .handle(&field)
                        .on_change(move |s| bill.set(s))
                        .on_key(|ev| ev.stop()),
                ),
            )
            .child(div("flex gap-1").children(TIPS.into_iter().enumerate().map(|(i, p)| {
                let on = percent_now == p;
                let percent = percent.clone();
                let b = button("h-6 flex-1 rounded-full text-[11.5px] font-semibold transition-[background-color,color] duration-150")
                    .class(if on { "bg-ios-green text-black" } else { "bg-white/[0.1] text-white/70 [@media(hover:hover)]:hover:bg-white/[0.16]" })
                    .key(p)
                    .pressed(on)
                    .animate(pose().opacity(1).y(0))
                    .transition(if calm { calm_tween() } else { body() }.delay(stagger(i, 0.035)))
                    .on_click(move |_| percent.set(p))
                    .child(p.to_string()).child("%");
                if calm { b.no_initial() } else { b.initial(pose().opacity(0).y(4)).while_tap(pose().scale(0.96)) }
            })))
            .child(
                div("mt-auto flex items-end justify-between gap-2")
                    .child(
                        div("min-w-0")
                            .child(div("text-[10.5px] text-white/50").child("Tip ").child(dollars(tip)))
                            .child(div("truncate text-[18px] font-semibold tracking-[-0.02em] tabular-nums text-white").title(dollars(total)).child(dollars(total))),
                    )
                    .child(
                        div("flex items-center gap-1.5")
                            .child(step("Fewer people", "−", people <= 1, -1))
                            .child(span("w-5 text-center text-[12.5px] font-semibold tabular-nums").child(people.to_string()))
                            .child(step("More people", "+", people >= MOST_PEOPLE, 1)),
                    )
                    .child(
                        div("min-w-0 text-right")
                            .child(div("text-[10.5px] text-white/50").child("Each"))
                            .child(div("text-[15px] font-semibold tabular-nums text-[var(--color-ios-green)]").child(dollars(each))),
                    ),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bill_is_read_as_far_as_it_makes_sense() {
        assert_eq!(["48.50", "$1,234.5", "1.2.3", "", ".", ".5"].map(amount), [48.5, 1234.5, 1.2, 0.0, 0.0, 0.5]);
    }
}
