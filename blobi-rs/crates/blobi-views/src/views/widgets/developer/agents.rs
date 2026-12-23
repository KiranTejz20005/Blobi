//! Coding agents' sessions.
use super::{empty, list, row_spring, state_dot, WidgetData};
use crate::data::agents::{agents as sessions, Agents, Doing, Session, Source};
use crate::kit::widgets::MEDIUM;
use crate::kit::{tile, title};
use blobi_ui::ui::*;

fn state(s: Doing) -> (&'static str, &'static str) {
    match s {
        Doing::Idle => ("Idle", "bg-white/35"),
        Doing::Working => ("Working", "bg-ios-blue"),
        Doing::Waiting => ("Needs you", "bg-ios-orange"),
        Doing::Done => ("Done", "bg-ios-green"),
    }
}
fn source(s: Source) -> &'static str {
    match s {
        Source::Claude => "Claude",
        Source::Cursor => "Cursor",
        Source::Codex => "Codex",
        Source::Antigravity => "Antigravity",
    }
}

/// What each session is doing, and a permission it is waiting on, which you can allow or deny from
/// here instead of switching to the terminal.
pub fn agents(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("AgentsWidget");
    let agents = sessions(cx);
    let sessions = agents.sessions();
    let waiting = sessions.iter().filter(|s| s.pending.is_some()).count();
    let count = if waiting > 0 {
        Some(span("text-[11px] font-semibold leading-none text-ios-orange").child(waiting.to_string()).child(" waiting"))
    } else {
        let n = sessions.len();
        (n > 0).then(|| span("text-[11px] leading-none text-white/50").child(n.to_string()).child(" ").child(if n == 1 { "session" } else { "sessions" }))
    };
    let body = if agents.connected() == Some(false) {
        let a = agents.clone();
        div("my-auto flex flex-col items-center gap-2 text-center")
            .child(span("text-[12px] leading-snug text-white/70").child("See Claude Code, Cursor, Codex and Antigravity sessions from here."))
            .child(button("rounded-full bg-white px-3 py-1 text-[12px] font-semibold text-black transition-transform active:scale-95").on_click(move |_| a.connect()).child("Connect Claude Code"))
    } else if sessions.is_empty() {
        empty(group().child("No sessions running.").child(br()).child("Start a coding agent."))
    } else {
        list("gap-1.5").child(presence(Leave::Sync).skip_first().children(sessions.iter().map(|s| row(&agents, s))))
    };
    tile(MEDIUM).view(cx, div("flex h-full flex-col").child(div("flex items-baseline justify-between").child(title("var(--color-ios-purple)", "Agents")).child(count)).child(body))
}

fn row(agents: &Agents, s: &Session) -> Node {
    let (doing, dot) = state(s.state);
    let titled = !s.title.is_empty();
    let ask = |id: &str, allow: bool, class: &str, label: &'static str| {
        let (a, id) = (agents.clone(), id.to_string());
        button(format!("h-[24px] flex-1 rounded-full {class} active:scale-95")).on_click(move |_| a.decide(&id, allow, None)).child(label)
    };
    let detail = match &s.pending {
        Some(p) => Some(div("mt-1.5").child(div("truncate text-[11px] leading-tight text-white/70").child(span("font-semibold text-white/90").child(&p.tool)).child(" · ").child(&p.summary)).child(
            div("mt-1.5 flex gap-1.5").child(ask(&p.id, false, "bg-white/[0.12] text-[11.5px] font-semibold text-white transition-[transform,background-color] hover:bg-white/[0.2]", "Deny")).child(ask(
                &p.id,
                true,
                "bg-white text-[11.5px] font-semibold text-black transition-transform",
                "Allow",
            )),
        )),
        None => (!s.detail.is_empty()).then(|| div("mt-1 truncate text-[11px] leading-tight text-white/55").child(&s.detail)),
    };
    div("shrink-0 rounded-[10px] bg-white/[0.07] px-2.5 py-1.5")
        .key(&s.id)
        .layout_position()
        .initial(pose().opacity(0).y(6))
        .animate(pose().opacity(1).y(0))
        .exit(pose().opacity(0))
        .transition(row_spring())
        .child(
            div("flex items-center gap-1.5")
                .child(state_dot(dot, s.state == Doing::Working))
                .child(span("min-w-0 flex-1 truncate text-[12.5px] font-medium leading-none text-white").child(if titled { &s.title } else { &s.name }))
                .child(span("shrink-0 text-[10.5px] leading-none text-white/50").child(source(s.source)).child(" · ").child(if titled { format!("{} · ", s.name) } else { String::new() }).child(doing)),
        )
        .child(detail)
        .child(s.git.as_ref().map(|g| {
            div("mt-1 flex items-center gap-1.5 text-[10.5px] leading-none text-white/45")
                .title(g.files.join("\n"))
                .child(icon_stroke("GitBranch", 11.0, 2.2).class("shrink-0"))
                .child(span("truncate").child(&g.branch))
                .child(span("shrink-0").child("· ").child(if g.changed == 0 { "clean".into() } else { format!("{} changed", g.changed) }))
        }))
}
