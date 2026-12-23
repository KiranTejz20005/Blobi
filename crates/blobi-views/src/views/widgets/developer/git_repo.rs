//! The repository chosen in Settings.
use super::git_parts::*;
use super::WidgetData;
use crate::data::feeds::{GitRepo, RepoState};
use crate::data::poll;
use crate::kit::tile;
use crate::kit::widgets::MEDIUM;
use blobi_ui::ui::*;

/// The repository, 4 × 2: its name and branch on top, what has changed in the middle (three counts
/// in three equal columns, so they never reflow as numbers change), and the last commit along the
/// bottom. It never claims a clean tree it could not read: no folder, no Git, or a folder that is
/// not a repository each say so.
pub fn git_repo(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("GitRepoWidget");
    tile(MEDIUM).view(cx, body(cx))
}

fn body(cx: &Cx) -> Node {
    const NAME: &str = "Local Git";
    let mark = icon_stroke("FolderGit2", 12.0, 2.2).class("text-ios-purple");
    let Some(repo) = poll::<GitRepo>(cx, "github:get-local-repo", Some(5.0)).get() else {
        return git_busy(mark, NAME, "Reading the repository…");
    };
    let name = if repo.repo_name.is_empty() { NAME } else { &repo.repo_name };
    match repo.state {
        RepoState::Ready => {}
        RepoState::Unset => return git_needs(cx, mark, NAME, "Choose a repository in Settings to see its branch and changes."),
        RepoState::NoGit => return git_needs(cx, mark, name, "Git isn't installed, or isn't on your PATH."),
        RepoState::NotARepo => return git_needs(cx, mark, name, "That folder isn't a Git repository. Choose another in Settings."),
    }

    let moved = |n: u32, tone, name, what: &str| (n > 0).then(|| git_pill(tone).title(format!("{n} to {what}")).child(icon_stroke(name, 11.0, 2.6)).child(n.to_string()));
    let trailing = group()
        .child(moved(repo.ahead, PillTone::Blue, "ArrowUp", "push"))
        .child(moved(repo.behind, PillTone::Orange, "ArrowDown", "pull"))
        .child(git_pill(PillTone::Gray).class("t-mono").title(repo.branch.clone()).child(icon_stroke("GitBranch", 11.0, 2.4).class("shrink-0 text-ios-purple")).child(span("max-w-[84px] truncate").child(&repo.branch)));

    let middle = if repo.clean {
        div("flex items-center gap-2.5 self-stretch rounded-[10px] bg-ios-green/10 px-3 py-2")
            .child(icon_stroke("CheckCircle2", 18.0, 2.2).class("shrink-0 text-ios-green"))
            .child(div("min-w-0").child(span("t-body block !font-semibold !leading-tight text-ios-green").child("Working tree clean")).child(span("t-caption block !leading-tight").child("Nothing to commit")))
    } else {
        let counts = [(repo.modified_count, "Modified", "text-ios-orange"), (repo.staged_count, "Staged", "text-ios-green"), (repo.untracked_count, "Untracked", "text-white")];
        div("grid grid-cols-3 self-stretch rounded-[10px] bg-white/[0.05] py-2").children(counts.into_iter().enumerate().map(|(i, (n, label, tone))| {
            div("flex flex-col items-center")
                .class_if(i > 0, "border-l border-white/[0.08]")
                .key(label)
                .child(span(format!("t-headline {}", if n > 0 { tone } else { "text-white/35" })).child(n.to_string()))
                .child(span("t-caption mt-1 !leading-none").child(label))
        }))
    };

    let commit = match &repo.last_commit {
        Some(c) => group()
            .child(span("t-mono shrink-0 text-[11px] font-semibold text-white/75").child(&c.hash))
            .child(span("t-callout min-w-0 flex-1 truncate !font-normal text-white/85").child(&c.message))
            .child(span("t-caption shrink-0 tabular-nums !leading-none").child(&c.relative_time)),
        None => span("t-caption").child("No commits yet"),
    };

    div("flex h-full select-none flex-col justify-between text-white")
        .child(git_header(mark, &repo.repo_name).tint("bg-ios-purple/15").view(Some(trailing)))
        .child(middle)
        .child(div("flex h-5 items-center gap-1.5 border-t border-white/[0.08] pt-1.5").child(icon_stroke("GitCommit", 13.0, 2.2).class("shrink-0 text-white/55")).child(commit))
}
