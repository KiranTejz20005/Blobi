//! The second thing running, in a circle of its own beside the closed notch, as the Island splits
//! in two (`Satellite.tsx`). Hover it and a small card opens under it with only what belongs to
//! it; the notch itself stays shut.
use super::live::{build_name, countdown, elapsed, small_megabytes, Activity, Live};
use crate::data::agents::{Doing, Session, Source};
use crate::data::planner::{length_seconds, Timer};
use crate::kit::*;
use crate::views::companion::{claude_glyph, Burst, ASKING, CLAUDE};
use blobi_ui::geom::pt;
use blobi_ui::ui::*;
use serde_json::Value;
use std::rc::Rc;

/// The circle is as tall as the closed notch.
const SIZE: f32 = 30.0;
const BLUE: &str = "#0A84FF";
const RED: &str = "#FF453A";
const GREEN: &str = "#34C759";
/// How far the pointer may drift from the circle and its card before the card lets go.
const LEAVE: f32 = 40.0;

/// Each coding tool has its own colour.
pub(super) fn tint_of(s: Source) -> &'static str {
    match s {
        Source::Claude => CLAUDE,
        Source::Antigravity => "#4C9AFF",
        Source::Codex => "#30D5A0",
        Source::Cursor => "#BF5AF2",
    }
}
fn state_name(s: Doing) -> &'static str {
    match s {
        Doing::Idle => "Idle",
        Doing::Working => "Working",
        Doing::Waiting => "Needs you",
        Doing::Done => "Done",
    }
}

/// What the agents' card can ask of the notch.
pub trait Desk {
    fn decide(&self, request: &str, allow: bool);
    /// Bring the question back up in the notch.
    fn ask(&self);
    fn chat(&self, session: &Session);
    fn diff(&self, session: &Session);
}

pub struct Satellite<'a> {
    pub kind: Live,
    /// Which side of the notch it sits on.
    pub side: Side,
    pub timer: &'a Timer,
    /// The session length, for Again.
    pub minutes: f64,
    pub activity: &'a Activity,
    pub agents: &'a [Session],
    /// The session that just finished, for its moment.
    pub finished: Option<&'a Session>,
    /// The companion's colour; None without one, or with a photo.
    pub accent: Option<&'a str>,
    pub desk: Rc<dyn Desk>,
}

/// What a circle is showing: its name, what is in it, and what its card says.
struct Shown {
    label: String,
    face: Node,
    details: Node,
}

/// A small pill in the card.
fn action(label: &str, fill: Option<&str>, on_press: impl Fn() + 'static) -> Node {
    button("h-[24px] rounded-full px-3.5 text-[11.5px] font-semibold leading-none transition-colors")
        .css(fill.map_or("background:rgba(255,255,255,0.1);color:white".into(), |c| format!("background:{c};color:black")))
        .while_tap(pose().scale(0.96))
        .transition(body())
        .on_click(move |e| {
            e.stop();
            on_press();
        })
        .child(label)
}
/// A ring that turns while something is under way and its end is unknown.
fn turning(color: &str) -> Node {
    let circle = |color: &str| shape::circle().attr("cx", 11).attr("cy", 11).attr("r", 9).attr("fill", "none").attr("stroke", color).attr("stroke-width", 2.6);
    svg("")
        .view(0.0, 0.0, 22.0, 22.0)
        .size(22.0, 22.0)
        .animate(pose().rotate(360))
        .transition(tween(1.0).ease(LINEAR).forever())
        .child(circle("rgba(255,255,255,0.14)"))
        .child(circle(color).attr("stroke-linecap", "round").attr("stroke-dasharray", "16 40.55"))
}
fn face() -> Node {
    span("relative grid h-[22px] w-[22px] place-items-center")
}
/// A ring that leaves the circle.
fn ripple(width: f32, color: &str) -> Node {
    span("absolute inset-0 rounded-full").css(format!("box-shadow:inset 0 0 0 {width}px {color}"))
}
/// The small words over a card.
fn over(words: impl Into<String>, color: &str) -> Node {
    span("text-[11px] font-semibold leading-none").css(format!("color:{color}")).child(words.into())
}
fn row(buttons: [Node; 2]) -> Node {
    div("mt-3 flex gap-1.5").children(buttons)
}

