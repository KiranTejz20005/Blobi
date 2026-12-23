//! Where we are: the month, how much of it has gone, the week, and the days to a date.
use super::upcoming::edge;
use super::WidgetData;
use crate::data::feeds;
use crate::kit::time::{day_start, first_weekday, local, say, weekday, Fmt, When};
use crate::kit::widgets::{span as units, SizeKey, MEDIUM, UNIT};
use crate::kit::*;
use blobi_ui::ui::*;
use chrono::{Datelike, Days, Months, NaiveDate, Timelike};
use std::collections::HashSet;

fn first_of_month(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap_or(d)
}
fn days_in_month(d: NaiveDate) -> u32 {
    (first_of_month(d) + Months::new(1) - Days::new(1)).day()
}

pub fn calendar(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("CalendarWidget");
    let now = cx.now(Every::Minute);
    let size = widget_size(cx, SizeKey::M);
    let today = now.date_naive();
    let events = feeds::events(cx, d.ics_url.as_deref()).data.map(|e| e.events).unwrap_or_default();
    // Reminders and the calendar's events as one list: what is coming up, whichever it came from.
    let upcoming = feeds::upcoming(&d.reminders.all(), &events, now.timestamp_millis());
    let next = upcoming.first().map(|u| {
        div(format!("mt-auto border-l-2 pl-1.5 {}", edge(u)))
            .child(span("block truncate text-[11.5px] font-medium leading-tight text-white").child(&u.title))
            .child(span("block truncate text-[11px] leading-tight text-white/60").child(&u.when))
    });
    const RED: &str = "var(--color-ios-red)";

    if size == SizeKey::S {
        return tile(TILE).view(
            cx,
            div("flex h-full flex-col")
                .child(title(RED, say(&now, Fmt::Weekday)))
                .child(span("t-display mt-1 !text-[46px] !font-medium").child(today.day().to_string()))
                .child(next.unwrap_or_else(|| span("t-caption mt-auto").child(say(&now, Fmt::MonthYear)))),
        );
    }

    let grid = |cell: u32, text: u32| {
        let first = first_weekday();
        let lead = (weekday(&first_of_month(today)) + 7 - first) % 7;
        // Days of this month with something on them, for a dot under the date.
        let busy: HashSet<u32> = events.iter().map(|e| local(e.start as i64).date_naive()).filter(|d| (d.year(), d.month()) == (today.year(), today.month())).map(|d| d.day()).collect();
        // The first of January 2023 was a Sunday: a week of real dates, for letters in the user's language.
        let letter = |i: u32| NaiveDate::from_ymd_opt(2023, 1, 1 + first + i).map(|d| say(&day_start(d), Fmt::WeekdayNarrow)).unwrap_or_default();
        div("grid min-w-0 flex-1 grid-cols-7 place-items-center leading-none")
            .css(format!("grid-auto-rows:{cell}px;font-size:{text}px"))
            .label(say(&now, Fmt::MonthYear))
            .children((0..7).map(|i| span("font-semibold text-white/55").child(letter(i))))
            .children((0..lead).map(|_| span("")))
            .children((1..=days_in_month(today)).map(|n| {
                let lit = n == today.day();
                span("relative grid place-items-center rounded-full font-medium")
                    .class(if lit { "bg-ios-red-fill font-semibold text-white" } else { "text-white/85" })
                    .css(format!("width:{0}px;height:{0}px", cell - 1))
                    .child(n.to_string())
                    .child(busy.contains(&n).then(|| span(format!("absolute bottom-[1px] h-[3px] w-[3px] rounded-full {}", if lit { "bg-white" } else { "bg-ios-blue" }))))
            }))
    };

    if size == SizeKey::L {
        let coming = div("mt-2 flex flex-col gap-1.5 border-t border-white/[0.08] pt-2");
        return tile(MEDIUM).height(units(4)).view(
            cx,
            div("flex h-full flex-col")
                .child(div("mb-1.5 flex items-baseline justify-between").child(span("t-title text-ios-red").child(say(&now, Fmt::Month))).child(span("t-caption").child(today.year().to_string())))
                .child(grid(21, 12))
                .child(if upcoming.is_empty() {
                    coming.child(span("t-caption").child("Nothing coming up"))
                } else {
                    coming.children(upcoming.iter().take(2).map(|u| {
                        div(format!("border-l-2 pl-1.5 {}", edge(u)))
                            .key(&u.id)
                            .child(span("block truncate text-[12px] font-medium leading-tight text-white").child(&u.title))
                            .child(span("t-caption block truncate leading-tight").child(&u.when))
                    }))
                }),
        );
    }

    tile(MEDIUM).view(
        cx,
        div("flex h-full gap-3")
            .child(
                div("flex w-[92px] shrink-0 flex-col")
                    .child(title(RED, say(&now, Fmt::Weekday)))
                    .child(span("mt-1 text-[38px] font-medium leading-none tracking-[-0.02em] text-white").child(today.day().to_string()))
                    .child(next.unwrap_or_else(|| span("mt-auto text-[11px] leading-tight text-white/55").child(say(&now, Fmt::Month)))),
            )
            .child(grid(15, 11)),
    )
}

