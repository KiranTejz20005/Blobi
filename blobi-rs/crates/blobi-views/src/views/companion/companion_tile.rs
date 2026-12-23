//! The companion's card on Home and the one thing it is for: a timer, reminders, the time or
//! today's screen time (`renderer/components/widgets/CompanionTile.tsx`).
use super::gaze::Hold;
use super::time_field::{time_field, Time};
use super::{companion, companion_color, PalState};
use crate::data::now_ms;
use crate::data::planner::{format_length, input_time, length_seconds, next_at, until_label, when_label, Reminder, Reminders, Tasks, Timer, LENGTHS};
use crate::data::system::format_screen_time;
use crate::kit::js::{fixed, pad2};
use crate::kit::orb::{orb, Form};
use crate::kit::time::{local, say, time12, Fmt};
use crate::kit::*;
use blobi_ui::geom::{pt, Color, Point};
use blobi_ui::ui::*;
use chrono::Timelike;
use serde_json::json;
use std::f32::consts::{PI, TAU};
use std::rc::Rc;

const COMPANION_WIDTH: f32 = 236.0;
/// Wide: the reminders beside the form for a new one.
const COMPANION_REMINDER_WIDTH: f32 = 520.0;
/// Time's card is wider, so the day's wave has room.
const COMPANION_TIME_WIDTH: f32 = 330.0;

/// How wide the card is, folded or open.
pub fn companion_width(mode: &str, open: bool) -> f32 {
    match mode {
        "reminder" if open => COMPANION_REMINDER_WIDTH,
        "time" if open => COMPANION_TIME_WIDTH,
        _ => COMPANION_WIDTH,
    }
}

/// The ring's diameter on screen. The orb is drawn at 64 px and scaled up; its dots sit at 0.44 of it.
const RING: f32 = 132.0;
const RING_R: f32 = RING * 0.44;

const FOCUS: &str = "focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)]";

pub struct CompanionTile<'a> {
    pub avatar: &'a str,
    /// The user's picture, as a data URL, for the avatar called `photo`.
    pub photo: Option<&'a str>,
    pub tasks: &'a Tasks,
    pub reminders: &'a Reminders,
    pub timer: &'a Timer,
    pub screen_ms: Option<f64>,
    /// The current track, if any: a new one is a moment to react to.
    pub track: Option<&'a str>,
    pub playing: bool,
    pub mode: &'a str,
    pub sleeps: &'a str,
    pub minutes: f64,
    pub on_minutes: Rc<dyn Fn(f64)>,
    /// Focus: the lengths are showing. Reminder and time: the card is unfolded.
    pub open: bool,
    pub on_toggle: Rc<dyn Fn()>,
}

/// Where a mode wants the companion to look: the middle of an element, or a place in a drawing.
#[derive(Clone)]
struct Aim {
    at: Handle,
    /// The sun's place in the day's drawing.
    sun: State<Option<Point>>,
}
impl Aim {
    fn point(&self) -> Option<Point> {
        let r = self.at.peek()?;
        let c = r.center();
        Some(self.sun.get().map_or(c, |s| {
            // The drawing keeps its shape and sits in the middle of its box.
            let k = (r.w / DAY_W).min(r.h / DAY_H);
            pt(c.x + (s.x - DAY_W / 2.0) * k, c.y + (s.y - DAY_H / 2.0) * k)
        }))
    }
}

/// How far the body leans toward something `dx`, `dy` away: across, down and turned.
fn lean(dx: f32, dy: f32) -> [f32; 3] {
    let within = |v: f32, m: f32| v.clamp(-m, m);
    [within(dx * 0.06, 7.0), within(dy * 0.05, 4.0), within(dx * 0.08, 9.0)]
}

/// Whether it is asleep. With the clock it keeps the clock's hours; elsewhere the setting decides.
fn asleep(mode: &str, sleeps: &str, hour: u32, idle: bool) -> bool {
    match (mode, sleeps) {
        ("time", _) => !(6..22).contains(&hour),
        (_, "time") => !(6..23).contains(&hour),
        (_, "idle") => idle,
        _ => false,
    }
}

/// True for a moment after one of `signals` changed.
fn stirred<T: PartialEq + Clone + 'static>(cx: &Cx, signals: T) -> bool {
    let cx = &cx.scope("stirred");
    let on = cx.state(|| false);
    let begun = cx.state(|| false);
    cx.effect(signals, {
        let (on, app) = (on.clone(), cx.app());
        move || {
            let settle = begun.quiet(|b| std::mem::replace(b, true)).then(|| {
                on.set(true);
                app.after(1.8, move || on.set(false))
            });
            move || {
                if let Some(t) = settle {
                    t.cancel();
                }
            }
        }
    });
    on.get()
}