fn times_up(s: &Satellite, accent: &str) -> Shown {
    let ripples = (0..2)
        .map(|i| ripple(2.0, GREEN).key(i).initial(pose().scale(1).opacity(0.7)).animate(pose().scale(2.1).opacity(0)).transition(tween(1.1).delay(0.15 + i as f32 * 0.4).repeat(2).repeat_delay(0.5).ease(EASE_OUT)));
    let tick = span("grid place-items-center").initial(pose().opacity(0).scale(0.9)).animate(pose().opacity(1).scale(1)).transition(pop().delay(0.25)).child(icon_stroke("Check", 11.0, 3.4).css(format!("color:{GREEN}")));
    let bell = span("grid place-items-center")
        .initial(pose().rotate(0))
        .animate(pose().rotate([0, -14, 12, -8, 5, 0]))
        .transition(tween(0.7).delay(0.1))
        .child(ring(Ring { size: 24.0, stroke: Some(3.0), share: 1.0, color: GREEN.into() }, tick));
    let (again, dismiss, minutes) = (s.timer.clone(), s.timer.clone(), s.minutes);
    Shown {
        label: "Focus done. Time's up".into(),
        face: face().children(ripples).child(bell),
        details: group().child(over("Done", GREEN)).child(span("mt-1.5 block text-[18px] font-semibold leading-none tracking-[-0.02em] text-white").child("Time's up")).child(row([
            action("Again", Some(accent), move || {
                again.reset();
                again.start(length_seconds(minutes), false);
            }),
            action("Dismiss", None, move || dismiss.reset()),
        ])),
    }
}

fn focusing(s: &Satellite, accent: &str) -> Shown {
    let t = s.timer;
    let paused = !t.running();
    let share = if t.duration_ms() > 0.0 { (t.remaining_ms() / t.duration_ms()).clamp(0.0, 1.0) } else { 1.0 };
    let left = (t.remaining_ms() / 60_000.0).ceil() as i64;
    let glyph = if paused { icon_stroke("Pause", 9.0, 3.0) } else { icon_stroke("Hourglass", 10.0, 2.6) };
    let (flip, reset) = (t.clone(), t.clone());
    Shown {
        label: format!("Focus, {left} {} left", if left == 1 { "minute" } else { "minutes" }),
        face: ring(Ring { size: 24.0, stroke: Some(3.0), share: share as f32, color: accent.to_string() }, glyph.css(format!("color:{accent}"))),
        details: group()
            .child(span("text-[11px] font-semibold leading-none text-white/55").child(if paused { "Paused" } else { "Focusing" }))
            .child(span("mt-1.5 block text-[26px] font-semibold leading-none tabular-nums tracking-[-0.035em]").css(format!("color:{accent}")).child(countdown(t.remaining_ms())))
            .child(row([
                action(if paused { "Resume" } else { "Pause" }, Some(if paused { accent } else { "white" }), move || if paused { flip.start(flip.remaining_ms() / 1000.0, true) } else { flip.stop() }),
                action("Reset", None, move || reset.reset()),
            ])),
    }
}

fn recording(cx: &Cx, a: &Activity) -> Shown {
    let halo = ripple(2.5, RED).animate(pose().scale([1.0, 1.18, 1.0]).opacity([1.0, 0.45, 1.0])).transition(tween(1.4).ease(EASE_IN_OUT).forever());
    Shown {
        label: "Screen recording".into(),
        face: face().child(halo).child(span("h-[9px] w-[9px] rounded-full").css(format!("background:{RED}"))),
        details: group()
            .child(over("Recording", RED))
            .child(span("mt-1.5 block text-[26px] font-semibold leading-none tabular-nums tracking-[-0.035em] text-white").child(a.recording.as_ref().map(|r| so_far(cx, r.since))))
            .child(span("mt-2 block truncate text-[11.5px] leading-none text-white/55").child(a.recording.as_ref().map(|r| r.name.clone()).unwrap_or_default())),
    }
}
/// How long something has been going.
fn so_far(cx: &Cx, since: i64) -> Node {
    text(elapsed(since, cx.now(Every::Second).timestamp_millis()))
}

