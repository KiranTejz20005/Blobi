//! What goes with the weather: the wind, the air, and the sun's hours.
use super::{city, WidgetData};
use crate::data::feeds;
use crate::kit::sun::{sun_times, Polar};
use crate::kit::time::{local, DAY_MS, HOUR_MS, MINUTE_MS};
use crate::kit::widgets::SizeKey;
use crate::kit::*;
use blobi_ui::ui::*;
use std::f64::consts::PI;

const NO_CITY: &str = "Choose a city in Settings, under Widgets.";

fn compass(degrees: f64) -> &'static str {
    ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][js::round(degrees / 45.0).rem_euclid(8.0) as usize % 8]
}

/// A compass and the wind's speed and direction, from the same forecast as the Weather widget.
pub fn wind(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("WindBar");
    let wind = feeds::weather(cx, d.place.as_ref()).0.map(|w| w.wind);
    let words = match wind {
        Some(w) => div("min-w-0")
            .child(
                span("block text-[22px] font-semibold tabular-nums leading-none text-white")
                    .child(js::num(js::round(w.speed * if d.fahrenheit { 2.236936 } else { 3.6 })))
                    .child(" ")
                    .child(span("text-[13px] font-medium text-white/70").child(if d.fahrenheit { "mph" } else { "km/h" })),
            )
            .child(span("mt-1 block text-[12px] leading-none text-white/60").child(compass(w.from)).child(" wind")),
        None => span("text-[12.5px] leading-snug text-white/60").child(if d.place.is_some() { "Loading…" } else { NO_CITY }),
    };
    bar(
        cx,
        div("flex h-full items-center gap-3 pl-1")
            .child(
                svg("shrink-0")
                    .view(0.0, 0.0, 100.0, 100.0)
                    .size(43.0, 43.0)
                    .label(wind.map_or("Wind".to_string(), |w| format!("Wind from the {}", compass(w.from))))
                    .child(shape::circle().attr("cx", 50).attr("cy", 50).attr("r", 47).attr("fill", "#2c2c2e"))
                    .children((0..24).map(|i| {
                        let quarter = i % 6 == 0;
                        shape::line()
                            .attr("x1", 50)
                            .attr("y1", 7)
                            .attr("x2", 50)
                            .attr("y2", if quarter { 15 } else { 11 })
                            .attr("stroke", "#ffffff")
                            .attr("stroke-opacity", if quarter { 0.7 } else { 0.3 })
                            .attr("stroke-width", if quarter { 3 } else { 2 })
                            .attr("transform", format!("rotate({} 50 50)", i * 15))
                    }))
                    .child(wind.map(|w| {
                        // The arrow points where the wind is going: opposite to where it comes from.
                        shape::g()
                            .css("transform-origin:50px 50px")
                            .initial(pose().rotate(0))
                            .animate(pose().rotate(w.from as f32 + 180.0))
                            .transition(spring(60.0, 14.0))
                            .child(shape::path().attr("d", "M50 22 L60 52 L50 46 L40 52 Z").attr("fill", "#ffffff"))
                    })),
            )
            .child(words),
    )
}

/// The US index's bands, as the EPA names them, and their colours.
fn aqi_band(aqi: f64) -> (&'static str, &'static str) {
    match aqi {
        ..=50.0 => ("Good", "var(--color-ios-green)"),
        ..=100.0 => ("Moderate", "var(--color-ios-yellow)"),
        ..=150.0 => ("Unhealthy for sensitive groups", "var(--color-ios-orange)"),
        ..=200.0 => ("Unhealthy", "var(--color-ios-red)"),
        ..=300.0 => ("Very unhealthy", "var(--color-ios-purple)"),
        _ => ("Hazardous", "#a52a4a"),
    }
}

/// The WHO's bands for the UV index.
fn uv_band(uv: f64) -> &'static str {
    match uv {
        ..3.0 => "Low",
        ..6.0 => "Moderate",
        ..8.0 => "High",
        ..11.0 => "Very high",
        _ => "Extreme",
    }
}

