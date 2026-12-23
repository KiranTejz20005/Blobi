//! The machine's own battery, then each Bluetooth device that reports one.
use super::WidgetData;
use crate::kit::widgets::{span as units, SizeKey, MEDIUM};
use crate::kit::*;
use blobi_ui::ui::*;

struct Row {
    name: String,
    /// 0 to 1.
    share: f64,
    charging: bool,
    icon: &'static str,
}

impl Row {
    fn percent(&self) -> String {
        format!("{}%", js::round(self.share * 100.0))
    }
    /// Red when low and not charging.
    fn color(&self) -> &'static str {
        if self.share <= 0.2 && !self.charging {
            "var(--color-ios-red)"
        } else {
            "var(--color-ios-green)"
        }
    }
    fn ring(&self, size: f32, glyph: f32) -> Node {
        let glyph = if self.charging { icon_stroke("Zap", glyph, 2.4).attr("fill", "currentColor").class("text-ios-green") } else { icon_stroke(self.icon, glyph, 2.0).class("text-white") };
        ring(Ring { size, share: self.share as f32, color: self.color().into(), stroke: None }, glyph)
    }
    fn caption(&self) -> &str {
        if self.charging {
            "Charging"
        } else {
            &self.name
        }
    }
}

fn rows(d: &WidgetData, most: usize) -> Vec<Row> {
    let own = d.battery.supported.then(|| Row { name: "This PC".into(), share: d.battery.level, charging: d.battery.charging, icon: "Laptop" });
    let others = d.bluetooth.iter().filter_map(|b| Some(Row { name: b.name.clone(), share: b.battery? / 100.0, charging: false, icon: "Bluetooth" }));
    own.into_iter().chain(others).take(most).collect()
}

pub fn batteries(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("BatteriesWidget");
    let size = widget_size(cx, SizeKey::S);
    let rows = rows(d, if size == SizeKey::L { 6 } else { 4 });
    let name = || title("var(--color-ios-green)", "Batteries");
    let rolls = |row: &Row, class: &str| rolling(&cx.scope(format!("row {}", row.name)), &row.percent(), class, "");

    if rows.is_empty() {
        // A desktop, or a laptop with no Bluetooth devices reporting a charge.
        return tile(if size == SizeKey::S { TILE } else { MEDIUM }).view(
            cx,
            div("flex h-full flex-col")
                .child(name())
                .child(div("my-auto flex flex-col items-center gap-2 text-white/70").child(icon_stroke("Plug", 24.0, 1.8)).child(span("text-center text-[12px] leading-snug").child("Plugged in. No battery to show."))),
        );
    }

    if size == SizeKey::L {
        return tile(MEDIUM).height(units(4)).view(
            cx,
            div("flex h-full flex-col").child(name()).child(div("mt-3 flex flex-1 flex-col justify-start gap-3").children(rows.iter().map(|row| {
                div("flex min-w-0 items-center gap-3").key(&row.name).child(row.ring(38.0, 14.0)).child(
                    div("min-w-0 flex-1")
                        .child(
                            div("flex items-baseline justify-between gap-2")
                                .child(span("truncate text-[13px] font-medium leading-none text-white").child(&row.name))
                                .child(rolls(row, "text-[13px] font-semibold leading-none text-white")),
                        )
                        .child(
                            span("mt-2 block h-[4px] overflow-hidden rounded-full bg-white/[0.14]")
                                .child(span("block h-full rounded-full").css(format!("background:{}", row.color())).no_initial().animate(pose().width(row.percent())).transition(glide())),
                        )
                        .child(row.charging.then(|| span("t-caption mt-1.5 block leading-none").child("Charging"))),
                )
            }))),
        );
    }

    if size == SizeKey::M {
        return tile(MEDIUM).view(
            cx,
            div("flex h-full flex-col").child(name()).child(div("flex flex-1 items-center justify-around").children(rows.iter().map(|row| {
                div("flex w-[58px] min-w-0 flex-col items-center gap-1.5")
                    .key(&row.name)
                    .title(row.name.clone())
                    .child(row.ring(44.0, 15.0))
                    .child(rolls(row, "text-[13px] font-semibold leading-none text-white"))
                    .child(span("t-caption w-full truncate text-center leading-none").child(row.caption()))
            }))),
        );
    }

    let list = if rows.len() <= 2 {
        div("flex h-full flex-col justify-center gap-3").key("list").children(rows.iter().map(|row| {
            div("flex min-w-0 items-center gap-2.5")
                .key(&row.name)
                .child(row.ring(40.0, 15.0))
                .child(div("min-w-0").child(rolls(row, "text-[17px] font-semibold leading-none text-white")).child(span("mt-1 block truncate text-[11px] leading-none text-white/60").child(row.caption())))
        }))
    } else {
        div("grid h-full grid-cols-2 place-items-center").key("grid").children(rows.iter().map(|row| {
            div("flex flex-col items-center gap-[3px]")
                .key(&row.name)
                .title(format!("{} · {}", row.name, row.percent()))
                .child(row.ring(36.0, 13.0))
                .child(span("text-[11px] font-medium leading-none text-white/80").child(js::num(js::round(row.share * 100.0))).child("%"))
        }))
    };
    tile(TILE).view(cx, list)
}
