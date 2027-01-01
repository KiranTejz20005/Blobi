//! What the notch says when it is closed (`CollapsedStatus.tsx`).
use super::limits::rate_limits;
use super::live::{build_name, countdown, elapsed, initials, megabytes, split, Activity, Kind, Live, Moment, Peek};
use super::satellite::tint_of;
use crate::data::agents::{Doing, Session};
use crate::data::feeds::Upcoming;
use crate::data::media::{simple_title, NowPlaying};
use crate::data::planner::Timer;
use crate::data::system::{format_screen_time, Battery, Privacy, ProviderLimits};
use crate::kit::js::round as whole;
use crate::kit::time::time12;
use crate::kit::*;
use blobi_ui::ui::*;
use serde_json::json;
use std::f32::consts::TAU;

/// How wide the closed notch is with nothing on it, holding a moment, showing something under way,
/// and playing music (the art and a scrolling title).
pub const IDLE_WIDTH: f32 = 240.0;
pub const MOMENT_WIDTH: f32 = 320.0;
pub const BUSY_WIDTH: f32 = 300.0;
pub const PLAYING_WIDTH: f32 = 248.0;
/// A notification has two lines, like the Island's banner.
pub const NOTIFICATION: (f32, f32) = (380.0, 64.0);
pub const FILE: (f32, f32) = (370.0, 52.0);
/// An agent finishing has two lines too: what finished, and what it was doing. Its subagents
/// say less, so their banner is a little narrower.
pub const AGENT: (f32, f32) = (372.0, 54.0);
pub const SUBAGENTS: (f32, f32) = (344.0, 50.0);

/// The Island's privacy colours: orange for the microphone, green for the camera.
const MIC: &str = "#FF9500";
const CAMERA: &str = "#34C759";
/// The phone's low-battery red.
const LOW: &str = "#FF453A";
/// At or under this, the bar keeps the charge in view.
const LOW_LEVEL: f64 = 0.2;
/// Focus's own colour, as in Control Center.
const FOCUS: &str = "#BF5AF2";
const GOOD: &str = "#34C759";
const BLUE: &str = "#0A84FF";
/// The earbuds and the plain glyphs: a soft white, not the full one.
const INK: &str = "#E5E5EA";

/// What the closed bar is drawn from.
pub struct Bar<'a> {
    pub playing: Option<&'a NowPlaying>,
    pub timer: &'a Timer,
    /// The companion's colour, for the focus ring; None without one.
    pub accent: Option<&'a str>,
    /// The right side: "time", the AI limits ("ai"), or today's screen time ("screen").
    pub right: &'a str,
    pub screen_ms: Option<f64>,
    pub limits: &'a [ProviderLimits],
    pub privacy: &'a Privacy,
    pub battery: Battery,
    /// Something that just happened: the bar gives itself to it for a moment.
    pub moment: Option<&'a Moment>,
    pub agents: &'a [Session],
    pub activity: &'a Activity,
    /// The calendar's next event, from an hour before it. It gives way to whatever is running.
    pub event: Option<&'a Upcoming>,
    /// Chosen with the wheel when several things run at once.
    pub peek: Option<Peek>,
}

/// One thing at a time: a moment, something under way, or else the usual status.
pub fn bar(cx: &Cx, b: &Bar) -> Node {
    let cx = &cx.scope("CollapsedStatus");
    let (main, _) = split(b.playing, b.timer, b.activity);
    let body = if let Some(m) = b.moment {
        let part = |s: &Option<String>| s.clone().unwrap_or_default();
        match m.kind {
            Kind::Notification => notification(cx, m).key(format!("notification:{}:{}:{}", part(&m.app), m.name, part(&m.body))),
            Kind::FileReceived => file_received(cx, m).key(format!("file:{}", m.name)),
            // Keyed by the banner's id, so a group of subagents counts up in place.
            Kind::AgentDone | Kind::SubagentsDone => agent_done(cx, m).key(format!("agent:{}", m.agent.as_ref().map_or("", |a| &a.id))),
            kind => moment(cx, m).key(format!("{kind:?}:{}", m.name)),
        }
    } else if let Some(live @ (Live::Recording | Live::Build | Live::Download)) = main {
        under_way(cx, b.activity).key(format!("activity:{live:?}"))
    } else {
        div("flex min-w-0 flex-1").key("status").initial(pose().opacity(0)).animate(pose().opacity(1)).exit(pose().opacity(0).with(tween(0.12))).child(status(cx, b))
    };
    presence(Leave::Wait).skip_first().child(body)
}

// ---- the usual status

/// Three bars that only move while audio is playing.
fn pulse(cx: &Cx) -> Node {
    const BARS: [([&str; 4], f32, f32); 4] =
        [(["25%", "85%", "35%", "25%"], 0.75, 0.0), (["40%", "100%", "55%", "40%"], 0.95, 0.15), (["25%", "70%", "90%", "25%"], 0.85, 0.05), (["30%", "90%", "40%", "30%"], 1.05, 0.2)];
    div("flex items-end gap-[2px] h-[10px]").children(BARS.into_iter().map(|(h, secs, delay)| {
        let bar = span("w-[2px] rounded-full bg-[#34C759]");
        if cx.calm() {
            bar.css("height:55%")
        } else {
            bar.animate(pose().height(h)).transition(tween(secs).ease(EASE_IN_OUT).delay(delay).forever())
        }
    }))
}

