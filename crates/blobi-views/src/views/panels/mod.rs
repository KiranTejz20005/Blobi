//! What opens over or out of the notch: the clipboard, dictation, agent chats, moments.
pub mod agent_ask;
pub mod agent_chat;
pub mod anchored_panel;
pub mod capture;
pub mod clipboard;
mod diff_card;
pub mod done;
pub mod flow;
mod markdown;
pub mod pick_up;
pub mod reminder;

use crate::kit::picture;
use crate::views::companion::{companion, PalState};
use blobi_ui::ui::{img, nothing, Cx, Node};

/// The user's photo, or their companion hard at work.
fn avatar(cx: &Cx, look: &str, photo: Option<&str>, class: &'static str, size: f32) -> Node {
    if look == "photo" {
        return photo.map_or_else(nothing, |url| img(picture(cx, url), class));
    }
    companion(cx, look, size, PalState::Working, true, false)
}
