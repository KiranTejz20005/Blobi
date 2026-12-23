//! Glasses of water today.
use super::super::WidgetData;
use crate::data::planner::day_key;
use crate::data::stored;
use crate::kit::js::{fixed, num};
use crate::kit::widgets::SizeKey;
use crate::kit::*;
use blobi_ui::ui::*;
use serde::{Deserialize, Serialize};

const GLASS_ML: f64 = 250.0;
const MOST: i64 = 40;

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct Drunk {
    day: String,
    count: i64,
}

/// "2", "1.75": so many glasses in litres.
fn litres(glasses: f64) -> String {
    let s = fixed(glasses * GLASS_ML / 1000.0, 2);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub fn water(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("WaterWidget");
    let goal = d.water_goal;
    let size = widget_size(cx, SizeKey::S);
    let today = day_key(cx.now(Every::Minute).date_naive());
    let kept = stored(cx, "water", Drunk::default);
    // A new day starts at zero, whenever the notch was last opened.
    let count = kept.value_with(|w| if w.day == today { w.count } else { 0 });
    let reached = count as f64 >= goal;
    let name = || title("var(--color-ios-blue)", "Water");

    let buttons = |box_: &str| {
        let change = |by: i64| {
            let (kept, today) = (kept.clone(), today.clone());
            move |ev: &mut Ev| {
                ev.stop();
                let had = kept.value_with(|w| if w.day == today { w.count } else { 0 });
                kept.set(Drunk { day: today.clone(), count: (had + by).clamp(0, MOST) });
            }
        };
        div("flex items-center gap-1.5")
            .child(
                button(format!("grid place-items-center rounded-full bg-white/[0.12] text-white transition-opacity disabled:opacity-30 {box_}"))
                    .label("Remove a glass")
                    .disabled(count == 0)
                    .while_tap(pose().scale(0.96))
                    .transition(press())
                    .on_click(change(-1))
                    .child(icon_stroke("Minus", 13.0, 2.8)),
            )
            .child(
                button(format!("grid place-items-center rounded-full bg-ios-blue text-white {box_}"))
                    .label("Add a glass of water")
                    .while_tap(pose().scale(0.96))
                    .transition(press())
                    .on_click(change(1))
                    .child(icon_stroke("Plus", 14.0, 2.8)),
            )
    };

    if size == SizeKey::M {
        let drops = goal.max(count as f64).max(0.0) as i64;
        return frame(SizeKey::M).class("!p-2.5").view(
            cx,
            div("flex h-full flex-col")
                .stop_clicks()
                .child(div("flex items-baseline justify-between").child(name()).child(span("t-caption").child(if reached { "Goal reached".into() } else { format!("{} to go", num(goal - count as f64)) })))
                .child(div("my-auto flex max-h-[52px] flex-wrap content-center justify-center gap-x-2 gap-y-1 overflow-hidden").children((0..drops).map(|i| {
                    let full = i < count;
                    icon("Droplet", 18.0).key(i).class(if full { "text-ios-blue" } else { "text-white/25" }).attr("fill", if full { "currentColor" } else { "none" })
                })))
                .child(div("flex items-center justify-between gap-2").child(span("t-caption min-w-0 truncate").child(litres(count as f64)).child(" L of ").child(litres(goal)).child(" L")).child(buttons("h-8 w-8"))),
        );
    }

    let share = if goal > 0.0 { count as f32 / goal as f32 } else { 0.0 };
    let color = if reached { "var(--color-ios-green)" } else { "var(--color-ios-blue)" };
    frame(SizeKey::S).class("!p-2.5").view(
        cx,
        div("flex h-full flex-col items-center")
            .stop_clicks()
            .child(div("flex w-full items-baseline justify-between").child(name()).child(span("t-caption").child(num(goal)).child(" goal")))
            .child(div("my-auto").child(ring(Ring { size: 52.0, share, color: color.into(), stroke: Some(5.5) }, rolling(cx, &count.to_string(), "t-headline !text-[18px]", ""))))
            .child(buttons("h-[26px] w-[26px]")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn litres_lose_their_empty_decimals() {
        assert_eq!([0.0, 1.0, 2.0, 7.0, 8.0, 40.0].map(litres), ["0", "0.25", "0.5", "1.75", "2", "10"]);
    }
}
