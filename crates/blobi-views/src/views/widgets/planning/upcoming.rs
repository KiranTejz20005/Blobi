//! What comes next: the agenda bar, the calendar's events, and the very next thing.
use super::WidgetData;
use crate::data::feeds::{self, CalEvent, Upcoming};
use crate::data::planner::midnight;
use crate::kit::time::{local, say, Fmt, When, HOUR_MS, MINUTE_MS};
use crate::kit::widgets::{SizeKey, MEDIUM, UNIT};
use crate::kit::*;
use blobi_ui::ui::*;
use chrono::Datelike;

/// The coloured edge that says where something came from: blue the calendar, orange a reminder.
pub fn edge(u: &Upcoming) -> &'static str {
    if u.from_calendar {
        "border-ios-blue"
    } else {
        "border-ios-orange"
    }
}

/// The date, and the next things as meetings: coloured titles over their times.
pub fn agenda(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("AgendaBar");
    let now = cx.now(Every::Minute);
    let events = feeds::events(cx, d.ics_url.as_deref()).data.map(|e| e.events).unwrap_or_default();
    let upcoming = feeds::upcoming(&d.reminders.all(), &events, now.timestamp_millis());
    let list = div("min-w-0 flex-1");
    bar(
        cx,
        div("flex h-full items-center gap-2.5")
            .child(
                span("flex h-[43px] w-[43px] shrink-0 flex-col items-center justify-center rounded-[10px] bg-[#2c2c2e]")
                    .child(span("text-[19px] font-medium leading-none text-white").child(now.day().to_string()))
                    .child(span("mt-0.5 text-[11px] leading-none text-white/60").child(say(&now, Fmt::MonthShort))),
            )
            .child(if upcoming.is_empty() {
                list.child(span("text-[13px] text-white/60").child("No events today"))
            } else {
                list.children(upcoming.iter().take(2).enumerate().map(|(i, u)| {
                    div("flex min-w-0 items-baseline gap-2 leading-[1.25]")
                        .key(&u.id)
                        .child(
                            span("min-w-0 truncate text-[12.5px] font-semibold [overflow-wrap:anywhere]")
                                .css(if i > 0 { "color:var(--color-ios-purple)" } else { "color:var(--color-ios-blue)" })
                                .title(u.title.clone())
                                .child(&u.title),
                        )
                        .child(span("shrink-0 text-[11px] text-white/60").child(&u.when))
                }))
            })
            .child((upcoming.len() > 2).then(|| span("shrink-0 self-end rounded-full bg-[#2c2c2e] px-1.5 py-[2px] text-[11px] text-white/70").child("+").child((upcoming.len() - 2).to_string()))),
    )
}

/// "Today", "Tomorrow", or "Friday, Nov 20".
fn day_heading(ms: f64, now: &When) -> String {
    let day = local(ms as i64);
    match (day.date_naive() - now.date_naive()).num_days() {
        ..=0 => "Today".into(),
        1 => "Tomorrow".into(),
        _ => say(&day, Fmt::WeekdayMonthShortDay),
    }
}

fn hours(e: &CalEvent) -> String {
    if e.all_day {
        "All day".into()
    } else {
        format!("{} – {}", clock(e.start), clock(e.end))
    }
}

fn event_row(e: &CalEvent, now: f64, compact: bool) -> Node {
    let live = e.start <= now && e.end > now && !e.all_day;
    let place = e.location.as_deref().filter(|l| !l.is_empty()).map(|l| format!(" · {l}"));
    let when = hours(e);
    div("flex min-w-0 items-stretch gap-2").key(&e.id).child(span(format!("w-[3px] shrink-0 rounded-full {}", if live { "bg-ios-orange" } else { "bg-ios-blue" }))).child(
        div("min-w-0 flex-1")
            .child(span("block min-w-0 truncate font-medium leading-tight text-white [overflow-wrap:anywhere]").class(if compact { "text-[12px]" } else { "text-[12.5px]" }).title(e.title.clone()).child(&e.title))
            .child(
                span("t-caption block min-w-0 truncate leading-tight")
                    .title(format!("{when}{}", place.as_deref().unwrap_or_default()))
                    .child(live.then(|| span("font-semibold text-ios-orange").child("Now · ")))
                    .child(when)
                    .child(place),
            ),
    )
}

