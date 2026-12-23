//! Focus minutes: today's, and the week as bars.
use super::super::WidgetData;
use crate::kit::js::{num, round as whole};
use crate::kit::widgets::SizeKey;
use crate::kit::*;
use blobi_ui::ui::*;

const DAY_LETTERS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];

fn hours_minutes(minutes: f64) -> String {
    if minutes >= 60.0 {
        format!("{}h {}m", num((minutes / 60.0).floor()), num(minutes % 60.0))
    } else {
        format!("{}m", num(minutes))
    }
}

pub fn focus_stats(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("FocusStatsWidget");
    let size = widget_size(cx, SizeKey::S);
    let focus = &d.focus;
    let sessions = if focus.sessions == 1 { "1 session".to_string() } else { format!("{} sessions", focus.sessions) };
    let name = || title("var(--color-ios-orange)", "Focus");

    let bars = |height: u32| {
        let best = focus.week.iter().fold(1.0, |a: f64, b| a.max(*b));
        div("flex items-end justify-between gap-1.5").css(format!("height:{height}px")).children(focus.week.iter().enumerate().map(|(i, &minutes)| {
            let today = i == focus.weekday;
            div("flex flex-1 flex-col items-center gap-1")
                .key(i)
                .child(
                    div("flex w-full flex-1 items-end").child(
                        span("w-full rounded-[4px]")
                            .css(format!("background:{};min-height:3px", if today { "var(--color-ios-orange)" } else { "rgba(255,255,255,0.22)" }))
                            .no_initial()
                            .animate(pose().height(format!("{}%", (minutes / best * 100.0).max(4.0))))
                            .transition(glide())
                            .title(format!("{}: {}", DAY_LETTERS[i], hours_minutes(minutes))),
                    ),
                )
                .child(span("text-[10px] font-semibold leading-none").class(if today { "text-white" } else { "text-white/45" }).child(DAY_LETTERS[i]))
        }))
    };

    match size {
        SizeKey::S => frame(SizeKey::S).view(
            cx,
            div("flex h-full flex-col")
                .child(name())
                .child(span("t-headline mt-auto block !text-[28px]").child(hours_minutes(focus.minutes)))
                .child(span("t-caption mt-1 leading-none").child(format!("{sessions} today"))),
        ),
        SizeKey::L => {
            let total: f64 = focus.week.iter().sum();
            let days = focus.week.iter().filter(|m| **m > 0.0).count();
            frame(SizeKey::L).view(
                cx,
                div("flex h-full flex-col")
                    .child(name())
                    .child(
                        div("mt-3 flex items-end justify-between")
                            .child(div("").child(span("t-display block").child(hours_minutes(focus.minutes))).child(span("t-caption mt-1 block").child(format!("{sessions} today"))))
                            .child(div("text-right").child(span("t-headline block").child(hours_minutes(total))).child(span("t-caption mt-1 block").child("this week"))),
                    )
                    .child(div("mt-4 flex-1").child(bars(140)))
                    .child(
                        div("mt-3 flex justify-between border-t border-white/[0.08] pt-2")
                            .child(span("t-caption").child("Active ").child(days.to_string()).child(" of 7 days"))
                            .child(span("t-caption").child("Daily average ").child(hours_minutes(whole(total / 7.0)))),
                    ),
            )
        }
        _ => frame(SizeKey::M).view(
            cx,
            div("flex h-full gap-4")
                .child(
                    div("flex w-[96px] shrink-0 flex-col")
                        .child(name())
                        .child(span("t-headline mt-auto block !text-[26px]").child(hours_minutes(focus.minutes)))
                        .child(span("t-caption mt-1 leading-tight").child(&sessions).child(" today")),
                )
                .child(div("min-w-0 flex-1").child(bars(96))),
        ),
    }
}