impl CompanionTile<'_> {
    /// Stopped with time still on it.
    fn paused(&self) -> bool {
        self.timer.active() && !self.timer.running()
    }

    /// While the pointer is on the card its eyes and its lean go to what the card shows, not to the
    /// pointer: with a session the ring's lit end, otherwise what the mode aims at.
    fn gaze(&self, cx: &Cx, engaged: bool, middle: &Handle, aim: &Aim) -> [Mv; 3] {
        let body = [cx.motion(0.0), cx.motion(0.0), cx.motion(0.0)];
        let focus = self.mode == "focus";
        if !engaged || (focus && !self.timer.active()) {
            return body;
        }
        let cx = &cx.scope("gaze");
        let goal = cx.state(|| [0.0f32; 3]);
        let app = cx.app();
        let to = {
            let body = body.clone();
            move |next: [f32; 3]| {
                let before = goal.quiet(|g| std::mem::replace(g, next));
                for i in 0..3 {
                    if before[i] != next[i] {
                        app.glide(&body[i], next[i], &spring(120.0, 14.0).mass(0.8));
                    }
                }
            }
        };
        let hold = Hold::take(cx);
        let look = {
            let (to, hold, middle, aim, timer) = (to.clone(), hold.clone(), middle.clone(), aim.clone(), self.timer.clone());
            move || {
                let Some(c) = middle.peek().map(|r| r.center()) else { return };
                let at = if focus {
                    let gone = if timer.duration_ms() > 0.0 { 1.0 - (timer.remaining_ms() / timer.duration_ms()) as f32 } else { 1.0 };
                    let (sin, cos) = (gone * TAU - PI / 2.0).sin_cos();
                    Some(pt(c.x + cos * RING_R, c.y + sin * RING_R))
                } else {
                    aim.point()
                };
                if let Some(at) = at {
                    hold.at(at);
                    to(lean(at.x - c.x, at.y - c.y));
                }
            }
        };
        let deps = (self.mode.to_string(), self.timer.duration_ms().to_bits());
        cx.effect(deps.clone(), {
            let look = look.clone();
            move || {
                look();
                // The eyes settle back rather than staying on the last thing they saw.
                move || {
                    to([0.0; 3]);
                    hold.release();
                }
            }
        });
        cx.interval(deps, 0.09, look);
        body
    }

    pub fn view(&self, cx: &Cx) -> Node {
        let cx = &cx.scope("CompanionTile");
        let (mode, open) = (self.mode, self.open);
        let now = cx.now(Every::Minute);
        let app = cx.app();
        let photo = self.avatar == "photo";
        // The companion's own colour: every mode wears it.
        let accent = if photo { "#ffffff" } else { companion_color(self.avatar) };
        let engaged = cx.state(|| false);
        let middle = cx.handle();
        let aim = Aim { at: cx.handle(), sun: cx.state(|| None) };
        let body_mv = self.gaze(cx, engaged.get(), &middle, &aim);

        // A task ticked is a small celebration; the list cleared is a bigger one.
        let tasks = self.tasks.all();
        let (done, all) = (tasks.iter().filter(|t| t.done).count(), tasks.len());
        let (hearts, confetti) = (cx.state(|| 0u32), cx.state(|| 0u32));
        let last_done = cx.state(|| None::<usize>);
        cx.effect(done, {
            let (hearts, confetti) = (hearts.clone(), confetti.clone());
            move || {
                if last_done.quiet(|l| l.replace(done)).is_some_and(|before| done > before) {
                    hearts.update(|n| *n += 1);
                    if done == all {
                        confetti.update(|n| *n += 1);
                    }
                }
            }
        });
        // Back from the desktop.
        cx.on("companion:returned-home", {
            let hearts = hearts.clone();
            move |_| hearts.update(|n| *n += 2)
        });

        let hour = now.hour();
        let night = !(6..22).contains(&hour);
        let idle = !self.playing && !self.timer.running() && done == all;
        let asleep = asleep(mode, self.sleeps, hour, idle);
        // Waking is a moment too: it stretches into life when the morning comes.
        let stirred = stirred(cx, (self.track.map(String::from), done, self.timer.finished(), mode == "time" && !night));
        let state = if stirred {
            PalState::Working
        } else if asleep {
            PalState::Sleeping
        } else {
            PalState::Default
        };

        // ---- pulled out of the notch onto the desktop
        let pull = cx.state(|| None::<Point>);
        let from = cx.state(|| None::<Point>);
        let carried = cx.state(|| false);
        let out = pull.get().filter(|p| p.x.hypot(p.y) > 25.0);

        let rest = || pose().rotate(0).x(0).y(0).scale(1);
        let swing = |p: Pose, secs: f32| (p, tween(secs).ease(EASE_IN_OUT).forever());
        // Each mode's own way of moving, on top of the lean, while the pointer is on it. Asleep it breathes regardless.
        let (moves, pace) = if mode == "time" && asleep {
            swing(pose().y([3.0, 5.0, 3.0]).scale_y([0.97, 1.01, 0.97]).scale_x([1.02, 0.99, 1.02]).rotate(-4), 3.6)
        } else if !engaged.get() {
            (rest().scale_x(1).scale_y(1), tween(0.4))
        } else if mode == "focus" && self.timer.running() {
            swing(pose().rotate([-2.5, 2.5, -2.5]), 4.0)
        } else if mode == "time" {
            swing(pose().y([0.0, -3.0, 0.0]).scale([1.0, 1.02, 1.0]), 4.0)
        } else {
            (rest(), tween(0.4))
        };
        let [x, y, turn] = &body_mv;
        let figure = if photo {
            self.photo.and_then(|url| picture(cx, url)).map(|p| img(Some(p), "h-[68px] w-[68px] rounded-full object-cover shadow-[0_0_0_1px_rgba(255,255,255,0.1)]"))
        } else {
            Some(div("").bind(Prop::X, x).bind(Prop::Y, y).bind(Prop::Rotate, turn).child(div("").animate(moves).transition(pace).child(companion(cx, self.avatar, 84.0, state, true, false))))
        };

        let landed = carried.clone();
        let (a, f, c, dragged) = (app.clone(), from.clone(), carried.clone(), pull.clone());
        let (g, h, p, avatar) = (from.clone(), hearts.clone(), pull.clone(), self.avatar.to_string());
        let desktop = app.clone();
        let stage = div("relative mr-3 grid h-full w-[96px] shrink-0 place-items-center group/avatar cursor-grab active:cursor-grabbing")
            .handle(&middle)
            .title("Drag down to desktop to place anywhere on Windows")
            .on_down(move |ev| {
                c.quiet(|c| *c = false);
                if ev.button == Button::Left {
                    f.quiet(|f| *f = Some(pt(ev.x, ev.y)));
                    ev.capture();
                }
            })
            .on_move(move |ev| {
                if let Some(s) = from.quiet(|f| *f) {
                    let by = pt(ev.x - s.x, ev.y - s.y);
                    if by.x.hypot(by.y) > 8.0 {
                        dragged.put(Some(by));
                    }
                }
            })
            .on_up(move |ev| {
                let Some(s) = g.quiet(Option::take) else { return };
                p.put(None);
                if (ev.x - s.x).hypot(ev.y - s.y) > 30.0 {
                    carried.quiet(|c| *c = true);
                    let at = a.on_desktop(ev.x, ev.y).unwrap_or(pt(ev.x, ev.y));
                    a.invoke("companion:spawn", vec![json!({ "avatar": avatar, "x": at.x - 75.0, "y": at.y - 75.0 })]);
                    h.update(|n| *n += 1);
                }
            })
            .child(
                button("absolute top-1 left-1 z-20 p-1 rounded-full bg-black/60 backdrop-blur-md text-white/50 hover:text-white hover:bg-white/20 transition-all opacity-0 group-hover/avatar:opacity-100")
                    .title("Detach companion to desktop")
                    .on_down(|ev| ev.stop())
                    .on_click(move |ev| {
                        ev.stop();
                        desktop.invoke("companion:toggle-desktop", Vec::new());
                    })
                    .child(icon_stroke("Monitor", 11.0, 2.4)),
            )
            .child(
                span("absolute -bottom-0.5 z-20 text-[8.5px] font-medium text-white/70 bg-black/70 backdrop-blur-sm px-1.5 py-0.2 rounded-full border border-white/10 opacity-0 group-hover/avatar:opacity-100 transition-opacity pointer-events-none whitespace-nowrap")
                    .child("Drag to desktop"),
            )
            .child(out.map(|_| {
                div("absolute -bottom-5 z-30 px-2 py-0.5 rounded-full bg-blue-600 text-white text-[9px] font-bold shadow-lg animate-pulse whitespace-nowrap pointer-events-none").child("Drop on desktop!")
            }))
            .child(
                div("pointer-events-none relative z-10 grid place-items-center transition-transform")
                    .css(out.map_or(String::new(), |p| format!("transform:translate({}px,{}px) scale(1.08)", p.x, p.y)))
                    .child(figure)
                    .child(presence(Leave::Sync).key("zzz").child(asleep.then(|| snores(accent)))),
            )
            .child(focus_ring(cx, self.timer, accent, mode == "focus"))
            .child(burst(cx, hearts.get(), Shot::Hearts, accent).key("hearts"))
            .child(burst(&cx.scope("cleared"), confetti.get(), Shot::Confetti, "").key("confetti"));

        // Reminder and time change their face when they unfold; focus keeps its own.
        let face = cx.scope(if matches!(mode, "reminder" | "time") { format!("{mode}:{open}") } else { mode.to_string() });
        aim.sun.quiet(|s| *s = None);
        let centred = |n: Node| div("flex h-full items-center").child(n);
        let inside = match mode {
            "focus" => centred(self.focus(&face, accent)),
            "reminder" => self.reminder(&face, accent, &aim),
            "time" => centred(time(&face, &now, accent, &aim, open)),
            _ => centred(screen(&face, self.screen_ms, &aim)),
        };
        let words = div("flex h-full min-w-0 flex-1 flex-col justify-center").child(
            presence(Leave::Wait).skip_first().child(
                div("h-full min-w-0")
                    .key(if matches!(mode, "reminder" | "time") { format!("{mode}:{open}") } else { mode.to_string() })
                    .initial(pose().opacity(0).y(4))
                    .animate(pose().opacity(1).y(0))
                    .exit(pose().opacity(0).y(-4))
                    .transition(tween(0.14))
                    .child(inside),
            ),
        );
        let form = (mode == "reminder" && open).then(|| side_panel(212.0, reminder_form(cx, self.reminders, accent)).key("reminder-form"));
        let lengths = open && mode == "focus" && !self.timer.active();
        // A length half typed is still there when they open again.
        let own = (cx.state(String::new), cx.state(String::new));
        let (over, off) = (engaged.clone(), engaged);
        let card = div("relative h-full")
            .child(
                div("flex h-full items-center")
                    .no_initial()
                    .animate(if lengths { pose().opacity(0).x(-14).scale(0.97) } else { pose().opacity(1).x(0).scale(1) })
                    .transition(body())
                    .css(if lengths { "pointer-events:none" } else { "pointer-events:auto" })
                    .on_enter(move |_| over.set(true))
                    .on_leave(move |_| off.set(false))
                    .on_click_capture(move |ev| {
                        // Letting go after pulling it out is not a tap on the card.
                        if landed.quiet(std::mem::take) {
                            ev.stop();
                        }
                    })
                    .child(stage)
                    .child(words)
                    .child(presence(Leave::Sync).skip_first().child(form)),
            )
            // The lengths take the card's face; the card and its neighbours keep their size.
            .child(presence(Leave::Sync).key("lengths").child(lengths.then(|| self.lengths(accent, own))));
        let mut t = tile(companion_width(mode, open)).spills().tinted(true).glow((!photo).then(|| format!("radial-gradient(70% 120% at 18% 50%, color-mix(in srgb, {accent} 26%, transparent), transparent 70%)")));
        if matches!(mode, "reminder" | "time") {
            let toggle = self.on_toggle.clone();
            t = t.on_click(
                match (mode, open) {
                    ("time", true) => "Fold the day",
                    ("time", false) => "Show the day",
                    (_, true) => "Fold the reminders",
                    (_, false) => "Show the reminders",
                },
                move || toggle(),
            );
        }
        t.view(cx, card)
    }

    /// The session as a small timer: the figures lead, an arrow beside them opens the lengths while
    /// nothing runs, and one pill says the one thing to do next.
    fn focus(&self, cx: &Cx, accent: &'static str) -> Node {
        let (timer, minutes) = (self.timer, self.minutes);
        let (running, finished, paused, active) = (timer.running(), timer.finished(), self.paused(), timer.active());
        let figures = if active {
            countdown(timer.remaining_ms())
        } else if finished {
            "Break".into()
        } else {
            format_length(minutes)
        };
        let (t, toggle, r) = (timer.clone(), self.on_toggle.clone(), timer.clone());
        let _ = cx;
        div("min-w-0")
            .child(tile_label("", if finished { "Done" } else if paused { "Paused" } else if running { "Focusing" } else { "Focus" }))
            .child(
                div("mt-1 flex items-center")
                    .child(
                        span("text-[26px] font-semibold tabular-nums leading-none tracking-[-0.035em] transition-colors duration-300")
                            .css(format!("color:{}", if active || finished { accent } else { "white" }))
                            .child(figures),
                    )
                    // Turns round while the lengths are open.
                    .child((!active && !finished).then(|| {
                        button(format!("ml-1 grid h-[22px] w-[22px] place-items-center rounded-full text-white/60 transition-colors hover:bg-white/[0.1] hover:text-white {FOCUS} focus-visible:outline-offset-1"))
                            .label(if self.open { "Close the lengths" } else { "Pick a length" })
                            .on_click(move |ev| {
                                ev.stop();
                                toggle();
                            })
                            .animate(pose().rotate(if self.open { 180 } else { 0 }))
                            .transition(spring(400.0, 30.0))
                            .child(icon_stroke("ChevronRight", 13.0, 2.2))
                    })),
            )
            .child(
                div("mt-2 flex items-center")
                    .child(
                        button(format!("h-[22px] min-w-[58px] rounded-full px-3 text-[11px] font-semibold leading-none transition-colors {FOCUS} focus-visible:outline-offset-2"))
                            .label(if running { "Pause focus" } else if paused { "Resume focus" } else { "Start focus" })
                            .css(if running { "background:rgba(255,255,255,0.1);color:white".to_string() } else { format!("background:{accent};color:black") })
                            .on_click(move |ev| {
                                ev.stop();
                                if running {
                                    t.stop();
                                } else if paused {
                                    // The same session: the ring goes on from where it was.
                                    t.start(t.remaining_ms() / 1000.0, true);
                                } else {
                                    t.start(length_seconds(minutes), false);
                                }
                            })
                            .child(if running { "Pause" } else if paused { "Resume" } else if finished { "Again" } else { "Start" }),
                    )
                    // The way out: back to an idle timer, whenever there is a session to drop. It opens
                    // its own room as it arrives, so Pause does not jump to make way for it.
                    .child(presence(Leave::Sync).skip_first().child((active || finished).then(|| {
                        let folded = || pose().opacity(0).scale(0.5).width(0).margin_left(0);
                        button(format!("grid h-[22px] shrink-0 place-items-center overflow-hidden rounded-full bg-white/[0.08] text-white/60 transition-colors hover:bg-white/[0.14] hover:text-white {FOCUS} focus-visible:outline-offset-1"))
                            .key("reset")
                            .label("Reset focus")
                            .title("Reset")
                            .on_click(move |ev| {
                                ev.stop();
                                r.reset();
                            })
                            .initial(folded())
                            .animate(pose().opacity(1).scale(1).width(22).margin_left(6))
                            .exit(folded())
                            .transition(body())
                            .child(icon_stroke("RotateCcw", 11.0, 2.2))
                    }))),
            )
    }

    /// Every length, and one of one's own: five seconds to three hours.
    fn lengths(&self, accent: &str, (min, sec): (State<String>, State<String>)) -> Node {
        let number = |s: &State<String>| s.with(|s| s.parse::<f64>().unwrap_or(0.0));
        let seconds = number(&min) * 60.0 + number(&sec);
        let valid = (5.0..=180.0 * 60.0).contains(&seconds);
        let set: Rc<dyn Fn()> = {
            let (min, sec, pick, toggle) = (min.clone(), sec.clone(), self.on_minutes.clone(), self.on_toggle.clone());
            Rc::new(move || {
                if valid {
                    pick(seconds / 60.0);
                    min.set(String::new());
                    sec.set(String::new());
                    // Set: the lengths fold away, leaving the new time and Start.
                    toggle();
                }
            })
        };
        let ways = LENGTHS.iter().enumerate().map(|(i, m)| {
            let (m, pick, toggle) = (*m, self.on_minutes.clone(), self.on_toggle.clone());
            let on = m == self.minutes;
            button("h-[22px] rounded-full text-[11px] font-semibold tabular-nums transition-colors")
                .key(m.to_string())
                .pressed(on)
                .css(if on { format!("background:{accent};color:black") } else { "background:rgba(255,255,255,0.07);color:rgba(255,255,255,0.6)".into() })
                .initial(pose().opacity(0).scale(0.8))
                .animate(pose().opacity(1).scale(1))
                .while_tap(pose().scale(0.92))
                .transition(body().delay(0.04 + i as f32 * 0.015))
                // Picking one is the whole task: it applies and the card returns to the timer.
                .on_click(move |_| {
                    pick(m);
                    toggle();
                })
                .child(m.to_string())
        });
        let field = |value: &State<String>, unit: &'static str, label: &'static str, digits: usize| {
            let (to, enter, a, b) = (value.clone(), set.clone(), min.clone(), sec.clone());
            input(value.get(), "h-[26px] w-[48px] rounded-[8px] bg-white/[0.06] text-center text-[13px] font-semibold tabular-nums text-white outline-none transition-colors placeholder:text-[11px] placeholder:font-medium placeholder:text-white/50 focus:bg-white/[0.1]")
                .key(unit)
                .label(label)
                .placeholder(unit)
                .on_change(move |v| to.set(digits_of(&v, digits, unit == "sec")))
                .on_key(move |ev| {
                    if ev.is("Enter") {
                        enter();
                    } else if ev.is("Escape") {
                        a.set(String::new());
                        b.set(String::new());
                    }
                })
        };
        let (back, sent) = (self.on_toggle.clone(), set.clone());
        let to = pose().opacity(0).x(16).scale(0.97);
        div("absolute inset-0 flex flex-col")
            .key("lengths")
            .initial(to.clone())
            .animate(pose().opacity(1).x(0).scale(1))
            .exit(to.with(tween(0.14)))
            .transition(body())
            .on_click(|ev| ev.stop())
            .child(
                button("mb-2 flex items-center gap-0.5 self-start text-[11px] font-semibold leading-none text-white/55 transition-colors hover:text-white")
                    .label("Back to the timer")
                    .on_click(move |_| back())
                    .child(icon_stroke("ChevronLeft", 13.0, 2.4))
                    .child("Length"),
            )
            .child(div("grid grid-cols-5 gap-1").children(ways))
            .child(
                div("mt-auto flex items-center gap-1").child(field(&min, "min", "Minutes", 3)).child(span("text-[13px] font-semibold text-white/50").child(":")).child(field(&sec, "sec", "Seconds", 2)).child(
                    button("ml-auto h-[26px] rounded-full px-3.5 text-[11px] font-semibold transition-colors disabled:opacity-35")
                        .disabled(!valid)
                        .css(if valid { format!("background:{accent};color:black") } else { "background:rgba(255,255,255,0.08);color:rgba(255,255,255,0.6)".into() })
                        .on_click(move |_| sent())
                        .child("Set"),
                ),
            )
    }

    /// Folded, the next one: its time, big, and what it is about. Open, every one of them, each with
    /// its way out. When one comes due the notch opens on it by itself.
    fn reminder(&self, cx: &Cx, accent: &'static str, aim: &Aim) -> Node {
        let now = now_ms(&cx.app());
        let list = self.reminders.all();
        if self.open {
            let title = if list.is_empty() { "Reminders".to_string() } else { format!("Reminders · {}", list.len()) };
            return div("flex h-full min-w-0 flex-col py-0.5").child(tile_label("", title)).child(if list.is_empty() {
                span("mt-1.5 text-[12px] leading-snug text-white/65").child("None yet. Pick a time on the right.")
            } else {
                div("mt-1 min-h-0 flex-1 overflow-y-auto pr-1 [scrollbar-color:rgba(255,255,255,0.18)_transparent] [scrollbar-width:thin]").on_wheel(|ev| ev.stop()).children(list.iter().map(|r| self.row(r, now, accent)))
            });
        }
        let next = list.first();
        let title = match next {
            Some(n) if n.at <= now as f64 => "Reminder · now".to_string(),
            Some(n) => format!("Reminder · {}", until_label(n.at, now as f64)),
            None => "Reminder".into(),
        };
        div("flex h-full min-w-0 flex-col justify-center").child(tile_label("", title)).child(match next {
            Some(n) => {
                let about = if !n.message.is_empty() {
                    n.message.clone()
                } else if list.len() > 1 {
                    format!("+{} more", list.len() - 1)
                } else {
                    "No message".into()
                };
                div("mt-1 min-w-0")
                    .handle(&aim.at)
                    .child(span("block text-[24px] font-semibold leading-none tracking-[-0.03em] tabular-nums text-white").child(when_label(n.at, now)))
                    .child(span("mt-1.5 line-clamp-2 break-words text-[11.5px] leading-snug text-white/55").child(about))
            }
            None => div("mt-1.5 flex items-center gap-2 text-white/50")
                .handle(&aim.at)
                .child(icon_stroke("BellRing", 15.0, 2.0).css(format!("color:{accent}")))
                .child(span("text-[12.5px] leading-snug").child("Tap to set a reminder")),
        })
    }

    fn row(&self, r: &Reminder, now: i64, accent: &str) -> Node {
        let due = r.at <= now as f64;
        let when = when_label(r.at, now);
        let (reminders, id) = (self.reminders.clone(), r.id.clone());
        div("group/r flex items-start gap-2 rounded-[8px] px-1 py-1 hover:bg-white/[0.05]")
            .key(r.id.clone())
            .on_click(|ev| ev.stop())
            .child(
                div("min-w-0 flex-1")
                    .child(
                        span("block text-[12px] font-semibold tabular-nums leading-tight")
                            .css(format!("color:{}", if due { accent } else { "white" }))
                            .child(if due { format!("Now · {when}") } else { when }),
                    )
                    .child((!r.message.is_empty()).then(|| span("block break-words text-[11px] leading-snug text-white/55").child(&r.message))),
            )
            .child(
                button(format!("mt-0.5 grid h-[22px] w-[22px] shrink-0 place-items-center rounded-full text-white/60 opacity-0 transition-all hover:bg-white/[0.1] hover:text-white focus-visible:opacity-100 group-hover/r:opacity-100 group-focus-within/r:opacity-100 {FOCUS} focus-visible:outline-offset-1"))
                    .label("Remove reminder")
                    .on_click(move |ev| {
                        ev.stop();
                        reminders.remove(&id);
                    })
                    .child(icon_stroke("X", 12.0, 2.2)),
            )
    }
}

