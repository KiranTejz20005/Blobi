//! The Clock app's timer: a ruler of minutes to set it, then the time left. Setting and running
//! share one shell, so Start never makes it outgrow its card.
use super::WidgetData;
use crate::data::planner::length_seconds;
use crate::kit::js::{pad2, round as js_round};
use crate::kit::widgets::{span as units, SizeKey, MEDIUM, UNIT};
use crate::kit::*;
use blobi_ui::ui::*;
use std::rc::Rc;

const MAX_MIN: i64 = 60;
const ACCENT: &str = "var(--color-ios-orange)";

/// How far a flick at this speed (px/s) would carry (Apple's `Designing Fluid Interfaces`).
fn project(velocity: f64) -> f64 {
    const DECELERATION: f64 = 0.998;
    velocity / 1000.0 * DECELERATION / (1.0 - DECELERATION)
}
fn clamp_min(n: f64) -> i64 {
    (js_round(n) as i64).clamp(0, MAX_MIN)
}
/// `05:00`, or `1:00:00` from an hour on; part of a second counts as a whole one.
fn pad_clock(secs: f64) -> String {
    let s = secs.ceil().max(0.0) as i64;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{}:{}", pad2(m), pad2(s))
    } else {
        format!("{}:{}", pad2(m), pad2(s))
    }
}
/// The length from Settings in whole minutes, or 25 when that is none.
fn seed(minutes: f64) -> i64 {
    match clamp_min(js_round(length_seconds(minutes) / 60.0)) {
        0 => 25,
        n => n,
    }
}

/// A pointer dragging something sideways, read the way Motion reads it: it starts after 3 pixels,
/// and its speed is that of the last tenth of a second.
#[derive(Clone, Default)]
struct Pan {
    /// Where the pointer was and when; the first is where it went down.
    trail: Vec<(f32, f32, f64)>,
    /// Where the thing was when the drag started.
    origin: Option<f32>,
}
impl Pan {
    fn down(x: f32, y: f32, now: f64) -> Pan {
        Pan { trail: vec![(x, y, now)], origin: None }
    }
    /// How far the pointer has come, once it counts as dragging. `at` is where the thing is now.
    fn moved(&mut self, x: f32, y: f32, now: f64, at: f32) -> Option<f32> {
        let first = *self.trail.first()?;
        let (dx, dy) = (x - first.0, y - first.1);
        if self.origin.is_none() && dx.hypot(dy) < 3.0 {
            return None;
        }
        // One place for each frame.
        if self.trail.len() > 1 && self.trail.last().is_some_and(|l| l.2 == now) {
            self.trail.pop();
        }
        self.trail.push((x, y, now));
        Some(*self.origin.get_or_insert(at) + dx)
    }
    /// Pixels a second.
    fn speed(&self) -> f64 {
        const WINDOW: f64 = 0.1;
        let t = &self.trail;
        let Some(last) = t.last().filter(|_| t.len() > 1) else { return 0.0 };
        let mut i = t.iter().rposition(|p| last.2 - p.2 > WINDOW).unwrap_or(0);
        // A long rest before the first move says nothing about the speed.
        if i == 0 && t.len() > 2 && last.2 - t[0].2 > WINDOW * 2.0 {
            i = 1;
        }
        let secs = last.2 - t[i].2;
        if secs == 0.0 {
            0.0
        } else {
            (last.0 - t[i].0) as f64 / secs
        }
    }
}

/// Past either end the ruler gives less than a fifth of the way.
fn elastic(x: f32, min: f32) -> f32 {
    const GIVE: f32 = 0.18;
    if x < min {
        min + (x - min) * GIVE
    } else if x > 0.0 {
        x * GIVE
    } else {
        x
    }
}

