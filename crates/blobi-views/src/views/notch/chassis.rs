//! The notch itself, drawn inside the full-width strip that is otherwise not there: its size and
//! how it moves, when it opens and lets go, its ears, and what hangs off it (`NotchChassis.tsx`).
//!
//! The strip's height is the only hard limit: what is taller is cut off by the window.
use super::backdrop::{backdrop, backdrop_in, Corners, SMOKE};
use super::dock::{circle, lock, Circle};
use crate::kit::dock_icons::{dock_icon, Glyph};
use crate::kit::*;
use blobi_ui::ui::*;
use serde_json::{json, Value};

/// The top bar: the notch itself when closed. Open, the controls live on the dock, so the bar
/// shrinks to a sliver of top margin.
pub const BAR_CLOSED: f32 = 30.0;
const BAR_OPEN: f32 = 6.0;
/// Closed and tucked behind a browser: a sliver at the screen's edge, still easy to reach.
const BAR_TUCKED: f32 = 6.0;
/// The open notch's padding around its content, even on every side. Views size themselves as
/// content + `CHROME_X` / `CHROME_Y`.
pub const PAD: f32 = 12.0;
const PAD_TOP: f32 = PAD - BAR_OPEN;
pub const CHROME_X: f32 = PAD * 2.0;
pub const CHROME_Y: f32 = BAR_OPEN + PAD_TOP + PAD;
/// How far the curves at the notch's top corners reach out along the screen's edge.
const EAR: f32 = 10.0;
/// `--radius-notch-closed` and `--radius-notch-open`.
const RADIUS: (f32, f32) = (15.0, 36.0);

/// How far past its edge the pointer may drift before the notch lets go, and how much more while
/// it is open: just enough to reach the dock.
const LEAVE_MARGIN: f32 = 12.0;
const LEAVE_MARGIN_OPEN_EXTRA: f32 = 20.0;
/// Bands that count as the notch while it is open: along its top, across the gap to the dock under
/// it, and beside it. Sized to the notch, or the whole screen edge would keep it open.
const TOP_BRIDGE: f32 = 10.0;
const DOCK_BRIDGE: f32 = 36.0;
const SIDE_BRIDGE: f32 = 28.0;
/// Past the margin but not moving: how long before it lets go anyway.
const AWAY_STILL: f64 = 0.28;
/// While open, leaving at speed closes it only this far past the margin: a slanting move to the
/// dock briefly looks like leaving.
const FLICK_CLOSE_EXTRA: f32 = 20.0;
/// A short wait before opening on hover, so that sliding past does not open it.
const OPEN_ARM: f64 = 0.055;

/// Where the pointer has been, while the notch decides whether it is leaving.
#[derive(Default)]
struct Watch {
    last: f32,
    speed: f32,
    was: Option<(f32, f32, f64)>,
    away: Option<Timeout>,
}
impl Watch {
    fn still(&mut self, wait: Option<Timeout>) {
        if let Some(t) = std::mem::replace(&mut self.away, wait) {
            t.cancel();
        }
    }
}

/// What a move of the pointer means to a notch it had opened.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Verdict {
    Stay,
    /// Let go if nothing else happens for a beat.
    Wait,
    /// As before.
    Keep,
    /// Gone; `true` when it left with speed.
    Close(bool),
}
/// By intent rather than by the edge: near it, stay; past it and still heading away, close; past
/// it and then still, close after a beat; coming back, a fresh beat. The notch also changes size
/// under a still pointer, which is why the edge alone never closes it.
fn judge(far: f32, last: f32, waiting: bool, open: bool, speed: f32) -> Verdict {
    let margin = LEAVE_MARGIN + if open { LEAVE_MARGIN_OPEN_EXTRA } else { 0.0 };
    if far <= margin {
        Verdict::Stay
    } else if waiting && far > last {
        if open && far < margin + FLICK_CLOSE_EXTRA {
            Verdict::Wait
        } else {
            Verdict::Close(speed > FLICK_SPEED)
        }
    } else if !waiting || far < last {
        Verdict::Wait
    } else {
        Verdict::Keep
    }
}