pub fn air(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("AirQualityWidget");
    let size = widget_size(cx, SizeKey::S);
    let feed = feeds::air(cx, d.place.as_ref());
    let lacks = |what: &str| needs(cx, size, "Air quality", "var(--color-ios-green)", what);
    let Some(place) = &d.place else { return lacks(NO_CITY) };
    let Some((data, aqi)) = feed.data.and_then(|a| Some((a.clone(), a.aqi?))) else {
        return lacks(if feed.failed {
            "Can't reach the air readings right now."
        } else if feed.loading {
            "Loading…"
        } else {
            "No reading for this place."
        });
    };
    let (band, color) = aqi_band(aqi);
    let city = city(&place.name);
    let share = (aqi / 300.0).min(1.0) as f32;
    let reading = js::num(js::round(aqi));

    if size == SizeKey::M {
        let whole = |v: Option<f64>| v.map_or("—".to_string(), |v| js::fixed(v, 0));
        let fact = |label: &str, value: String, sub: Option<&str>| {
            div("min-w-0").child(span("t-eyebrow block").child(label)).child(span("t-headline mt-1 block").child(value)).child(sub.map(|s| span("t-caption block truncate leading-tight").child(s)))
        };
        return frame(SizeKey::M).view(
            cx,
            div("flex h-full items-center gap-4")
                .child(
                    div("flex shrink-0 flex-col items-center gap-1.5")
                        .child(ring(Ring { size: 74.0, share, color: color.into(), stroke: Some(7.0) }, rolling(cx, &reading, "t-headline", "")))
                        .child(span("t-caption leading-none").child("AQI · ").child(city)),
                )
                .child(div("flex min-w-0 flex-1 flex-col gap-2.5").child(span("t-title truncate").css(format!("color:{color}")).child(band)).child(
                    div("grid grid-cols-3 gap-2").child(fact("UV", whole(data.uv), data.uv.map(uv_band))).child(fact("PM2.5", whole(data.pm25), Some("µg/m³"))).child(fact("PM10", whole(data.pm10), Some("µg/m³"))),
                )),
        );
    }

    frame(SizeKey::S).view(
        cx,
        div("flex h-full flex-col")
            .child(title_of(color, group().child("Air · ").child(city)))
            .child(
                div("my-auto flex items-center gap-3")
                    .child(ring(Ring { size: 50.0, share, color: color.into(), stroke: None }, rolling(cx, &reading, "text-[15px] font-semibold leading-none text-white", "")))
                    .child(span("t-callout min-w-0 !font-semibold leading-tight text-white").child(band.replace(" for sensitive groups", ""))),
            )
            .child(span("t-caption leading-none").child(data.uv.map_or("US AQI".to_string(), |uv| format!("UV {} · {}", js::fixed(uv, 0), uv_band(uv))))),
    )
}

fn length_label(ms: f64) -> String {
    let hour = HOUR_MS as f64;
    format!("{}h {}m", (ms / hour).floor(), js::round((ms % hour) / MINUTE_MS as f64))
}