/// The date on the left while the time is on the right.
fn date(cx: &Cx) -> Node {
    let cx = &cx.scope("DateBadge");
    let now = cx.now(Every::Minute);
    span("flex items-baseline gap-[3px] whitespace-nowrap").child(animated_phrase(cx, &now.format("%a").to_string(), "t-bar-primary", "")).child(rolling(cx, &now.format("%-d").to_string(), "t-bar-secondary", ""))
}
/// 12-hour, with a small AM or PM.
fn clock(cx: &Cx) -> Node {
    let cx = &cx.scope("Clock");
    let (clock, meridiem) = time12(&cx.now(Every::Minute));
    span("flex items-baseline gap-[3px] whitespace-nowrap").child(rolling(cx, &clock, "t-bar-primary", "")).child(animated_phrase(cx, meridiem, "t-bar-secondary", ""))
}

/// Slots of the bar fade and slide a little; nothing changes width.
fn slot(cx: &Cx, class: &'static str) -> Node {
    let (from, at, to, how) = bar_slot(cx.calm());
    div(class).initial(from).animate(at).exit(to).transition(how)
}

fn low(b: &Battery) -> bool {
    b.supported && !b.charging && b.level <= LOW_LEVEL
}

/// The chosen reading (the time only when the left does not show it), a low battery when there is
/// one, then any privacy dots at the very edge.
fn right(cx: &Cx, b: &Bar, shows: &str, time_on_left: bool, limits: &[ProviderLimits]) -> Node {
    let cx = &cx.scope("Right");
    let reading = match shows {
        "time" => (!time_on_left).then(|| clock(cx)),
        "screen" => b.screen_ms.map(|ms| {
            span("flex items-center gap-1 whitespace-nowrap text-[12px] font-semibold leading-none tabular-nums text-white/75")
                .label("Screen time today")
                .child(icon_stroke("Hourglass", 12.0, 2.2).class("block shrink-0 text-white/45"))
                .child(span("block").child(format_screen_time(ms)))
        }),
        _ => Some(rate_limits(cx, limits)),
    };
    let (from, at, to, how) = bar_slot(cx.calm());
    let charge = low(&b.battery).then(|| {
        span("flex items-center gap-1 whitespace-nowrap text-[11px] font-semibold tabular-nums")
            .key("battery")
            .label("Battery low")
            .css(format!("color:{LOW}"))
            .initial(from)
            .animate(at)
            .exit(to)
            .transition(how)
            .child(icon_stroke("BatteryLow", 12.0, 2.2))
            .child(rolling(cx, &percent(b.battery.level), "", ""))
    });
    let dot = |on: bool, color: &'static str, what: &str, apps: &[String]| {
        on.then(|| {
            let who = if apps.is_empty() { String::new() } else { format!(": {}", apps.join(", ")) };
            span("h-[6px] w-[6px] shrink-0 rounded-full")
                .key(color)
                .label(format!("{what} in use{who}"))
                .css(format!("background:{color}"))
                .initial(pose().scale(0.85).opacity(0))
                .animate(pose().scale(1).opacity(1))
                .exit(pose().scale(0.85).opacity(0))
                .transition(pop())
        })
    };
    div("ml-auto flex shrink-0 items-center gap-2").child(reading).child(presence(Leave::Sync).child(charge).child(dot(b.privacy.camera, CAMERA, "Camera", &b.privacy.camera_apps)).child(dot(
        b.privacy.mic,
        MIC,
        "Microphone",
        &b.privacy.mic_apps,
    )))
}

/// The art and the title, on one row.
fn playing(cx: &Cx, m: &NowPlaying) -> Node {
    let cx = &cx.scope("PlayingStatus");
    let art = m
        .thumbnail_url
        .as_deref()
        .map(|url| img(picture(cx, url), "h-[16px] w-[16px] shrink-0 rounded-[4px] object-cover ring-1 ring-white/12").initial(pose().opacity(0).scale(0.92)).animate(pose().opacity(1).scale(1)).transition(pop()));
    slot(cx, "flex min-w-0 flex-1 items-center gap-2").key("playing").child(art.unwrap_or_else(|| pulse(cx))).child(scrolling_text(
        cx,
        &simple_title(&m.title, &m.artist),
        "t-bar-primary min-w-0 flex-1 text-[11px] font-semibold leading-none text-white/88",
        22.0,
        2.5,
    ))
}

