//! The AI limits on the closed bar (`RateLimitPill.tsx`). The original also opens a card under it,
//! which the notch's own edge has always cut off, so there is none here.
use crate::data::system::{Limit, ProviderLimits};
use crate::kit::js::round as whole;
use crate::kit::*;
use blobi_ui::ui::*;

/// Green, then amber from half, then red from four fifths.
pub fn quota_color(used: f64) -> &'static str {
    if used >= 80.0 {
        "#FF453A"
    } else if used >= 50.0 {
        "#FF9F0A"
    } else {
        "#34C759"
    }
}

fn badge(label: &str) -> String {
    match &*label.to_uppercase() {
        "SESSION" => "5h".into(),
        "WEEK" => "7d".into(),
        "MONTH" => "30d".into(),
        _ => label.into(),
    }
}

pub fn rate_limits(cx: &Cx, all: &[ProviderLimits]) -> Node {
    let cx = &cx.scope("RateLimitPill");
    let known: Vec<&ProviderLimits> = all.iter().filter(|p| p.error.is_none() && !p.limits.is_empty()).collect();
    if known.is_empty() && !all.iter().any(|p| p.error.is_some()) {
        return nothing();
    }
    let first = known.first().map_or(&[][..], |p| &p.limits);
    let (session, rolls) = (first.iter().find(|l| l.label == "SESSION"), first.iter().find(|l| l.label != "SESSION"));
    let most = known.iter().flat_map(|p| &p.limits).map(|l| l.used).fold(0.0, f64::max);
    let dot = format!("background-color:{}", quota_color(most));
    let reading = |cx: &Cx, l: &Limit| {
        span("flex items-center gap-0.5").child(span("text-white/50 text-[10px] font-medium").child(badge(&l.label))).child(rolling(cx, &format!("{}%", whole(l.used)), "", &format!("color:{}", quota_color(l.used))))
    };
    div("relative inline-flex items-center pointer-events-auto").child(
        button("group relative flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-white/[0.07] [@media(hover:hover)]:hover:bg-white/[0.14] border border-white/10 backdrop-blur-md transition-[background-color,transform] duration-150 ease-out cursor-pointer select-none")
            .label("AI limits")
            .while_tap(pose().scale(0.96))
            .transition(press())
            .child(
                span("relative flex h-2 w-2 items-center justify-center")
                    .child(span("animate-ping absolute inline-flex h-full w-full rounded-full opacity-60").css(&dot))
                    .child(span("relative inline-flex rounded-full h-1.5 w-1.5").css(&dot)),
            )
            .child(
                div("flex items-center gap-1.5 text-[11px] font-semibold tabular-nums leading-none")
                    .child(session.map(|l| reading(&cx.scope("session"), l)))
                    .child((session.is_some() && rolls.is_some()).then(|| span("text-white/20").child("·")))
                    .child(rolls.map(|l| reading(&cx.scope("rolling"), l)))
                    .child((session.is_none() && rolls.is_none()).then(|| span("text-white/60 text-[10px]").child("AI Limits"))),
            ),
    )
}