pub fn sun(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("SunWidget");
    let size = widget_size(cx, SizeKey::S);
    let wall = cx.now(Every::Minute);
    let now = wall.timestamp_millis() as f64;
    let lacks = |what: &str| needs(cx, size, "Sun", "var(--color-ios-orange)", what);
    let Some(place) = &d.place else { return lacks(NO_CITY) };
    let today = sun_times(&wall, place.lat, place.lon);
    let (Some(sunrise), Some(sunset)) = (today.sunrise, today.sunset) else {
        return lacks(if today.polar == Some(Polar::Day) { "The sun does not set today." } else { "The sun does not rise today." });
    };
    let daylight = sunset - sunrise;
    let up = now >= sunrise && now < sunset;
    let (next, at) = if now < sunrise {
        ("Sunrise", sunrise)
    } else if now < sunset {
        ("Sunset", sunset)
    } else {
        ("Sunrise", sun_times(&local(now as i64 + DAY_MS), place.lat, place.lon).sunrise.unwrap_or(sunrise))
    };
    let glow = |to: u32| Some(format!("linear-gradient(180deg, {}, #1c1c1e {to}%)", if up { "#1a3f6e" } else { "#0b1533" }));
    let left = || format!("{} of daylight left", length_label(sunset - now));

    if size == SizeKey::M {
        // The sun rides an arc from the left horizon to the right; at night it waits at the end it is nearest.
        let t = ((now - sunrise) / daylight).clamp(0.0, 1.0);
        const W: f64 = 254.0;
        const H: f64 = 74.0;
        const RX: f64 = (W - 20.0) / 2.0;
        let x = W / 2.0 - RX * (PI * t).cos();
        let y = H - 8.0 - (H - 18.0) * (PI * t).sin();
        let end = |side: &str, row: &str, name: &'static str, at: f64| {
            div(side.to_string()).child(span(format!("t-eyebrow flex items-center {row}")).child(icon_stroke(name, 11.0, 2.4)).child(name)).child(span("t-title mt-0.5 block").child(clock(at)))
        };
        return frame(SizeKey::M).glow(glow(90)).view(
            cx,
            div("flex h-full flex-col")
                .child(div("flex items-baseline justify-between").child(title_of("var(--color-ios-orange)", group().child("Sun · ").child(city(&place.name)))).child(span("t-caption").child(if up {
                    left()
                } else {
                    format!("{next} {}", clock(at))
                })))
                .child(
                    svg("mt-1")
                        .view(0.0, 0.0, W as f32, H as f32)
                        .css(format!("width:100%;height:{H}px"))
                        .child(shape::line().attr("x1", 0).attr("x2", W).attr("y1", H - 8.0).attr("y2", H - 8.0).attr("stroke", "rgba(255,255,255,0.25)").attr("stroke-width", 1))
                        .child(
                            shape::path()
                                .attr("d", format!("M 10 {} A {RX} {} 0 0 1 {} {}", H - 8.0, H - 18.0, W - 10.0, H - 8.0))
                                .attr("fill", "none")
                                .attr("stroke", "rgba(255,255,255,0.28)")
                                .attr("stroke-width", 1.5)
                                .attr("stroke-dasharray", "3 4"),
                        )
                        .child(shape::circle().attr("cx", x).attr("cy", y).attr("r", if up { 6.0 } else { 4.5 }).attr("fill", if up { "#ffd60a" } else { "rgba(255,255,255,0.5)" })),
                )
                .child(div("mt-auto flex justify-between").child(end("", "gap-1", "Sunrise", sunrise)).child(end("text-right", "justify-end gap-1", "Sunset", sunset))),
        );
    }

    frame(SizeKey::S).glow(glow(95)).view(
        cx,
        div("flex h-full flex-col")
            .child(div("flex items-start justify-between gap-2").child(title("var(--color-ios-orange)", next)).child(icon_stroke(next, 16.0, 2.2).class("shrink-0 text-ios-orange")))
            .child(span("t-headline mt-2 !text-[26px]").child(clock(at)))
            .child(span("t-caption mt-1 leading-tight").child(if up { left() } else { format!("{} of daylight", length_label(daylight)) }))
            .child(span("t-caption mt-auto truncate leading-none").child(if next == "Sunset" { format!("Sunrise was {}", clock(sunrise)) } else { format!("Sunset {}", clock(sunset)) })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readings_fall_in_their_bands() {
        assert_eq!([0.0, 22.5, 240.0, 350.0].map(compass), ["N", "NE", "SW", "N"]);
        assert_eq!([50.0, 50.4, 151.0, 301.0].map(|a| aqi_band(a).0), ["Good", "Moderate", "Unhealthy", "Hazardous"]);
        assert_eq!([2.9, 3.0, 8.0, 11.0].map(uv_band), ["Low", "Moderate", "Very high", "Extreme"]);
        assert_eq!(length_label(5.5 * 3_600_000.0), "5h 30m");
    }
}
