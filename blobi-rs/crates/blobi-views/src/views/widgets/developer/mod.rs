//! Agents and tools, GitHub, and what is read from the network.
mod agents;
mod claude_tasks;
mod feeds;
mod git_parts;
mod git_repo;
mod github;
mod tools;

pub use agents::agents;
pub use claude_tasks::claude_tasks;
pub use feeds::{crypto, news};
pub use git_parts::git_mark;
pub use git_repo::git_repo;
pub use github::{github_graph, github_pulse};
pub use tools::{clipboard, cursor, downloads};

use super::WidgetData;
use blobi_ui::ui::*;

/// How the rows of the lists here come, go and change places.
fn row_spring() -> Trans {
    spring(420.0, 36.0)
}

/// "sample-app" of "C:\Work\sample-app".
fn folder_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).find(|p| !p.is_empty()).unwrap_or(path)
}

/// Rows that scroll inside a card, without a bar.
fn list(class: &str) -> Node {
    div(format!("mt-2 flex min-h-0 flex-1 flex-col {class} overflow-y-auto [scrollbar-width:none]"))
}

/// The dot before a session or a task, with a ring spreading from it while it works.
fn state_dot(color: &'static str, working: bool) -> Node {
    span("relative grid h-[8px] w-[8px] shrink-0 place-items-center").child(working.then(|| span("absolute inset-0 animate-ping rounded-full bg-ios-blue/60"))).child(span(format!("h-[8px] w-[8px] rounded-full {color}")))
}

/// A card's one line of text when its list is empty.
fn empty(what: impl IntoNodes) -> Node {
    div("my-auto text-center text-[12px] leading-snug text-white/60").child(what)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_called_by_their_last_part() {
        assert_eq!(["C:\\Work\\app", "/home/me/site/", "C:\\", "\\"].map(folder_name), ["app", "site", "C:", "\\"]);
    }
}
