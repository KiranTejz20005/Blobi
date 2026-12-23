//! The Screen time page (`ScreenTimePanel.tsx`): a ring of the day's apps, the week as bars you can
//! pick, the day by the hour, the numbers that matter, and every app with its own icon.
use crate::data::system::{format_screen_time as span_of, AppTime, ScreenReport};
use crate::data::{poll, read};
use crate::kit::js::round;
use crate::kit::picture;
use crate::kit::time::{at_wall, say, Fmt};
use blobi_ui::ui::*;
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;

fn moves() -> Trans {
    spring(380.0, 36.0)
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
struct Day {
    date: String,
    total: f64,
    apps: Vec<AppTime>,
    /// Use in each hour of the day, when it was recorded.
    hours: Option<Vec<f64>>,
}

fn day_name(date: &str, f: Fmt) -> String {
    let noon = NaiveDate::parse_from_str(date, "%Y-%m-%d").ok().and_then(|d| d.and_hms_opt(12, 0, 0));
    noon.map_or_else(|| date.to_string(), |t| say(&at_wall(t), f))
}
fn narrow_day(date: &str) -> String {
    day_name(date, Fmt::WeekdayShort).chars().take(3).collect()
}
/// As the chart's axis says it: whole hours, or minutes under one.
fn axis(ms: f64) -> String {
    if ms >= 3_600_000.0 {
        format!("{}h", round(ms / 3_600_000.0))
    } else {
        format!("{}m", round(ms / 60_000.0))
    }
}
fn hour_label(h: usize) -> String {
    format!("{}{}", if h.is_multiple_of(12) { 12 } else { h % 12 }, if h < 12 { 'a' } else { 'p' })
}
/// A steady colour for each app's name, so the same app is the same hue everywhere.
fn hue(name: &str) -> u32 {
    name.chars().fold(0, |h, c| (h * 31 + c.encode_utf16(&mut [0; 2])[0] as u32) % 360)
}
fn tint(name: &str, light: u32) -> String {
    format!("hsl({} 62% {light}%)", hue(name))
}

type Icons = HashMap<String, Option<String>>;
/// Each app's own icon, as Windows shows it, asked for once.
fn icons(cx: &Cx, names: Vec<String>) -> State<Icons> {
    let icons = cx.store("screentime icons", Icons::new);
    cx.scope("icons").effect(names.clone(), {
        let (icons, app) = (icons.clone(), cx.app());
        move || {
            let missing: Vec<String> = icons.with(|have| names.into_iter().filter(|n| !have.contains_key(n)).collect());
            if !missing.is_empty() {
                app.ask("screentime:icons", vec![json!(missing)], move |v| {
                    if let Some(mut found) = read::<Icons>(&v) {
                        icons.update(|have| have.extend(missing.into_iter().map(|n| (n.clone(), found.remove(&n).flatten()))));
                    }
                });
            }
        }
    });
    icons
}
fn app_icon(cx: &Cx, name: &str, size: f32, icons: &State<Icons>) -> Node {
    let own = icons.with(|i| i.get(name).cloned().flatten()).and_then(|url| picture(cx, &url));
    match own {
        Some(p) => img(Some(p), "shrink-0 rounded-[8px] object-contain").css(format!("width:{size}px;height:{size}px")),
        None => span("squircle grid shrink-0 place-items-center rounded-[8px] font-semibold text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.22)]")
            .css(format!("width:{size}px;height:{size}px;background:{};font-size:{}px", tint(name, 46), size * 0.45))
            .child(name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()),
    }
}

fn panel(title: &str, right: Option<(&'static str, String)>, content: Node) -> Node {
    let head = (!title.is_empty()).then(|| {
        div("mb-3 flex items-center justify-between")
            .child(h3("text-[10.5px] font-semibold uppercase tracking-[0.08em] text-white/40").child(title))
            .child(right.map(|(what, r)| span("text-[10.5px] text-white/40").child(what).child(r)))
    });
    div("squircle mb-3 rounded-[18px] bg-white/[0.065] p-4 shadow-[inset_0_0_0_1px_rgba(255,255,255,0.07)]").child(head).child(content)
}

struct Slice {
    name: String,
    ms: f64,
    color: String,
}
/// The four biggest, and the rest as one.
fn slices(apps: &[AppTime]) -> Vec<Slice> {
    let mut out: Vec<Slice> = apps.iter().take(4).map(|a| Slice { name: a.name.clone(), ms: a.ms, color: tint(&a.name, 54) }).collect();
    let rest: f64 = apps.iter().skip(4).map(|a| a.ms).sum();
    if rest > 0.0 {
        out.push(Slice { name: "Other".into(), ms: rest, color: "rgba(255,255,255,0.28)".into() });
    }
    out
}
/// The day's share by app, as a ring with the total in its middle.
fn donut(parts: &[Slice], total: f64, label: &str) -> Node {
    const R: f64 = 40.0;
    let round = 2.0 * std::f64::consts::PI * R;
    let circle = || shape::circle().attr("cx", 50).attr("cy", 50).attr("r", R).attr("fill", "none").attr("stroke-width", 11);
    let mut from = 0.0;
    let arcs: Vec<Node> = parts
        .iter()
        .filter(|_| total > 0.0)
        .enumerate()
        .map(|(i, part)| {
            let len = part.ms / total * round;
            let start = from;
            from += len;
            let gap = (len * 0.3).min(2.2);
            circle()
                .key(format!("{i} {}", part.name))
                .attr("stroke", &part.color)
                .attr("stroke-dashoffset", -start)
                .initial(pose().dash_array(format!("0 {round}")))
                .animate(pose().dash_array(format!("{} {round}", (len - gap).max(0.0))))
                .transition(moves())
        })
        .collect();
    div("relative h-[112px] w-[112px] shrink-0").child(svg("h-full w-full -rotate-90").view(0.0, 0.0, 100.0, 100.0).child(circle().attr("stroke", "rgba(255,255,255,0.07)")).children(arcs)).child(
        div("absolute inset-0 grid place-items-center text-center").child(
            div("").child(div("text-[21px] font-semibold leading-none tracking-tight tabular-nums text-white").child(span_of(total))).child(div("mt-1 text-[10px] uppercase tracking-[0.06em] text-white/40").child(label)),
        ),
    )
}

fn stat(label: &str, value: &str, sub: Option<String>, icon: Option<Node>) -> Node {
    div("squircle flex min-w-0 flex-1 items-center gap-2.5 rounded-[14px] bg-white/[0.065] px-3 py-2.5 shadow-[inset_0_0_0_1px_rgba(255,255,255,0.07)]").child(icon).child(
        div("min-w-0")
            .child(div("text-[10px] font-semibold uppercase tracking-[0.06em] text-white/40").child(label))
            .child(div("mt-0.5 truncate text-[15px] font-semibold leading-tight tabular-nums text-white").child(value))
            .child(sub.map(|s| div("truncate text-[10.5px] text-white/45").child(s))),
    )
}

/// That day's apps and hours; today's are asked for again every half minute.
fn detail(cx: &Cx, date: Option<String>, today: bool) -> Option<Day> {
    let cx = &cx.scope("day");
    let (day, turn) = (cx.state(|| None::<Day>), cx.state(|| 0u32));
    let ask = {
        let (day, turn, app) = (day.clone(), turn.clone(), cx.app());
        move |date: &str| {
            let (day, turn, now) = (day.clone(), turn.clone(), turn.get());
            app.ask("screentime:day", vec![json!(date)], move |v| {
                if turn.get() == now {
                    day.put(read(&v));
                }
            });
        }
    };
    cx.effect((date.clone(), today), {
        let (ask, date) = (ask.clone(), date.clone());
        move || {
            turn.quiet(|t| *t += 1);
            if let Some(d) = date {
                ask(&d);
            }
        }
    });
    if let Some(d) = date.filter(|_| today) {
        cx.scope("again").interval(d.clone(), 30.0, move || ask(&d));
    }
    day.get()
}

const LIT: &str = "linear-gradient(180deg, #D79BFF, #8E5BFF)";

fn week(report: &ScreenReport, picked: Option<&str>, average: f64, selected: &State<Option<String>>) -> Node {
    let max = report.week.iter().map(|d| d.ms).fold(1.0, f64::max);
    let top = (max / 3_600_000.0).ceil() * 3_600_000.0;
    let today = report.week.get(6).map(|d| d.date.clone());
    let lines = [0.0, 0.5, 1.0].map(|f| {
        div("absolute inset-x-0 flex items-center gap-2")
            .css(format!("bottom:calc({}% + 15px)", f * 80.0))
            .child(span("w-6 shrink-0 text-right text-[9.5px] tabular-nums text-white/35").child(if f == 0.0 { "0".to_string() } else { axis(top * f) }))
            .child(span("h-px flex-1 bg-white/[0.07]"))
    });
    let days = report.week.iter().map(|day| {
        let on = Some(&*day.date) == picked;
        let height = (day.ms / top * 100.0).max(if day.ms > 0.0 { 3.0 } else { 2.0 }) * 0.8;
        let (selected, date) = (selected.clone(), Some(day.date.clone()).filter(|d| Some(d) != today.as_ref()));
        let bar = span("w-full max-w-[34px] rounded-t-[7px] rounded-b-[3px]")
            .css(if on { format!("background:{LIT};box-shadow:0 6px 18px -6px rgba(166,110,255,0.8)") } else { "background:linear-gradient(180deg, rgba(255,255,255,0.34), rgba(255,255,255,0.14))".into() })
            .initial(pose().height(3))
            .animate(pose().height(format!("{height}%")))
            .transition(moves());
        button("group flex h-full min-w-0 flex-1 flex-col items-center justify-end outline-none")
            .key(&day.date)
            .pressed(on)
            .label(format!("{}: {}", day_name(&day.date, Fmt::WeekdayMonthShortDay), span_of(day.ms)))
            .on_click(move |ev| {
                ev.stop();
                selected.set(date.clone());
            })
            .child(
                div("flex w-full flex-1 flex-col items-center justify-end pb-1.5")
                    .css("min-height:0")
                    .child((on && day.ms > 0.0).then(|| span("mb-1 whitespace-nowrap text-[10px] font-semibold tabular-nums text-white").child(span_of(day.ms))))
                    .child(bar),
            )
            .child(span("h-[14px] text-[10.5px] leading-[14px] transition-colors").class(if on { "font-semibold text-white" } else { "text-white/45 group-hover:text-white/75" }).child(narrow_day(&day.date)))
    });
    let content = div("relative h-[112px] pl-8")
        .children(lines)
        .child((average > 0.0).then(|| div("pointer-events-none absolute left-8 right-0 border-t border-dashed border-white/30").css(format!("bottom:calc({}% + 20px)", average / top * 80.0))))
        .child(div("relative flex h-full items-end gap-2").label("Pick a day").children(days));
    panel("Last 7 days", (average > 0.0).then(|| ("avg ", span_of(average))), content)
}

fn by_hour(hours: &[f64]) -> Option<Node> {
    let max = hours.iter().copied().fold(0.0, f64::max);
    let peak = hours.iter().position(|h| *h == max).filter(|_| max > 0.0)?;
    let bars = hours.iter().enumerate().map(|(h, ms)| {
        let tall = (ms / max.max(1.0) * 100.0).max(if *ms > 0.0 { 4.0 } else { 2.0 });
        div("flex h-full min-w-0 flex-1 items-end").key(h.to_string()).title(format!("{}: {}", hour_label(h), span_of(*ms))).child(
            span("w-full rounded-[3px]")
                .css(format!("background:{}", if h == peak { LIT } else { "rgba(255,255,255,0.22)" }))
                .initial(pose().height(2))
                .animate(pose().height(format!("{tall}%")))
                .transition(moves().delay(h as f32 * 0.008)),
        )
    });
    let content = group()
        .child(div("flex h-[64px] items-end gap-[3px]").label("Screen time by hour").children(bars))
        .child(div("mt-1.5 flex justify-between text-[9.5px] tabular-nums text-white/35").children([0, 6, 12, 18, 0].map(|h| span("").child(hour_label(h)))));
    Some(panel("By hour", Some(("busiest ", hour_label(peak))), content))
}

pub fn screen_time(cx: &Cx) -> Node {
    let cx = &cx.scope("ScreenTimePanel");
    let report = poll::<ScreenReport>(cx, "screentime:report", Some(30.0)).get();
    let selected = cx.state(|| None::<String>);
    let today = report.as_ref().and_then(|r| r.week.get(6)).map(|d| d.date.clone());
    let date = selected.get().or(today.clone());
    let is_today = date == today;
    let day = detail(cx, date.clone(), is_today).unwrap_or_default();
    let week_top = report.as_ref().and_then(|r| r.week_top.clone());
    let icons = icons(cx, day.apps.iter().chain(&week_top).map(|a| a.name.clone()).collect());
    let Some(report) = report else { return div("py-10 text-center text-[12px] text-white/50").child("Loading…") };

    let total_week: f64 = report.week.iter().map(|d| d.ms).sum();
    let counted = report.week.iter().filter(|d| d.ms > 0.0).count();
    let average = if counted > 0 { total_week / counted as f64 } else { 0.0 };
    let (apps, total) = (&day.apps, day.total);
    let biggest = apps.first().map_or(1.0, |a| a.ms);
    let label = match &date {
        _ if is_today => "Today".to_string(),
        Some(d) => narrow_day(d),
        None => String::new(),
    };
    let none = if is_today { "Nothing counted yet today." } else { "Nothing was counted on this day." };
    let ring = slices(apps);
    let against = (is_today && average > 0.0 && total > 0.0).then(|| {
        let over = total >= average;
        span(if over { "text-ios-orange" } else { "text-ios-green" }).child(" · ").child(if over { "▲" } else { "▼" }).child(" ").child(span_of((total - average).abs())).child(" vs average")
    });
    let head = if is_today { "Today".to_string() } else { date.as_deref().map(|d| day_name(d, Fmt::WeekdayMonthShortDay)).unwrap_or_default() };
    let legend = ring.iter().map(|part| {
        div("flex items-center gap-2 text-[12px]")
            .key(&part.name)
            .child(span("h-[8px] w-[8px] shrink-0 rounded-full").css(format!("background:{}", part.color)))
            .child(span("min-w-0 flex-1 truncate text-white/85").child(&part.name))
            .child(span("shrink-0 tabular-nums text-white/55").child(span_of(part.ms)))
    });
    let overview = div("flex items-center gap-4").child(donut(&ring, total, &label)).child(
        div("min-w-0 flex-1")
            .child(div("mb-2 text-[11.5px] text-white/50").child(head).child(against))
            .child(div("flex flex-col gap-1.5").child(ring.is_empty().then(|| span("text-[12px] text-white/50").child(none))).children(legend)),
    );
    let rows =
        apps.iter().enumerate().map(|(i, app)| {
            div("flex items-center gap-3 px-3.5 py-2.5")
                .key(&app.name)
                .layout_position()
                .initial(pose().opacity(0).y(4))
                .animate(pose().opacity(1).y(0))
                .transition(moves().delay(i.min(8) as f32 * 0.025))
                .child(app_icon(cx, &app.name, 30.0, &icons))
                .child(
                    div("min-w-0 flex-1")
                        .child(
                            div("flex items-baseline justify-between gap-2")
                                .child(span("truncate text-[13px] font-medium text-white/95").child(&app.name))
                                .child(span("shrink-0 text-[12px] tabular-nums text-white/65").child(span_of(app.ms))),
                        )
                        .child(div("mt-1.5 h-[4px] rounded-full bg-white/[0.08]").child(
                            div("h-full rounded-full").css(format!("background:{}", tint(&app.name, 54))).initial(pose().width(0)).animate(pose().width(format!("{}%", app.ms / biggest * 100.0))).transition(moves()),
                        )),
                )
                .child(span("w-[34px] shrink-0 text-right text-[11px] tabular-nums text-white/40").child(if total > 0.0 { format!("{}%", round(app.ms / total * 100.0)) } else { String::new() }))
        });
    let most = week_top.as_ref();
    group()
        .child((!report.tracking).then(|| {
            div("squircle mb-3 rounded-[14px] bg-ios-orange/15 px-3.5 py-2.5 text-[12px] leading-snug text-white/80 shadow-[inset_0_0_0_1px_rgba(255,149,0,0.3)]")
                .child("Counting is off, so nothing new is recorded. Turn it on in General.")
        }))
        .child(panel("", None, overview))
        .child(week(&report, date.as_deref(), average, &selected))
        .child(day.hours.as_deref().and_then(by_hour))
        .child(div("mb-3 flex gap-2").child(stat("This week", &span_of(total_week), (counted > 0).then(|| format!("{counted} {} counted", if counted == 1 { "day" } else { "days" })), None)).child(stat(
            "Most used",
            most.map_or("–", |a| &a.name),
            most.map(|a| span_of(a.ms)),
            most.map(|a| app_icon(cx, &a.name, 26.0, &icons)),
        )))
        .child(h3("mb-1.5 px-1 text-[10.5px] font-semibold uppercase tracking-[0.08em] text-white/40").child("Apps · ").child(label.to_lowercase()))
        .child(div("squircle mb-4 divide-y divide-white/[0.06] overflow-hidden rounded-[16px] bg-white/[0.065] shadow-[inset_0_0_0_1px_rgba(255,255,255,0.07)]").child(if apps.is_empty() {
            div("px-3.5 py-5 text-center text-[12px] text-white/50").child(none)
        } else {
            group().children(rows)
        }))
        .child(p("mb-3 px-1 text-[11px] leading-snug text-white/40").child("Counted on this PC from the app in front while you use it. Idle, locked and sleeping time isn’t counted."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_hours_and_days_short() {
        assert_eq!([axis(7_200_000.0), axis(1_800_000.0)], ["2h", "30m"]);
        assert_eq!([0, 6, 12, 18].map(hour_label), ["12a", "6a", "12p", "6p"]);
        assert_eq!(narrow_day("2026-11-17"), "Tue");
    }

    #[test]
    fn the_same_name_has_the_same_hue() {
        // ((67 * 31) + 111) * 31 + … as the original counts.
        assert_eq!(hue("Co"), (67 * 31 + 111) % 360);
    }

    #[test]
    fn the_fifth_app_and_on_are_other() {
        let apps: Vec<AppTime> = (0..6).map(|i| AppTime { name: i.to_string(), ms: 10.0 }).collect();
        let s = slices(&apps);
        assert_eq!((s.len(), &*s[4].name, s[4].ms), (5, "Other", 20.0));
        assert!(by_hour(&[0.0; 24]).is_none());
    }
}