/// Minutes on a scale that is dragged under a fixed caret: long marks with numbers every five.
fn minute_ruler(cx: &Cx, value: i64, compact: bool, on_change: Rc<dyn Fn(i64)>) -> Node {
    let cx = &cx.scope("MinuteRuler");
    let calm = cx.calm();
    let app = cx.app();
    let step: f32 = if compact { 6.0 } else { 8.0 };
    let ruler = if compact { 28.0 } else { 48.0 };
    let height = ruler + if compact { 0.0 } else { 16.0 };
    let x = cx.motion(-value as f32 * step);
    let pan = cx.state(|| None::<Pan>);
    let last = cx.state(|| value);
    cx.effect((value, calm), {
        let (x, pan, app) = (x.clone(), pan.clone(), app.clone());
        move || {
            let to = -value as f32 * step;
            let dragging = pan.with(|p| p.as_ref().is_some_and(|p| p.origin.is_some()));
            if !dragging && (x.get() != to || x.moving()) {
                app.fling(&x, to, x.velocity(), &if calm { calm_tween() } else { text_swap() });
            }
        }
    });

    let down = {
        let (x, pan, app) = (x.clone(), pan.clone(), app.clone());
        move |ev: &mut Ev| {
            ev.stop();
            if ev.button == Button::Left {
                ev.capture();
                // Caught where it is.
                x.set(x.get());
                pan.quiet(|p| *p = Some(Pan::down(ev.x, ev.y, app.seconds())));
            }
        }
    };
    let moved = {
        let (x, pan, app, last, change) = (x.clone(), pan.clone(), app.clone(), last.clone(), on_change.clone());
        move |ev: &mut Ev| {
            let Some(to) = pan.quiet(|p| p.as_mut().and_then(|p| p.moved(ev.x, ev.y, app.seconds(), x.get()))) else { return };
            x.set(elastic(to, -MAX_MIN as f32 * step));
            app.refresh();
            let next = clamp_min((-x.get() / step) as f64);
            if last.quiet(|l| std::mem::replace(l, next)) != next {
                change(next);
            }
        }
    };
    let up = {
        let x = x.clone();
        move |_: &mut Ev| {
            let Some(p) = pan.quiet(Option::take).filter(|p| p.origin.is_some()) else { return };
            let speed = p.speed();
            let next = clamp_min(-(x.get() as f64 + project(speed)) / step as f64);
            last.quiet(|l| *l = next);
            on_change(next);
            app.fling(&x, -next as f32 * step, speed as f32, &if calm { calm_tween() } else { body() });
        }
    };

    const MASK: &str = "linear-gradient(to right, transparent, black 12%, black 88%, transparent)";
    div("relative w-full select-none")
        .css(format!("height:{height}px"))
        .label("Timer duration in minutes")
        .child(div("absolute inset-x-0 top-0 overflow-hidden").css(format!("height:{height}px;mask-image:{MASK}")).child(
            div("absolute top-0 touch-none will-change-transform").css(format!("left:50%;height:{height}px;width:{}px", MAX_MIN as f32 * step)).bind(Prop::X, &x).on_down(down).on_move(moved).on_up(up).children(
                (0..=MAX_MIN).map(|n| {
                    let major = n % 5 == 0;
                    let (w, h, top, opacity) = match (major, compact) {
                        (true, true) => (2.0, 16, 6, 1.0),
                        (true, false) => (2.0, 26, 10, 1.0),
                        (false, true) => (1.5, 8, 14, 0.55),
                        (false, false) => (1.5, 13, 23, 0.55),
                    };
                    div("absolute top-0 flex flex-col items-center")
                        .css(format!("left:{}px;transform:translateX(-50%)", n as f32 * step))
                        .child(span("rounded-full").css(format!("width:{w}px;height:{h}px;margin-top:{top}px;background:{ACCENT};opacity:{opacity}")))
                        .child((major && !compact).then(|| span("mt-1.5 text-[11px] font-medium tabular-nums tracking-[-0.01em]").css(format!("color:{ACCENT}")).child(n.to_string())))
                }),
            ),
        ))
        .child(
            div("pointer-events-none absolute left-1/2 z-[2] -translate-x-1/2")
                .css(format!("top:{}px", ruler - if compact { 1.0 } else { 2.0 }))
                .child(span("block border-x-[5px] border-b-[7px] border-x-transparent border-b-[var(--color-ios-orange)]").css("width:0px;height:0px")),
        )
}

/// What is left as a bar, where the ruler was.
fn progress_track(share: f64, compact: bool, status: &'static str, calm: bool) -> Node {
    let left = (1.0 - share).clamp(0.0, 1.0);
    div("relative flex w-full flex-col justify-center")
        .css(format!("height:{}px", if compact { 28 } else { 64 }))
        .label(status)
        .child(
            div("relative h-2 w-full overflow-hidden rounded-full bg-white/[0.08]")
                .child(div("absolute inset-y-0 left-0 origin-left rounded-full bg-ios-orange").css("width:100%").animate(pose().scale_x(left as f32)).transition(if calm { calm_tween() } else { glide() })),
        )
        .child((!compact).then(|| span("mt-2 text-center text-[11px] font-medium tracking-[0.02em] text-white/45").child(status)))
}