/// Whether the notch is open, and why. Ask for it first: what goes in the notch depends on it.
#[derive(Clone)]
pub struct Shell {
    hovered: State<bool>,
    pinned: State<bool>,
    /// Opened from the keyboard: it holds open and keeps its dock in view, since without a pointer
    /// there is no hovering to bring it back.
    by_keyboard: State<bool>,
    /// A keyboard action is under way: the next change of size lands at once.
    by_key: State<bool>,
    /// The pointer left with speed: the next close may overshoot a little.
    flick: State<bool>,
    arm: State<Option<Timeout>>,
    /// The notch itself.
    pub whole: Handle,
    app: App,
    pub open: bool,
    /// Closed and out of a browser's way.
    pub sliver: bool,
    /// Pinned open, the dock and the apps step away until the pointer is back, so that a pinned
    /// notch is just its content.
    chrome: bool,
}

impl Shell {
    /// `close` changes to fold the notch away now, even under the pointer.
    pub fn new(cx: &Cx, keep_open: bool, close: u32, tucked: bool) -> Shell {
        let cx = &cx.scope("NotchChassis");
        let (hovered, pinned, by_keyboard) = (cx.state(|| false), cx.state(|| false), cx.state(|| false));
        let (is_hovered, is_pinned, keyed) = (hovered.get(), pinned.get(), by_keyboard.get());
        let open = is_hovered || is_pinned || keep_open || keyed;
        let s = Shell {
            hovered,
            pinned,
            by_keyboard,
            by_key: cx.state(|| false),
            flick: cx.state(|| false),
            arm: cx.state(|| None),
            whole: cx.handle(),
            app: cx.app(),
            open,
            sliver: tucked && !open,
            chrome: open && (!is_pinned || is_hovered || keyed),
        };
        // The shortcut toggles it; Esc folds it away; the keyboard goes to the first thing in it.
        cx.on("notch:toggle", {
            let s = s.clone();
            move |_| {
                if s.by_keyboard.get() || s.pinned.get() {
                    return s.close_keyboard();
                }
                s.by_key.quiet(|v| *v = true);
                s.by_keyboard.set(true);
                s.app.send("notch:keyboard", json!(true));
                let whole = s.whole.clone();
                s.app.after(0.45, move || whole.focus_first());
            }
        });
        cx.on_key({
            let s = s.clone();
            move |e| {
                if open && e.is("Escape") {
                    s.close_keyboard();
                }
            }
        });
        // Asked to fold away: the pointer has to leave and come back to open it again.
        cx.effect(close, {
            let s = s.clone();
            move || {
                if close > 0 {
                    s.hover(false);
                }
            }
        });
        cx.effect(is_pinned, {
            let app = s.app.clone();
            move || app.send("notch:pinned", json!(is_pinned))
        });
        s.watch(cx, is_hovered);
        s
    }

    fn close_keyboard(&self) {
        self.pinned.set(false);
        self.by_key.quiet(|v| *v = true);
        self.by_keyboard.set(false);
        self.hovered.set(false);
        self.app.send("notch:keyboard", json!(false));
    }
    /// The pointer came or went. That is never a keyboard action: it clears what a key press may
    /// have left behind.
    fn hover(&self, over: bool) {
        self.by_key.quiet(|v| *v = false);
        self.hovered.set(over);
    }
    fn disarm(&self) {
        if let Some(t) = self.arm.quiet(Option::take) {
            t.cancel();
        }
    }
    fn enter(&self) {
        self.disarm();
        let s = self.clone();
        let t = self.app.after(OPEN_ARM, move || s.hover(true));
        self.arm.quiet(|a| *a = Some(t));
    }

