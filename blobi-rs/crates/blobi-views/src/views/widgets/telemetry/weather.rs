//! The forecast for the chosen city, at three sizes.
use super::{city, WidgetData};
use crate::data::feeds;
use crate::kit::time::{local, say, Fmt, HOUR_MS, MINUTE_MS};
use crate::kit::widgets::{span as units, SizeKey, MEDIUM};
use crate::kit::*;
use blobi_ui::ui::*;
use chrono::Timelike;

struct Sky {
    label: &'static str,
    icon: &'static str,
    background: &'static str,
}

/// A WMO weather code as words, an icon and a sky.
fn sky(code: i32, day: bool) -> Sky {
    let either = |a, b| if day { a } else { b };
    let clear = either("linear-gradient(180deg, #1a5fa8, #2a74bc)", "linear-gradient(180deg, #0b1533, #27365f)");
    let cloudy = either("linear-gradient(180deg, #4a5a6c, #66778a)", "linear-gradient(180deg, #1c222c, #363f4d)");
    let wet = either("linear-gradient(180deg, #37475a, #526377)", "linear-gradient(180deg, #161b24, #2c3543)");
    let (label, icon, background) = match code {
        0 | 1 => (either("Sunny", "Clear"), either("Sun", "Moon"), clear),
        2 => ("Partly cloudy", either("CloudSun", "CloudMoon"), clear),
        3 => ("Cloudy", "Cloud", cloudy),
        ..=48 => ("Fog", "CloudFog", cloudy),
        ..=57 => ("Drizzle", "CloudDrizzle", wet),
        ..=67 | 80..=82 => ("Rain", "CloudRain", wet),
        ..=77 | 85 | 86 => ("Snow", "CloudSnow", cloudy),
        _ => ("Thunderstorm", "CloudLightning", wet),
    };
    Sky { label, icon, background }
}

fn hour_label(hour: u32) -> String {
    format!("{} {}", if hour.is_multiple_of(12) { 12 } else { hour % 12 }, if hour < 12 { "AM" } else { "PM" })
}

/// A forecast older than this says so.
const STALE_MS: f64 = 90.0 * MINUTE_MS as f64;

fn ago(ms: f64) -> String {
    let minutes = js::round(ms / MINUTE_MS as f64);
    if minutes < 60.0 {
        format!("{minutes} min ago")
    } else {
        format!("{} h ago", js::round(minutes / 60.0))
    }
}

