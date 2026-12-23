//! Dictation in the closed notch: that it listens, what it hears, and whether it was pasted
//! (`notch/FlowCapsule.tsx`).
use crate::data::flow::Phase;
use crate::kit::*;
use blobi_ui::ui::*;
use std::rc::Rc;

pub struct FlowCapsule {
    pub phase: Phase,
    pub transcript: String,
    pub audio_level: f32,
    pub error: Option<String>,
}

pub fn flow_capsule(cx: &Cx, f: FlowCapsule, on_done: impl Fn() + 'static, on_cancel: impl Fn() + 'static) -> Node {
    let cx = &cx.scope("FlowCapsule");
    let calm = cx.calm();
    let phase = f.phase;
    let (done, cancel): (Rc<dyn Fn()>, Rc<dyn Fn()>) = (Rc::new(on_done), Rc::new(on_cancel));
    cx.on_key({
        let (done, cancel) = (done.clone(), cancel.clone());
        move |ev| {
            if ev.is("Escape") {
                ev.prevent();
                cancel();
            } else if ev.is("Enter") && (ev.mods.ctrl || ev.mods.meta || phase == Phase::Listening) {
                ev.prevent();
                done();
            }
        }
    });

    let label = match phase {
        Phase::Listening => "Flow Voice",
        Phase::Transcribing => "Transcribing…",
        Phase::Done => "Pasted!",
        Phase::Idle => "Dictation",
    };
    let hint = match &f.error {
        Some(e) => e.clone(),
        None if !f.transcript.is_empty() => format!("\"{}\"", f.transcript),
        None if phase == Phase::Listening => "Speak now… (Ctrl+Shift+Space to finish)".into(),
        None => String::new(),
    };

    let glyph = match phase {
        Phase::Listening => listening(calm, f.audio_level),
        Phase::Transcribing => icon("Loader2", 13.0).class("animate-spin text-indigo-400"),
        Phase::Done => {
            let tick = div("flex h-4 w-4 items-center justify-center rounded-full border border-emerald-500/40 bg-emerald-500/20")
                .animate(pose().scale(1).opacity(1))
                .transition(glyph_swap())
                .child(icon_stroke("Check", 10.0, 3.0).class("text-emerald-400"));
            if calm {
                tick.no_initial()
            } else {
                tick.initial(pose().scale(0.85).opacity(0))
            }
        }
        Phase::Idle => icon("Mic", 13.0).class("text-white/50"),
    };
    let away = |scale: f32| if calm { pose().opacity(0) } else { pose().opacity(0).scale(scale) };
    let action = |name: &str, title: &str, class: &str, run: Rc<dyn Fn()>| {
        button(format!("cursor-pointer rounded-full p-1 {class}")).title(title.to_string()).on_click(move |_| run()).while_tap(pose().scale(0.96)).transition(press()).child(icon_stroke(name, 13.0, 2.5))
    };

    div("relative flex h-full w-full select-none items-center justify-between px-3 py-1 pointer-events-auto")
        .initial(pose().opacity(0).y(-6).scale(0.94))
        .animate(pose().opacity(1).y(0).scale(1))
        .exit(pose().opacity(0).y(-4).scale(0.96).with(tween(0.12)))
        .transition(content_reveal())
        .child(
            div("flex min-w-0 items-center gap-2")
                .child(
                    presence(Leave::Wait)
                        .skip_first()
                        .child(div("flex shrink-0 items-center").key(phase as usize).initial(away(0.88)).animate(pose().opacity(1).scale(1)).exit(away(0.92)).transition(glyph_swap()).child(glyph)),
                )
                .child(div("flex min-w-0 items-center gap-2 overflow-hidden").child(animated_phrase(&cx.scope("label"), label, "whitespace-nowrap text-[11.5px] font-semibold text-white/90", "")).child(
                    (!hint.is_empty()).then(|| {
                        let color = if f.error.is_some() { "text-amber-400" } else { "text-white/50" };
                        animated_phrase(&cx.scope("hint"), &hint, &format!("max-w-[280px] truncate text-[11px] {color}"), "")
                    }),
                )),
        )
        .child(div("ml-2 flex shrink-0 items-center gap-1").child(presence(Leave::Sync).skip_first().child((phase == Phase::Listening).then(|| {
            div("flex items-center gap-1")
                .key("actions")
                .initial(pose().opacity(0).x(6))
                .animate(pose().opacity(1).x(0))
                .exit(pose().opacity(0).x(6))
                .transition(if calm { calm_tween() } else { text_swap() })
                .child(action(
                    "Check",
                    "Finish & Paste (Enter)",
                    "text-emerald-400 transition-[background-color,color,transform] duration-150 ease-out [@media(hover:hover)]:hover:bg-emerald-500/20 [@media(hover:hover)]:hover:text-emerald-300",
                    done,
                ))
                .child(action(
                    "X",
                    "Cancel (Esc)",
                    "text-white/40 transition-[background-color,color,transform] duration-150 ease-out [@media(hover:hover)]:hover:bg-white/10 [@media(hover:hover)]:hover:text-white",
                    cancel,
                ))
        }))))
}

/// A pulsing dot, and six bars that follow the voice.
fn listening(calm: bool, level: f32) -> Node {
    div("flex items-center gap-1")
        .child(
            span("relative flex h-2.5 w-2.5 items-center justify-center")
                .child((!calm).then(|| span("absolute inline-flex h-full w-full rounded-full bg-purple-400/70").animate(pose().scale([1.0, 1.55]).opacity([0.55, 0.0])).transition(tween(1.2).ease(EASE_OUT).forever())))
                .child(span("relative inline-flex h-2 w-2 rounded-full bg-purple-500")),
        )
        .child(div("flex h-3.5 items-center gap-[2.5px] px-1").children([0.4, 0.8, 1.2, 0.7, 0.9, 0.5].iter().enumerate().map(|(i, k)| {
            span("h-[14px] w-[2px] origin-bottom rounded-full bg-gradient-to-t from-purple-500 to-indigo-400").key(i).animate(pose().scale_y((level * k / 1.2).clamp(0.22, 1.0))).transition(tween(0.07).ease(LINEAR))
        })))
}
