//! GitHub: the pulse (what needs you, and twenty weeks of contributions) and the contribution graph.
use super::git_parts::*;
use super::WidgetData;
use crate::data::feeds::{contribution_stats, heatmap_cells, sum_last, weeks_that_fit, Checks, GitHubActivity, GitHubDay, GitHubPulse};
use crate::data::poll;
use crate::kit::js::num;
use crate::kit::time::grouped;
use crate::kit::widgets::{span as units, SizeKey, MEDIUM};
use crate::kit::{tile, widget_size};
use blobi_ui::ui::*;
use std::rc::Rc;

/// Seconds between looks.
const EVERY: f64 = 30.0;

struct GitHub {
    pulse: Option<GitHubPulse>,
    activity: Option<GitHubActivity>,
    days: Rc<[GitHubDay]>,
}
fn github(cx: &Cx) -> GitHub {
    let pulse = poll::<GitHubPulse>(cx, "github:get-pulse", Some(EVERY)).get();
    let activity = poll::<GitHubActivity>(cx, "github:get-activity", Some(EVERY)).get();
    let days = activity.as_ref().map(|a| a.days.as_slice()).unwrap_or_default().into();
    GitHub { pulse, activity, days }
}

/// Twenty weeks of seven-pixel squares, two pixels apart: 178 × 61.
const WEEKS: u32 = 20;
const CELL: f32 = 7.0;
const GAP: f32 = 2.0;

fn checks(state: Checks) -> (&'static str, Node) {
    let mark = |name, class: &str| icon_stroke(name, 13.0, 2.4).class(class);
    match state {
        Checks::Success => ("Passing", mark("CheckCircle2", "text-ios-green")),
        Checks::Failure => ("Failing", mark("AlertCircle", "text-ios-red")),
        Checks::Pending => ("Running", mark("Clock", "text-ios-blue")),
        Checks::Unknown => ("No checks", span("h-[7px] w-[7px] rounded-full bg-white/30")),
    }
}

/// One line of the list: an icon, what it is about, and a count or state at the end. All the same
/// height; with an address it opens it.
fn line(cx: &Cx, icon: Node, label: String, mono: bool, url: Option<String>, end: Node) -> Node {
    let app = cx.app();
    button("flex min-h-0 flex-1 items-center justify-between gap-2 rounded-[8px] bg-white/[0.05] px-2 text-left outline-none transition-colors enabled:hover:bg-white/[0.1] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-1 disabled:cursor-default")
        .disabled(url.is_none())
        .on_click(move |_| {
            if let Some(url) = &url {
                open_github(&app, url);
            }
        })
        .child(
            span("flex min-w-0 items-center gap-1.5")
                .child(span("grid h-[14px] w-[14px] shrink-0 place-items-center").child(icon))
                .child(span("t-callout truncate !font-medium text-white/90").class_if(mono, "t-mono").child(label)),
        )
        .child(end)
}

/// GitHub at a glance, 6 × 2. The left column is what needs you (your open pull requests, reviews
/// waiting on you, the default branch's checks); the right is the last twenty weeks of
/// contributions. Both columns share the box's top and bottom edge.
pub fn github_pulse(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("GitHubPulseWidget");
    tile(units(6)).view(cx, pulse_body(cx))
}

fn pulse_body(cx: &Cx) -> Node {
    let GitHub { pulse, activity, days } = github(cx);
    let hovered = cx.state(|| None::<GitHubDay>);
    let Some(pulse) = pulse else { return git_busy(git_mark(), "GitHub", "Reading GitHub…") };
    if !pulse.configured {
        return git_needs(cx, git_mark(), "GitHub", "Add a GitHub token in Settings to see your pull requests, reviews and contributions.");
    }
    if pulse.failed {
        return git_needs(cx, git_mark(), "GitHub", "Can't read GitHub. Check your token in Settings, or your connection.");
    }

    let (pr, review) = (pulse.my_prs.first(), pulse.to_review.first());
    let (state, mark) = checks(pulse.main_branch_ci.state);
    let login = pulse.login.as_ref().filter(|l| !l.is_empty());
    let app = cx.app();
    let profile = login.map(|l| format!("https://github.com/{l}")).map(|url| move || open_github(&app, &url));
    let stars = git_pill(PillTone::Gray).title("Stars across your repositories").child(icon_stroke("Star", 11.0, 2.4).class("fill-white/60 text-white/60")).child(num(pulse.total_stars));
    let count = |tone, n: usize| git_pill(tone).child(n.to_string());
    let branch = &pulse.main_branch_ci.branch;

    let heading = match hovered.get() {
        Some(day) => span("t-callout truncate !font-semibold text-ios-green").child(day_label(&day)).child(" · ").child(day.count.to_string()),
        None => {
            let total: u32 = heatmap_cells(&days, WEEKS).iter().map(|c| c.day.count).sum();
            span("t-callout truncate !leading-none")
                .child(span("font-semibold tabular-nums text-white").child(if activity.is_some() { total.to_string() } else { "—".into() }))
                .child(span("t-caption").child(" in ").child(WEEKS.to_string()).child(" weeks"))
        }
    };

    div("flex h-full select-none gap-3.5 text-white")
        // Left: what needs you.
        .child(
            div("flex min-w-0 flex-1 flex-col gap-2").child(git_header(git_mark(), "GitHub").subtitle(login.map(|l| format!("@{l}"))).on_click(profile).view(Some(stars))).child(
                div("flex min-h-0 flex-1 flex-col gap-1")
                    .child(line(
                        cx,
                        icon_stroke("GitPullRequest", 13.0, 2.2).class("text-ios-blue"),
                        pr.map_or("No open pull requests".into(), |pr| format!("#{} {}", pr.number, pr.title)),
                        false,
                        pr.map(|pr| pr.url.clone()),
                        count(PillTone::Blue, pulse.my_prs.len()),
                    ))
                    .child(line(
                        cx,
                        icon_stroke("Eye", 13.0, 2.2).class("text-ios-purple"),
                        review.map_or("Nothing to review".into(), |r| format!("{}#{}", r.repo.rsplit('/').next().unwrap_or_default(), r.number)),
                        false,
                        review.map(|r| r.url.clone()),
                        count(PillTone::Purple, pulse.to_review.len()),
                    ))
                    .child(line(
                        cx,
                        icon_stroke("GitBranch", 13.0, 2.2).class("text-ios-green"),
                        if branch.is_empty() { "main".into() } else { branch.clone() },
                        true,
                        None,
                        span("t-caption flex shrink-0 items-center gap-1 !leading-none !text-white/75").child(mark).child(state),
                    )),
            ),
        )
        .child(div("w-px shrink-0 self-stretch bg-white/[0.08]"))
        // Right: the last twenty weeks. Its three rows share the box with the left column's.
        .child(
            div("flex shrink-0 flex-col justify-between")
                .css(format!("width:{}px", WEEKS as f32 * CELL + (WEEKS - 1) as f32 * GAP))
                .child(div("flex h-5 items-center").child(heading))
                .child(heatmap(cx, &days, Grid { weeks: WEEKS, cell: CELL, gap: GAP, spread: None }, &hovered))
                .child(heat_legend()),
        )
}

