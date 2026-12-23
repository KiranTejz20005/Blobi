//! Prices and headlines.
use super::WidgetData;
use crate::data::feeds::{crypto as prices, news as headlines, Coin};
use crate::kit::js::{fixed, num, round};
use crate::kit::time::money;
use crate::kit::widgets::SizeKey;
use crate::kit::{frame, needs, title, widget_size};
use blobi_ui::ui::*;
use serde_json::json;

const ORANGE: &str = "var(--color-ios-orange)";
const PINK: &str = "var(--color-ios-pink)";

fn price(x: f64, currency: &str) -> String {
    money(
        x,
        &currency.to_uppercase(),
        if x >= 100.0 {
            0
        } else if x >= 1.0 {
            2
        } else {
            4
        },
    )
}

/// Points of a line over `values`, scaled to their own range, two pixels from the top and bottom.
fn trend_points(values: &[f64], width: f64, height: f64) -> String {
    let (lo, hi) = values.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    let range = if hi > lo { hi - lo } else { 1.0 };
    let last = (values.len().max(2) - 1) as f64;
    values.iter().enumerate().map(|(i, v)| format!("{},{}", i as f64 / last * width, height - 2.0 - (v - lo) / range * (height - 4.0))).collect::<Vec<_>>().join(" ")
}

/// A line over `values`: green if it ended up, red if down.
fn trend(values: &[f64], width: f32, height: f32) -> Node {
    let [first, .., last] = values else { return span("").css(format!("width:{width}px;height:{height}px")) };
    svg("").view(0.0, 0.0, width, height).size(width, height).child(
        shape::polyline()
            .attr("points", trend_points(values, width as f64, height as f64))
            .attr("fill", "none")
            .attr("stroke", if last >= first { "var(--color-ios-green)" } else { "var(--color-ios-red)" })
            .attr("stroke-width", 1.5)
            .attr("stroke-linejoin", "round")
            .attr("stroke-linecap", "round"),
    )
}

fn change(value: Option<f64>, class: &str) -> Node {
    let Some(v) = value else { return span(format!("t-caption {class}")).child("—") };
    let (name, color) = if v >= 0.0 { ("TrendingUp", "text-ios-green") } else { ("TrendingDown", "text-ios-red") };
    span(format!("inline-flex items-center gap-0.5 text-[11.5px] font-semibold leading-none {color} {class}")).child(icon_stroke(name, 11.0, 2.6)).child(fixed(v.abs(), 1)).child("%")
}

pub fn crypto(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("CryptoWidget");
    let size = widget_size(cx, SizeKey::M);
    let currency = &d.crypto_currency;
    let feed = prices(cx, &d.crypto_coins, currency);
    let say = |what| needs(cx, size, "Crypto", ORANGE, what);
    if d.crypto_coins.is_empty() {
        return say("Pick coins in Settings, under Widgets.");
    }
    let coins = feed.data.unwrap_or_default();
    let Some(first) = coins.first() else {
        return say(if feed.failed {
            "Can't reach the price feed right now."
        } else if feed.loading {
            "Loading…"
        } else {
            "No prices."
        });
    };

    if size == SizeKey::S {
        return frame(SizeKey::S).view(
            cx,
            div("flex h-full flex-col")
                .child(div("flex items-baseline justify-between gap-2").child(title(ORANGE, first.symbol.as_str())).child(change(first.change, "")))
                .child(span("t-headline mt-2 block truncate !text-[22px]").child(price(first.price, currency)))
                // As wide as the card: the class says so, over the size the picture is drawn for.
                .child(trend(&first.trend, 108.0, 36.0).class("mt-auto").css("width:100%")),
        );
    }

    let large = size == SizeKey::L;
    let (w, h) = if large { (74.0, 28.0) } else { (60.0, 24.0) };
    let row = |c: &Coin| {
        div("flex min-w-0 items-center gap-3")
            .key(&c.id)
            .child(div("min-w-0 flex-1").child(span("block truncate text-[13px] font-semibold leading-none text-white").child(&c.symbol)).child(span("t-caption mt-1 block truncate leading-none").child(&c.name)))
            .child(trend(&c.trend, w, h))
            .child(div("w-[86px] shrink-0 text-right").child(span("block truncate text-[13px] font-semibold leading-none tabular-nums text-white").child(price(c.price, currency))).child(change(c.change, "mt-1")))
    };
    frame(size).view(
        cx,
        div("flex h-full flex-col")
            .child(title(ORANGE, "Crypto"))
            .child(div(format!("mt-2.5 flex flex-1 flex-col {}", if large { "justify-between" } else { "justify-around" })).children(coins.iter().take(if large { 6 } else { 3 }).map(row))),
    )
}

