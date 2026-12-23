//! Every lettered drive and what is free on it, read again every few minutes.
use super::WidgetData;
use crate::data::poll;
use crate::kit::widgets::{span as units, SizeKey, MEDIUM};
use crate::kit::*;
use blobi_ui::ui::*;
use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Disk {
    name: String,
    /// Bytes.
    total: f64,
    free: f64,
}
impl Disk {
    fn used(&self) -> f64 {
        1.0 - self.free / self.total.max(1.0)
    }
    fn color(&self) -> &'static str {
        if self.used() > 0.9 {
            "var(--color-ios-red)"
        } else {
            TEAL
        }
    }
}

const TEAL: &str = "var(--color-ios-teal)";

fn gb(bytes: f64) -> String {
    js::num(js::round(bytes / 1024f64.powi(3)))
}

pub fn storage(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("StorageWidget");
    let size = widget_size(cx, SizeKey::S);
    let disks = poll::<Vec<Disk>>(cx, "system:disks", Some(300.0)).get();
    let reading = || disks.is_none().then(|| span("t-caption").child("Reading…"));
    let dial =
        |d: Option<&Disk>, size, glyph| ring(Ring { size, share: d.map_or(0.0, Disk::used) as f32, color: d.map_or(TEAL, Disk::color).into(), stroke: None }, icon_stroke("HardDrive", glyph, 2.0).class("text-white"));
    let all = disks.as_deref().unwrap_or_default();

    if size == SizeKey::L {
        return tile(MEDIUM).height(units(4)).view(
            cx,
            div("flex h-full flex-col").child(title(TEAL, "Storage")).child(
                div("mt-3 flex flex-1 flex-col justify-start gap-3.5")
                    .children(all.iter().take(6).map(|d| {
                        div("")
                            .key(&d.name)
                            .child(
                                div("flex items-baseline justify-between")
                                    .child(span("text-[13px] font-medium leading-none text-white").child(&d.name))
                                    .child(span("t-caption leading-none").child(gb(d.free)).child(" GB free of ").child(gb(d.total)).child(" GB")),
                            )
                            .child(
                                span("mt-2 block h-[6px] overflow-hidden rounded-full bg-white/[0.14]")
                                    .child(span("block h-full rounded-full").css(format!("background:{}", d.color())).no_initial().animate(pose().width(format!("{}%", js::round(d.used() * 100.0)))).transition(glide())),
                            )
                    }))
                    .child(reading()),
            ),
        );
    }

    if size == SizeKey::M {
        return tile(MEDIUM).view(
            cx,
            div("flex h-full flex-col").child(title(TEAL, "Storage")).child(
                div("flex flex-1 items-center justify-around")
                    .children(all.iter().take(3).map(|d| {
                        div("flex min-w-0 items-center gap-2.5").key(&d.name).child(dial(Some(d), 44.0, 16.0)).child(
                            div("min-w-0")
                                .child(span("block whitespace-nowrap text-[14px] font-semibold leading-none text-white").child(gb(d.free)).child(" GB"))
                                .child(span("t-caption mt-1 block leading-none").child(&d.name).child(" free")),
                        )
                    }))
                    .child(reading()),
            ),
        );
    }

    // The drive Windows is on leads.
    let one = all.iter().find(|d| d.name == "C:").or(all.first());
    tile(TILE).view(
        cx,
        div("flex h-full flex-col")
            .child(title(TEAL, "Storage"))
            .child(
                div("my-auto flex items-center gap-3").child(dial(one, 46.0, 17.0)).child(
                    div("min-w-0")
                        .child(span("block whitespace-nowrap text-[15px] font-semibold leading-none text-white").child(one.map_or("—".into(), |d| format!("{} GB", gb(d.free)))))
                        .child(span("mt-1 block text-[11px] leading-none text-white/60").child("free")),
                ),
            )
            .child(span("text-[11px] leading-none text-white/60").child(one.map_or("Reading…".into(), |d| format!("{} · {} GB", d.name, gb(d.total))))),
    )
}