    /// Leaving is judged from where the pointer is, which the app says whenever it moves: the
    /// window hears nothing of a pointer that is no longer on it.
    fn watch(&self, cx: &Cx, hovered: bool) {
        let cx = &cx.scope("watch");
        let watch = cx.state(Watch::default);
        cx.effect((hovered, self.open), {
            let watch = watch.clone();
            move || {
                watch.quiet(|w| {
                    w.still(None);
                    *w = Watch::default();
                })
            }
        });
        let s = self.clone();
        cx.on("notch:cursor", move |args: &Value| {
            if !hovered {
                return;
            }
            let at = &args[0];
            let n = |k: &str| at[k].as_f64().map(|v| v as f32);
            let (Some(x), Some(y)) = (n("x"), n("y")) else { return };
            let far = n("away").unwrap_or(f32::INFINITY);
            let now = s.app.seconds() * 1000.0;
            let verdict = watch.quiet(|w| {
                if let Some((px, py, t)) = w.was {
                    w.speed = w.speed * 0.5 + ((x - px).hypot(y - py) / (now - t).max(1.0) as f32) * 0.5;
                }
                w.was = Some((x, y, now));
                let v = judge(far, w.last, w.away.is_some(), s.open, w.speed);
                w.last = far;
                v
            });
            match verdict {
                Verdict::Keep => {}
                Verdict::Stay => watch.quiet(|w| w.still(None)),
                Verdict::Wait => {
                    let (s2, w2) = (s.clone(), watch.clone());
                    let t = s.app.after(AWAY_STILL, move || {
                        w2.quiet(|w| w.away = None);
                        s2.flick.quiet(|f| *f = false);
                        s2.hover(false);
                    });
                    watch.quiet(|w| w.still(Some(t)));
                }
                Verdict::Close(fast) => {
                    watch.quiet(|w| w.still(None));
                    s.flick.quiet(|f| *f = fast);
                    s.hover(false);
                }
            }
        });
    }
}

/// What the notch is made of for now.
pub struct Look {
    pub glass: bool,
    pub closed: (f32, f32),
    pub expanded: (f32, f32),
    /// What the closed bar shows; nothing once open.
    pub bar: Node,
    /// Shown only while open, under the bar.
    pub content: Option<Node>,
    /// Behind everything, inside the notch's rounded shape.
    pub ambient: Node,
    pub dock_side: Side,
    /// The dock's circles; the lock and the power button are added at its end. None for no dock.
    pub rail: Option<Node>,
    /// A bar floating beside or under the notch while it is open: the apps.
    pub below: Option<Node>,
    pub below_side: Side,
    /// Circles beside the closed notch, one per running thing: left, right. They have cards of
    /// their own; the notch does not open for them.
    pub satellites: (Vec<Node>, Vec<Node>),
    /// How big the dock's buttons and icons are; its labels keep their size.
    pub dock_scale: f32,
}

/// One of the two small curves where the notch meets the top of the screen, flaring outward so
/// that it reads as part of the edge, like a MacBook's.
fn ear(cx: &Cx, left: bool, glass: bool) -> Node {
    let (w, h, e) = (EAR + 1.0, EAR, EAR);
    // Apple's continuous curvature, as a cubic: from along the screen's edge to down the notch's side.
    let d = if left { format!("M 0 0 L {w} 0 L {w} {h} L {e} {h} C {e} {} {} 0 0 0 Z", h * 0.45, e * 0.45) } else { format!("M 0 0 L {w} 0 C {} 0 1 {} 1 {h} L 0 {h} Z", w - e * 0.45, h * 0.45) };
    div("pointer-events-none absolute top-0 isolate z-10")
        .css(format!("width:{w}px;height:{h}px;{}:-{e}px", if left { "left" } else { "right" }))
        .child(svg("absolute inset-0 block overflow-visible").view(0.0, 0.0, w, h).size(w, h).child(shape::path().attr("d", &d).attr("fill", if glass { SMOKE } else { "var(--notch-ear, #000000)" })))
        .child(glass.then(|| backdrop_in(cx, d.clone())))
}

