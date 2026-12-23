//! The card of the widgets that read something real, and what they say when they have nothing
//! (`Frame` and `Needs` in `renderer/components/widgets/NewWidgets.tsx`).
use super::parts::title;
use super::tile::{tile, Tile, TILE};
use super::time::{local, say, Fmt};
use super::widgets::{span as units, SizeKey, MEDIUM};
use blobi_ui::ui::*;

/// The card for a size: small is a square, medium is wide, large is wide and tall.
pub fn frame(size: SizeKey) -> Tile {
    let t = tile(if size == SizeKey::S { TILE } else { MEDIUM });
    if size == SizeKey::L {
        t.height(units(4))
    } else {
        t
    }
}

/// What a widget says when it has nothing to show yet, and what to do about it.
pub fn needs(cx: &Cx, size: SizeKey, name: &str, color: &str, what: &str) -> Node {
    let cx = &cx.scope("Needs");
    frame(size).view(cx, div("flex h-full flex-col").child(title(color, name)).child(span("t-callout mt-auto !font-normal leading-snug text-white/70").child(what)))
}

/// "3:45 PM", from milliseconds.
pub fn clock(ms: f64) -> String {
    say(&local(ms as i64), Fmt::Time)
}