#[derive(Clone, Copy)]
enum PillTone {
    Orange,
    Grey,
    Green,
}

fn pill(cx: &Cx, name: &'static str, tone: PillTone, disabled: bool, compact: bool, on_press: impl Fn() + 'static) -> Node {
    let face = match tone {
        PillTone::Orange => "color:var(--color-ios-orange);background:color-mix(in srgb, var(--color-ios-orange) 18%, transparent)",
        PillTone::Green => "color:var(--color-ios-green);background:color-mix(in srgb, var(--color-ios-green) 18%, transparent)",
        PillTone::Grey => "color:rgba(255,255,255,0.75);background:rgba(255,255,255,0.1)",
    };
    let b = button("shrink-0 rounded-full font-semibold tracking-[-0.01em] transition-[background-color,transform,opacity] duration-150 ease-out disabled:opacity-40")
        .class(if compact { "px-2.5 py-1.5 text-[11px]" } else { "px-4 py-2 text-[13px]" })
        .css(face)
        .label(name)
        .disabled(disabled)
        .transition(press())
        .on_click(move |ev| {
            ev.stop();
            on_press();
        })
        .child(name);
    if cx.calm() || disabled {
        b
    } else {
        b.while_tap(pose().scale(0.97))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Idle,
    Running,
    Paused,
    Done,
}

pub fn timer(cx: &Cx, d: &WidgetData) -> Node {
    let cx = &cx.scope("TimerBar");
    let size = widget_size(cx, SizeKey::M);
    let (compact, large) = (size == SizeKey::B, size == SizeKey::L);
    let calm = cx.calm();
    let t = d.timer.clone();
    let (left, finished) = (t.remaining_ms(), t.finished());
    let mode = match () {
        _ if finished => Mode::Done,
        _ if t.running() => Mode::Running,
        _ if left > 0.0 => Mode::Paused,
        _ => Mode::Idle,
    };
    let idle = mode == Mode::Idle;
    let share = match mode {
        Mode::Done => 1.0,
        Mode::Idle => 0.0,
        _ if t.duration_ms() > 0.0 => 1.0 - left / t.duration_ms(),
        _ => 0.0,
    };

    let mins = cx.state(|| seed(d.minutes));
    // Back to the length in Settings whenever there is no run.
    cx.effect((d.minutes.to_bits(), idle), {
        let (mins, minutes) = (mins.clone(), d.minutes);
        move || {
            if idle {
                mins.set(seed(minutes));
            }
        }
    });
    let chosen = mins.get();
    let face = match mode {
        Mode::Done => "00:00".into(),
        Mode::Idle => pad_clock(chosen as f64 * 60.0),
        _ => pad_clock(left / 1000.0),
    };

    let act = |f: fn(&crate::data::planner::Timer, i64)| {
        let t = t.clone();
        move || f(&t, chosen)
    };
    let primary = match mode {
        Mode::Idle => pill(cx, if compact { "Start" } else { "Start Timer" }, PillTone::Orange, chosen <= 0, compact, act(|t, mins| t.start(mins as f64 * 60.0, false))),
        Mode::Done => pill(
            cx,
            "Restart",
            PillTone::Orange,
            false,
            compact,
            act(|t, mins| {
                let secs = if mins > 0 { mins as f64 * 60.0 } else { js_round(t.duration_ms() / 1000.0).max(1.0) };
                t.reset();
                t.start(secs, false);
            }),
        ),
        Mode::Running => pill(cx, "Pause", PillTone::Orange, false, compact, act(|t, _| t.stop())),
        Mode::Paused => pill(cx, "Resume", PillTone::Green, false, compact, act(|t, _| t.start(t.remaining_ms() / 1000.0, true))),
    };
    let fades = |n: Node, away: Pose, rest: Pose, trans: Trans| {
        let n = n.animate(rest).transition(if calm { calm_tween() } else { trans });
        if calm {
            n.no_initial()
        } else {
            n.initial(away.clone()).exit(away)
        }
    };
    let ease = |secs| tween(secs).ease(EASE_STRONG);
    let actions = div("flex items-center gap-2").child((!idle).then(|| pill(cx, "Cancel", PillTone::Grey, false, compact, act(|t, _| t.reset())))).child(
        presence(Leave::Wait).skip_first().child(
            fades(div(""), pose().opacity(0).scale(0.96), pose().opacity(1).scale(1), glyph_swap())
                .key(match mode {
                    Mode::Idle => "start",
                    Mode::Running => "running",
                    Mode::Paused => "paused",
                    Mode::Done => "done",
                })
                .child(primary),
        ),
    );
    let status = match mode {
        Mode::Done => "Done",
        Mode::Paused => "Paused",
        _ => "Remaining",
    };
    let stage = presence(Leave::Wait).skip_first().child(fades(div("w-full"), pose().opacity(0), pose().opacity(1), ease(0.16)).key(if idle { "ruler" } else { "progress" }).child(if idle {
        let mins = mins.clone();
        minute_ruler(cx, chosen, compact, Rc::new(move |n| mins.set(n)))
    } else {
        progress_track(share, compact, status, calm)
    }));
    let readout = rolling(
        cx,
        &face,
        &format!(
            "font-light tabular-nums leading-none tracking-[-0.04em] {}",
            if compact {
                "text-[20px]"
            } else if large {
                "text-[44px]"
            } else {
                "text-[34px]"
            }
        ),
        &format!("color:{ACCENT}"),
    );

    let inside = if compact {
        div("flex h-full items-center gap-2.5").child(div("min-w-0 flex-1").child(stage)).child(readout).child(actions)
    } else {
        let n = div("flex h-full min-h-0 flex-col justify-between gap-2").animate(pose().opacity(1)).transition(if calm { calm_tween() } else { ease(0.18) });
        let n = if calm { n.no_initial() } else { n.initial(pose().opacity(0.85)) };
        n.child(div("flex min-h-0 flex-1 flex-col justify-center").class_if(large, "gap-3").child(stage)).child(div("flex items-end justify-between gap-3 px-0.5").child(actions).child(readout))
    };
    tile(MEDIUM)
        .height(if compact {
            UNIT
        } else if large {
            units(4)
        } else {
            TILE
        })
        .class(if compact { "!px-2.5 !py-1.5" } else { "!p-3" })
        .view(cx, div("flex h-full min-h-0 flex-col overflow-hidden").stop_clicks().child(inside))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_rounds_up_and_grows_an_hour() {
        assert_eq!([0.0, 59.2, 1500.0, 3600.0, -3.0].map(pad_clock), ["00:00", "01:00", "25:00", "1:00:00", "00:00"]);
    }

    #[test]
    fn a_length_from_settings_becomes_whole_minutes() {
        assert_eq!([0.0, -1.0, 0.2, 1.5, 25.0, 90.0].map(seed), [25, 25, 25, 2, 25, 60]);
    }

    #[test]
    fn a_drag_starts_after_three_pixels_from_where_the_ruler_was() {
        let mut p = Pan::down(100.0, 10.0, 0.0);
        assert_eq!(p.moved(98.0, 10.0, 0.016, -200.0), None);
        assert_eq!(p.moved(96.0, 10.0, 0.032, -200.0), Some(-204.0));
        // The ruler has moved since; the drag is still measured from where it began.
        assert_eq!(p.moved(90.0, 10.0, 0.048, -204.0), Some(-210.0));
    }

    #[test]
    fn speed_is_that_of_the_last_tenth_of_a_second() {
        let mut p = Pan::down(0.0, 0.0, 0.0);
        for i in 1..=20 {
            p.moved(i as f32 * 10.0, 0.0, 1.0 + i as f64 * 0.02, 0.0);
        }
        assert!((p.speed() - 500.0).abs() < 1.0, "{}", p.speed());
        assert_eq!(Pan::down(0.0, 0.0, 0.0).speed(), 0.0);
        // The rest between going down and the first move is left out.
        let mut p = Pan::down(0.0, 0.0, 0.0);
        p.moved(10.0, 0.0, 1.0, 0.0);
        p.moved(20.0, 0.0, 1.02, 0.0);
        assert!((p.speed() - 500.0).abs() < 1.0, "{}", p.speed());
    }

    #[test]
    fn the_ruler_gives_a_little_past_its_ends() {
        assert_eq!([elastic(-240.0, -480.0), elastic(100.0, -480.0), elastic(-580.0, -480.0)], [-240.0, 18.0, -498.0]);
    }
}
