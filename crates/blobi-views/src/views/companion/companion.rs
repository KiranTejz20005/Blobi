//! One companion of either kind (`renderer/components/ui/Companion.tsx`).
use super::mech::mech;
use super::pal::{pal, PalState};
use crate::data::settings::PALS;
use blobi_ui::ui::*;

/// The one bot in use, from the bot-avatars package.
const MECH_COLOR: &str = "#95A6C4";

/// A companion's own colour, whichever kind it is.
pub fn companion_color(kind: &str) -> &'static str {
    PALS.iter().find(|p| p.0 == kind).map_or(MECH_COLOR, |p| p.2)
}

/// One companion, `size` pixels wide. `interactive` ones react to the pointer and to being poked;
/// `paused` ones neither blink nor look around.
pub fn companion(cx: &Cx, kind: &str, size: f32, state: PalState, interactive: bool, paused: bool) -> Node {
    if PALS.iter().any(|p| p.0 == kind) {
        pal(cx, kind, size, state, interactive, paused)
    } else {
        mech(cx, size, state, interactive, paused)
    }
}
