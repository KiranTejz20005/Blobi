//! Things to use: notes, sums, search, habits, water, apps, the player.
mod bars;
mod calculator;
mod focus_stats;
mod habits;
mod quick_apps;
mod tip;
mod water;

pub use bars::{converter, now_playing, search};
pub use calculator::calculator;
pub use focus_stats::focus_stats;
pub use habits::habits;
pub use quick_apps::quick_apps;
pub use tip::tip;
pub use water::water;

use super::WidgetData;
use crate::data::planner;
use crate::kit::*;
use blobi_ui::ui::*;

pub fn notes(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("NotesWidget");
    let notes = planner::notes(cx);
    let text = notes.text();
    tile(TILE).view(
        cx,
        div("flex h-full flex-col").stop_clicks().child(title("var(--color-ios-yellow)", "Notes")).child(
            textarea(text, 2, "mt-1.5 min-h-0 w-full flex-1 resize-none bg-transparent text-[12.5px] leading-snug text-white caret-ios-yellow outline-none [scrollbar-width:none] placeholder:text-white/50")
                .label("Notes")
                .max_length(2000)
                .placeholder("Write something")
                .on_change(move |next| notes.edit(&next)),
        ),
    )
}
