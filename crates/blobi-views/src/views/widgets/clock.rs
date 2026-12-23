//! Clock faces: the clock at its three sizes, and the world clock.
use crate::kit::time::{say, zone_time, Fmt};
use crate::kit::widgets::{city_label, span as units, SizeKey, MEDIUM};
use crate::kit::*;
use blobi_ui::ui::*;
use chrono::Timelike;
use std::f32::consts::PI;

struct Dial {
    size: f32,
    hour: u32,
    minute: u32,
    second: Option<u32>,
    numerals: bool,
}

/// White by day and dark by night, with an orange second hand when there are seconds.
fn dial(d: Dial) -> Node {
    let day = (6..18).contains(&d.hour);
    let ink = if day { "#000000" } else { "#ffffff" };
    const ORANGE: &str = "var(--color-ios-orange)";
    let turn = |deg: f32| format!("rotate({deg} 50 50)");
    let hand = |y1: f32, y2: f32, color: &str, width: f32, deg: f32| {
        shape::line().attr("x1", 50).attr("y1", y1).attr("x2", 50).attr("y2", y2).attr("stroke", color).attr("stroke-width", width).attr("stroke-linecap", "round").attr("transform", turn(deg))
    };
    let n = d.numerals;
    svg("shrink-0")
        .view(0.0, 0.0, 100.0, 100.0)
        .size(d.size, d.size)
        .child(shape::circle().attr("cx", 50).attr("cy", 50).attr("r", 50).attr("fill", if day { "#ffffff" } else { "#1c1c1e" }))
        .children((0..12).map(|i| {
            if n {
                let a = (i + 1) as f32 * PI / 6.0;
                shape::text()
                    .attr("x", 50.0 + 37.0 * a.sin())
                    .attr("y", 50.0 - 37.0 * a.cos())
                    .attr("fill", ink)
                    .attr("font-size", 12)
                    .attr("font-weight", 600)
                    .attr("text-anchor", "middle")
                    .attr("dominant-baseline", "central")
                    .child((i + 1).to_string())
            } else {
                let quarter = i % 3 == 0;
                shape::line()
                    .attr("x1", 50)
                    .attr("y1", 6)
                    .attr("x2", 50)
                    .attr("y2", if quarter { 15 } else { 11 })
                    .attr("stroke", ink)
                    .attr("stroke-opacity", if quarter { 0.85 } else { 0.4 })
                    .attr("stroke-width", if quarter { 3 } else { 2 })
                    .attr("transform", turn(i as f32 * 30.0))
            }
        }))
        .child(hand(50.0, if n { 28.0 } else { 26.0 }, ink, if n { 3.5 } else { 5.0 }, ((d.hour % 12) as f32 + d.minute as f32 / 60.0) * 30.0))
        .child(hand(50.0, if n { 16.0 } else { 12.0 }, ink, if n { 2.5 } else { 3.5 }, d.minute as f32 * 6.0))
        .child(d.second.map(|s| hand(58.0, 12.0, ORANGE, 1.2, s as f32 * 6.0)))
        .child(shape::circle().attr("cx", 50).attr("cy", 50).attr("r", if d.second.is_some() { 2.4 } else { 3.0 }).attr("fill", if d.second.is_some() { ORANGE } else { ink }))
}

pub fn clock(cx: &Cx, cities: &[String]) -> Node {
    let cx = &cx.scope("ClockWidget");
    let now = cx.now(Every::Second);
    let size = widget_size(cx, SizeKey::S);
    let spoken = say(&now, Fmt::Time);
    let face = |size| dial(Dial { size, hour: now.hour(), minute: now.minute(), second: Some(now.second()), numerals: true });

    if size == SizeKey::S {
        return tile(TILE).class("!p-2.5").view(cx, div("grid h-full place-items-center").label(spoken).child(face(116.0)));
    }

    // "3:45 PM" as the digits and the period apart, so the digits can be big.
    let (digits, period) = spoken.split_once(char::is_whitespace).unwrap_or((&spoken, ""));
    let date = say(&now, Fmt::WeekdayMonthDay);
    let readout = div("min-w-0")
        .child(div("flex items-baseline gap-1.5").child(span("t-display").child(digits)).child((!period.is_empty()).then(|| span("t-callout text-white/60").child(period))))
        .child(span("t-body mt-1.5 block truncate text-white/70").child(&date));
    let whole = format!("{spoken}, {date}");

    if size == SizeKey::M {
        return tile(MEDIUM).view(cx, div("flex h-full items-center gap-4").label(whole).child(face(106.0)).child(readout));
    }

    // Large: this city's clock, and the cities the user keeps under it.
    tile(MEDIUM).height(units(4)).view(
        cx,
        div("flex h-full flex-col").child(div("flex items-center gap-4").label(whole).child(face(118.0)).child(readout)).child(div("mt-auto grid grid-cols-4 gap-1").children(cities.iter().take(4).map(|zone| {
            let (hour, minute, ahead) = zone_time(zone, &now);
            div("flex min-w-0 flex-col items-center")
                .key(zone)
                .child(dial(Dial { size: 50.0, hour, minute, second: None, numerals: false }))
                .child(span("mt-1.5 w-full truncate text-center text-[11.5px] font-medium leading-none text-white").child(city_label(zone)))
                .child(span("t-caption mt-1 whitespace-nowrap leading-none").child(offset_label(ahead)))
        }))),
    )
}

/// "+5:30" or "−8h", the way the Clock app says how far away a city is.
fn offset_label(minutes: i64) -> String {
    if minutes == 0 {
        return "Same time".into();
    }
    let (whole, rest) = (minutes.abs() / 60, minutes.abs() % 60);
    format!("{}{whole}{}", if minutes > 0 { '+' } else { '−' }, if rest > 0 { format!(":{rest:02}") } else { "h".into() })
}

pub fn world_clock(cx: &Cx, cities: &[String]) -> Node {
    let cx = &cx.scope("WorldClockWidget");
    let now = cx.now(Every::Minute);
    tile(MEDIUM).view(
        cx,
        div("flex h-full items-center justify-around").children(cities.iter().map(|zone| {
            let (hour, minute, ahead) = zone_time(zone, &now);
            div("flex w-[60px] min-w-0 flex-col items-center")
                .key(zone)
                .child(dial(Dial { size: 54.0, hour, minute, second: None, numerals: false }))
                .child(span("mt-2 w-full truncate text-center text-[11.5px] font-medium leading-none text-white").child(city_label(zone)))
                .child(span("mt-1 whitespace-nowrap text-[11px] leading-none text-white/60").child(offset_label(ahead)))
        })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_read_like_the_clock_app() {
        assert_eq!([0, 330, -480, -570].map(offset_label), ["Same time", "+5:30", "−8h", "−9:30"]);
    }
}