impl Shell {
    pub fn view(&self, cx: &Cx, look: Look, on_wheel: impl Fn(&mut Ev) + 'static) -> Node {
        let cx = &cx.scope("NotchChassis view");
        let (open, sliver, calm) = (self.open, self.sliver, cx.calm());
        // One driver for the size, the corners and the bar's height: all four set off with the same
        // spring in the same moment, so they cannot drift apart, and a new goal starts from where
        // each is, at the speed it has.
        let to = if open { [look.expanded.0, look.expanded.1, BAR_OPEN, RADIUS.1] } else { [look.closed.0, if sliver { BAR_TUCKED } else { look.closed.1 }, look.closed.1, RADIUS.0] };
        let moving = [cx.motion(to[0]), cx.motion(to[1]), cx.motion(to[2]), cx.motion(to[3])];
        cx.effect(to.map(f32::to_bits), {
            let (s, moving) = (self.clone(), moving.clone());
            move || {
                let (keyed, flicked) = (s.by_key.quiet(std::mem::take), s.flick.quiet(std::mem::take));
                // A keyboard action lands at once; less movement is a short even glide; a flick away
                // may overshoot a little.
                let how = if keyed {
                    instant()
                } else if calm {
                    calm_tween()
                } else if flicked && !open {
                    notch_momentum()
                } else {
                    notch()
                };
                moving.iter().zip(to).for_each(|(v, to)| s.app.glide(v, to, &how));
            }
        });
        let [width, height, bar, radius] = &moving;
        let glass = look.glass;
        let surface = if glass { format!("background:{SMOKE}") } else { "background:var(--notch-bg, #000000)".into() };

        let bridge = |class: &'static str, css: String| div("pointer-events-none absolute z-0").class(class).css(css).part(false, true);
        let bridges = open.then(|| {
            let side = match look.dock_side {
                Side::Bottom => bridge("inset-x-0 top-full", format!("height:{DOCK_BRIDGE}px")),
                Side::Left => bridge("top-0 right-full h-full", format!("width:{SIDE_BRIDGE}px")),
                Side::Right => bridge("top-0 left-full h-full", format!("width:{SIDE_BRIDGE}px")),
            };
            group().child(bridge("inset-x-0 top-0", format!("height:{TOP_BRIDGE}px"))).child(side)
        });

        let (left, right) = look.satellites;
        let beside = |circles: Vec<Node>, class: &'static str| {
            let circles = if open || sliver { Vec::new() } else { circles };
            div("pointer-events-none absolute top-0 flex items-center gap-2").class(class).css(format!("height:{BAR_CLOSED}px")).child(presence(Leave::Sync).children(circles))
        };

        // Laid out once at the open size, centred, and only uncovered as the notch springs around it.
        let (w, h) = look.expanded;
        let content = look.content.filter(|_| open).map(|content| {
            let (from, to) =
                if calm { (pose().opacity(0), pose().opacity(0).with(tween(0.12).ease(EASE_STRONG))) } else { (pose().opacity(0).y(12).blur(4), pose().opacity(0).y(-12).blur(4).with(tween(0.15).ease(EASE_STRONG))) };
            let how = if calm { calm_tween() } else { content_reveal().on(Prop::Opacity, tween(0.18).ease(EASE_STRONG)) };
            div("absolute")
                .key("content")
                .initial(from)
                .animate(pose().opacity(1).y(0).blur(0))
                .exit(to)
                .transition(how)
                .css(format!("top:{BAR_OPEN}px;left:50%;margin-left:{}px;width:{w}px;height:{}px;padding:{PAD_TOP}px {PAD}px {PAD}px;transform-origin:top center", -w / 2.0, h - BAR_OPEN))
                .child(content)
        });
        let enter = {
            let s = self.clone();
            move |_: &mut Ev| s.enter()
        };
        let main = div("squircle relative isolate w-full h-full text-white overflow-hidden flex flex-col border border-transparent transition-[background-color] duration-150 ease-out")
            .css(format!(
                "border-radius:0;{surface};box-shadow:{}",
                if open {
                    "0 28px 64px -18px rgba(0,0,0,0.92), 0 0 0 1px rgba(255,255,255,0.1), inset 0 1px 0 rgba(255,255,255,0.14)"
                } else {
                    "0 10px 28px -6px rgba(0,0,0,0.8), 0 0 0 1px rgba(255,255,255,0.07), inset 0 1px 0 rgba(255,255,255,0.1)"
                }
            ))
            .bind(Prop::RadiusBottom, radius)
            .on_enter(enter.clone())
            .on_leave({
                let s = self.clone();
                // Only a hover that has not opened it yet: once open, see `watch`.
                move |_| {
                    if !s.hovered.get() {
                        s.disarm();
                    }
                }
            })
            .on_wheel(move |e| {
                if !open && !sliver {
                    on_wheel(e);
                }
            })
            .child(glass.then(|| backdrop(&cx.scope("main glass"), Corners::Bottom(radius))))
            .child(look.ambient)
            .child(div("relative flex shrink-0 items-center justify-between px-5").bind(Prop::Height, bar).child(div("flex min-w-0 flex-1 items-center gap-2").child((!sliver).then_some(look.bar))))
            .child(presence(Leave::Sync).child(content));