fn focus(cx: &Cx, b: &Bar) -> Node {
    let cx = &cx.scope("focus");
    let t = b.timer;
    let paused = !t.running();
    let share = if t.duration_ms() > 0.0 { t.remaining_ms() / t.duration_ms() } else { 1.0 };
    let length = TAU * 4.5;
    let circle = || shape::circle().attr("cx", 6).attr("cy", 6).attr("r", 4.5).attr("fill", "none").attr("stroke-width", 2);
    let word = paused.then(|| {
        span("rounded-full bg-white/[0.08] px-1 py-0.2 text-[8.5px] font-bold text-white/50 tracking-wider")
            .key("paused")
            .initial(pose().opacity(0).scale(0.92))
            .animate(pose().opacity(1).scale(1))
            .exit(pose().opacity(0).scale(0.92))
            .transition(text_swap())
            .child("PAUSED")
    });
    slot(cx, "flex min-w-0 flex-1 items-center gap-1.5")
        .key("focus")
        .child(
            svg("h-[11px] w-[11px] shrink-0 -rotate-90").view(0.0, 0.0, 12.0, 12.0).child(circle().attr("stroke", "rgba(255,255,255,0.18)")).child(
                circle()
                    .attr("stroke", b.accent.unwrap_or("white"))
                    .attr("stroke-linecap", "round")
                    .attr("stroke-dasharray", length)
                    // The bar's timer ticks once a second, and a second is less than a pixel of this ring.
                    .attr("stroke-dashoffset", length * share as f32)
                    .animate(pose().opacity(if paused { 0.45 } else { 1.0 }))
                    .transition(tween(0.3).ease(LINEAR)),
            ),
        )
        .child(rolling(cx, &countdown(t.remaining_ms()), &format!("text-[12px] font-semibold whitespace-nowrap transition-colors {}", if paused { "text-white/45" } else { "text-white/80" }), ""))
        .child(presence(Leave::Sync).skip_first().child(word))
}

/// The next event: its name, cut short before its time is.
fn next_event(cx: &Cx, e: &Upcoming) -> Node {
    let cx = &cx.scope("next event");
    slot(cx, "flex min-w-0 flex-1 items-center gap-1.5")
        .key("event")
        .child(icon_stroke("Calendar", 12.0, 2.3).class("block shrink-0 text-[#FF453A]"))
        .child(animated_phrase(cx, &e.title, "t-bar-primary", ""))
        .child(animated_phrase(&cx.scope("when"), &e.when, "t-bar-secondary shrink-0 whitespace-nowrap", ""))
}

/// One line for what the wheel has brought up.
fn peeked(cx: &Cx, b: &Bar, peek: Peek) -> Option<Node> {
    const LINE: &str = "truncate text-[12px] font-semibold text-white/85";
    let cx = &cx.scope(format!("{peek:?}"));
    let row = |mark: Node, words: &str| slot(cx, "flex min-w-0 flex-1 items-center gap-2").child(mark).child(animated_phrase(cx, words, LINE, ""));
    let mark = |name: &str| icon_stroke(name, 13.0, 2.4).class("shrink-0 text-[#0A84FF]");
    let node = match peek {
        Peek::Music => playing(cx, b.playing.filter(|m| m.is_playing)?),
        Peek::Focus => b.timer.active().then(|| focus(cx, b))?,
        Peek::Event => next_event(cx, b.event?),
        Peek::Agents => {
            let mut running = b.agents.iter().filter(|a| a.running());
            let label = running.next().map_or("0 agents".into(), |a| format!("{} · {}", a.source.name(), if a.state == Doing::Waiting { "needs you" } else { "working" }));
            slot(cx, "min-w-0 flex-1").child(animated_phrase(cx, &label, LINE, ""))
        }
        Peek::Recording => {
            let since = b.activity.recording.as_ref()?.since;
            let now = cx.now(Every::Second).timestamp_millis();
            row(span("h-[7px] w-[7px] shrink-0 rounded-full bg-[var(--color-ios-red)]"), &format!("Recording · {}", elapsed(since, now)))
        }
        Peek::Build => row(mark("Hammer"), &build_name(&b.activity.build.as_ref()?.name)),
        Peek::Download => row(mark("Download"), &b.activity.download.as_ref()?.name),
    };
    Some(node.key(format!("{peek:?}")))
}

fn status(cx: &Cx, b: &Bar) -> Node {
    let cx = &cx.scope("Status");
    const ROW: &str = "flex min-w-0 flex-1 items-center justify-between gap-2";
    let music = b.playing.filter(|m| m.is_playing);
    // Music has no room for the reading on the right, only for what must not be missed.
    let urgent = b.privacy.camera || b.privacy.mic || low(&b.battery);
    let edge = |cx: &Cx| right(cx, b, "time", true, &[]);

    if let Some(peek) = b.peek {
        let musical = peek == Peek::Music;
        return div(ROW)
            .child(div("flex min-w-0 flex-1 items-center").child(presence(Leave::Wait).child(peeked(cx, b, peek))))
            .child((!musical).then(|| right(cx, b, b.right, false, b.limits)))
            .child((musical && music.is_some() && urgent).then(|| edge(cx)));
    }
    let focusing = b.timer.active() && music.is_none();
    let event = b.event.filter(|_| !focusing && music.is_none());
    let idle = !focusing && music.is_none() && event.is_none();
    // The time belongs on the right, with the date on the left; when something else has the right,
    // the time takes the left.
    let time_on_left = idle && b.right != "time";
    div(ROW)
        .child(
            div("flex min-w-0 items-center gap-2")
                .class_if(music.is_some() || event.is_some(), "flex-1")
                .child(presence(Leave::Pop).child(idle.then(|| {
                    let d = slot(cx, "min-w-0").key(if time_on_left { "time" } else { "date" });
                    d.child(if time_on_left { clock(cx) } else { date(cx) })
                })))
                .child(presence(Leave::Pop).child(event.map(|e| next_event(cx, e))))
                .child(presence(Leave::Pop).child(focusing.then(|| focus(cx, b))))
                .child(presence(Leave::Pop).child(music.map(|m| playing(cx, m)))),
        )
        .child(music.is_none().then(|| right(cx, b, b.right, time_on_left, b.limits)))
        .child((music.is_some() && urgent).then(|| edge(cx)))
}