pub fn weather(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("WeatherWidget");
    let place = d.place.as_ref();
    let (weather, failed) = feeds::weather(cx, place);
    let now = cx.now(Every::Minute).timestamp_millis() as f64;
    let size = widget_size(cx, SizeKey::M);
    let fahrenheit = d.fahrenheit;
    let degrees = move |celsius: f64| format!("{}°", js::num(js::round(if fahrenheit { celsius * 9.0 / 5.0 + 32.0 } else { celsius })));

    let Some(weather) = weather else {
        let why = if place.is_none() {
            "Choose a city in Settings, under Widgets."
        } else if failed {
            "Can't reach the forecast right now."
        } else {
            "Loading…"
        };
        return tile(MEDIUM).view(cx, div("flex h-full flex-col").child(title("var(--color-ios-teal)", "Weather")).child(span("mt-auto text-[12.5px] leading-snug text-white/70").child(why)));
    };

    // A forecast held while offline still shows the hours that are ahead now.
    let ahead: Vec<_> = weather.hours.iter().filter(|h| h.at + HOUR_MS as f64 > now).take(6).collect();
    let (temp, code, day) = ahead.first().copied().or(weather.hours.first()).map_or((weather.temp, weather.code, weather.is_day), |h| (h.temp, h.code, h.is_day));
    let Sky { label, icon, background } = sky(code, day);
    let city = city(place.map_or("", |p| &p.name)).to_string();
    let range = |n: Node| n.child("H:").child(degrees(weather.high)).child(" L:").child(degrees(weather.low));
    let glow = Some(background.to_string());

    if size == SizeKey::S {
        return tile(TILE).glow(glow).view(
            cx,
            div("flex h-full flex-col justify-between text-white")
                .child(div("flex items-start justify-between gap-2").child(span("min-w-0 truncate text-[13px] font-semibold leading-none").child(city)).child(icon_stroke(icon, 16.0, 2.0).class("shrink-0")))
                .child(
                    div("")
                        .child(span("t-display block !text-[40px] !font-normal").child(degrees(temp)))
                        .child(span("mt-1.5 block truncate text-[11.5px] font-medium leading-none").child(label))
                        .child(range(span("mt-1 block text-[11.5px] font-medium leading-none text-white/85"))),
                ),
        );
    }

    let old = now - weather.updated_at;
    let header = div("flex items-start justify-between gap-3")
        .child(
            div("min-w-0")
                .child(span("block truncate text-[13px] font-semibold leading-none").child(city).child((old > STALE_MS).then(|| span("font-normal text-white/75").child(" · ").child(ago(old)))))
                .child(span("t-display mt-1 block !font-normal").class(if size == SizeKey::L { "!text-[40px]" } else { "!text-[30px]" }).child(degrees(temp))),
        )
        .child(
            div("flex shrink-0 flex-col items-end")
                .child(icon_stroke(icon, 16.0, 2.0))
                .child(span("mt-1 text-[11.5px] font-medium leading-none").child(label))
                .child(range(span("mt-1 text-[11.5px] font-medium leading-none"))),
        );

    let hourly = div("flex justify-between").children(ahead.iter().enumerate().map(|(i, h)| {
        div("flex w-[38px] flex-col items-center gap-[5px]")
            .key(h.at as i64)
            .child(span("text-[11px] font-medium leading-none text-white/90").child(if i == 0 { "Now".to_string() } else { hour_label(local(h.at as i64).hour()) }))
            .child(icon_stroke(sky(h.code, h.is_day).icon, 15.0, 2.0))
            .child(span("text-[12px] font-medium leading-none").child(degrees(h.temp)))
    }));

    if size != SizeKey::L {
        return tile(MEDIUM).glow(glow).view(cx, div("flex h-full flex-col justify-between text-white").child(header).child(hourly));
    }

    // The range across the week, so each day's bar sits where it belongs on the scale.
    let lo = weather.days.iter().map(|d| d.low).fold(f64::INFINITY, f64::min);
    let hi = weather.days.iter().map(|d| d.high).fold(f64::NEG_INFINITY, f64::max);
    let wind = js::round(weather.wind.speed * 3.6 * if fahrenheit { 0.621371 } else { 1.0 });
    let facts: Vec<String> =
        [weather.humidity.map(|h| format!("Humidity {}%", js::round(h))), weather.precip.map(|p| format!("Rain {} mm", js::fixed(p, 1))), Some(format!("Wind {wind} {}", if fahrenheit { "mph" } else { "km/h" }))]
            .into_iter()
            .flatten()
            .collect();
    let days = weather.days.iter().enumerate().map(|(i, day)| {
        let (start, long) = if hi == lo { (0.0, 1.0) } else { ((day.low - lo) / (hi - lo), (day.high - day.low) / (hi - lo)) };
        div("flex items-center gap-2 text-[12px] font-medium leading-none")
            .key(day.at as i64)
            .child(span("w-[38px] shrink-0").child(if i == 0 { "Today".to_string() } else { say(&local(day.at as i64), Fmt::WeekdayShort) }))
            .child(icon_stroke(sky(day.code, true).icon, 14.0, 2.0).class("shrink-0"))
            .child(span("w-[28px] shrink-0 text-right text-white/70").child(degrees(day.low)))
            .child(span("relative h-[4px] flex-1 rounded-full bg-white/[0.2]").child(span("absolute inset-y-0 rounded-full bg-white/90").css(format!("left:{}%;width:{}%", start * 100.0, long.max(0.08) * 100.0))))
            .child(span("w-[28px] shrink-0").child(degrees(day.high)))
    });
    tile(MEDIUM).height(units(4)).glow(glow).view(
        cx,
        div("flex h-full flex-col text-white")
            .child(header)
            .child(span("t-caption mt-1.5 block !text-white/80").child(facts.join(" · ")))
            .child(div("mt-2.5").child(hourly))
            .child(div("mt-2.5 flex flex-1 flex-col justify-between border-t border-white/[0.18] pt-1.5").children(days)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_have_a_name_and_an_icon() {
        let names = |day| [0, 2, 3, 45, 55, 61, 81, 73, 86, 95].map(|c| sky(c, day).label);
        assert_eq!(names(true), ["Sunny", "Partly cloudy", "Cloudy", "Fog", "Drizzle", "Rain", "Rain", "Snow", "Snow", "Thunderstorm"]);
        assert_eq!((sky(1, false).label, sky(1, false).icon, sky(2, false).icon), ("Clear", "Moon", "CloudMoon"));
    }

    #[test]
    fn hours_and_ages_read_like_the_original() {
        assert_eq!([0, 9, 12, 15].map(hour_label), ["12 AM", "9 AM", "12 PM", "3 PM"]);
        assert_eq!([95.0, 59.4, 150.0].map(|m| ago(m * 60_000.0)), ["2 h ago", "59 min ago", "3 h ago"]);
    }
}