fn building(cx: &Cx, a: &Activity) -> Shown {
    let name = a.build.as_ref().map_or("Project Build".into(), |b| build_name(&b.name));
    let time = a.build.as_ref().map(|b| so_far(cx, b.since));
    Shown { label: format!("{name}, building"), ..working("Hammer", 2.6, "Building", &name, time) }
}
fn downloading(a: &Activity) -> Shown {
    let name = a.download.as_ref().map_or("", |d| &d.name);
    let size = a.download.as_ref().map(|d| text(small_megabytes(d.bytes)));
    Shown { label: format!("Downloading {name}").trim().into(), ..working("Download", 2.8, "Downloading", name, size) }
}
fn working(glyph: &str, stroke: f32, doing: &str, name: &str, amount: Option<Node>) -> Shown {
    Shown {
        label: String::new(),
        face: face().child(span("absolute inset-0").child(turning(BLUE))).child(icon_stroke(glyph, 9.0, stroke).css(format!("color:{BLUE}"))),
        details: group()
            .child(over(doing, BLUE))
            .child(span("mt-1.5 block truncate text-[15px] font-semibold leading-tight text-white").child(name))
            .child(span("mt-1 block text-[18px] font-semibold leading-none tabular-nums text-white/80").child(amount)),
    }
}

fn agents(cx: &Cx, s: &Satellite, close: Rc<dyn Fn()>) -> Shown {
    let calm = cx.calm();
    // Only the sessions that are running.
    let running: Vec<&Session> = s.agents.iter().filter(|a| a.running()).collect();
    let waiting = running.iter().filter(|a| a.state == Doing::Waiting).count();
    let lead = running.iter().find(|a| a.state == Doing::Waiting).or(running.iter().find(|a| a.state == Doing::Working)).or(running.first());

    // The last running session just finished: its moment, in its own colour, before the circle lets go.
    if let (true, Some(done)) = (running.is_empty(), s.finished) {
        let tint = tint_of(done.source);
        // Two rings leave the circle once, then it rests.
        let ripples = (0..if calm { 0 } else { 2 })
            .map(|i| ripple(1.5, tint).key(i).initial(pose().scale(0.9).opacity(0.8)).animate(pose().scale(2.2).opacity(0)).transition(tween(1.0).delay(0.2 + i as f32 * 0.22).ease(EASE_OUT)));
        let tick = span("grid place-items-center")
            .initial(pose().opacity(0).scale(0.9).rotate(-30))
            .animate(pose().opacity(1).scale(1).rotate(0))
            .transition(pop().delay(0.08))
            .child(icon_stroke("Check", 12.0, 3.4).css(format!("color:{tint}")));
        let named = !done.name.is_empty() && !done.title.is_empty();
        return Shown {
            label: format!("{} finished", done.source.name()),
            face: face().children(ripples).child(ring(Ring { size: 24.0, stroke: Some(2.6), share: 1.0, color: tint.into() }, tick)),
            details: group().child(over("Done", GREEN)).child(span("mt-1.5 block truncate text-[14px] font-semibold leading-tight text-white").child(about(done))).child(
                span("mt-1 block truncate text-[11px] leading-tight text-white/50")
                    .child(span("font-semibold").css(format!("color:{tint}")).child(done.source.name()))
                    .child(named.then(|| text(format!(" · {}", done.name)))),
            ),
        };
    }

    let needs = waiting > 0;
    let own = tint_of(lead.map_or(Source::Claude, |a| a.source));
    let mark = if needs { ASKING } else { own };
    // Another session finished while some still run: one ring leaves the burst in its colour.
    let passed = s.finished.filter(|_| !calm).map(|f| ripple(1.5, tint_of(f.source)).key(f.id.clone()).initial(pose().scale(0.9).opacity(0.9)).animate(pose().scale(2.1).opacity(0)).transition(tween(0.9).ease(EASE_OUT)));
    // Asking, a ring leaves the burst on every beat: it wants an answer.
    let beat = needs.then(|| {
        let r = ripple(1.5, ASKING).key("beat").initial(pose().scale(0.8).opacity(0.7));
        if calm {
            r.animate(pose().scale(1.15).opacity(0.35)).transition(instant())
        } else {
            r.animate(pose().scale(1.7).opacity(0)).transition(tween(1.5).ease(EASE_OUT).forever())
        }
    });
    // More than one running: a count springs in on the corner, in the lead's colour.
    let count = (running.len() > 1).then(|| {
        span("absolute -bottom-1.5 -right-2 grid h-[13px] min-w-[13px] place-items-center rounded-full px-[3px] text-[8.5px] font-bold leading-none text-black")
            .key("count")
            .css(format!("background:{mark}"))
            .initial(pose().scale(0.9).opacity(0))
            .animate(pose().scale(1).opacity(1))
            .exit(pose().scale(0.9).opacity(0))
            .transition(pop())
            .child(running.len().to_string())
    });
    let at_work = running.iter().filter(|a| a.state == Doing::Working).count();
    let sum = match (needs, waiting, running.len()) {
        (true, 2.., _) => format!("{waiting} need you"),
        (true, ..) => "Needs you".into(),
        (_, _, n @ 2..) => format!("{n} sessions · {at_work} working"),
        _ => "Working".into(),
    };
    let list = running.iter().enumerate().map(|(i, a)| agent_card(&cx.scope(a.id.clone()), a, i, calm, &s.desk, &close));
    Shown {
        label: if needs { "An agent needs you" } else { "An agent is working" }.into(),
        face: face().child(passed).child(beat).child(claude_glyph(cx, 22.0, if needs { Burst::Asking } else { Burst::Working }, Some(mark))).child(presence(Leave::Sync).child(count)),
        details: group().child(over(sum, if needs { ASKING } else { CLAUDE })).child(div("mt-2 flex max-h-[260px] flex-col gap-2 overflow-y-auto [scrollbar-width:none]").child(presence(Leave::Pop).children(list))),
    }
}