// ---- moments

/// A pair of earbuds, which Lucide does not have: two heads on short stems.
fn earbuds(size: f32) -> Node {
    let bud = |x: f32| [shape::circle().attr("cx", x).attr("cy", 7.2).attr("r", 3.9), shape::rect().attr("x", x - 1.9).attr("y", 9.6).attr("width", 3.8).attr("height", 10.4).attr("rx", 1.9)];
    svg("").view(0.0, 0.0, 24.0, 24.0).size(size, size).attr("fill", "currentColor").children(bud(6.8)).children(bud(17.2))
}

/// The battery as the status bar draws it: the fill grows from empty.
fn battery_glyph(level: f64, color: &str, charging: bool) -> Node {
    span("relative block h-[13px] w-[27px] shrink-0")
        .child(span("absolute inset-y-0 left-0 right-[3px] rounded-[4px] border-[1.5px]").css(format!("border-color:{color}66")))
        .child(span("absolute right-0 top-1/2 h-[5px] w-[2px] -translate-y-1/2 rounded-r-[1px]").css(format!("background:{color}66")))
        .child(
            span("absolute bottom-[2.5px] left-[2.5px] top-[2.5px] origin-left rounded-[2px]")
                .css(format!("background:{color};width:18px"))
                .initial(pose().scale_x(0))
                .animate(pose().scale_x(level.clamp(0.1, 1.0) as f32))
                .transition(spring(120.0, 20.0).delay(0.15)),
        )
        .child(charging.then(|| icon_stroke("Zap", 9.0, 0.0).attr("fill", "white").class("absolute left-[7px] top-[2px] text-white")))
}

/// Pops in from the edge it belongs to, a beat after the pill has opened.
fn enter(side: Side, delay: f32, class: &str, children: impl IntoNodes) -> Node {
    let (from, at) = from_edge(side, 10.0);
    span(format!("flex min-w-0 items-center {class}")).initial(from).animate(at).transition(pop().delay(delay)).child(children)
}

fn word(cx: &Cx, text: &str, color: Option<&str>, muted: bool) -> Node {
    let class = format!("truncate text-[13px] font-semibold leading-none {}", if muted { "text-white/60" } else { "text-white" });
    animated_phrase(cx, text, &class, &color.map_or(String::new(), |c| format!("color:{c}")))
}

/// A thin level bar that glides to its value: the volume pill's slider.
fn level_bar(level: f64, color: &str) -> Node {
    span("relative block h-[4px] w-[64px] shrink-0 overflow-hidden rounded-full bg-white/[0.16]")
        .child(span("absolute inset-y-0 left-0 w-full origin-left rounded-full").css(format!("background:{color}")).animate(pose().scale_x(level.clamp(0.0, 1.0) as f32)).transition(glide()))
}

/// A tick that draws itself.
fn drawn_check(color: &str) -> Node {
    svg("").view(0.0, 0.0, 16.0, 16.0).size(16.0, 16.0).child(
        shape::path()
            .attr("d", "M3 8.5l3.2 3.2L13 4.8")
            .attr("fill", "none")
            .attr("stroke", color)
            .attr("stroke-width", 2.4)
            .attr("stroke-linecap", "round")
            .attr("stroke-linejoin", "round")
            .initial(pose().path_length(0))
            .animate(pose().path_length(1))
            .transition(tween(0.35).delay(0.3)),
    )
}

fn percent(level: f64) -> String {
    format!("{}%", whole(level * 100.0))
}

