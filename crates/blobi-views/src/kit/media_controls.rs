//! Previous, play or pause, next (`MediaControls.tsx`).
use super::motion::{press, EASE_STRONG};
use blobi_ui::ui::*;

/// Filled, not stroked: at this size a stroked play triangle reads as a wire.
pub fn glyph(name: &str, size: f32) -> Node {
    icon_stroke(name, size, 0.0).attr("fill", "currentColor")
}

/// `solid` is the main control: a filled disc rather than a bare glyph.
fn control(cx: &Cx, label: &'static str, solid: bool, click: impl Fn() + 'static, face: Node) -> Node {
    let looks = if solid { "w-10 h-10 bg-white text-black hover:bg-white/90" } else { "w-9 h-9 text-white/60 hover:text-white" };
    let b = button(format!("grid place-items-center rounded-full transition-colors {looks} focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2"))
        .label(label)
        .on_click(move |ev| {
            ev.stop();
            click();
        })
        .transition(press())
        .child(face);
    if cx.calm() {
        b
    } else {
        b.while_tap(pose().scale(0.96))
    }
}

/// `command` hears "previous", "playpause" or "next".
pub fn media_controls(cx: &Cx, playing: bool, command: impl Fn(&'static str) + Clone + 'static) -> Node {
    let cx = &cx.scope("MediaControls");
    let face = if playing { glyph("Pause", 19.0) } else { glyph("Play", 19.0).class("translate-x-[1px]") };
    let face = if cx.calm() {
        face
    } else {
        let swap = span("grid place-items-center").key(playing).initial(pose().opacity(0)).animate(pose().opacity(1)).exit(pose().opacity(0)).transition(tween(0.12).ease(EASE_STRONG));
        presence(Leave::Pop).skip_first().child(swap.child(face))
    };
    let on = |what: &'static str| {
        let command = command.clone();
        move || command(what)
    };
    div("flex items-center gap-0.5")
        .child(control(cx, "Previous track", false, on("previous"), glyph("SkipBack", 17.0)))
        .child(control(cx, if playing { "Pause" } else { "Play" }, true, on("playpause"), face))
        .child(control(cx, "Next track", false, on("next"), glyph("SkipForward", 17.0)))
}
