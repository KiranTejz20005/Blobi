//! The notch's motion language, in one place (`renderer/lib/motion.ts`). Every pill, card and
//! control draws its springs from here so the whole app moves with one voice.
use blobi_ui::ui::{pose, settle, spring, tween, Pose, Prop, Trans};
use blobi_ui::Curve;

/// Strong ease-out, for opacity-only exits and calm moves.
pub const EASE_STRONG: Curve = Curve(0.23, 1.0, 0.32, 1.0);

/// The pill's own body: the notch resizing, a card growing. Snappy, barely overshoots.
pub fn body() -> Trans {
    spring(400.0, 32.0)
}
/// Small glyphs and labels arriving: a little overshoot, the Island's pop.
pub fn pop() -> Trans {
    spring(480.0, 26.0)
}
/// A reading settling on a new value: a bar, a ring. Slow enough to see.
pub fn glide() -> Trans {
    spring(160.0, 24.0)
}
/// A press: fast and stiff, so it feels pushed rather than animated.
pub fn press() -> Trans {
    spring(600.0, 32.0)
}
/// The fluid morph: natural mass with an organic feel.
pub fn fluid() -> Trans {
    spring(380.0, 30.0).mass(0.8)
}
/// The notch shell and everything that travels with it. A resize settles, it does not wobble.
pub fn notch() -> Trans {
    spring(400.0, 38.0)
}
/// The same spring under-damped, for when the pointer left with a flick.
pub fn notch_momentum() -> Trans {
    spring(400.0, 26.0)
}
/// A surface hanging off the notch leaving: faster than it came.
pub fn dock_exit() -> Trans {
    tween(0.16).ease(EASE_STRONG).on(Prop::Opacity, tween(0.1).ease(EASE_STRONG))
}
/// Reduced motion: a short, even tween with no spring.
pub fn calm_tween() -> Trans {
    tween(0.15).ease(EASE_STRONG)
}
/// Short label or digit swap: critically damped, settled in under 300 ms.
pub fn text_swap() -> Trans {
    settle(0.28)
}
/// Glyphs and icons swapping in place.
pub fn glyph_swap() -> Trans {
    settle(0.22)
}
/// Content under the notch shell: arrives just after the morph begins.
pub fn content_reveal() -> Trans {
    settle(0.32)
}
/// Dock and tray circles: a slight delay so the shell leads.
pub fn dock_enter(delay: f32) -> Trans {
    notch().delay(delay)
}
/// Pointer speed (px/ms) above which leaving counts as a flick.
pub const FLICK_SPEED: f32 = 1.2;

/// Stagger for a row of cards or items entering together.
pub fn stagger(index: usize, step: f32) -> f32 {
    index as f32 * step
}

/// An edge of the screen or the notch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Bottom,
}

/// Adds where a surface hanging off the notch starts and returns to: the edge it grew from.
pub fn dock_offset(p: Pose, side: Side) -> Pose {
    match side {
        Side::Bottom => p.y(-10),
        Side::Right => p.x(-10),
        Side::Left => p.x(10),
    }
}

/// How a slot enters from the edge it belongs to: where it starts, where it rests.
pub fn from_edge(side: Side, travel: f32) -> (Pose, Pose) {
    let from = if side == Side::Left { -travel } else { travel };
    (pose().opacity(0).scale(0.92).x(from), pose().opacity(1).scale(1).x(0))
}

/// Closed-bar slots: opacity and a small slide only. (initial, animate, exit, transition)
pub fn bar_slot(calm: bool) -> (Pose, Pose, Pose, Trans) {
    let away = || if calm { pose().opacity(0) } else { pose().opacity(0).x(-8) };
    (away(), pose().opacity(1).x(0), away(), if calm { calm_tween() } else { pop() })
}