        // Around the notch while it is open: the dock and the apps. Under it they stack, the apps
        // against the notch; beside it they hang from the screen's edge, the dock nearest. The notch
        // grows about its centre, so nothing under it slides sideways between views.
        let chrome = self.chrome;
        let tray = look.below.filter(|_| chrome).map(|apps| {
            let side = look.below_side;
            let bottom = side == Side::Bottom;
            div("pointer-events-auto relative isolate border border-transparent")
                .class(if bottom { "rounded-[12px] px-3 py-1" } else { "rounded-b-[12px] border-t-0 px-1 pb-1.5 pt-2" })
                .class(if glass { "shadow-[0_0_0_1px_rgba(255,255,255,0.1)]" } else { "shadow-[0_0_0_1px_var(--card-border,rgba(255,255,255,0.08))]" })
                .css(&surface)
                .key("tray")
                .part(true, true)
                .on_enter(enter.clone())
                .initial(dock_offset(pose().opacity(0).scale(0.94), side))
                .animate(pose().opacity(1).scale(1).x(0).y(0))
                .exit(dock_offset(pose().opacity(0).scale(0.94), side).with(dock_exit()))
                .transition(dock_enter(0.06))
                .child(glass.then(|| backdrop(&cx.scope("tray glass"), Corners::Css(if bottom { "border-radius:12px" } else { "border-radius:0 0 12px 12px" }))))
                .child(apps)
        });
        let rail = look.rail.filter(|_| chrome).map(|circles| {
            let side = look.dock_side;
            let bottom = side == Side::Bottom;
            let class = match (bottom, glass) {
                (true, false) => "flex items-center gap-[3px] border h-[calc(var(--dock-btn,24px)_+_8px)] rounded-full px-1.5 backdrop-blur-2xl bg-[#101014]/90 border-white/[0.14] shadow-[0_16px_40px_-6px_rgba(0,0,0,0.85),inset_0_1px_0_rgba(255,255,255,0.22)]",
                (true, true) => "flex items-center gap-[3px] border h-[calc(var(--dock-btn,24px)_+_8px)] rounded-full px-1.5 backdrop-blur-2xl border-white/[0.14] shadow-[0_16px_40px_-6px_rgba(0,0,0,0.85)]",
                (false, false) => "flex flex-col items-center gap-[3px] border w-[calc(var(--dock-btn,24px)_+_8px)] rounded-b-[18px] border-t-0 px-1 pb-1 pt-1.5 bg-black border-white/[0.08]",
                (false, true) => "flex flex-col items-center gap-[3px] border w-[calc(var(--dock-btn,24px)_+_8px)] rounded-b-[18px] border-t-0 px-1 pb-1 pt-1.5 border-white/[0.1]",
            };
            let origin = match side {
                Side::Bottom => "top center",
                Side::Right => "top left",
                Side::Left => "top right",
            };
            let (pinned, app) = (self.pinned.clone(), self.app.clone());
            div("pointer-events-auto relative isolate")
                .class(class)
                .css(format!("transform-origin:{origin};background:{}", if glass { SMOKE } else { "#000000" }))
                .key("rail")
                .part(true, true)
                .on_enter(enter.clone())
                .initial(dock_offset(pose().opacity(0).scale(0.92), side))
                .animate(pose().opacity(1).scale(1).x(0).y(0))
                .exit(dock_offset(pose().opacity(0).scale(0.92), side).with(dock_exit()))
                .transition(dock_enter(0.04))
                .child(glass.then(|| backdrop(&cx.scope("rail glass"), Corners::Css(if bottom { "border-radius:9999px" } else { "border-radius:0 0 18px 18px" }))))
                .child(circles)
                .child(div(if bottom { "mx-0.5 h-3.5 w-px bg-white/[0.1]" } else { "my-0.5 h-px w-3.5 bg-white/[0.1]" }))
                .child(lock(cx, side, pinned.get(), move || pinned.toggle()))
                // Closes Blobi until it is opened again from the Start menu.
                .child(circle(cx, side, Circle::action("Close Blobi"), dock_icon(Glyph::Power, 14.0, false), move || app.send("app:quit", Value::Null)))
        });

