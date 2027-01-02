//! The companions, their card on Home, and the one that walks on the desktop.
mod ai_orbs;
mod blobling;
mod claude_glyph;
mod companion;
mod companion_tile;
mod desktop_companion;
mod gaze;
mod mech;
mod mech_sim;
mod mech_skin;
mod pal;
mod time_field;

pub use ai_orbs::{ai_card, provider_width};
pub use blobling::{arrives, blobling, bubble, busy, request, tint_of, Blobling, Mood, ASKING_DIM};
pub use claude_glyph::{claude_glyph, Burst, ASKING, CLAUDE};
pub use companion::{companion, companion_color};
pub use companion_tile::{companion_width, CompanionTile};
pub use desktop_companion::desktop;
pub use mech::pretend_seed;
pub use pal::PalState;
