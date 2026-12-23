//! The words of the song beside the player (`LyricsPanel.tsx`).
use crate::data::media::{active_line, Found, Line};
use blobi_ui::ui::*;

const FADE: &str = "[mask-image:linear-gradient(to_bottom,transparent,black_26%,black_74%,transparent)]";

/// How far each line is from the one being sung decides how much of it you see.
fn emphasis(distance: usize) -> f32 {
    match distance {
        0 => 1.0,
        1 => 0.5,
        2 => 0.32,
        _ => 0.2,
    }
}

/// Timed lyrics carry the current line to the middle as it is sung, with the lines around it
/// receding; the edges fade out so no line is cut off mid-letter. Untimed lyrics scroll on their own.
pub fn lyrics_panel(cx: &Cx, lyrics: &Found, position: f64) -> Node {
    let cx = &cx.scope("LyricsPanel");
    let lyrics = match lyrics {
        Found::Loading => return loading(cx),
        Found::None => {
            return div("grid h-full place-items-center text-center text-[12.5px] font-medium text-white/45").initial(pose().opacity(0)).animate(pose().opacity(1)).child("No lyrics for this song").key("none");
        }
        Found::Some(l) => l,
    };
    match &lyrics.synced {
        Some(lines) => synced(cx, lines, position),
        None => div(format!("h-full overflow-y-auto py-4 pr-1 [scrollbar-width:none] {FADE}"))
            .key("plain")
            .children(lyrics.plain.iter().flatten().enumerate().map(|(i, line)| p("text-[14px] font-semibold leading-snug text-white/70").class(if line.is_empty() { "h-3" } else { "py-[3px]" }).key(i).child(line))),
    }
}

fn loading(cx: &Cx) -> Node {
    let calm = cx.calm();
    div("flex h-full flex-col justify-center gap-3 px-1").key("loading").label("Loading lyrics").children([80, 55, 70].into_iter().enumerate().map(|(i, width)| {
        let bar = span("block h-[10px] rounded-full bg-white/[0.14]").key(i).css(format!("width:{width}%"));
        if calm {
            bar
        } else {
            bar.animate(pose().opacity([0.4, 1.0, 0.4])).transition(tween(1.4).ease(EASE_IN_OUT).forever().delay(i as f32 * 0.15))
        }
    }))
}

fn synced(cx: &Cx, lines: &[Line], position: f64) -> Node {
    let cx = &cx.scope("synced");
    let active = active_line(lines, position).unwrap_or(0);
    // The line you are on is carried to the middle with a settled, critically damped spring.
    let carry = || if cx.calm() { spring(1000.0, 50.0) } else { spring(170.0, 26.0) };
    let (room, shift) = (cx.handle(), cx.state(|| 0.0f32));
    let rows: Vec<Handle> = (0..lines.len()).map(|i| cx.scope(i).handle()).collect();
    // Wrapped lines differ in height, so the middle is measured, not assumed.
    cx.effect((active, lines.to_vec()), {
        let (room, row, shift) = (room.clone(), rows.get(active).cloned(), shift.clone());
        move || {
            if let (Some(room), Some(row)) = (room.laid(), row.and_then(|r| r.laid())) {
                shift.set(room.h / 2.0 - (row.y - room.y + row.h / 2.0));
            }
        }
    });
    div(format!("relative h-full overflow-hidden {FADE}")).key("synced").handle(&room).label("Lyrics").child(div("").no_initial().animate(pose().y(shift.get())).transition(carry()).children(
        lines.iter().zip(&rows).enumerate().map(|(i, (line, row))| {
            p("py-[4px] text-[15px] font-semibold leading-[1.25] tracking-[-0.01em] text-white")
                .key(i)
                .handle(row)
                .css("transform-origin:left center")
                .no_initial()
                // The line being sung is full size and full white; the rest step back.
                .animate(pose().opacity(emphasis(i.abs_diff(active))).scale(if i == active { 1.0 } else { 0.93 }))
                .transition(carry())
                .child(&line.text)
        }),
    ))
}