        let scale = look.dock_scale;
        let shell = div("relative isolate z-[1] select-none cursor-default")
            .handle(&self.whole)
            .part(true, true)
            .css(format!("--dock-btn:{}px;--dock-icon:{scale}", 24.0 * scale))
            .bind(Prop::Width, width)
            .bind(Prop::Height, height)
            // A drag opens it like a hover, at once and without locking it.
            .on_drag_over({
                let s = self.clone();
                move |_| {
                    if !s.hovered.get() {
                        s.disarm();
                        s.hover(true);
                    }
                }
            });
        shell
            .child(bridges)
            .child(beside(left, "right-full flex-row-reverse pr-3"))
            .child(beside(right, "left-full pl-3"))
            .child((!sliver).then(|| group().child(ear(&cx.scope("left ear"), true, glass)).child(ear(&cx.scope("right ear"), false, glass))))
            .child(main)
            .children(around(look.dock_side, rail, look.below_side, tray))
    }
}

/// The places around the notch, each holding what was put on its side.
fn around(dock_side: Side, rail: Option<Node>, below_side: Side, tray: Option<Node>) -> Vec<Node> {
    let (mut rail, mut tray) = (rail, tray);
    [Side::Bottom, Side::Left, Side::Right]
        .into_iter()
        .map(|side| {
            let rail = presence(Leave::Sync).child(rail.take_if(|_| dock_side == side));
            let tray = presence(Leave::Sync).child(tray.take_if(|_| below_side == side));
            match side {
                Side::Bottom => div("pointer-events-none absolute inset-x-0 top-full z-[2] flex flex-col items-center gap-1.5 pt-1").child(tray).child(rail),
                Side::Left => div("pointer-events-none absolute top-0 z-[2] flex items-start gap-1.5 right-full flex-row-reverse pr-1.5").child(rail).child(tray),
                Side::Right => div("pointer-events-none absolute top-0 z-[2] flex items-start gap-1.5 left-full pl-1.5").child(rail).child(tray),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaving_is_judged_by_where_the_pointer_is_going() {
        // Within reach of the open notch, and of the closed one.
        assert_eq!(judge(30.0, 0.0, false, true, 0.0), Verdict::Stay);
        assert_eq!(judge(13.0, 0.0, false, false, 0.0), Verdict::Wait);
        // Further out each time.
        assert_eq!(judge(40.0, 35.0, true, true, 5.0), Verdict::Wait);
        assert_eq!(judge(60.0, 40.0, true, true, 5.0), Verdict::Close(true));
        assert_eq!(judge(60.0, 40.0, true, true, 0.3), Verdict::Close(false));
        // Turned round, and at rest.
        assert_eq!(judge(50.0, 60.0, true, true, 1.0), Verdict::Wait);
        assert_eq!(judge(50.0, 50.0, true, true, 0.0), Verdict::Keep);
    }
}