pub fn events(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("EventsWidget");
    const RED: &str = "var(--color-ios-red)";
    let size = widget_size(cx, SizeKey::M);
    let now = cx.now(Every::Minute);
    let ms = now.timestamp_millis() as f64;
    let feed = feeds::events(cx, d.ics_url.as_deref());
    if d.ics_url.as_deref().is_none_or(str::is_empty) {
        return needs(cx, size, "Events", RED, "Paste your calendar link in Settings, under Widgets.");
    }
    let Some(data) = feed.data else {
        let what = if feed.failed {
            "Can't read that calendar. Check the link in Settings."
        } else if feed.loading {
            "Loading…"
        } else {
            ""
        };
        return needs(cx, size, "Events", RED, what);
    };
    let upcoming: Vec<&CalEvent> = data.events.iter().filter(|e| e.end > ms).collect();
    let none = |class: &str| span(format!("t-callout {class} !font-normal text-white/70")).child("Nothing coming up");

    if size == SizeKey::S {
        let card = div("flex h-full flex-col");
        return frame(SizeKey::S).view(
            cx,
            match upcoming.first() {
                Some(e) => card
                    .child(title(RED, if e.start <= ms && !e.all_day { "Now".into() } else { day_heading(e.start, &now) }))
                    .child(span("t-title mt-2 line-clamp-3 !text-[14px]").child(&e.title))
                    .child(span("t-caption mt-auto leading-tight").child(hours(e))),
                None => card.child(title(RED, "Events")).child(none("mt-auto")),
            },
        );
    }

    if size == SizeKey::L {
        let mut groups: Vec<(String, Vec<&CalEvent>)> = Vec::new();
        for e in upcoming.iter().take(8) {
            let heading = day_heading(e.start.max(ms), &now);
            match groups.last_mut() {
                Some(g) if g.0 == heading => g.1.push(e),
                _ => groups.push((heading, vec![e])),
            }
        }
        return frame(SizeKey::L).view(
            cx,
            div("flex h-full flex-col").child(title(RED, "Events")).child(
                div("mt-2.5 flex min-h-0 flex-1 flex-col gap-2.5 overflow-hidden")
                    .child(groups.is_empty().then(|| none("")))
                    .children(groups.iter().map(|(heading, list)| div("flex flex-col gap-1.5").key(heading).child(span("t-eyebrow").child(heading)).children(list.iter().map(|e| event_row(e, ms, true))))),
            ),
        );
    }

    frame(SizeKey::M).view(
        cx,
        div("flex h-full flex-col")
            .child(title(RED, "Events"))
            .child(div("mt-2 flex flex-1 flex-col justify-around").child(upcoming.is_empty().then(|| none(""))).children(upcoming.iter().take(3).map(|e| event_row(e, ms, false)))),
    )
}

/// "Now", "in 25m" or "in 1h 5m", to the nearest minute.
fn until(at: f64, now: f64) -> String {
    let m = js::round((at - now).max(0.0) / MINUTE_MS as f64) as i64;
    match (m / 60, m % 60) {
        (0, 0) => "Now".into(),
        (0, m) => format!("in {m}m"),
        (h, 0) => format!("in {h}h"),
        (h, m) => format!("in {h}h {m}m"),
    }
}

/// When what `next_up` shows can next be different: something begins or ends, a minute of either
/// label is over, or the day is. Both labels turn on whole and half minutes before the time.
fn next_change(d: &WidgetData, events: &[CalEvent], next: Option<&Upcoming>, now: &When) -> i64 {
    let t = now.timestamp_millis();
    const HALF: i64 = MINUTE_MS / 2;
    let label = next.map(|u| u.at as i64).filter(|at| *at > t).map(|at| at - (at - t - 1) / HALF * HALF);
    let edges = d.reminders.all().into_iter().map(|r| r.at as i64).chain(events.iter().flat_map(|e| [e.start as i64, e.end as i64]));
    edges.filter(|e| *e > t).chain(label).fold(midnight(now, 1).timestamp_millis(), i64::min)
}