/// "3:07", rounded up, so that it says 0:00 only when it is over.
fn countdown(ms: f64) -> String {
    let total = (ms / 1000.0).ceil() as i64;
    format!("{}:{}", total / 60, pad2(total % 60))
}

/// What may be typed for a part of a length.
fn digits_of(v: &str, most: usize, seconds: bool) -> String {
    let v: String = v.chars().filter(char::is_ascii_digit).take(most).collect();
    if seconds && v.parse::<u32>().is_ok_and(|n| n > 59) {
        "59".into()
    } else {
        v
    }
}

/// Asleep: z's drifting up, one after another.
fn snores(accent: &str) -> Node {
    div("pointer-events-none absolute right-2 top-2").key("zzz").initial(pose().opacity(0)).animate(pose().opacity(1)).exit(pose().opacity(0)).children((0..3).map(|i| {
        span("absolute font-bold leading-none")
            .key(i)
            .css(format!("color:{accent};font-size:{}px;text-shadow:0 0 6px {accent}", 9 + i * 3))
            .initial(pose().opacity(0).x(0).y(0))
            .animate(pose().opacity([0.0, 1.0, 1.0, 0.0]).x([0.0, 4.0, 8.0, 11.0]).y([0.0, -5.0, -11.0, -16.0]))
            .transition(tween(3.0).ease(EASE_OUT).forever().delay(i as f32))
            .child("z")
    }))
}

