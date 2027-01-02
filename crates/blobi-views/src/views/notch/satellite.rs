//! The second thing running, in a circle of its own beside the closed notch, as the Island splits
//! in two (`Satellite.tsx`). Hover it and a small card opens under it with only what belongs to
//! it; the notch itself stays shut.
use super::live::{build_name, countdown, elapsed, small_megabytes, Activity, Live};
use crate::data::agents::{Doing, Session};
use crate::data::planner::{length_seconds, Timer};
use crate::kit::*;
use crate::views::companion::{arrives, blobling, bubble, busy, request, tint_of, Blobling, Mood, ASKING, ASKING_DIM};
use blobi_ui::geom::pt;
use blobi_ui::ui::*;
use serde_json::Value;
use std::rc::Rc;

/// The circle is as tall as the closed notch.
const SIZE: f32 = 30.0;
/// The card with the agents, wide enough for a line of what each one does.
const AGENTS_WIDTH: f32 = 340.0;
const BLUE: &str = "#0A84FF";
const RED: &str = "#FF453A";
const GREEN: &str = "#34C759";
/// How far the pointer may drift from the circle and its card before the card lets go.
const LEAVE: f32 = 40.0;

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
    /// What it says, for which the circle stretches into a pill.
    word: Option<Word>,
    details: Node,
}

/// A word in a bubble of its own colour.
struct Word {
    says: String,
    fill: &'static str,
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
        word: None,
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
        word: None,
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
        word: None,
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
        word: None,
        face: face().child(span("absolute inset-0").child(turning(BLUE))).child(icon_stroke(glyph, 9.0, stroke).css(format!("color:{BLUE}"))),
        details: group()
            .child(over(doing, BLUE))
            .child(span("mt-1.5 block truncate text-[15px] font-semibold leading-tight text-white").child(name))
            .child(span("mt-1 block text-[18px] font-semibold leading-none tabular-nums text-white/80").child(amount)),
    }
}

/// A blobling in the pill takes this much of it; more of them stand shoulder to shoulder.
const SEAT: f32 = 20.0;
/// More sessions than this are a number.
const SEATS: usize = 3;

