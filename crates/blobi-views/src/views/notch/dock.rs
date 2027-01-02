//! The circles beside or under the notch: places to go, and controls (`ViewSwitcher.tsx`).
use crate::data::agents::Session;
use crate::kit::*;
use crate::views::companion::{blobling, tint_of, Blobling, Mood};
use blobi_ui::ui::*;

const LABEL: &str = "pointer-events-none absolute whitespace-nowrap rounded-full bg-[#16161a]/95 backdrop-blur-xl px-2.5 py-[3.5px] text-[11px] font-semibold tracking-[0.01em] text-white/95 opacity-0 border border-white/15 shadow-[0_8px_24px_rgba(0,0,0,0.75)] transition-[opacity,transform] duration-[140ms] ease-[cubic-bezier(0.23,1,0.32,1)] [@media(hover:hover)_and_(pointer:fine)]:group-hover/rail:opacity-100 [@media(hover:hover)_and_(pointer:fine)]:group-hover/rail:delay-150 group-focus-visible/rail:opacity-100 group-focus-visible/rail:delay-0 group-focus-visible/rail:translate-x-0 group-focus-visible/rail:translate-y-0 z-50";
/// The chosen one's white disc. It glides between the views, which share it.
const DISC: &str = "absolute inset-0 rounded-full bg-white shadow-[0_2px_12px_rgba(255,255,255,0.45),inset_0_1px_0_rgba(255,255,255,0.7)]";

/// A circle's name, shown on the dock's open side after a short hover, the way tooltips wait.
fn name(side: Side, words: &str) -> Node {
    let place = match side {
        Side::Bottom => "left-1/2 top-[calc(100%+10px)] -translate-x-1/2 translate-y-1 [@media(hover:hover)_and_(pointer:fine)]:group-hover/rail:translate-y-0",
        Side::Right => "left-[calc(100%+12px)] top-1/2 -translate-y-1/2 -translate-x-1 [@media(hover:hover)_and_(pointer:fine)]:group-hover/rail:translate-x-0",
        Side::Left => "right-[calc(100%+12px)] top-1/2 -translate-y-1/2 translate-x-1 [@media(hover:hover)_and_(pointer:fine)]:group-hover/rail:translate-x-0",
    };
    span(format!("{LABEL} {place}")).child(words)
}
fn side_key(side: Side) -> &'static str {
    match side {
        Side::Left => "left",
        Side::Right => "right",
        Side::Bottom => "bottom",
    }
}
fn disc(id: &str, side: Side) -> Node {
    span(DISC).shared(format!("{id}-{}", side_key(side))).transition(notch())
}

/// One circle. `disc_id` names the disc it shows when active; those with the same name share it.
pub struct Circle<'a> {
    pub label: &'a str,
    /// None for a plain action, which is neither on nor off.
    pub active: Option<bool>,
    pub disc_id: &'a str,
}
impl<'a> Circle<'a> {
    pub fn action(label: &'a str) -> Circle<'a> {
        Circle { label, active: None, disc_id: "" }
    }
}

pub fn circle(cx: &Cx, side: Side, c: Circle, icon: Node, on_click: impl Fn() + 'static) -> Node {
    let (calm, active) = (cx.calm(), c.active == Some(true));
    let mut b = button(format!(
        "group/rail relative grid h-[var(--dock-btn,24px)] w-[var(--dock-btn,24px)] shrink-0 place-items-center rounded-full outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2 transition-[transform,background-color,color] duration-150 ease-out {} cursor-pointer {}",
        if calm { "" } else { "[@media(hover:hover)_and_(pointer:fine)]:hover:scale-[1.06] active:scale-[0.96]" },
        if active { "text-[var(--dock-active-text)]" } else { "text-white/50 hover:bg-white/[0.12] hover:text-white" }
    ))
    .label(c.label.to_string());
    if let Some(on) = c.active {
        b = b.pressed(on);
    }
    if !calm {
        b = b.while_tap(pose().scale(0.96));
    }
    b.transition(press())
        .on_click(move |e| {
            e.stop();
            on_click();
        })
        .child(active.then(|| disc(c.disc_id, side)))
        .child(span("relative z-10 [transform:scale(var(--dock-icon,1))]").child(icon))
        .child(name(side, c.label))
}

/// Agent chat is the blobling of `lead`, the session that is most in need of a look.
pub fn agent_chat(cx: &Cx, side: Side, active: bool, lead: &Session, on_click: impl Fn() + 'static) -> Node {
    let cx = &cx.scope("AgentChatRailButton");
    let (mood, colour) = (Mood::of(lead), tint_of(lead.source));
    let waiting = mood == Mood::Asking;
    let tint = match (active, waiting) {
        (true, _) => "text-[var(--dock-active-text)] shadow-[0_0_0_1px_rgba(255,255,255,0.35)]",
        (_, true) => "text-[#FFB800] shadow-[0_0_0_1px_rgba(255,184,0,0.45)] hover:bg-[#FFB800]/15",
        _ => "text-white/45 hover:text-white",
    };
    let glyph = blobling(cx, Blobling { source: lead.source, mood, size: 18.0, alive: true });
    let b = button(format!(
        "group/rail relative grid h-[var(--dock-btn,24px)] w-[var(--dock-btn,24px)] shrink-0 place-items-center rounded-full outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2 transition-[transform,background-color,box-shadow,color] duration-150 ease-out {} cursor-pointer {tint}",
        if cx.calm() { "" } else { "[@media(hover:hover)_and_(pointer:fine)]:hover:scale-[1.08] active:scale-[0.96]" },
    ))
    .label("Agent chat")
    .pressed(active)
    .transition(press());
    let b = if cx.calm() { b } else { b.while_tap(pose().scale(0.96)) };
    b.on_click(move |e| {
        e.stop();
        on_click();
    })
    .child(active.then(|| disc("rail-agent-chat", side)))
    .child((!active).then(|| span("absolute inset-0 rounded-full").css(format!("background:{}1f", if waiting { "#FFB800" } else { colour }))))
    .child(span("relative z-10 [transform:scale(1.08)]").child(glyph))
    .child(name(side, "Agent chat"))
}

/// The lock: pinning is something you can see and do.
pub fn lock(cx: &Cx, side: Side, pinned: bool, on_click: impl Fn() + 'static) -> Node {
    let b = button(format!(
        "group/rail relative grid h-[var(--dock-btn,24px)] w-[var(--dock-btn,24px)] shrink-0 place-items-center rounded-full outline-none focus-visible:outline-2 focus-visible:outline-ios-blue transition-[background-color,color,transform] duration-150 ease-out {}",
        if pinned { "bg-white text-black" } else { "text-white/45 [@media(hover:hover)]:hover:bg-white/[0.1] [@media(hover:hover)]:hover:text-white" }
    ))
    .label(if pinned { "Unpin" } else { "Pin open" })
    .pressed(pinned)
    .transition(notch());
    let b = if cx.calm() { b } else { b.while_tap(pose().scale(0.96)) };
    b.on_click(move |e| {
        e.stop();
        on_click();
    })
    .child(span("[transform:scale(var(--dock-icon,1))]").child(dock_icons::dock_icon(if pinned { dock_icons::Glyph::Lock } else { dock_icons::Glyph::Unlocked }, 14.0, false)))
    .child(name(side, if pinned { "Unlock" } else { "Keep open" }))
}