/// The session, worn by the companion: the breathing dotted ring around it lights up clockwise as
/// the time passes. Paused, it holds its breath.
fn focus_ring(cx: &Cx, timer: &Timer, accent: &str, shown: bool) -> Node {
    let cx = &cx.scope("FocusRing");
    let visible = shown && (timer.active() || timer.finished());
    presence(Leave::Sync).key("ring").child(visible.then(|| {
        let t = timer.clone();
        // Done, the ring is whole: the session came all the way round.
        let gone = move || if t.finished() || t.duration_ms() <= 0.0 { 1.0 } else { 1.0 - t.remaining_ms() / t.duration_ms() };
        div("pointer-events-none absolute inset-0 z-0 grid place-items-center")
            .key("ring")
            .initial(pose().opacity(0).scale(0.9))
            .animate(pose().opacity(1).scale(1))
            .exit(pose().opacity(0).scale(0.9).with(tween(0.18)))
            .transition(body())
            .child(div("").css(format!("transform:scale({})", RING / 64.0)).child(orb(cx, Form::Ring, Color::parse(accent).unwrap_or(Color::WHITE), !timer.running(), gone)))
    }))
}

/// A panel that opens beside the card, its width in step with the card's own so nothing in the card
/// is squeezed and let go again. What is in it is laid out once and only uncovered.
fn side_panel(width: f32, inside: Node) -> Node {
    let shut = || pose().width(0).opacity(0);
    div("h-full shrink-0 overflow-hidden")
        .initial(shut())
        .animate(pose().width(width).opacity(1))
        .exit(shut())
        .transition(body().on(Prop::Opacity, tween(0.15)))
        .child(div("ml-3 h-full").css(format!("width:{}px", width - 12.0)).child(inside))
}

