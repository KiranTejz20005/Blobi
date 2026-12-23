//! Time spent at this PC: today's, and the week's with its busiest apps.
use super::WidgetData;
use crate::data::system::{format_screen_time, screen_report};
use crate::kit::time::{at_wall, say, Fmt};
use crate::kit::widgets::MEDIUM;
use crate::kit::*;
use blobi_ui::ui::*;
use chrono::{NaiveDate, NaiveTime};

const PURPLE: &str = "var(--color-ios-purple)";

pub fn screen_time(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("ScreenTimeWidget");
    let now = cx.now(Every::Minute);
    tile(TILE).view(
        cx,
        div("flex h-full flex-col")
            .child(title(PURPLE, "Screen time"))
            .child(span("mt-auto text-[30px] font-semibold leading-none tracking-[-0.02em] text-white").child(d.screen_ms.map_or("—".into(), format_screen_time)))
            .child(span("mt-1.5 text-[11.5px] leading-none text-white/60").child("Today, ").child(say(&now, Fmt::MonthShortDay))),
    )
}

/// "T" for "2026-11-17".
fn weekday(date: &str) -> String {
    let noon = NaiveTime::from_hms_opt(12, 0, 0).unwrap_or_default();
    date.parse::<NaiveDate>().map_or(String::new(), |d| say(&at_wall(d.and_time(noon)), Fmt::WeekdayNarrow))
}

/// The last seven days as bars, today highlighted, and today's busiest apps.
pub fn screen_week(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("ScreenWeekWidget");
    let report = screen_report(cx);
    let note = || div("my-auto text-center text-[12px] leading-snug text-white/60 text-pretty");
    let total = report.as_ref().map(|r| format_screen_time(r.week.get(6).map_or(0.0, |d| d.ms)));
    let body = match &report {
        None => note().key("loading").child("Loading screen time…"),
        Some(r) if !r.tracking => note().key("off").child("Tracking is off.").child(br()).child("Turn it on in Settings → General."),
        Some(r) => {
            let most = r.week.iter().map(|d| d.ms).fold(1.0, f64::max);
            let top = r.apps.first().map(|a| a.ms).filter(|ms| *ms > 0.0).unwrap_or(1.0);
            let days = r.week.iter().enumerate().map(|(i, day)| {
                let today = i == 6;
                div("flex h-full min-w-0 flex-1 flex-col items-center justify-end gap-1")
                    .key(&day.date)
                    .title(format!("{}: {}", day.date, format_screen_time(day.ms)))
                    .child(
                        div("flex h-full w-full items-end").child(
                            div("w-full origin-bottom rounded-[4px]")
                                .css(format!("height:100%;background:{}", if today { PURPLE } else { "rgba(255,255,255,0.22)" }))
                                .no_initial()
                                .animate(pose().scale_y((day.ms / most).max(0.03) as f32))
                                .transition(spring(420.0, 36.0)),
                        ),
                    )
                    .child(span("text-[9px] leading-none").class(if today { "text-white" } else { "text-white/45" }).child(weekday(&day.date)))
            });
            let apps = r.apps.iter().take(3).map(|app| {
                div("min-w-0")
                    .key(&app.name)
                    .child(
                        div("flex items-baseline justify-between gap-2")
                            .child(span("truncate text-[11.5px] leading-none text-white").child(&app.name))
                            .child(span("shrink-0 text-[10.5px] leading-none tabular-nums text-white/55").child(format_screen_time(app.ms))),
                    )
                    .child(
                        div("mt-1 h-[3px] rounded-full bg-white/10")
                            .child(div("h-full w-full origin-left rounded-full bg-ios-purple").initial(pose().scale_x(0)).animate(pose().scale_x((app.ms / top) as f32)).transition(glide())),
                    )
            });
            div("mt-2.5 flex min-h-0 flex-1 gap-3")
                .key("report")
                .child(div("flex w-[104px] shrink-0 items-end gap-[5px]").label("Screen time, last seven days").children(days))
                .child(div("flex min-w-0 flex-1 flex-col gap-[7px] overflow-hidden").children(apps).child(r.apps.is_empty().then(|| span("my-auto text-[12px] text-white/55").child("Nothing counted yet today."))))
        }
    };
    tile(MEDIUM).view(
        cx,
        div("flex h-full flex-col")
            .child(div("flex items-baseline justify-between").child(title(PURPLE, "Screen time")).child(total.map(|t| span("text-[15px] font-semibold leading-none tabular-nums text-white").child(t))))
            .child(body),
    )
}