fn agents(cx: &Cx, s: &Satellite, close: Rc<dyn Fn()>) -> Shown {
    let calm = cx.calm();
    // Only the sessions that are running, those that wait on you first.
    let mut running: Vec<&Session> = s.agents.iter().filter(|a| a.running()).collect();
    running.sort_by_key(|a| a.state != Doing::Waiting);
    // Everyone who is there, side by side. One that joins or leaves makes or gives up its room.
    let crowd = |all: &[&Session], more: usize| {
        let seats = all.iter().map(|a| {
            let seat = span("relative block h-[30px] shrink-0").key(a.id.clone());
            let inside = arrives(span("absolute").css("left:-1px;top:3px"), calm, 0.0).child(blobling(&cx.scope(format!("seat {}", a.id)), Blobling { source: a.source, mood: Mood::of(a), size: 22.0, alive: true }));
            seat.initial(pose().width(0)).animate(pose().width(SEAT)).exit(pose().width(0)).transition(if calm { calm_tween() } else { body() }).child(inside)
        });
        span("relative flex items-center")
            .css("padding:0 5px")
            .child(presence(Leave::Sync).skip_first().children(seats))
            .child((more > 0).then(|| span("pl-1 text-[11px] font-semibold leading-none tabular-nums text-white/70").child(format!("+{more}"))))
    };

    // The last running session just finished: its moment, before the pill lets go.
    if running.is_empty() {
        let Some(done) = s.finished else {
            return Shown { label: "Agents".into(), face: crowd(&[], 0), word: None, details: nothing() };
        };
        let done = Session { state: Doing::Done, pending: None, ..done.clone() };
        return Shown {
            label: format!("{} finished", done.source.name()),
            face: crowd(&[&done], 0),
            word: Some(Word { says: "Done!".into(), fill: tint_of(done.source) }),
            details: agent_row(cx, &done, 0, &s.desk, &close),
        };
    }

    let waiting: Vec<&&Session> = running.iter().filter(|a| a.state == Doing::Waiting).collect();
    let word = match waiting[..] {
        [] => None,
        [one] => Some(
            match &one.pending {
                Some(p) if p.questions.is_some() => "Question",
                Some(_) => "May I?",
                None => "Your turn",
            }
            .to_string(),
        ),
        _ => Some(format!("{} need you", waiting.len())),
    };
    let seen = running.len().min(SEATS);
    let rows = running.iter().enumerate().map(|(i, a)| agent_row(cx, a, i, &s.desk, &close));
    Shown {
        label: if waiting.is_empty() { "An agent is working" } else { "An agent needs you" }.into(),
        face: crowd(&running[..seen], running.len() - seen),
        word: word.map(|says| Word { says, fill: ASKING }),
        details: div("flex flex-col gap-1 overflow-y-auto [scrollbar-width:none]").css("max-height:380px").child(presence(Leave::Pop).children(rows)),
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
/// Who works where: "Claude · blobi · main".
fn place(a: &Session) -> String {
    let folder = if a.title.is_empty() { "" } else { &a.name };
    let branch = a.git.as_ref().map_or("", |g| &g.branch);
    let helpers = match a.subagents {
        0 => String::new(),
        1 => "1 helper".into(),
        n => format!("{n} helpers"),
    };
    [a.source.name(), folder, branch, &helpers].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// Allow is what the eye should find; Deny is there beside it.
fn choice(label: &str, first: bool, on_press: impl Fn() + 'static) -> Node {
    button("h-[28px] flex-1 rounded-full text-[12px] font-semibold leading-none transition-colors")
        .class(if first { "text-black" } else { "bg-white/[0.1] text-white hover:bg-white/[0.18]" })
        .css(if first { format!("background:{ASKING}") } else { String::new() })
        .while_tap(pose().scale(0.95))
        .transition(press())
        .on_click(move |e| {
            e.stop();
            on_press();
        })
        .child(label)
}

/// One session, told by its blobling: what it is about, and in a bubble what it is doing now or
/// what it wants from you. Its subagents are the little ones at its feet. A click opens its chat;
/// the lines it changed open the changes.
fn agent_row(cx: &Cx, a: &Session, i: usize, desk: &Rc<dyn Desk>, close: &Rc<dyn Fn()>) -> Node {
    const WHO: f32 = 46.0;
    let cx = &cx.scope(format!("row {}", a.id));
    let calm = cx.calm();
    let (from, to) = if calm { (pose().opacity(0), pose().opacity(0)) } else { (pose().opacity(0).y(6), pose().opacity(0).with(tween(0.12))) };
    let wait = 0.04 + i.min(5) as f32 * 0.05;
    // Each of these also folds the card away.
    let go = |diff: bool| {
        let (a, desk, close) = (a.clone(), desk.clone(), close.clone());
        move || {
            close();
            if diff {
                desk.diff(&a)
            } else {
                desk.chat(&a)
            }
        }
    };
    let (chat, keyed) = (go(false), go(false));
    let has_diff = a.latest_diff.is_some() || a.diffs.as_ref().is_some_and(|d| !d.is_empty());
    let changes = has_diff.then(|| {
        let see = go(true);
        let d = a.latest_diff.as_ref();
        button("flex h-[18px] shrink-0 items-center gap-1 rounded-full bg-white/[0.07] px-2 text-[11px] font-semibold leading-none tabular-nums transition-colors hover:bg-white/[0.16]")
            .label("See the changes")
            .title(d.map_or("See the changes".into(), |d| format!("See the changes in {}", d.file_name)))
            .while_tap(pose().scale(0.95))
            .transition(press())
            .on_click(move |e| {
                e.stop();
                see();
            })
            .children(match d {
                Some(d) => vec![span("text-emerald-400").child(format!("+{}", d.added)), span("text-rose-400").child(format!("−{}", d.removed))],
                None => vec![span("text-white/60").child("Changes")],
            })
    });

    let mood = Mood::of(a);
    let tint = tint_of(a.source);
    let glow = if mood == Mood::Asking { ASKING } else { tint };
    // The light it stands in, and the little ones in front of it.
    let little = (0..a.subagents.min(3)).map(|n| {
        let spot = span("absolute").key(n).css(format!("left:{}px;top:{}px", 32.0 - n as f32 * 15.0, 32.0 + (n % 2) as f32 * 3.0));
        arrives(spot, calm, wait + 0.16 + n as f32 * 0.06).child(blobling(&cx.scope(format!("little {n}")), Blobling { source: a.source, mood: Mood::Working, size: 18.0, alive: true }))
    });
    let who = div("relative shrink-0")
        .css(format!("width:{WHO}px;height:{WHO}px"))
        .child(span("absolute rounded-full").css(format!("left:-10px;top:-10px;right:-10px;bottom:-10px;background:radial-gradient(circle, {glow}3d 0%, {glow}00 68%)")))
        .child(arrives(span("absolute inset-0"), calm, wait).child(blobling(cx, Blobling { source: a.source, mood, size: WHO, alive: true })))
        .child(presence(Leave::Pop).children(little));

    let says = if let Some(p) = &a.pending {
        let question = p.questions.as_ref().map(|q| q.first().map_or(p.summary.clone(), |q| q.question.clone()));
        let decide = |allow: bool| {
            let (desk, id) = (desk.clone(), p.id.clone());
            move || desk.decide(&id, allow)
        };
        let buttons = if question.is_some() {
            let (desk, close) = (desk.clone(), close.clone());
            vec![choice("Answer", true, move || {
                close();
                desk.ask()
            })]
        } else {
            vec![choice("Allow", true, decide(true)), choice("Deny", false, decide(false))]
        };
        let command = (question.is_none() && !p.summary.is_empty())
            .then(|| span("mt-1.5 line-clamp-2 break-words rounded-[8px] bg-black/30 px-2 py-1.5 font-mono text-[11px] text-white/85").css("line-height:15px").child(p.summary.clone()));
        bubble("mt-2 rounded-[14px] p-2.5", ASKING_DIM, 10.0)
            .child(span("line-clamp-2 break-words text-[12.5px] font-semibold").css(format!("line-height:17px;color:{ASKING}")).child(question.unwrap_or_else(|| request(&p.tool))))
            .child(command)
            .child(div("mt-2.5 flex gap-1.5").stop_clicks().children(buttons))
    } else {
        let words = match a.state {
            Doing::Done => "All done!",
            Doing::Waiting => "Your turn.",
            _ if a.detail.is_empty() => "Thinking",
            _ => &a.detail,
        };
        bubble("mt-2 inline-flex max-w-full items-center gap-2 rounded-[12px] px-2.5 py-1.5", "#212126", 8.0)
            .child(span("min-w-0 truncate text-[12px] text-white/90").css("line-height:16px").child(words.to_string()))
            .child((a.state == Doing::Working).then(|| busy(tint, calm)))
    };
    let says = if calm { says } else { says.initial(pose().opacity(0).scale(0.85).x(-10)).animate(pose().opacity(1).scale(1).x(0)).transition(pop().delay(wait + 0.08)) };

    div("flex shrink-0 cursor-pointer items-start gap-3.5 rounded-[16px] p-2.5 outline-none transition-colors duration-150 hover:bg-white/[0.05] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)]")
        .key(a.id.clone())
        .label(format!("Open the chat: {}", about(a)))
        .focusable(true)
        .layout_position()
        .initial(from)
        .animate(pose().opacity(1).y(0))
        .exit(to)
        .transition(if calm { calm_tween() } else { settle(0.32).delay(wait) })
        .on_click(move |e| {
            e.stop();
            chat();
        })
        .on_key(move |e| {
            if e.target_is_self && (e.is("Enter") || e.is(" ")) {
                e.prevent();
                keyed();
            }
        })
        .child(who)
        .child(
            div("min-w-0 flex-1")
                .child(div("flex items-center gap-2").child(span("min-w-0 flex-1 truncate text-[13px] font-semibold text-white").css("line-height:18px").title(about(a)).child(about(a))).child(changes))
                .child(span("block truncate text-[11px] text-white/50").css("line-height:15px").child(place(a)))
                .child(says),
        )
}

/// What the pill says: a small bubble that pops out of the blobling beside it.
fn speech(w: Word, calm: bool) -> Node {
    let said = bubble("rounded-[9px] px-2 text-[11px] font-bold tabular-nums", w.fill, 3.0).key(w.says.clone()).child(span("block text-black").css("line-height:18px").child(w.says));
    if calm {
        said
    } else {
        said.initial(pose().scale(0.5).x(-12)).animate(pose().scale(1).x(0)).transition(pop().delay(0.06))
    }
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
    // As black as the notch it came from, and a shade lighter while its card is open.
    let button = div("pointer-events-auto flex cursor-pointer items-center justify-center rounded-full")
        .css(format!(
            "height:{SIZE}px;min-width:{SIZE}px;background:{};box-shadow:0 0 0 1px rgba(255,255,255,{}),0 6px 18px rgba(0,0,0,0.45);transition-property:background,box-shadow;transition-duration:180ms;transition-timing-function:ease",
            if open { "#1c1c1f" } else { "#000000" },
            if open { 0.16 } else { 0.1 }
        ))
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
        .child(span("grid place-items-center").key(format!("{:?}:{done}", s.kind)).initial(swap).animate(pose().opacity(1).scale(1).blur(0)).transition(if calm { tween(0.15) } else { settle(0.3) }).child(shown.face))
        // The word takes its room smoothly, so the pill stretches out of the circle and back into it.
        .child(presence(Leave::Sync).child(shown.word.map(|w| {
            let shut = || if calm { pose().opacity(0) } else { pose().opacity(0).width(0) };
            span("block whitespace-nowrap")
                .key("word")
                .initial(shut())
                .animate(pose().opacity(1).width("auto"))
                .exit(shut())
                .transition(if calm { calm_tween() } else { body().on(Prop::Opacity, tween(0.16)) })
                .child(span("block pr-1.5 pl-1").child(speech(w, calm)))
        })));

    // It grows out of the circle it belongs to, and goes back quicker than it came.
    let (from, to) = if calm { (pose().opacity(0), pose().opacity(0)) } else { (pose().opacity(0).y(-6).scale(0.96), pose().opacity(0).y(-4).scale(0.98).with(tween(0.14).ease(EASE_STRONG))) };
    let card = open.then(|| {
        div(format!(
            "squircle pointer-events-auto absolute top-full z-30 mt-2.5 overscroll-contain {} rounded-[20px] {}",
            if s.kind == Live::Agents { "p-2" } else { "w-[235px] p-3.5" },
            if right { "left-0" } else { "right-0" }
        ))
        .handle(&card)
        // Counted as part of the notch for the pointer, though the notch is shut.
        .part(true, true)
        .label(shown.label)
        .initial(from)
        .animate(pose().opacity(1).y(0).scale(1))
        .exit(to)
        .transition(if calm { tween(0.15) } else { settle(0.3) })
        .css(format!(
            "{}background:#0b0b0d;box-shadow:0 0 0 1px rgba(255,255,255,0.09),0 20px 48px rgba(0,0,0,0.55);transform-origin:{}",
            if s.kind == Live::Agents { format!("width:{AGENTS_WIDTH}px;") } else { String::new() },
            if right { "top left" } else { "top right" }
        ))
        .child(shown.details)
    });
    div("relative").child(button).child(presence(Leave::Sync).child(card))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::agents::{FileDiff, Pending};
    use crate::data::planner::timer;
    use blobi_ui::gfx::Gfx;
    use std::cell::RefCell;

    struct Nobody;
    impl Bridge for Nobody {
        fn invoke(&self, _: &str, _: Vec<Value>, _: u64) {}
        fn send(&self, _: &str, _: Value) {}
    }
    /// Notes what it is asked.
    #[derive(Default)]
    struct Notes(RefCell<Vec<String>>);
    impl Desk for Notes {
        fn decide(&self, request: &str, allow: bool) {
            self.0.borrow_mut().push(format!("{request} {allow}"));
        }
        fn ask(&self) {
            self.0.borrow_mut().push("ask".into());
        }
        fn chat(&self, s: &Session) {
            self.0.borrow_mut().push(format!("chat {}", s.id));
        }
        fn diff(&self, s: &Session) {
            self.0.borrow_mut().push(format!("diff {}", s.id));
        }
    }
    fn session(id: &str, state: Doing) -> Session {
        Session { id: id.into(), title: format!("Task {id}"), name: "blobi".into(), state, ..Default::default() }
    }
    fn page(agents: Vec<Session>, finished: Option<Session>) -> (Page, Rc<Notes>) {
        let notes = Rc::new(Notes::default());
        let desk = notes.clone();
        let mut p = Page::new(Gfx::new().unwrap(), Rc::new(Nobody), Rc::new(SystemClock), move |cx| {
            let (timer, activity) = (timer(cx, false), Activity::default());
            let it = Satellite { kind: Live::Agents, side: Side::Right, timer: &timer, minutes: 25.0, activity: &activity, agents: &agents, finished: finished.as_ref(), accent: None, desk: desk.clone() };
            div("flex").child(satellite(cx, it))
        });
        p.resize(400.0, 600.0);
        p.step(0.0);
        p.step(2.0);
        (p, notes)
    }
    fn says(p: &Page) -> Vec<String> {
        p.lines().into_iter().map(|l| l.0).collect()
    }
    /// Presses something and lets what follows settle.
    fn press(p: &mut Page, name: &str, now: f64) {
        assert!(p.press(name), "{name} in {:?}", says(p));
        p.step(now);
        p.step(now + 1.0);
    }

    #[test]
    fn the_pill_speaks_only_when_it_has_something_to_say() {
        let (one, _) = page(vec![session("a", Doing::Working), session("b", Doing::Idle)], None);
        assert!(says(&one).is_empty(), "{:?}", says(&one));
        assert_eq!(one.find("An agent is working").unwrap().w, SIZE, "a plain circle");
        let (two, _) = page(vec![session("a", Doing::Working), session("b", Doing::Working)], None);
        assert!(says(&two).is_empty(), "two are two bloblings, not a number");
        assert!(two.find("An agent is working").unwrap().w > SIZE);
        let many: Vec<Session> = ["a", "b", "c", "d", "e"].map(|id| session(id, Doing::Working)).into();
        assert_eq!(says(&page(many, None).0), ["+2"]);
        let (asks, _) = page(vec![session("a", Doing::Working), session("b", Doing::Waiting)], None);
        assert_eq!(says(&asks), ["Your turn"]);
        let pending = |questions| Some(Pending { id: "p".into(), tool: "Bash".into(), summary: "ls".into(), questions });
        let wants = |questions| page(vec![Session { pending: pending(questions), ..session("a", Doing::Waiting) }], None).0;
        assert_eq!(says(&wants(None)), ["May I?"]);
        assert_eq!(says(&wants(Some(Vec::new()))), ["Question"]);
        let (two, _) = page(vec![session("a", Doing::Waiting), session("b", Doing::Waiting)], None);
        assert_eq!(says(&two), ["2 need you"]);
        let (done, _) = page(vec![session("a", Doing::Done)], Some(session("a", Doing::Done)));
        assert_eq!(says(&done), ["Done!"]);
        // Between its last session and its leaving there is nothing to show, and nothing breaks.
        assert!(says(&page(vec![], None).0).is_empty());
    }

    #[test]
    fn the_card_answers_and_opens_what_it_lists() {
        let pending = Pending { id: "p".into(), tool: "Bash".into(), summary: "npm install".into(), questions: None };
        let asks = Session { pending: Some(pending), ..session("b", Doing::Waiting) };
        let works = Session { latest_diff: Some(FileDiff { added: 4, removed: 2, ..Default::default() }), ..session("a", Doing::Working) };
        let (mut p, notes) = page(vec![works, asks], None);
        press(&mut p, "An agent needs you", 3.0);
        let top = |p: &Page, words: &str| p.lines().into_iter().find(|l| l.0 == words).unwrap_or_else(|| panic!("{words}")).1.y;
        assert!(top(&p, "Task b") < top(&p, "Task a"), "the one that waits comes first");
        press(&mut p, "Allow", 5.0);
        press(&mut p, "Deny", 7.0);
        press(&mut p, "See the changes", 9.0);
        assert!(p.find("Allow").is_none(), "opening the changes folds the card away");
        press(&mut p, "An agent needs you", 11.0);
        press(&mut p, "Open the chat: Task a", 13.0);
        assert_eq!(*notes.0.borrow(), ["p true", "p false", "diff a", "chat a"]);
    }
}