/// The next reminder or event, and the time left.
pub fn next_up(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("NextUpWidget");
    let bar = widget_size(cx, SizeKey::M) == SizeKey::B;
    let now = cx.app().wall();
    let ms = now.timestamp_millis();
    let events = feeds::events(cx, d.ics_url.as_deref()).data.map(|e| e.events).unwrap_or_default();
    let upcoming = feeds::upcoming(&d.reminders.all(), &events, ms);
    let next = upcoming.first();
    // The original looks every second; this wakes when there is something new to show, and at least
    // every hour, since a timer does not count the time the PC slept.
    let change = next_change(d, &events, next, &now).min((ms / HOUR_MS + 1) * HOUR_MS);
    let turn = cx.state(|| 0u32);
    cx.effect((change, turn.get()), {
        let app = cx.app();
        move || {
            let wake = app.after((change - ms) as f64 / 1000.0 + 0.005, move || turn.update(|t| *t = t.wrapping_add(1)));
            move || wake.cancel()
        }
    });

    let t = tile(MEDIUM);
    let t = if bar { t.height(UNIT).class("!p-2.5") } else { t };
    let words = div("min-w-0 flex-1").child(title("var(--color-ios-orange)", "Next up"));
    t.view(
        cx,
        div("flex h-full min-w-0 items-center gap-3")
            .class_if(!bar, "py-0.5")
            .child(match next {
                Some(u) => words
                    .child(p("mt-1 min-w-0 truncate font-semibold leading-tight tracking-[-0.01em] text-white text-balance").class(if bar { "text-[13px]" } else { "text-[15px]" }).title(u.title.clone()).child(&u.title))
                    .child((!bar).then(|| p("mt-1 truncate text-[11.5px] leading-none text-white/55").child(&u.when))),
                None => {
                    words.child(p("mt-1.5 text-[12.5px] leading-snug text-white/60 text-pretty").class(if bar { "line-clamp-1" } else { "line-clamp-2" }).child("Nothing scheduled. Add a reminder or connect a calendar."))
                }
            })
            .child(next.map(|u| {
                span("shrink-0 rounded-full bg-[color-mix(in_srgb,var(--color-ios-orange)_22%,transparent)] font-semibold tabular-nums text-[var(--color-ios-orange)]")
                    .class(if bar { "px-2 py-1 text-[11px]" } else { "px-2.5 py-1.5 text-[12px]" })
                    .key(&u.id)
                    .initial(pose().opacity(0).scale(0.92))
                    .animate(pose().opacity(1).scale(1))
                    .transition(body())
                    .child(until(u.at, ms as f64))
            })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::time::{pretend, DAY_MS};
    use chrono::FixedOffset;

    /// 17 November 2026, 10:09:30, a Tuesday.
    const NOW: i64 = 1_794_890_370_000;

    #[test]
    fn time_left_is_to_the_nearest_minute() {
        let at = |secs: i64| until((NOW + secs * 1000) as f64, NOW as f64);
        assert_eq!([at(-5), at(29), at(30), at(25 * 60 + 29), at(59 * 60 + 30), at(65 * 60)], ["Now", "Now", "in 1m", "in 25m", "in 1h", "in 1h 5m"]);
    }

    #[test]
    fn days_have_names_when_they_are_near() {
        pretend(FixedOffset::east_opt(19800), Some("en-US"));
        let now = local(NOW);
        let on = |days: i64| day_heading((NOW + days * DAY_MS) as f64, &now);
        assert_eq!([on(-1), on(0), on(1), on(3)], ["Today", "Today", "Tomorrow", "Friday, Nov 20"]);
    }
}