/// What a moment puts on the left and the right of the pill.
fn sides(cx: &Cx, m: &Moment) -> (Node, Node) {
    let tint = |name: &str, size: f32, stroke: f32, color: &str| icon_stroke(name, size, stroke).css(format!("color:{color}"));
    let gauge = |level: f64| ring(Ring { size: 20.0, stroke: Some(3.0), share: level as f32, color: if level <= LOW_LEVEL { LOW } else { GOOD }.into() }, nothing());
    let blue = |name: &str, stroke: f32| icon_stroke(name, 16.0, stroke).class("mr-2 shrink-0 text-[#0A84FF]");
    // Each word keeps its own place in the source, so none takes over another's.
    let (cx, rx) = (&cx.scope("left"), &cx.scope("right"));
    let detail = |or: &'static str| m.detail.clone().unwrap_or_else(|| or.into());
    let slider = |level: f64, color: &str| {
        span("flex items-center gap-2.5").child(level_bar(level, color)).child(rolling(rx, &whole(level * 100.0).to_string(), "min-w-[2ch] justify-end text-[12px] font-semibold text-white/80", ""))
    };
    let charge = |color: &str, charging: bool| span("flex items-center gap-2").child(m.level.map(|l| word(rx, &percent(l), Some(color), false))).child(battery_glyph(m.level.unwrap_or(1.0), color, charging));
    match m.kind {
        Kind::Headphones => (
            span("").css(format!("color:{INK}")).child(earbuds(20.0)),
            // The ring is the charge; with none to report, a tick says it connected.
            m.level.map(gauge).unwrap_or_else(|| span("grid h-[20px] w-[20px] place-items-center rounded-full").css(format!("background:{GOOD}")).child(icon_stroke("Check", 12.0, 3.4).class("text-black"))),
        ),
        Kind::Bluetooth => (group().child(blue("Bluetooth", 2.2)).child(word(cx, &m.name, None, false)), m.level.map(gauge).unwrap_or_else(|| word(rx, &detail("Connected"), None, true))),
        Kind::Wifi => (tint("Wifi", 18.0, 2.4, INK), word(rx, &m.name, None, true)),
        Kind::Mic => (tint("Mic", 17.0, 2.3, MIC), word(rx, &m.name, Some(MIC), false)),
        Kind::Camera => (tint("Camera", 17.0, 2.3, CAMERA), word(rx, &m.name, Some(CAMERA), false)),
        Kind::Focus => (tint("Moon", 18.0, 2.2, FOCUS).attr("fill", FOCUS), word(rx, &detail("On"), Some(FOCUS), false)),
        Kind::FocusOff => (icon_stroke("Moon", 18.0, 2.2).class("text-white/55"), word(rx, "Off", None, true)),
        Kind::Volume => {
            let (muted, value) = (m.detail.as_deref() == Some("muted"), m.level.unwrap_or(0.0));
            let name = if muted || value == 0.0 {
                "VolumeX"
            } else if value < 0.5 {
                "Volume1"
            } else {
                "Volume2"
            };
            (tint(name, 17.0, 2.3, if muted { LOW } else { INK }), slider(value, if muted { LOW } else { GOOD }))
        }
        Kind::Brightness => (tint("Sun", 17.0, 2.3, INK), slider(m.level.unwrap_or(0.0), "#F5F5F7")),
        Kind::DownloadDone => (group().child(blue("Download", 2.4)).child(word(cx, &m.name, None, false)), drawn_check(GOOD)),
        Kind::Update => (group().child(blue("Download", 2.4)).child(word(cx, &m.name, None, false)), word(rx, &detail(""), None, true)),
        Kind::Full => (
            span("flex items-baseline gap-1.5").child(word(cx, "Full Battery", None, false)).child(word(cx, "100%", Some(GOOD), false)),
            span("flex items-center gap-2").child(battery_glyph(1.0, GOOD, false)).child(drawn_check(INK)),
        ),
        Kind::Charging => (word(cx, &m.name, None, false), charge(GOOD, true)),
        Kind::Battery => (word(cx, &m.name, None, false), charge(if m.level.is_some_and(|l| l <= LOW_LEVEL) { LOW } else { INK }, false)),
        // These have a layout of their own.
        Kind::Notification | Kind::FileReceived | Kind::AgentDone | Kind::SubagentsDone => (nothing(), nothing()),
    }
}

/// The pill widens (the notch does that), then the left side springs in from the left and the
/// status from the right, and after a beat both go and the usual bar returns.
fn moment(cx: &Cx, m: &Moment) -> Node {
    let cx = &cx.scope(format!("moment {:?} {}", m.kind, m.name));
    let (left, right) = sides(cx, m);
    let more = m.level.map(percent).or_else(|| m.detail.clone()).filter(|d| !d.is_empty());
    let spoken = more.map_or(m.name.clone(), |d| format!("{}, {d}", m.name));
    div("flex min-w-0 flex-1 items-center justify-between gap-3")
        .label(spoken.clone())
        .title(spoken)
        .initial(pose().opacity(0))
        .animate(pose().opacity(1))
        .exit(pose().opacity(0).with(tween(0.12).ease(EASE_STRONG)))
        .transition(content_reveal())
        .child(enter(Side::Left, 0.05, "", left))
        .child(enter(Side::Right, 0.12, "shrink-0", right))
}

/// The sender's initials in a circle with the app's mark on its corner, the sender and "now" on the
/// first line, the message under it.
fn notification(cx: &Cx, m: &Moment) -> Node {
    let cx = &cx.scope("notification");
    let (from, at) = from_edge(Side::Left, 10.0);
    let said: Vec<&str> = [m.app.as_deref(), Some(&*m.name), m.body.as_deref()].into_iter().flatten().filter(|s| !s.is_empty()).collect();
    div("flex min-w-0 flex-1 items-center gap-3")
        .label(said.join(", "))
        .initial(pose().opacity(0))
        .animate(pose().opacity(1))
        .exit(pose().opacity(0).with(tween(0.16)))
        .child(
            span("relative grid h-[38px] w-[38px] shrink-0 place-items-center rounded-full bg-gradient-to-b from-[#9a9aa0] to-[#6b6b72] text-[13px] font-semibold text-white")
                .initial(from)
                .animate(at)
                .transition(pop().delay(0.05))
                .child(initials(&m.name))
                .child(m.app.as_deref().filter(|a| !a.is_empty()).map(|app| {
                    span("absolute -bottom-[3px] -right-[3px] grid h-[17px] w-[17px] place-items-center rounded-[5px] bg-[#0A84FF] text-[9px] font-bold text-white ring-2 ring-[#0b0b0d]")
                        .child(initials(app).chars().take(1).collect::<String>())
                })),
        )
        .child(
            span("flex min-w-0 flex-1 flex-col gap-[3px]")
                .initial(pose().opacity(0).x(10))
                .animate(pose().opacity(1).x(0))
                .transition(pop().delay(0.1))
                .child(
                    span("flex items-baseline justify-between gap-2")
                        .child(animated_phrase(cx, &m.name, "truncate text-[13px] font-semibold leading-none text-white", ""))
                        .child(span("shrink-0 text-[11px] font-medium leading-none text-white/45").child("now")),
                )
                .child(m.body.as_deref().filter(|b| !b.is_empty()).map(|b| animated_phrase(cx, b, "line-clamp-2 text-[12px] leading-[1.25] text-white/80", ""))),
        )
}

