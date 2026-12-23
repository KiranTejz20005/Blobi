//! A focus session just ended (`widgets/DoneView.tsx`): the companion says so in a speech bubble.
use super::avatar;
use crate::data::planner::{length_seconds, Timer};
use crate::kit::*;
use blobi_ui::ui::*;
use blobi_ui::Curve;

pub const DONE_WIDTH: f32 = 280.0;
pub const DONE_HEIGHT: f32 = 124.0;

/// A few ways to say it, so that it is not the same line every time.
const CHEERS: [&str; 4] = ["Done!", "Nailed it!", "All done!", "Nice work!"];

fn went(ms: f64) -> String {
    let secs = js::round(ms / 1000.0);
    if secs < 60.0 {
        format!("{} sec", js::num(secs))
    } else {
        format!("{} min", js::num(js::round(secs / 60.0)))
    }
}

/// `look` is the companion's kind, or `photo`; `minutes` how long the next session would be.
pub fn done_view(cx: &Cx, timer: &Timer, minutes: f64, look: &str, photo: Option<&str>, accent: &str, on_done: impl Fn() + Clone + 'static) -> Node {
    let cx = &cx.scope("DoneView");
    let calm = cx.calm();
    // The time it ended picks the line.
    let cheer = cx.memo((), |_| CHEERS[cx.app().wall().timestamp_millis().unsigned_abs() as usize / 7 % CHEERS.len()]);
    let enter = |n: Node, from: Pose, trans: Trans| if calm { n.no_initial().transition(calm_tween()) } else { n.initial(from).transition(trans) };

    let who = enter(div("grid h-[52px] w-[52px] shrink-0 place-items-center"), pose().y(12).scale(0.92).opacity(0), pop()).animate(pose().y(0).scale(1).opacity(1)).child(avatar(
        cx,
        look,
        photo,
        "h-[44px] w-[44px] rounded-full object-cover",
        48.0,
    ));
    let bubble = enter(div("relative rounded-[14px] bg-white px-3 py-1.5 shadow-[0_8px_20px_-8px_rgba(0,0,0,0.8)]"), pose().scale(0.92).opacity(0), pop().delay(0.12))
        .css("transform-origin:0% 50%")
        .animate(pose().scale(1).opacity(1))
        // The tail: a corner pointing left, at the companion.
        .child(span("absolute -left-[4px] top-1/2 h-[9px] w-[9px] -translate-y-1/2 rotate-45 rounded-[2px] bg-white"))
        .child(span("relative block whitespace-nowrap text-[13px] font-bold leading-tight text-black").child(cheer))
        .child(span("relative block whitespace-nowrap text-[11px] font-medium leading-tight text-black/50").child("Focus complete"));

    let tap = |n: Node| if calm { n } else { n.while_tap(pose().scale(0.96)) }.transition(press());
    let (again, done) = ((timer.clone(), on_done.clone()), (timer.clone(), on_done));
    let next = enter(div("mt-2.5 flex items-center gap-3"), pose().opacity(0), tween(0.18).ease(Curve(0.23, 1.0, 0.32, 1.0)).delay(0.2))
        .animate(pose().opacity(1))
        .child(
            span("text-[11px] font-medium text-white/50")
                .child(span("font-semibold tabular-nums").css(format!("color:{accent}")).child(went(timer.duration_ms())))
                .child(" ")
                .child("of focus"),
        )
        .child(
            div("flex gap-1.5")
                .child(
                    tap(button("h-[26px] shrink-0 whitespace-nowrap rounded-full px-4 text-[11px] font-semibold text-black").css(format!("background:{accent}")))
                        .on_click(move |_| {
                            again.0.reset();
                            again.0.start(length_seconds(minutes), false);
                            (again.1)();
                        })
                        .child("Again"),
                )
                .child(
                    tap(button("h-[26px] shrink-0 whitespace-nowrap rounded-full bg-white/[0.08] px-4 text-[11px] font-medium text-white/70 transition-[background-color,color] duration-150 ease-out hover:bg-white/[0.14] hover:text-white"))
                        .on_click(move |_| {
                            done.0.reset();
                            (done.1)();
                        })
                        .child("Done"),
                ),
        );
    div("flex h-full flex-col items-center justify-center").stop_clicks().child(div("flex items-center gap-2.5").child(who).child(bubble)).child(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_long_it_went() {
        assert_eq!([went(25.0 * 60_000.0), went(45_000.0), went(90_000.0)], ["25 min", "45 sec", "2 min"]);
    }
}
