//! Bars: the converter, the search box and the player.
use super::super::WidgetData;
use crate::kit::js::{num, precise};
use crate::kit::*;
use blobi_ui::ui::*;
use serde_json::json;

struct Pair {
    from: &'static str,
    to: &'static str,
    /// None for temperatures, which start from different zeros.
    factor: Option<f64>,
}
const PAIRS: [Pair; 5] = [
    Pair { from: "km", to: "mi", factor: Some(0.621371) },
    Pair { from: "kg", to: "lb", factor: Some(2.204623) },
    Pair { from: "cm", to: "in", factor: Some(0.393701) },
    Pair { from: "L", to: "gal", factor: Some(0.264172) },
    Pair { from: "°C", to: "°F", factor: None },
];

/// What was typed on the other side, or None when it is not a number.
fn converted(typed: &str, pair: &Pair, reversed: bool) -> Option<String> {
    let v: f64 = typed.replacen(',', ".", 1).parse().ok()?;
    let out = match (pair.factor, reversed) {
        (None, false) => v * 9.0 / 5.0 + 32.0,
        (None, true) => (v - 32.0) * 5.0 / 9.0,
        (Some(f), false) => v * f,
        (Some(f), true) => v / f,
    };
    Some(num(precise(out, 6)))
}

/// Units, not currency: a number in, the other side out. Tap a unit to change the pair.
pub fn converter(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("ConverterBar");
    let (index, reversed, text) = (cx.state(|| 0usize), cx.state(|| false), cx.state(|| "1".to_string()));
    let (pair, back) = (&PAIRS[index.get()], reversed.get());
    let (near, far) = if back { (pair.to, pair.from) } else { (pair.from, pair.to) };
    let pill = |unit: &'static str| {
        let index = index.clone();
        button("h-[17px] w-[44px] rounded-full bg-[#3a3a3c] text-[11px] font-semibold leading-none text-white transition-colors hover:bg-[#48484a]")
            .label("Change the pair")
            .title("Change the pair")
            .on_click(move |ev| {
                ev.stop();
                index.update(|i| *i = (*i + 1) % PAIRS.len());
            })
            .child(unit)
    };
    let typed = text.get();
    let result = converted(&typed, pair, back).unwrap_or_else(|| "—".into());
    bar(
        cx,
        div("flex h-full items-center gap-3 pl-1.5")
            .stop_clicks()
            .child(
                div("min-w-0 flex-1")
                    .child(
                        input(typed, "block w-full bg-transparent text-[12px] leading-none text-white/60 outline-none")
                            .label(format!("Amount in {near}"))
                            .max_length(12)
                            .on_change(move |s| text.set(s.chars().filter(|c| matches!(c, '0'..='9' | '.' | ',' | '-')).collect())),
                    )
                    .child(span("mt-1 block truncate text-[22px] font-semibold tabular-nums leading-none tracking-[-0.02em] text-white").child(result)),
            )
            .child(div("flex shrink-0 items-center gap-1.5").child(div("flex flex-col items-center gap-[3px]").child(pill(near)).child(pill(far))).child(round(
                Round::new("Swap").size(26.0).tone(Tone::Dark),
                move || reversed.toggle(),
                icon_stroke("ArrowUpDown", 12.0, 2.2),
            ))),
    )
}

/// Opens the search in the default browser; Blobi itself loads nothing.
pub fn search(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("SearchBar");
    let query = cx.state(String::new);
    let go = {
        let (query, app) = (query.clone(), cx.app());
        move || {
            let q = query.get();
            if !q.trim().is_empty() {
                app.invoke("system:search", vec![json!(q)]);
                query.set(String::new());
            }
        }
    };
    let (enter, typed) = (go.clone(), query.get());
    let empty = typed.trim().is_empty();
    bar(
        cx,
        div("flex h-full items-center gap-2.5 pl-1.5")
            .stop_clicks()
            .child(icon("Search", 16.0).class("shrink-0 text-white/60"))
            .child(
                input(typed, "min-w-0 flex-1 bg-transparent text-[14px] text-white outline-none placeholder:text-white/50")
                    .label("Search the web")
                    .max_length(200)
                    .placeholder("Search web…")
                    .on_change(move |s| query.set(s))
                    .on_key(move |ev| {
                        if ev.is("Enter") {
                            enter();
                        }
                    }),
            )
            .child(round(Round::new("Search").size(28.0).tone(Tone::Dark).disabled(empty), go, icon_stroke("ArrowRight", 14.0, 2.4))),
    )
}

pub fn now_playing(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("NowPlayingBar");
    let Some(media) = &d.media else {
        return bar(
            cx,
            div("flex h-full items-center gap-3 pl-1 text-white/60")
                .child(span("grid h-[43px] w-[43px] place-items-center rounded-[9px] bg-[#2c2c2e]").child(icon_stroke("Music", 18.0, 1.8)))
                .child(span("text-[13px]").child("Nothing playing")),
        );
    };
    let progress = if media.duration > 0.0 { (media.position / media.duration).min(1.0) } else { 0.0 };
    let key = |label: &'static str, id: &'static str, size: f32, face: Node| {
        let app = cx.app();
        round(Round::new(label).size(size).tone(Tone::Dark), move || media_key(&app, id), face)
    };
    let art = media.thumbnail_url.as_deref().filter(|u| !u.is_empty());
    bar(
        cx,
        div("flex h-full items-center gap-2.5")
            .child(match art {
                Some(url) => img(picture(cx, url), "h-[43px] w-[43px] shrink-0 rounded-[9px] object-cover"),
                None => span("grid h-[43px] w-[43px] shrink-0 place-items-center rounded-[9px] bg-[#2c2c2e]").child(icon("Music", 18.0)),
            })
            .child(
                div("min-w-0 flex-1")
                    .child(span("block truncate text-[13px] font-semibold leading-tight text-white").child(&media.title))
                    .child(span("block truncate text-[11.5px] leading-tight text-white/60").child(&media.artist))
                    .child(
                        span("mt-1 block h-[3px] overflow-hidden rounded-full bg-white/[0.12]")
                            .child(span("block h-full w-full origin-left rounded-full bg-white/70").no_initial().animate(pose().scale_x(progress as f32)).transition(tween(0.6).ease(LINEAR))),
                    ),
            )
            .child(
                div("flex shrink-0 items-center gap-1")
                    .child(key("Previous track", "previous", 28.0, glyph("SkipBack", 12.0)))
                    .child(key(if media.is_playing { "Pause" } else { "Play" }, "play-pause", 32.0, glyph(if media.is_playing { "Pause" } else { "Play" }, 14.0)))
                    .child(key("Next track", "next", 28.0, glyph("SkipForward", 12.0))),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_go_both_ways() {
        let say = |typed, n: usize, back| converted(typed, &PAIRS[n], back);
        assert_eq!(say("1", 0, false).as_deref(), Some("0.621371"));
        assert_eq!(say("1", 0, true).as_deref(), Some("1.60934"));
        assert_eq!(say("2,5", 1, false).as_deref(), Some("5.51156"));
        assert_eq!((say("-40", 4, false).as_deref(), say("212", 4, true).as_deref()), (Some("-40"), Some("100")));
        assert_eq!([say("", 0, false), say("-", 0, false), say("1-2", 0, false), say("1,2,3", 0, false)], [const { None }; 4]);
    }
}