/// How long ago, in one unit: "now", "12m", "3h", "2d".
fn ago(at: f64, now: f64) -> String {
    if at == 0.0 {
        return String::new();
    }
    let minutes = round((now - at) / 60_000.0).max(0.0);
    match minutes {
        m if m < 1.0 => "now".into(),
        m if m < 60.0 => format!("{}m", num(m)),
        m if m < 1440.0 => format!("{}h", num(round(m / 60.0))),
        m => format!("{}d", num(round(m / 1440.0))),
    }
}

pub fn news(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("NewsWidget");
    let size = widget_size(cx, SizeKey::M);
    let now = cx.now(Every::Minute).timestamp_millis() as f64;
    let feed = headlines(cx, d.news_feed.as_deref());
    let say = |what| needs(cx, size, "News", PINK, what);
    if d.news_feed.as_ref().is_none_or(String::is_empty) {
        return say("Pick a news source in Settings, under Widgets.");
    }
    let Some(news) = feed.data else {
        return say(if feed.failed {
            "Can't read that feed. Check it in Settings."
        } else if feed.loading {
            "Loading…"
        } else {
            ""
        });
    };

    let large = size == SizeKey::L;
    let source = news.items.first().map(|i| i.source.as_str()).filter(|s| !s.is_empty()).unwrap_or("News");
    frame(if large { SizeKey::L } else { SizeKey::M }).view(
        cx,
        div("flex h-full flex-col").stop_clicks().child(title(PINK, source)).child(div("mt-2 flex min-h-0 flex-1 flex-col justify-around overflow-hidden").children(
            news.items.iter().take(if large { 6 } else { 3 }).map(|item| {
                let (app, link) = (cx.app(), item.link.clone());
                button("group block w-full min-w-0 rounded-[6px] text-left outline-none focus-visible:outline-2 focus-visible:outline-ios-blue")
                    .key(&item.link)
                    .title("Open in your browser")
                    .on_click(move |_| app.invoke("news:open", vec![json!(link)]))
                    .child(
                        span(format!("block font-medium leading-snug text-white transition-colors group-hover:text-white/75 {}", if large { "line-clamp-2 text-[12.5px]" } else { "truncate text-[12.5px]" }))
                            .child(&item.title),
                    )
                    .child(span("t-caption block leading-tight").child(ago(item.at, now)))
            }),
        )),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ages_take_one_unit() {
        let min = 60_000.0;
        assert_eq!([0.0, 100.0, 1e9 - 20.0 * 1000.0, 1e9 + 5.0 * min].map(|at| ago(at, 1e9)), ["", "12d", "now", "now"]);
        assert_eq!([12.4, 59.6, 90.0, 1440.0 * 2.5].map(|m| ago(1e12, 1e12 + m * min)), ["12m", "1h", "2h", "3d"]);
    }

    #[test]
    fn a_trend_fills_its_box() {
        assert_eq!(trend_points(&[1.0, 3.0, 2.0], 60.0, 24.0), "0,22 30,2 60,12");
        assert_eq!(trend_points(&[5.0, 5.0], 60.0, 24.0), "0,22 60,22");
    }
}