/// A file from, or to, the phone: rings going out, what it is, and what to do with it.
fn file_received(cx: &Cx, m: &Moment) -> Node {
    let cx = &cx.scope("file");
    let calm = cx.calm();
    let sent = m.app.as_deref() == Some("sent");
    let accent = if sent { "#34C759" } else { "#0A84FF" };
    let (title, badge) = if sent { ("AirDrop Sent", "PHONE") } else { ("AirDrop Received", "FROM PHONE") };
    let detail = m.detail.clone().unwrap_or_default();
    let wave = |alpha: &str| span("absolute inset-0 rounded-full border").css(format!("border-color:{accent}{alpha}"));
    let out = |n: Node, far: f32, from: f32, delay: f32| n.animate(pose().scale([0.85, far]).opacity([from, 0.0])).transition(tween(1.8).delay(delay).forever());
    let mark = if sent {
        icon_stroke("Check", 14.0, 3.0)
    } else {
        let arrow = div("").child(icon_stroke("Download", 14.0, 2.6));
        if calm {
            arrow
        } else {
            arrow.animate(pose().y([0, 2, 0])).transition(tween(1.4).ease(EASE_IN_OUT).forever())
        }
    };
    let go = |channel: &'static str| {
        let (app, path) = (cx.app(), m.body.clone());
        move |_: &mut Ev| {
            if let Some(p) = &path {
                app.invoke(channel, vec![json!(p)]);
            }
        }
    };
    let buttons = m.body.as_ref().filter(|b| !sent && !b.is_empty()).map(|_| {
        group()
            .child(
                button("flex items-center gap-1 rounded-full bg-white/15 [@media(hover:hover)]:hover:bg-white/25 active:bg-white/30 px-3 py-1 text-[11px] font-semibold text-white shadow-xs transition-[background-color,transform] duration-150 ease-out")
                    .while_tap(pose().scale(0.96))
                    .on_click(go("phone:open-file"))
                    .child("Open"),
            )
            .child(
                button("grid h-[24px] w-[24px] place-items-center rounded-full bg-white/10 [@media(hover:hover)]:hover:bg-white/20 text-white/70 [@media(hover:hover)]:hover:text-white transition-[background-color,color,transform] duration-150 ease-out")
                    .while_tap(pose().scale(0.96))
                    .label("Show in Folder")
                    .title("Show in Folder")
                    .on_click(go("phone:show-in-folder"))
                    .child(icon_stroke("Folder", 12.0, 2.4)),
            )
    });
    div("flex min-w-0 flex-1 items-center justify-between gap-3 px-1")
        .label(format!("{title}: {}, {detail}", m.name))
        .initial(pose().opacity(0).scale(0.95))
        .animate(pose().opacity(1).scale(1))
        .exit(pose().opacity(0).scale(0.95).with(tween(0.16)))
        .transition(spring(420.0, 28.0))
        .child(
            div("flex min-w-0 items-center gap-2.5")
                .child(
                    div("relative grid h-[32px] w-[32px] shrink-0 place-items-center")
                        .child(if calm { wave("70").css("opacity:.5;transform:scale(1.25)") } else { out(wave("70"), 1.45, 0.8, 0.0) })
                        .child((!calm).then(|| out(wave("40"), 1.3, 0.7, 0.6)))
                        .child(
                            div("grid h-[28px] w-[28px] place-items-center rounded-full text-white shadow-md")
                                .css(format!("background:linear-gradient(135deg, {});box-shadow:0 0 12px {accent}80", if sent { "#34C759 0%, #30D5A0 100%" } else { "#007AFF 0%, #5AC8FA 100%" }))
                                .child(mark),
                        ),
                )
                .child(
                    div("flex min-w-0 flex-col justify-center")
                        .child(
                            div("flex items-center gap-1.5 leading-none")
                                .child(animated_phrase(cx, title, "text-[12px] font-semibold text-white tracking-tight", ""))
                                .child(span("rounded-full px-1.5 py-0.5 text-[8.5px] font-bold tracking-wide").css(format!("background:{accent}25;color:{}", if sent { "#30D5A0" } else { "#5AC8FA" })).child(badge)),
                        )
                        .child(
                            div("mt-1 flex items-center gap-1.5 text-[11px] text-white/70 leading-none")
                                .child(animated_phrase(cx, &m.name, "truncate max-w-[150px] font-medium text-white/90", ""))
                                .child((!detail.is_empty()).then(|| animated_phrase(cx, &format!("• {detail}"), "shrink-0 text-white/45", ""))),
                        ),
                ),
        )
        .child(div("flex shrink-0 items-center gap-1.5").stop_clicks().child(buttons).child(sent.then(|| span("text-[11px] font-semibold text-[#34C759] px-2 py-0.5").child("Done"))))
}

// ---- agents finishing

/// A ring that leaves the emblem once and fades.
fn wave(color: &str, width: f32, delay: f32, far: f32) -> Node {
    span("absolute inset-0 rounded-full")
        .css(format!("box-shadow:inset 0 0 0 {width}px {color}"))
        .initial(pose().scale(0.85).opacity(0.85))
        .animate(pose().scale(far).opacity(0))
        .transition(tween(1.05).delay(delay).ease(EASE_OUT))
}