/// A tile's content box: its width less 14px of padding and 1px of border each side.
const INNER: f32 = MEDIUM - 30.0;

/// Contributions, 4 × 2 or 4 × 4. Medium is the heatmap across the full width with the year's total
/// under it; large makes the squares bigger and adds today, the month and the streaks. The grid is
/// as wide as the box, whatever the number of weeks it fits.
pub fn github_graph(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("GitHubGraphWidget");
    tile(MEDIUM).view(cx, graph_body(cx))
}

fn graph_body(cx: &Cx) -> Node {
    const NAME: &str = "Contributions";
    let large = widget_size(cx, SizeKey::M) == SizeKey::L;
    let GitHub { pulse, activity, days } = github(cx);
    let hovered = cx.state(|| None::<GitHubDay>);
    let Some(activity) = activity else { return git_busy(git_mark(), NAME, "Reading GitHub…") };
    if !activity.configured {
        return git_needs(cx, git_mark(), NAME, "Add a GitHub token in Settings to see your contribution graph.");
    }
    if activity.failed {
        return git_needs(cx, git_mark(), NAME, "Can't read GitHub. Check your token in Settings, or your connection.");
    }

    let (current, best, today) = contribution_stats(&days);
    let (cell, gap) = if large { (8.0, 3.0) } else { (6.0, 2.0) };
    let login = pulse.and_then(|p| p.login).filter(|l| !l.is_empty());
    let trailing = match hovered.get() {
        Some(day) => Some(span("t-callout !font-semibold text-ios-green").child(day_label(&day)).child(" · ").child(day.count.to_string())),
        None => (current > 0).then(|| git_pill(PillTone::Orange).child(icon_stroke("Flame", 11.0, 2.4).class("fill-current")).child(current.to_string()).child("-day streak")),
    };
    let (app, url) = (cx.app(), login.as_ref().map_or("https://github.com".into(), |l| format!("https://github.com/{l}")));
    let header = git_header(git_mark(), NAME).subtitle(login.map(|l| format!("@{l}"))).on_click(Some(move || open_github(&app, &url))).view(trailing);
    // The grid fills the box edge to edge: columns spread by a pixel or so rather than leaving a ragged right edge.
    let grid = heatmap(cx, &days, Grid { weeks: weeks_that_fit(INNER, cell, gap), cell, gap, spread: Some(INNER) }, &hovered);
    let year = div("flex items-center justify-between")
        .child(span("t-caption !leading-none").child(span("font-semibold tabular-nums text-white").child(grouped(activity.total_contributions))).child(" in the last year"))
        .child(heat_legend());

    if !large {
        return div("flex h-full select-none flex-col justify-between text-white").child(header).child(grid).child(year);
    }
    let stat = |value: String, label: &str| {
        div("flex min-w-0 flex-col justify-center rounded-[10px] bg-white/[0.05] px-3").child(span("t-headline truncate").child(value)).child(span("t-caption mt-1 truncate !leading-none").child(label))
    };
    let run = |n: u32| format!("{n} {}", if n == 1 { "day" } else { "days" });
    div("flex h-full select-none flex-col gap-3 text-white").child(header).child(grid).child(year).child(
        div("grid min-h-0 flex-1 grid-cols-2 grid-rows-2 gap-2")
            .child(stat(grouped(today as f64), "Today"))
            .child(stat(grouped(sum_last(&days, 30) as f64), "Last 30 days"))
            .child(stat(run(current), "Current streak"))
            .child(stat(run(best), "Longest streak")),
    )
}