/// What a session is about: its first prompt, or its folder.
fn about(a: &Session) -> String {
    if a.title.is_empty() {
        a.name.clone()
    } else {
        a.title.clone()
    }
}

fn agent_card(cx: &Cx, a: &Session, i: usize, calm: bool, desk: &Rc<dyn Desk>, close: &Rc<dyn Fn()>) -> Node {
    let tint = tint_of(a.source);
    let (from, to) = if calm { (pose().opacity(0), pose().opacity(0)) } else { (pose().opacity(0).y(-8).scale(0.94).blur(4), pose().opacity(0).scale(0.94).blur(4).with(tween(0.16))) };
    // Each of these also folds the card away.
    let go = |diff: bool| {
        let (a, desk, close) = (a.clone(), desk.clone(), close.clone());
        move |e: &mut Ev| {
            e.stop();
            close();
            if diff {
                desk.diff(&a)
            } else {
                desk.chat(&a)
            }
        }
    };
    let mark = if a.state == Doing::Waiting { claude_glyph(cx, 15.0, Burst::Asking, Some(ASKING)) } else { claude_glyph(cx, 15.0, Burst::Working, Some(tint)) };
    let named = !a.name.is_empty() && !a.title.is_empty();
    let has_diff = a.latest_diff.is_some() || a.diffs.as_ref().is_some_and(|d| !d.is_empty());
    let head = div("flex items-center justify-between gap-2")
        .child(
            div("flex items-center gap-2 min-w-0")
                .child(span("grid h-[20px] w-[20px] shrink-0 place-items-center rounded-full").css(format!("background:{tint}25")).child(mark))
                .child(
                    div("min-w-0").child(span("block truncate text-[12.5px] font-semibold leading-tight text-white group-hover/agent:text-white transition-colors").child(about(a))).child(
                        span("mt-0.5 block truncate text-[10.5px] leading-tight text-white/55")
                            .child(span("font-semibold").css(format!("color:{tint}")).child(a.source.name()))
                            .child(text(format!(" · {}", state_name(a.state))))
                            .child((a.subagents > 0).then(|| text(format!(" · {} {}", a.subagents, if a.subagents == 1 { "subagent" } else { "subagents" }))))
                            .child(named.then(|| text(format!(" · {}", a.name)))),
                    ),
                ),
        )
        .child(
            div("flex items-center gap-1.5 shrink-0")
                .child(has_diff.then(|| {
                    button("flex items-center gap-1 rounded-full bg-emerald-500/15 [@media(hover:hover)]:hover:bg-emerald-500/25 px-2.5 py-1 text-[11px] font-semibold text-emerald-300 transition-[background-color,color,transform] duration-150 ease-out border border-emerald-500/20 shadow-xs")
                        .while_tap(pose().scale(0.96))
                        .title("View live code diff")
                        .on_click(go(true))
                        .child(span("font-mono text-[10px]").child("±"))
                        .child(span("").child("Diff"))
                }))
                .child(
                    button("flex items-center gap-1 rounded-full bg-white/[0.1] [@media(hover:hover)]:hover:bg-white/[0.22] px-2.5 py-1 text-[11px] font-semibold text-white/90 [@media(hover:hover)]:hover:text-white transition-[background-color,color,transform] duration-150 ease-out shadow-xs")
                        .while_tap(pose().scale(0.96))
                        .on_click(go(false))
                        .child(icon("MessageSquare", 11.0).class("text-white/70"))
                        .child(span("").child("Chat")),
                ),
        );
    let changed = a.latest_diff.as_ref().map(|d| {
        div("mt-1.5 flex items-center justify-between gap-1.5 text-[10.5px] font-mono px-2 py-1 rounded-lg bg-black/40 border border-white/[0.08] hover:border-emerald-500/30 transition-colors")
            .on_click(go(true))
            .child(span("text-white/70 truncate").child(d.file_name.clone()))
            .child(div("flex items-center gap-1 shrink-0 font-semibold").child(span("text-emerald-400").child(format!("+{}", d.added))).child(span("text-rose-400").child(format!("−{}", d.removed))))
    });
    let asks = match &a.pending {
        Some(p) => {
            let question = p.questions.is_some();
            let words = match (question, p.summary.is_empty()) {
                (true, _) => p.summary.clone(),
                (_, true) => p.tool.clone(),
                _ => format!("{} · {}", p.tool, p.summary),
            };
            let decide = |allow: bool| {
                let (desk, id) = (desk.clone(), p.id.clone());
                move || desk.decide(&id, allow)
            };
            let buttons = if question {
                let desk = desk.clone();
                vec![action("Answer", Some(ASKING), move || desk.ask())]
            } else {
                vec![action("Allow", Some(GREEN), decide(true)), action("Deny", None, decide(false))]
            };
            group().child(span("mt-2 line-clamp-2 break-words text-[11px] leading-snug text-white/70 bg-black/30 p-1.5 rounded-[8px] block").child(words)).child(div("mt-2 flex gap-1.5").stop_clicks().children(buttons))
        }
        None if !a.detail.is_empty() => span("mt-1.5 line-clamp-2 break-words text-[11px] leading-snug text-white/50").child(a.detail.clone()),
        None => nothing(),
    };
    div("group/agent shrink-0 rounded-[6px] p-2.5 transition-[background-color,transform] duration-150 ease-out [@media(hover:hover)]:hover:bg-white/[0.08] cursor-pointer")
        .key(a.id.clone())
        .layout_position()
        .initial(from)
        .animate(pose().opacity(1).y(0).scale(1).blur(0))
        .exit(to)
        .transition(settle(0.4).delay(i.min(5) as f32 * 0.045))
        .on_click(go(false))
        .css(format!("background:color-mix(in srgb, {tint} 12%, rgba(255,255,255,0.045));box-shadow:inset 0 1px 0 rgba(255,255,255,0.07), 0 0 0 0.5px color-mix(in srgb, {tint} 28%, transparent)"))
        .child(head)
        .child(changed)
        .child(asks)
}

