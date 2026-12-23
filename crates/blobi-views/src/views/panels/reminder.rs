//! A reminder's time has come (`widgets/ReminderView.tsx`): the companion rings like an alarm clock,
//! with what it is about beside it.
use super::avatar;
use crate::data::now_ms;
use crate::data::planner::{when_label, Reminder};
use blobi_ui::ui::*;

pub const REMINDER_WIDTH: f32 = 392.0;
pub const REMINDER_HEIGHT: f32 = 112.0;

/// `look` is the companion's kind, or `photo`.
pub fn reminder_view(cx: &Cx, r: &Reminder, look: &str, photo: Option<&str>, accent: &str, on_snooze: impl Fn() + 'static, on_dismiss: impl Fn() + 'static) -> Node {
    let cx = &cx.scope("ReminderView");
    let calm = cx.calm();
    let ripples = (0..3).filter(|_| !calm).map(|i| {
        span("absolute inset-[14px] rounded-full border-2")
            .key(i)
            .css(format!("border-color:{accent}"))
            .initial(pose().scale(0.7).opacity(0))
            .animate(pose().scale([0.7, 1.45]).opacity([0.55, 0.0]))
            .transition(tween(1.8).ease(EASE_OUT).delay(i as f32 * 0.6).forever())
    });
    let who = div("relative").initial(pose().y(14).scale(0.6).opacity(0));
    let who = if calm {
        who.animate(pose().y(0).scale(1).opacity(1)).transition(spring(420.0, 22.0))
    } else {
        who.animate(pose().y(0).scale(1).opacity(1).rotate([0.0, -7.0, 7.0, -5.0, 5.0, 0.0])).transition(spring(420.0, 22.0).on(Prop::Rotate, tween(0.7).forever().repeat_delay(1.1)))
    };
    // Swinging from its top, as a bell does.
    let bell = span("absolute right-1 top-1 grid h-[24px] w-[24px] place-items-center rounded-full text-black shadow-[0_4px_10px_-4px_rgba(0,0,0,0.8)]")
        .css(format!("background:{accent};transform-origin:50% 0%"))
        .child(icon_stroke("BellRing", 13.0, 2.4));
    let bell = if calm { bell } else { bell.animate(pose().rotate([0.0, 18.0, -16.0, 12.0, -8.0, 0.0])).transition(tween(0.8).forever().repeat_delay(1.0)) };

    let words = div("flex min-w-0 max-w-[250px] flex-col")
        .initial(pose().opacity(0).x(-6))
        .animate(pose().opacity(1).x(0))
        .transition(tween(0.22).delay(0.15))
        .child(span("text-[12px] font-semibold").css(format!("color:{accent}")).child("Reminder · ").child(when_label(r.at, now_ms(&cx.app()))))
        .child(p("mt-1 line-clamp-2 break-words text-[15px] font-semibold leading-snug text-white").title(r.message.clone()).child(if r.message.is_empty() { "It's time" } else { &r.message }))
        .child(
            div("mt-2.5 flex gap-1.5")
                .child(
                    button("h-[26px] shrink-0 whitespace-nowrap rounded-full px-4 text-[11px] font-semibold text-black")
                        .css(format!("background:{accent}"))
                        .while_tap(pose().scale(0.94))
                        .on_click(move |_| on_dismiss())
                        .child("Got it"),
                )
                .child(
                    button("h-[26px] shrink-0 whitespace-nowrap rounded-full bg-white/[0.08] px-4 text-[11px] font-medium text-white/70 transition-colors hover:bg-white/[0.14] hover:text-white")
                        .while_tap(pose().scale(0.94))
                        .on_click(move |_| on_snooze())
                        .child("Snooze 5 min"),
                ),
        );
    div("flex h-full items-center justify-center gap-4")
        .stop_clicks()
        .child(div("relative grid h-[84px] w-[84px] shrink-0 place-items-center").children(ripples).child(who.child(avatar(cx, look, photo, "h-[52px] w-[52px] rounded-full object-cover", 56.0))).child(bell))
        .child(words)
}