/// How far through the month: a dot a day, filled as they pass.
pub fn progress(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("ProgressBar");
    let now = cx.now(Every::Minute);
    let (day, days) = (now.day(), days_in_month(now.date_naive()));
    let percent = month_gone(&now);
    bar(
        cx,
        div("flex h-full flex-col justify-between")
            .child(div("grid grid-cols-[repeat(16,1fr)] place-items-center gap-y-[5px]").label(format!("{percent} percent of {} gone", say(&now, Fmt::Month))).children((1..=days).map(|n| {
                span("h-[7px] w-[7px] rounded-full").class(match n.cmp(&day) {
                    std::cmp::Ordering::Less => "bg-white",
                    std::cmp::Ordering::Equal => "bg-white/60",
                    std::cmp::Ordering::Greater => "bg-white/[0.18]",
                })
            })))
            .child(
                div("flex items-baseline justify-between leading-none")
                    .child(span("text-[11px] text-white/60").child(say(&now, Fmt::MonthYear)))
                    .child(span("text-[12px] font-semibold tabular-nums text-white").child(percent.to_string()).child("%")),
            ),
    )
}

/// The percentage of the month that has passed, to the minute.
fn month_gone(now: &When) -> i64 {
    let today = now.day0() as f64 + (now.hour() * 60 + now.minute()) as f64 / 1440.0;
    js::round(today / days_in_month(now.date_naive()) as f64 * 100.0) as i64
}

/// Whole days from today to a day written "2030-01-05"; None when it is not one.
fn days_until(date: &str, today: NaiveDate) -> Option<i64> {
    Some((NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()? - today).num_days())
}

pub fn countdown(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("CountdownWidget");
    let now = cx.now(Every::Minute);
    let days = d.countdown.as_ref().and_then(|(_, date)| days_until(date, now.date_naive()));
    let name = d.countdown.as_ref().map(|c| c.0.as_str()).filter(|l| !l.is_empty()).unwrap_or("Countdown");
    let card = div("flex h-full flex-col").child(title("var(--color-ios-pink)", name));
    tile(TILE).view(
        cx,
        match days {
            Some(n) => card.child(rolling(cx, &n.abs().to_string(), "mt-auto text-[44px] font-semibold leading-none tracking-[-0.03em] text-white", "")).child(
                span("mt-1.5 text-[12px] leading-none text-white/60").child(match n {
                    0 => "Today",
                    1 => "day to go",
                    -1 => "day ago",
                    2.. => "days to go",
                    _ => "days ago",
                }),
            ),
            None => card.child(span("mt-auto text-[12px] leading-snug text-white/60").child("Pick a date in Settings, under Widgets.")),
        },
    )
}

/// Seven days, Monday first, with today lit.
pub fn week(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("WeekWidget");
    let bar = widget_size(cx, SizeKey::M) == SizeKey::B;
    let now = cx.now(Every::Minute);
    let calm = cx.calm();
    let today = now.date_naive();
    let monday = today - Days::new(today.weekday().num_days_from_monday() as u64);
    let t = tile(MEDIUM).class(if bar { "!p-2" } else { "!p-2.5" });
    let t = if bar { t.height(UNIT) } else { t };
    t.view(
        cx,
        div("flex h-full flex-col")
            .child((!bar).then(|| div("flex items-baseline justify-between").child(title("var(--color-ios-blue)", "This week")).child(span("text-[11px] font-medium text-white/50").child(say(&now, Fmt::MonthShortDay)))))
            .child(div("flex flex-1 items-center gap-1").class(if bar { "" } else { "mt-1.5 items-end" }).children((0..7).map(|i| {
                let d = monday + Days::new(i as u64);
                let lit = d == today;
                let cell = div("flex min-w-0 flex-1 flex-col items-center gap-0.5 rounded-[10px]")
                    .key(d.to_string())
                    .class(if bar { "py-0.5" } else { "py-1" })
                    .class_if(lit, "bg-[color-mix(in_srgb,var(--color-ios-blue)_28%,transparent)]")
                    .animate(pose().opacity(1).y(0))
                    .transition(body().delay(stagger(i, 0.03)));
                let cell = if calm { cell.no_initial() } else { cell.initial(pose().opacity(0).y(6)) };
                cell.child(span("text-[9.5px] font-semibold uppercase tracking-[0.06em]").class(if lit { "text-[var(--color-ios-blue)]" } else { "text-white/40" }).child(say(&day_start(d), Fmt::WeekdayNarrow))).child(
                    span("grid place-items-center rounded-full font-semibold tabular-nums")
                        .class(if bar { "h-5 w-5 text-[11px]" } else { "h-6 w-6 text-[12.5px]" })
                        .class(if lit {
                            "bg-ios-blue text-white"
                        } else if d < today {
                            "text-white/35"
                        } else {
                            "text-white"
                        })
                        .child(d.day().to_string()),
                )
            }))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::time::{at_wall, pretend};
    use chrono::FixedOffset;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn months_have_their_own_lengths() {
        assert_eq!([day(2026, 2, 28), day(2028, 2, 1), day(2026, 11, 30), day(2026, 12, 31)].map(days_in_month), [28, 29, 30, 31]);
    }

    #[test]
    fn a_month_goes_by_from_nothing_to_all() {
        pretend(FixedOffset::east_opt(19800), Some("en-US"));
        let at = |d, h, m| month_gone(&at_wall(day(2026, 11, d).and_hms_opt(h, m, 0).unwrap()));
        assert_eq!([at(1, 0, 0), at(16, 0, 0), at(17, 10, 9), at(30, 23, 59)], [0, 50, 55, 100]);
    }

    #[test]
    fn a_countdown_counts_days_both_ways() {
        let today = day(2026, 11, 17);
        assert_eq!(days_until("2026-12-25", today), Some(38));
        assert_eq!(days_until("2026-11-16", today), Some(-1));
        assert_eq!(days_until("soon", today), None);
    }
}
