//! Lines of text that move: a label that rolls when its words change, and one too long for its
//! place that drifts from end to end (`AnimatedPhrase.tsx`, `ScrollingText.tsx`).
use super::motion::{calm_tween, text_swap};
use blobi_ui::ui::*;

/// One line that crossfades and rolls when its words change: the Island's label swap, not a hard cut.
pub fn animated_phrase(cx: &Cx, phrase: &str, class: &str, css: &str) -> Node {
    let calm = cx.calm();
    let mut words = span("inline-block max-w-full truncate").key(phrase).initial(if calm { pose().opacity(0) } else { pose().opacity(0).y("72%") }).animate(pose().opacity(1).y(0)).exit(if calm {
        pose().opacity(0)
    } else {
        pose().opacity(0).y("-72%")
    });
    words = words.transition(if calm { calm_tween() } else { text_swap() }).child(phrase);
    span(format!("relative inline-flex min-w-0 overflow-hidden {class}")).css(css).label(phrase.to_string()).child(presence(Leave::Wait).skip_first().child(words))
}

/// Scrolls its text only when it is too wide, holding still for `pause` seconds at each end and
/// moving `speed` pixels a second between them. Fades at the edges make it one moving line rather
/// than a hard cut.
pub fn scrolling_text(cx: &Cx, text: &str, class: &str, speed: f32, pause: f32) -> Node {
    const FADE: &str = "mask-image:linear-gradient(to right, transparent 0%, black 10%, black 90%, transparent 100%)";
    let cx = &cx.scope("ScrollingText");
    let (room, line) = (cx.handle(), cx.handle());
    let over = line.size().0.round() - room.size().0.round();
    let far = if over > 1.0 && !cx.calm() { over } else { 0.0 };
    let moves = far > 0.0;
    let cycle = far / speed * 2.0 + pause * 2.0;
    div(format!("relative overflow-hidden {class}")).handle(&room).css(if moves { FADE } else { "" }).child(
        span("inline-block whitespace-nowrap will-change-transform")
            .handle(&line)
            .css(if moves { format!("animation:notch-marquee {cycle}s ease-in-out infinite;--marquee-distance:-{far}px") } else { String::new() })
            .child(text),
    )
}
