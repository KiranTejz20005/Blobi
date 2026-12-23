//! Reminders and tasks, ticked off where they stand.
use super::WidgetData;
use crate::data::planner::until_label;
use crate::kit::time::{local, same_day, say, Fmt, DAY_MS};
use crate::kit::widgets::{span as units, MEDIUM};
use crate::kit::*;
use blobi_ui::ui::*;

/// The system colours a list's circles take in turn, as the Reminders widget's do.
const RING_COLORS: [&str; 3] = ["#0A84FF", "#34C759", "#FF9500"];

/// A 13px circle in a 20px target: drawn small, easy to hit. It fills before the row leaves.
fn tick(cx: &Cx, name: &str, color: &str, on_tick: impl Fn() + 'static) -> Node {
    let cx = &cx.scope("Tick");
    let done = cx.state(|| false);
    let app = cx.app();
    let on = done.get();
    let mut circle = span("grid h-[13px] w-[13px] place-items-center rounded-full border-[1.5px]").css(format!("border-color:{color}")).transition(tween(0.3));
    if on {
        circle = circle.animate(pose().scale([1.0, 1.25, 1.0]).background(color));
    }
    let on_tick = std::rc::Rc::new(on_tick);
    button("grid h-[20px] w-[20px] shrink-0 place-items-center")
        .label(format!("Complete {name}"))
        .on_click(move |ev| {
            ev.stop();
            if !done.get() {
                done.set(true);
                let on_tick = on_tick.clone();
                app.after(0.32, move || on_tick());
            }
        })
        .child(circle.child(on.then(|| icon_stroke("Check", 9.0, 3.4).class("text-black"))))
}

/// When a reminder is: the time today, "Tomorrow", or "Overdue"; and whether it is late.
fn when_short(at: i64, now: i64) -> (String, bool) {
    let day = local(at);
    if at <= now {
        ("Overdue".into(), true)
    } else if same_day(&day, &local(now)) {
        (say(&day, Fmt::Time24), false)
    } else if same_day(&day, &local(now + DAY_MS)) {
        ("Tomorrow".into(), false)
    } else {
        (say(&day, Fmt::MonthShortDay), false)
    }
}

/// Reminders and open tasks in one list, each with its coloured circle and its time.
pub fn reminders(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("RemindersList");
    let now = cx.now(Every::Minute).timestamp_millis();
    struct Row {
        key: String,
        label: String,
        at: Option<f64>,
        done: Box<dyn Fn()>,
    }
    let timed = d.reminders.all().into_iter().map(|r| {
        let (store, id) = (d.reminders.clone(), r.id.clone());
        Row { key: format!("r{}", r.id), label: if r.message.is_empty() { "Reminder".into() } else { r.message }, at: Some(r.at), done: Box::new(move || store.remove(&id)) }
    });
    let open = d.tasks.all().into_iter().filter(|t| !t.done).map(|t| {
        let store = d.tasks.clone();
        Row { key: format!("t{}", t.id), label: t.label, at: None, done: Box::new(move || store.toggle(&t.id)) }
    });
    let rows: Vec<Row> = timed.chain(open).take(4).collect();
    tile(MEDIUM).view(
        cx,
        if rows.is_empty() {
            div("grid h-full place-items-center text-center text-[13px] text-white/60").child("All clear. Nothing to do.")
        } else {
            div("flex h-full flex-col justify-center gap-[6px]").children(rows.into_iter().enumerate().map(|(i, row)| {
                let cx = &cx.scope(&row.key);
                div("flex h-[20px] min-w-0 items-center gap-2")
                    .key(&row.key)
                    .child(tick(cx, &row.label, RING_COLORS[i % RING_COLORS.len()], row.done))
                    .child(span("min-w-0 flex-1 truncate text-[13px] leading-none text-white").child(&row.label))
                    .child(row.at.map(|at| {
                        let (text, late) = when_short(at as i64, now);
                        span("shrink-0 text-[12px] leading-none").class(if late { "font-medium text-ios-orange" } else { "text-white/60" }).title(until_label(at, now as f64)).child(text)
                    }))
            }))
        },
    )
}

pub fn tasks(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("TasksCard");
    let all = d.tasks.all();
    let open: Vec<_> = all.iter().filter(|t| !t.done).collect();
    tile(units(2)).view(
        cx,
        div("flex h-full flex-col")
            .child(
                div("flex items-baseline justify-between")
                    .child(title("var(--color-ios-blue)", "Tasks"))
                    .child((!open.is_empty()).then(|| span("text-[15px] font-semibold leading-none text-white").child(open.len().to_string()))),
            )
            .child(if open.is_empty() {
                div("my-auto flex flex-col items-center gap-1.5")
                    .key("none")
                    .child(
                        span("grid h-[28px] w-[28px] place-items-center rounded-full bg-ios-green")
                            .initial(pose().opacity(0).scale(0.92))
                            .animate(pose().opacity(1).scale(1))
                            .transition(spring(500.0, 18.0))
                            .child(icon_stroke("Check", 15.0, 3.0).class("text-black")),
                    )
                    .child(span("text-[12px] font-medium text-white/80").child(if all.is_empty() { "No tasks yet" } else { "All done" }))
            } else {
                div("mt-2.5 flex min-h-0 flex-col gap-[7px] overflow-hidden").key("open").children(open.iter().take(4).enumerate().map(|(i, t)| {
                    let (store, id) = (d.tasks.clone(), t.id.clone());
                    div("flex min-w-0 items-center gap-1.5")
                        .key(&t.id)
                        .child(tick(&cx.scope(&t.id), &t.label, RING_COLORS[i % RING_COLORS.len()], move || store.toggle(&id)))
                        .child(span("min-w-0 flex-1 truncate text-[12.5px] leading-none text-white").child(&t.label))
                }))
            }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::time::{pretend, HOUR_MS};
    use chrono::FixedOffset;

    #[test]
    fn a_reminder_says_when_as_shortly_as_it_can() {
        pretend(FixedOffset::east_opt(19800), Some("en-US"));
        // 17 November 2026, 10:09:30.
        let now = 1_794_890_370_000;
        let short = |ahead| when_short(now + ahead, now);
        assert_eq!(short(0), ("Overdue".into(), true));
        assert_eq!(short(5 * HOUR_MS), ("15:09".into(), false));
        assert_eq!(short(14 * HOUR_MS), ("Tomorrow".into(), false));
        assert_eq!(short(3 * DAY_MS), ("Nov 20".into(), false));
    }
}