/// Quick times: they fill the time field, and Set confirms.
const SOON: [(&str, i64); 3] = [("10 min", 10), ("30 min", 30), ("1 hour", 60)];

/// A new reminder: a time, a message or none, Set.
fn reminder_form(cx: &Cx, reminders: &Reminders, accent: &str) -> Node {
    let cx = &cx.scope("ReminderForm");
    let app = cx.app();
    let ahead = |minutes: i64| {
        let app = app.clone();
        move || Time::read(&input_time(now_ms(&app), minutes * 60_000))
    };
    let time = cx.state(ahead(10));
    let message = cx.state(String::new);
    let ready = time.get().value().is_some();
    let set = {
        let (time, message, reminders, app, soon) = (time.clone(), message.clone(), reminders.clone(), app.clone(), ahead(10));
        Rc::new(move || {
            let Some(at) = time.get().value().and_then(|t| next_at(&t, &local(now_ms(&app)))) else { return };
            message.with(|m| reminders.add(at, m));
            message.set(String::new());
            time.set(soon());
        })
    };
    let (enter, typed) = (set.clone(), message.clone());
    div("flex h-full w-[200px] shrink-0 flex-col border-l border-white/[0.08] pl-3")
        .on_click(|ev| ev.stop())
        .child(tile_label("", "New reminder"))
        .child(
            div("mt-1.5 flex gap-1.5")
                .child(time_field(cx, &time, "Time", "h-[26px] min-w-0 flex-1 rounded-[8px] bg-white/[0.08] px-2 text-[12px] font-medium text-white outline-none focus:bg-white/[0.12]"))
                .child(button("h-[26px] shrink-0 rounded-full px-3 text-[11px] font-semibold text-black disabled:opacity-40").css(format!("background:{accent}")).disabled(!ready).on_click(move |_| set()).child("Set")),
        )
        .child(
            input(message.get(), "mt-1.5 h-[26px] rounded-[8px] bg-white/[0.08] px-2 text-[12px] text-white outline-none placeholder:text-white/50 focus:bg-white/[0.12]")
                .max_length(120)
                .placeholder("Message (optional)")
                .on_change(move |v| typed.set(v))
                .on_key(move |ev| {
                    if ev.is("Enter") {
                        enter();
                    }
                }),
        )
        .child(div("mt-1.5 flex gap-1").children(SOON.iter().map(|(label, minutes)| {
            let (time, soon) = (time.clone(), ahead(*minutes));
            button("h-[22px] flex-1 rounded-full bg-white/[0.06] text-[11px] font-medium text-white/60 transition-colors hover:bg-white/[0.12] hover:text-white")
                .key(*label)
                .on_click(move |_| time.set(soon()))
                .child(*label)
        })))
}