/// Where the n-th of `of` dots sits on a circle of `radius` round a box of `size`, starting at the top.
fn orbit_spot(n: usize, of: usize, size: f32, radius: f32, dot: f32) -> (f32, f32) {
    let a = -TAU / 4.0 + TAU * n as f32 / of.max(1) as f32;
    (size / 2.0 + radius * a.cos() - dot / 2.0, size / 2.0 + radius * a.sin() - dot / 2.0)
}

/// The most dots the subagents' emblem draws; past that the count says the rest.
const ORBIT: usize = 6;

/// An agent finished, or some of its subagents did (after CatNotch's finished banner).
///
/// The session's own finish is the louder of the two: its emblem fills a ring in the tool's
/// colour, a tick draws itself inside, a soft glow blooms and two rings leave it. Subagents are
/// quieter: a grey ring with a small tick, and one dot round it for each subagent that finished,
/// each new one springing into place as the count rolls up.
fn agent_done(cx: &Cx, m: &Moment) -> Node {
    let cx = &cx.scope("agent done");
    let calm = cx.calm();
    let Some(a) = m.agent.as_ref() else { return nothing() };
    let tint = tint_of(a.source);
    let subs = a.subagents();
    const SIZE: f32 = 32.0;

    let emblem = if subs {
        let shown = (a.count as usize).clamp(1, ORBIT);
        let dots = (0..shown).map(|i| {
            const DOT: f32 = 5.0;
            let (x, y) = orbit_spot(i, shown.max(3), SIZE, 13.5, DOT);
            let dot = span("absolute rounded-full").key(i).css(format!("left:{x}px;top:{y}px;width:{DOT}px;height:{DOT}px;background:{tint};box-shadow:0 0 6px {tint}99"));
            if calm {
                dot
            } else {
                // Spots move as the circle fills up; each dot glides to its new place.
                dot.layout_position().initial(pose().scale(0).opacity(0)).animate(pose().scale(1).opacity(1)).transition(pop().delay(0.12 + i.min(2) as f32 * 0.05))
            }
        });
        div("relative grid shrink-0 place-items-center")
            .size(SIZE, SIZE)
            .child((!calm).then(|| wave(&format!("{tint}88"), 1.2, 0.05, 1.55).key(format!("wave {}", a.count))))
            .child(ring(Ring { size: 24.0, stroke: Some(2.0), share: 1.0, color: "rgba(255,255,255,0.32)".into() }, check_mark("rgba(255,255,255,0.78)", 11.0, 2.6, 0.2)))
            .child(presence(Leave::Pop).children(dots))
    } else {
        let glow = span("absolute -inset-1.5 rounded-full").css(format!("background:radial-gradient(circle, {tint}66 0%, {tint}00 70%)"));
        let glow = if calm { glow.css("opacity:.5") } else { glow.initial(pose().opacity(0).scale(0.6)).animate(pose().opacity([0.0, 1.0, 0.45]).scale([0.6, 1.15, 1.0])).transition(tween(1.2).ease(EASE_OUT)) };
        let waves = (!calm).then(|| [wave(tint, 1.6, 0.3, 2.0).key("w0"), wave(tint, 1.2, 0.52, 2.3).key("w1")]);
        div("relative grid shrink-0 place-items-center")
            .size(SIZE, SIZE)
            .child(glow)
            .children(waves.into_iter().flatten())
            .child(ring(Ring { size: 28.0, stroke: Some(2.6), share: 1.0, color: tint.into() }, check_mark(tint, 13.0, 3.0, 0.32)))
    };

    // "3 subagents finished": the count rolls when another one joins.
    let title = if subs && a.count > 1 {
        span("flex min-w-0 items-baseline gap-[4px]").child(rolling(cx, &a.count.to_string(), "text-[13px] font-semibold leading-none text-white", "")).child(animated_phrase(
            cx,
            "subagents finished",
            "truncate text-[13px] font-semibold leading-none text-white/90",
            "",
        ))
    } else {
        animated_phrase(cx, &a.title, "truncate text-[13px] font-semibold leading-none text-white", "")
    };
    let subtitle = a.subtitle.as_deref().filter(|s| !s.is_empty()).map(|s| animated_phrase(cx, s, "truncate text-[11.5px] leading-none text-white/55", ""));
    let badge = span("shrink-0 rounded-full px-2 py-[3px] text-[10px] font-bold leading-none tracking-wide")
        .css(if subs { "background:rgba(255,255,255,0.1);color:rgba(255,255,255,0.7)".to_string() } else { format!("background:{tint}26;color:{tint}") })
        .child(a.source.name());
    let (from, at) = from_edge(Side::Right, 10.0);
    let spoken = [Some(a.title.as_str()), a.subtitle.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(", ");

    div("flex min-w-0 flex-1 items-center gap-2.5 px-0.5")
        .label(spoken.clone())
        .title(spoken)
        .initial(if calm { pose().opacity(0) } else { pose().opacity(0).scale(0.96) })
        .animate(pose().opacity(1).scale(1))
        .exit(pose().opacity(0).scale(0.97).with(tween(0.16).ease(EASE_STRONG)))
        .transition(if calm { calm_tween() } else { spring(420.0, 28.0) })
        .child(emblem)
        .child(span("flex min-w-0 flex-1 flex-col justify-center gap-[5px]").initial(pose().opacity(0).x(-8)).animate(pose().opacity(1).x(0)).transition(pop().delay(0.08)).child(title).child(subtitle))
        .child(span("shrink-0").initial(from).animate(at).transition(pop().delay(0.18)).child(badge))
}

/// A tick that draws itself, sized for an emblem.
fn check_mark(color: &str, size: f32, stroke: f32, delay: f32) -> Node {
    svg("").view(0.0, 0.0, 16.0, 16.0).size(size, size).child(
        shape::path()
            .attr("d", "M3 8.5l3.2 3.2L13 4.8")
            .attr("fill", "none")
            .attr("stroke", color)
            .attr("stroke-width", stroke * 16.0 / size)
            .attr("stroke-linecap", "round")
            .attr("stroke-linejoin", "round")
            .initial(pose().path_length(0))
            .animate(pose().path_length(1))
            .transition(tween(0.38).delay(delay).ease(EASE_OUT)),
    )
}

// ---- things under way

/// A ring that turns while something is under way and its end is unknown.
fn spinner(cx: &Cx, color: &str) -> Node {
    let circle = |color: &str| shape::circle().attr("cx", 10).attr("cy", 10).attr("r", 7.5).attr("fill", "none").attr("stroke", color).attr("stroke-width", 2.4);
    let s = svg("").view(0.0, 0.0, 20.0, 20.0).size(18.0, 18.0).child(circle("rgba(255,255,255,0.16)")).child(circle(color).attr("stroke-linecap", "round").attr("stroke-dasharray", "14 33.12"));
    if cx.calm() {
        s
    } else {
        s.initial(pose().rotate(0)).animate(pose().rotate(360)).transition(tween(0.9).ease(LINEAR).forever())
    }
}

/// The thing on the left, how long (or how much) on the right. A recording outranks a build, which
/// outranks a download.
fn under_way(cx: &Cx, a: &Activity) -> Node {
    let cx = &cx.scope("ActivityView");
    let calm = cx.calm();
    let amount = |cx: &Cx, text: &str, class: &str| rolling(cx, text, &format!("text-[12px] font-semibold leading-none {class}"), "");
    let (left, right, spoken) = if let Some(r) = &a.recording {
        let time = elapsed(r.since, cx.now(Every::Second).timestamp_millis());
        let halo = || span("absolute inset-0 rounded-full bg-[var(--color-ios-red)]");
        let out = |n: Node, far: f32, from: f32, delay: f32| n.animate(pose().scale([1.0, far]).opacity([from, 0.0])).transition(tween(1.4).delay(delay).forever());
        let left = span("flex items-center gap-2")
            .child(
                span("relative grid h-[10px] w-[10px] place-items-center")
                    .child(if calm { halo().css("opacity:.25;transform:scale(1.6)") } else { out(halo(), 2.6, 0.65, 0.0) })
                    .child((!calm).then(|| out(halo(), 1.8, 0.4, 0.35)))
                    .child(span("h-[7px] w-[7px] rounded-full bg-[var(--color-ios-red)] shadow-[0_0_8px_var(--color-ios-red)]")),
            )
            .child(amount(cx, &time, "text-[var(--color-ios-red)]"));
        let right = span("rounded-full bg-[var(--color-ios-red)]/15 border border-[color:var(--color-ios-red)]/30 px-2 py-0.5 text-[10px] font-bold text-[var(--color-ios-red)] tracking-wider").child("REC");
        (left, right, format!("Screen recording, {time}"))
    } else if let Some(b) = &a.build {
        let (name, time) = (build_name(&b.name), elapsed(b.since, cx.now(Every::Second).timestamp_millis()));
        let hammer = span("text-[#0A84FF] shrink-0").child(icon_stroke("Hammer", 14.0, 2.4));
        let hammer = if calm { hammer } else { hammer.initial(pose().rotate(0)).animate(pose().rotate(360)).transition(tween(2.5).ease(LINEAR).forever()) };
        let left = span("flex items-center gap-2").child(hammer).child(word(cx, &name, None, false));
        (left, span("flex items-center gap-2").child(amount(cx, &time, "text-white/80")).child(spinner(cx, BLUE)), format!("{name}, building, {time}"))
    } else if let Some(d) = &a.download {
        let size = megabytes(d.bytes);
        let arrow = span("text-[#0A84FF] shrink-0").child(icon_stroke("Download", 15.0, 2.4));
        let arrow = if calm { arrow } else { arrow.animate(pose().y([0, 2, 0])).transition(tween(1.2).ease(EASE_IN_OUT).forever()) };
        let left = span("flex items-center gap-2").child(arrow).child(word(cx, &d.name, None, false));
        (left, span("flex items-center gap-2").child(amount(cx, &size, "text-white/80")).child(spinner(cx, BLUE)), format!("Downloading {}, {size}", d.name))
    } else {
        return nothing();
    };
    div("flex min-w-0 flex-1 items-center justify-between gap-3")
        .label(spoken)
        .initial(pose().opacity(0))
        .animate(pose().opacity(1))
        .exit(pose().opacity(0).with(tween(0.12)))
        .child(enter(Side::Left, 0.04, "", left))
        .child(enter(Side::Right, 0.1, "shrink-0", right))
}
