//! The dock's glyphs, drawn in the manner of SF Symbols: one weight, round caps and joins, and a
//! filled form for the chosen one (`DockIcons.tsx`). The filled form shows when the `group/rail`
//! button around it is pressed, so a glyph needs no state of its own.
use blobi_ui::ui::*;

/// Cut-outs inside a filled shape are drawn in the selected circle's own white.
const CUT: &str = "var(--cut, #fff)";

const HOUSE: &str = "M4 11.1 11.2 4.6a1.2 1.2 0 0 1 1.6 0L20 11.1V19a1.6 1.6 0 0 1-1.6 1.6h-3.1v-5.4a.6.6 0 0 0-.6-.6H9.3a.6.6 0 0 0-.6.6v5.4H5.6A1.6 1.6 0 0 1 4 19z";
const FOLDER: &str = "M3.6 7.4a2 2 0 0 1 2-2h3.3l2 2.2h7.5a2 2 0 0 1 2 2v7.8a2 2 0 0 1-2 2H5.6a2 2 0 0 1-2-2z";
const HEART: &str = "M12 19.6s-7.2-4.4-7.2-9.7A4.1 4.1 0 0 1 12 7.4a4.1 4.1 0 0 1 7.2 2.5c0 5.3-7.2 9.7-7.2 9.7z";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Home,
    Widgets,
    Tasks,
    Files,
    /// A gear: a ring of eight teeth around a hub.
    Settings,
    Pencil,
    Check,
    Lock,
    Unlocked,
    Power,
    Companion,
    /// Appearance: a disc, half of it filled.
    Look,
    Hourglass,
    Heart,
}

/// 14 px on the dock. `solid` draws the filled form only, whatever is pressed.
pub fn dock_icon(glyph: Glyph, size: f32, solid: bool) -> Node {
    let frame = |class: &'static str, fill: &str| {
        svg(class).view(0.0, 0.0, 24.0, 24.0).size(size, size).attr("fill", fill).attr("stroke", "currentColor").attr("stroke-width", 1.8).attr("stroke-linecap", "round").attr("stroke-linejoin", "round")
    };
    group()
        .child((!solid).then(|| frame("group-aria-pressed/rail:hidden", "none").children(shapes(glyph, false))))
        .child(frame(if solid { "" } else { "hidden group-aria-pressed/rail:block" }, "currentColor").children(shapes(glyph, true)))
}

fn shapes(glyph: Glyph, filled: bool) -> Vec<Node> {
    let path = |d: &str| shape::path().attr("d", d);
    let circle = |r: f32| shape::circle().attr("cx", 12).attr("cy", 12).attr("r", r);
    let rect = |x: f32, y: f32, w: f32, h: f32, r: f32| shape::rect().attr("x", x).attr("y", y).attr("width", w).attr("height", h).attr("rx", r);
    // Lines over the filled shape are cut out of it.
    let cut = |n: Node| if filled { n.attr("stroke", CUT).attr("fill", "none") } else { n };
    match glyph {
        Glyph::Home => vec![path(HOUSE)],
        Glyph::Files => vec![path(FOLDER)],
        Glyph::Heart => vec![path(HEART)],
        Glyph::Widgets => [(4.0, 4.0), (13.5, 4.0), (4.0, 13.5), (13.5, 13.5)].map(|(x, y)| rect(x, y, 6.5, 6.5, 1.8)).into(),
        Glyph::Tasks => vec![circle(8.4), cut(path("m8.4 12.3 2.5 2.5 4.8-5.2"))],
        Glyph::Settings => {
            let teeth = (0..8).map(|i| rect(10.4, 2.6, 3.2, 4.2, 1.1).attr("transform", format!("rotate({} 12 12)", i * 45)));
            if filled {
                std::iter::once(circle(6.2)).chain(teeth).chain([cut(circle(2.2))]).collect()
            } else {
                [circle(5.6), circle(2.1)].into_iter().chain(teeth).collect()
            }
        }
        Glyph::Pencil if filled => vec![path("m5 19 .9-3.9L16.6 4.4a1.9 1.9 0 0 1 2.7 0l.3.3a1.9 1.9 0 0 1 0 2.7L8.9 18.1z"), cut(path("m14.6 6.4 3 3"))],
        Glyph::Pencil => vec![path("m5 19 .9-3.9L16.6 4.4a1.9 1.9 0 0 1 2.7 0l.3.3a1.9 1.9 0 0 1 0 2.7L8.9 18.1zM14.6 6.4l3 3")],
        Glyph::Check => vec![path("m5.5 12.8 4.3 4.3 8.7-9.6").attr("stroke-width", 2.3)],
        Glyph::Lock | Glyph::Unlocked => {
            let shackle = path(if glyph == Glyph::Lock { "M8 10.6V8a4 4 0 0 1 8 0v2.6" } else { "M8 10.6V8a4 4 0 0 1 7.6-1.7" });
            vec![rect(5.0, 10.6, 14.0, 9.8, 2.4), if filled { shackle.attr("fill", "none") } else { shackle }]
        }
        Glyph::Power => vec![path("M12 3.6v7.6"), path("M7.2 6.9a7.6 7.6 0 1 0 9.6 0")],
        Glyph::Companion => {
            let eyes = cut(path("M9.2 12v1.2M14.8 12v1.2"));
            vec![rect(4.5, 6.5, 15.0, 12.5, 4.0), path("M12 6.5V3.8").attr("fill", "none"), if filled { eyes.attr("stroke-width", 2.2) } else { eyes }]
        }
        Glyph::Look if filled => {
            vec![circle(8.2), path("M12 3.8v16.4a8.2 8.2 0 0 1 0-16.4z").attr("fill", "none").attr("stroke", "none"), path("M12 6.4v11.2a5.6 5.6 0 0 1 0-11.2z").attr("stroke", "none").attr("fill", CUT)]
        }
        Glyph::Look => vec![circle(8.2), path("M12 3.8v16.4a8.2 8.2 0 0 0 0-16.4z").attr("fill", "currentColor")],
        Glyph::Hourglass if filled => vec![path("M7.4 4h9.2M7.4 20h9.2"), path("M8.2 4c0 4 2.2 5.4 3.8 8-1.6 2.6-3.8 4-3.8 8h7.6c0-4-2.2-5.4-3.8-8 1.6-2.6 3.8-4 3.8-8z")],
        Glyph::Hourglass => vec![path("M7.4 4h9.2M7.4 20h9.2"), path("M8.2 4c0 4 2.2 5.4 3.8 8-1.6 2.6-3.8 4-3.8 8M15.8 4c0 4-2.2 5.4-3.8 8 1.6 2.6 3.8 4 3.8 8")],
    }
}