const SUNRISE: u32 = 6 * 60;
const SUNSET: u32 = 18 * 60;
/// The day's drawing, and where in it the horizon is and how high the sun goes.
const DAY_W: f32 = 200.0;
const DAY_H: f32 = 44.0;
const HORIZON: f32 = 25.0;
const RISE: f32 = 17.0;

/// "3h 21m", "45m".
fn how_long(m: u32) -> String {
    if m >= 60 {
        format!("{}h {}m", m / 60, pad2(m % 60))
    } else {
        format!("{m}m")
    }
}
/// A minute of the day on a 12-hour clock: 360 is "6 AM".
fn hour_name(m: u32) -> String {
    let h = m / 60 % 12;
    format!("{} {}", if h == 0 { 12 } else { h }, if m < 720 { "AM" } else { "PM" })
}
/// The sun's height at a share of the day: over the horizon by day, highest at noon.
fn height(t: f32) -> f32 {
    HORIZON + RISE * (TAU * t).cos()
}

/// The clock with its date. Folded, one line about the light; open, the whole day as one smooth
/// wave through a horizon, with the sun riding it by day and a moon under it by night.
fn time(cx: &Cx, now: &crate::kit::time::When, accent: &str, aim: &Aim, open: bool) -> Node {
    let calm = cx.calm();
    let minute = now.hour() * 60 + now.minute();
    let up = (SUNRISE..SUNSET).contains(&minute);
    let (left, till) = (how_long(SUNSET.saturating_sub(minute)), how_long((SUNRISE + 1440 - minute) % 1440));
    let (hours, minutes) = (time12(now).0.split(':').next().unwrap_or_default().to_string(), pad2(now.minute()));
    let colon = span("mx-[1px]").css(format!("color:{accent}")).child(":");
    let clock = div("flex items-baseline text-[28px] font-semibold leading-none tracking-[-0.045em] tabular-nums text-white")
        .child(span("").child(hours))
        .child(if calm { colon.animate(pose().opacity(1)).transition(instant()) } else { colon.animate(pose().opacity([1.0, 0.15, 1.0])).transition(tween(1.0).ease(EASE_IN_OUT).forever()) })
        .child(
            presence(Leave::Pop)
                .skip_first()
                .child(span("").key(minutes.clone()).initial(pose().y(-10).opacity(0)).animate(pose().y(0).opacity(1)).exit(pose().y(10).opacity(0)).transition(spring(300.0, 26.0)).child(minutes)),
        )
        .child(span("ml-1 text-[11px] font-semibold tracking-normal text-white/50").child(if now.hour() < 12 { "AM" } else { "PM" }));

    if !open {
        return div("min-w-0").child(clock).child(span("mt-1.5 block text-[11px] font-semibold leading-none text-white/80").child(say(now, Fmt::WeekdayShortMonthShortDay))).child(
            span("mt-1.5 flex items-center gap-1 text-[11px] font-medium leading-none text-white/50")
                .child(span("").handle(&aim.at).css(format!("color:{}", if up { accent } else { "rgba(255,255,255,0.7)" })).child(icon_stroke(if up { "Sun" } else { "Moon" }, 10.0, 2.4)))
                .child(if up { format!("{left} left") } else { format!("Up in {till}") }),
        );
    }

    let t = minute as f32 / 1440.0;
    let sun = pt(t * DAY_W, height(t));
    aim.sun.quiet(|s| *s = Some(sun));
    let points: Vec<Point> = (0..=120).map(|i| i as f32 / 120.0).map(|t| pt(t * DAY_W, height(t))).collect();
    let line = |p: &Point| format!("{} {}", fixed(p.x as f64, 1), fixed(p.y as f64, 1));
    let day: String = points.iter().enumerate().map(|(i, p)| format!("{} {} ", if i == 0 { 'M' } else { 'L' }, line(p))).collect();
    let (dawn, dusk) = (DAY_W * 0.25, DAY_W * 0.75);
    let over: String = points.iter().filter(|p| (dawn..=dusk).contains(&p.x)).map(|p| format!("L {} ", line(p))).collect();
    let stroke = |d: &str, color: &str| shape::path().attr("d", d).attr("fill", "none").attr("stroke", color).attr("stroke-width", 2).attr("stroke-linecap", "round");
    let mark = |x: f32, label: String, before: bool| {
        shape::g()
            .key(label.clone())
            .child(shape::circle().attr("cx", x).attr("cy", HORIZON).attr("r", 1.6).attr("fill", "rgba(255,255,255,0.45)"))
            // Above the line and outside the crossing, where the wave is not.
            .child(
                shape::text()
                    .attr("x", x + if before { -5.0 } else { 5.0 })
                    .attr("y", HORIZON - 4.0)
                    .attr("text-anchor", if before { "end" } else { "start" })
                    .attr("font-size", 8)
                    .attr("font-weight", 500)
                    .attr("fill", "rgba(255,255,255,0.4)")
                    .css("font-variant-numeric:tabular-nums")
                    .child(label),
            )
    };
    let body = shape::g().attr("transform", format!("translate({} {})", sun.x, sun.y)).children(if up {
        let ray = |i: i32| {
            shape::line().attr("x1", 0).attr("y1", -6.5).attr("x2", 0).attr("y2", -8.8).attr("stroke", accent).attr("stroke-width", 1.3).attr("stroke-linecap", "round").attr("transform", format!("rotate({})", i * 45))
        };
        vec![
            shape::g().animate(pose().rotate(360)).transition(tween(24.0).ease(LINEAR).forever()).children((0..8).map(ray)),
            shape::circle().attr("r", 4.3).attr("fill", accent).css(format!("filter:drop-shadow(0 0 5px {accent})")),
        ]
    } else {
        let moon = |fill: &str| shape::circle().attr("r", 4.3).attr("fill", fill);
        vec![shape::g().attr("opacity", 0.8).child(moon("rgba(255,255,255,0.9)")).child(moon("#0d0f14").attr("cx", 2).attr("cy", -1.5))]
    });
    let light = |at: &str, alpha: f32| shape::stop().attr("offset", at).attr("stop-color", accent).attr("stop-opacity", alpha);
    let drawing = svg("mt-1.5 block w-full overflow-visible")
        .handle(&aim.at)
        .view(0.0, 0.0, DAY_W, DAY_H)
        .css(format!("height:{DAY_H}px"))
        .child(shape::linear_gradient().attr("id", "daylight").attr("x1", 0).attr("y1", 0).attr("x2", 0).attr("y2", 1).child(light("0%", 0.22)).child(light("100%", 0.0)))
        // Daylight, softly lit above the horizon.
        .child(shape::path().attr("d", format!("M {dawn} {HORIZON} {over}L {dusk} {HORIZON} Z")).attr("fill", "url(#daylight)"))
        .child(shape::line().attr("x1", 0).attr("y1", HORIZON).attr("x2", DAY_W).attr("y2", HORIZON).attr("stroke", "rgba(255,255,255,0.22)").attr("stroke-width", 1))
        // The whole day, faint; the part already gone, in the companion's colour.
        .child(stroke(&day, "rgba(255,255,255,0.13)"))
        .child(stroke(&day, accent).attr("stroke-opacity", 0.8).attr("pathLength", 1).attr("stroke-dasharray", format!("{t} 1")))
        .child(mark(dawn, hour_name(SUNRISE), true))
        .child(mark(dusk, hour_name(SUNSET), false))
        .child(body);
    div("w-full min-w-0")
        .child(
            div("flex items-center gap-2.5").child(clock).child(
                div("flex flex-col gap-[3px] leading-none")
                    .child(span("text-[11px] font-semibold text-white/80").child(say(now, Fmt::Weekday)))
                    .child(span("text-[11px] font-medium text-white/50").child(say(now, Fmt::MonthShortDay))),
            ),
        )
        .child(drawing)
        .child(span("mt-1.5 block text-[11px] font-medium leading-none text-white/50").child(if up { format!("{left} of daylight left") } else { format!("Sunrise in {till}") }))
}

