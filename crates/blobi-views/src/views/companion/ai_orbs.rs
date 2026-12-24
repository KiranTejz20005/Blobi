//! AI plan limits on Home, one card for each tool (`renderer/components/widgets/AiOrbs.tsx`).
use crate::data::now_ms;
use crate::data::system::{checking_ai_limits, format_reset, refresh_ai_limits, Limit, ProviderLimits};
use crate::kit::js::round;
use crate::kit::orb::{complication, Complication, Form};
use crate::kit::*;
use blobi_ui::geom::Color;
use blobi_ui::ui::*;

/// The notch's own accent, the orange of the pin's dot, for a limit nearly gone.
const WARNING: Color = Color { r: 1.0, g: 159.0 / 255.0, b: 10.0 / 255.0, a: 1.0 };

/// Card padding plus one column for each orb.
pub fn provider_width(p: &ProviderLimits) -> f32 {
    24.0 + if p.error.is_some() { 1.0 } else { p.limits.len() as f32 } * 72.0
}

/// One tool's card: a globe for each of its windows, filled to how much is used. `tint` is the
/// notch's tint as "r, g, b".
pub fn ai_card(cx: &Cx, provider: &ProviderLimits, tint: &str) -> Node {
    let cx = &cx.scope(format!("ai {}", provider.name));
    if let Some(why) = &provider.error {
        return retry(cx, provider, why);
    }
    let tint = Color::parse(&format!("rgb({tint})")).unwrap_or(Color::WHITE);
    let now = now_ms(&cx.app());
    let age = provider.age(now);
    let orbs: Vec<Node> = provider.limits.iter().map(|l| reading(&cx.scope(l.label.clone()), &provider.name, l, tint, now, age.as_deref())).collect();
    tile(provider_width(provider)).class("flex items-center justify-center").view(cx, orbs)
}

/// `age`: "as of 12m ago" when the reading is an older one, said on hover in place of the refill.
fn reading(cx: &Cx, name: &str, limit: &Limit, tint: Color, now: i64, age: Option<&str>) -> Node {
    let used = round(limit.used);
    let short = match &*limit.label {
        "SESSION" => "5h".to_string(),
        "WEEK" => "7d".into(),
        "MONTH" => "30d".into(),
        l => l.to_lowercase(),
    };
    complication(
        cx,
        Complication {
            fill: used / 100.0,
            form: Form::Globe,
            color: if used >= 80.0 { WARNING } else { tint },
            value: format!("{used}%"),
            // At rest, which window ("Claude 7d"); on hover, what is left and when it refills.
            label: format!("{name} {short}"),
            hint: Some(match age {
                Some(age) => format!("{}% left, {age}", 100.0 - used),
                None => format!("{}% left{}", 100.0 - used, refills(limit.resets_at.as_deref(), now)),
            }),
            idle: false,
            compact: false,
            click: None,
        },
    )
    .key(limit.label.clone())
}

/// " · 2h", the largest unit only.
fn refills(at: Option<&str>, now: i64) -> String {
    let long = format_reset(at, now);
    long.strip_prefix("resets in ").and_then(|t| t.split(' ').next()).map_or(String::new(), |t| format!(" · {t}"))
}

/// A tool whose reading failed: its name, why, and another try. The whole card is the button, so it
/// is easy to hit; the arrow turns while the check runs.
fn retry(cx: &Cx, provider: &ProviderLimits, why: &str) -> Node {
    let cx = &cx.scope("Retry");
    let app = cx.app();
    let (asked, turning) = (cx.state(|| false), cx.state(|| false));
    let waiting = turning.get() || checking_ai_limits(cx);
    // Another card's check is not this one's.
    cx.effect(waiting, {
        let asked = asked.clone();
        move || {
            if !waiting {
                asked.set(false);
            }
        }
    });
    let busy = asked.get() && waiting;
    let check = refresh_ai_limits(cx);
    let press = move || {
        if busy {
            return;
        }
        asked.set(true);
        turning.set(true);
        check();
        // At least one full turn, so a fast answer still reads as "checked".
        let turning = turning.clone();
        app.after(0.7, move || turning.set(false));
    };
    tile(provider_width(provider)).on_click(format!("Check {} again", provider.name), press).class("group/retry").view(
        cx,
        div("flex h-full flex-col items-center justify-center gap-2")
            .child(
                span("grid h-[34px] w-[34px] place-items-center rounded-full bg-white/[0.07] text-white/60 transition-colors group-hover/retry:bg-white/[0.12] group-hover/retry:text-white")
                    .child(span("grid").animate(pose().rotate(if busy { 360 } else { 0 })).transition(if busy { tween(0.7).ease(LINEAR).forever() } else { instant() }).child(icon_stroke("RotateCw", 14.0, 2.2))),
            )
            .child(span("flex flex-col items-center gap-[3px] leading-none").child(span("text-[11px] font-medium text-white/70").child(&provider.name)).child(span("text-[11px] text-white/50").child(if busy {
                "Checking…"
            } else if why == "expired" {
                "Sign in again"
            } else {
                "Tap to retry"
            }))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_largest_unit_is_said() {
        let now = 1_800_000_000_000;
        let at = |ms: i64| chrono::DateTime::from_timestamp_millis(now + ms).map(|t| t.to_rfc3339());
        assert_eq!(refills(at(134 * 60_000).as_deref(), now), " · 2h");
        assert_eq!(refills(at(26 * 86_400_000 + 3_600_000).as_deref(), now), " · 26d");
        assert_eq!(refills(None, now), "");
    }

    #[test]
    fn a_card_has_a_column_for_each_orb() {
        let limits = vec![Limit::default(), Limit::default()];
        assert_eq!(provider_width(&ProviderLimits { limits, ..Default::default() }), 168.0);
        assert_eq!(provider_width(&ProviderLimits { error: Some("expired".into()), ..Default::default() }), 96.0);
    }
}