pub fn satellite(cx: &Cx, s: Satellite) -> Node {
    let cx = &cx.scope(if s.kind == Live::Agents { "Satellite agents" } else { "Satellite" });
    let calm = cx.calm();
    let peek = cx.state(|| false);
    let open = peek.get();
    let (circle, card) = (cx.handle(), cx.handle());

    // The card lets go when the pointer has really left the circle and the card. The window stops
    // hearing of the pointer past their edge, so the app says where it is.
    let away = cx.state(|| None::<Timeout>);
    let stop = {
        let away = away.clone();
        move || {
            if let Some(t) = away.quiet(Option::take) {
                t.cancel();
            }
        }
    };
    cx.effect(open, {
        let stop = stop.clone();
        move || {
            stop();
            stop
        }
    });
    cx.on("notch:cursor", {
        let (circle, card, peek, app) = (circle.clone(), card.clone(), peek.clone(), cx.app());
        move |args: &Value| {
            let (Some(x), Some(y)) = (args[0]["x"].as_f64(), args[0]["y"].as_f64()) else { return };
            if !open {
                return;
            }
            let near = [&circle, &card].iter().any(|h| h.peek().is_some_and(|r| r.distance(pt(x as f32, y as f32)) <= LEAVE));
            if near {
                stop();
            } else if away.with(Option::is_none) {
                let peek = peek.clone();
                let t = app.after(0.5, move || peek.set(false));
                away.quiet(|a| *a = Some(t));
            }
        }
    });

    let accent = s.accent.unwrap_or(BLUE);
    let done = s.kind == Live::Focus && s.timer.finished() && !s.timer.running();
    let shown = match s.kind {
        Live::Focus if done => times_up(&s, accent),
        Live::Focus => focusing(&s, accent),
        Live::Recording => recording(cx, s.activity),
        Live::Build => building(cx, s.activity),
        Live::Download => downloading(s.activity),
        Live::Agents => agents(
            cx,
            &s,
            Rc::new({
                let peek = peek.clone();
                move || peek.set(false)
            }),
        ),
    };

    // The circle leaves the notch and returns into it along the same path.
    let right = s.side == Side::Right;
    let gap = if right { -(SIZE + 12.0) } else { SIZE + 12.0 };
    let hidden = || pose().opacity(0).scale(0.88).x(gap);
    let swap = if calm { pose().opacity(0) } else { pose().opacity(0).scale(0.25).blur(4) };
    let button = div("pointer-events-auto grid cursor-pointer place-items-center rounded-full border border-transparent bg-black/95 backdrop-blur-2xl shadow-[0_6px_20px_rgba(0,0,0,0.75),0_0_0_1px_rgba(255,255,255,0.14),inset_0_1px_0_rgba(255,255,255,0.18)] transition-[background-color,box-shadow,transform] duration-150 ease-out [@media(hover:hover)]:hover:bg-white/[0.08] [@media(hover:hover)]:hover:shadow-[0_6px_20px_rgba(0,0,0,0.75),0_0_0_1px_rgba(255,255,255,0.3),inset_0_1px_0_rgba(255,255,255,0.18)]")
        .size(SIZE, SIZE)
        .handle(&circle)
        .part(true, false)
        .label(shown.label.clone())
        .focusable(true)
        .initial(hidden())
        .animate(pose().opacity(1).scale(1).x(0))
        .exit(hidden().with(spring(450.0, 28.0).on(Prop::Opacity, tween(0.16))))
        .transition(spring(440.0, 26.0))
        .on_enter({
            let peek = peek.clone();
            move |_| peek.set(true)
        })
        .on_click({
            let peek = peek.clone();
            move |e| {
                e.stop();
                peek.toggle();
            }
        });
    let button = if calm { button } else { button.while_tap(pose().scale(0.96)) };
    // Swaps in place when what is running changes, rather than the circle being replaced.
    let button = button
        .child(span("grid place-items-center").key(format!("{:?}:{done}", s.kind)).initial(swap).animate(pose().opacity(1).scale(1).blur(0)).transition(if calm { tween(0.15) } else { settle(0.3) }).child(shown.face));

    let (from, to) = if calm { (pose().opacity(0), pose().opacity(0)) } else { (pose().opacity(0).y(12).blur(4), pose().opacity(0).y(-12).blur(4).with(tween(0.15).ease(EASE_STRONG))) };
    let card = open.then(|| {
        div(format!(
            "squircle pointer-events-auto absolute top-full z-30 mt-2.5 overscroll-contain {} rounded-[20px] border border-transparent bg-[#0c0c10]/95 backdrop-blur-3xl p-3.5 shadow-[0_24px_60px_rgba(0,0,0,0.85),0_0_0_1px_rgba(255,255,255,0.14),inset_0_1px_0_rgba(255,255,255,0.16)] {}",
            if s.kind == Live::Agents { "w-[285px]" } else { "w-[235px]" },
            if right { "left-0" } else { "right-0" }
        ))
        .handle(&card)
        // Counted as part of the notch for the pointer, though the notch is shut.
        .part(true, true)
        .label(shown.label)
        .initial(from)
        .animate(pose().opacity(1).y(0).blur(0))
        .exit(to)
        .transition(if calm { tween(0.15) } else { settle(0.3) })
        .css(if right { "transform-origin:top left" } else { "transform-origin:top right" })
        .child(shown.details)
    });
    div("relative").child(button).child(presence(Leave::Sync).child(card))
}