/// Today's total as one big figure, counted on this PC.
fn screen(cx: &Cx, ms: Option<f64>, aim: &Aim) -> Node {
    div("min-w-0")
        .child(tile_label("", "Screen time"))
        .child(span("mt-1 block text-[28px] font-semibold leading-none tracking-[-0.04em] tabular-nums text-white").handle(&aim.at).child(ms.map_or("—".to_string(), format_screen_time)))
        .child(scrolling_text(cx, "Today", "mt-2 text-[11px] leading-none text-white/50", 28.0, 2.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::desk::Desk;
    use crate::data::planner::{reminders, tasks, timer};

    #[test]
    fn it_sleeps_by_the_rule_chosen() {
        // The clock's companion keeps the clock's hours, whatever the setting.
        assert!(asleep("time", "never", 22, false) && !asleep("time", "idle", 12, true) && asleep("time", "never", 5, false));
        assert!(!asleep("focus", "time", 22, true) && asleep("focus", "time", 23, false) && !asleep("focus", "time", 6, false));
        assert!(asleep("screen", "idle", 12, true) && !asleep("screen", "idle", 3, false) && !asleep("screen", "never", 3, true));
    }

    #[test]
    fn it_leans_only_so_far() {
        assert_eq!(lean(1000.0, -1000.0), [7.0, -4.0, 9.0]);
        assert_eq!(lean(50.0, 0.0), [3.0, 0.0, 4.0]);
    }

    #[test]
    fn lengths_are_typed_in_digits() {
        assert_eq!(digits_of("1a2b34", 3, false), "123");
        assert_eq!((digits_of("75", 2, true), digits_of("07", 2, true)), ("59".to_string(), "07".to_string()));
        assert_eq!((countdown(5_900.0), countdown(1_500_000.0)), ("0:06".to_string(), "25:00".to_string()));
    }

    #[test]
    fn the_sun_crosses_the_horizon_at_six() {
        assert!((height(0.25) - HORIZON).abs() < 1e-3 && (height(0.75) - HORIZON).abs() < 1e-3);
        assert!(height(0.5) < HORIZON && height(0.0) > HORIZON, "up is less");
        assert_eq!((hour_name(SUNRISE), hour_name(SUNSET), hour_name(0)), ("6 AM".to_string(), "6 PM".to_string(), "12 AM".to_string()));
        assert_eq!((how_long(471), how_long(45), how_long(600)), ("7h 51m".to_string(), "45m".to_string(), "10h 00m".to_string()));
    }

    #[test]
    fn pulled_out_of_the_card_it_goes_to_the_desktop() {
        let mut d = Desk::new((300.0, 160.0), json!({}), |cx| {
            let (timer, tasks, reminders) = (timer(cx, true), tasks(cx), reminders(cx));
            CompanionTile {
                avatar: "bun",
                photo: None,
                tasks: &tasks,
                reminders: &reminders,
                timer: &timer,
                screen_ms: None,
                track: None,
                playing: false,
                mode: "focus",
                sleeps: "never",
                minutes: 25.0,
                on_minutes: Rc::new(|_| {}),
                open: false,
                on_toggle: Rc::new(|| {}),
            }
            .view(cx)
        });
        d.page.moved(1000.0, 0.0);
        let from = d.page.find("Drag down to desktop to place anywhere on Windows").expect("the companion").center();
        let drag = |d: &mut Desk, by: f32| {
            d.page.pointer(Some(from), Mods::default());
            d.page.down(from, Button::Left, Mods::default());
            let to = pt(from.x, from.y + by);
            d.page.pointer(Some(to), Mods::default());
            d.wait(0.1);
            let offered = d.says("Drop on desktop!");
            d.page.up(to, Button::Left, Mods::default());
            offered
        };
        assert!(!drag(&mut d, 5.0) && d.calls("companion:spawn").is_empty());
        assert!(drag(&mut d, 200.0));
        let sent = d.calls("companion:spawn");
        assert_eq!((sent.len(), &sent[0][0]["avatar"]), (1, &json!("bun")));
        // Its window is put with the pointer in its middle.
        let off = |k: &str, want: f32| (sent[0][0][k].as_f64().unwrap() - want as f64).abs();
        assert!(off("x", 925.0 + from.x) < 0.01 && off("y", from.y + 125.0) < 0.01, "{sent:?} {from:?}");
    }
}
