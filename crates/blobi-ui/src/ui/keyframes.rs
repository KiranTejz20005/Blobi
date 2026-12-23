//! The stylesheet's own animations. They are worked out while painting, from the time they began.
use crate::anim::Curve;
use crate::css::style::{Animation, Keyframes, Style};
use crate::css::value::{length, Env};

/// How far round it is, or None while it waits to start.
fn phase(a: &Animation, t: f64) -> Option<f32> {
    let t = t - a.delay as f64;
    (t >= 0.0).then(|| (t / a.secs as f64).fract() as f32)
}

/// Between two moments, eased.
fn part(p: f32, from: f32, to: f32, ease: Curve) -> f32 {
    ease.at(((p - from) / (to - from)).clamp(0.0, 1.0))
}

/// Move, scale and turn.
pub(crate) fn transform(a: &Animation, t: f64, css: &Style, w: f32, h: f32) -> ((f32, f32), f32, f32) {
    let still = ((0.0, 0.0), 1.0, 0.0);
    let Some(p) = phase(a, t) else { return still };
    match a.frames {
        Keyframes::Spin => ((0.0, 0.0), 1.0, 360.0 * a.ease.at(p)),
        Keyframes::Ping => ((0.0, 0.0), 1.0 + part(p, 0.0, 0.75, a.ease), 0.0),
        Keyframes::Bounce => {
            let up = -0.25 * h;
            let y = if p < 0.5 { up * (1.0 - part(p, 0.0, 0.5, Curve(0.8, 0.0, 1.0, 1.0))) } else { up * part(p, 0.5, 1.0, Curve(0.0, 0.0, 0.2, 1.0)) };
            ((0.0, y), 1.0, 0.0)
        }
        Keyframes::Marquee => {
            let env = Env { em: css.text.size, color: css.text.color, ..Env::default() };
            let far = css.text.vars.get("--marquee-distance").and_then(|v| length(v, &env)).map_or(0.0, |l| l.at(w));
            let k = if p < 0.55 { part(p, 0.22, 0.45, a.ease) } else { 1.0 - part(p, 0.55, 0.78, a.ease) };
            ((far * k, 0.0), 1.0, 0.0)
        }
        Keyframes::AirdropPulse => ((0.0, 0.0), 0.85 + 1.55 * a.ease.at(p), 0.0),
        Keyframes::Pulse | Keyframes::AirdropShimmer => still,
    }
}

/// Opacity, where the animation sets one.
pub(crate) fn opacity(a: &Animation, t: f64) -> Option<f32> {
    let p = phase(a, t)?;
    match a.frames {
        Keyframes::Ping => Some(1.0 - part(p, 0.0, 0.75, a.ease)),
        Keyframes::Pulse => Some(if p < 0.5 { 1.0 - 0.5 * part(p, 0.0, 0.5, a.ease) } else { 0.5 + 0.5 * part(p, 0.5, 1.0, a.ease) }),
        Keyframes::AirdropPulse => Some(if p < 0.5 { 0.9 - 0.5 * part(p, 0.0, 0.5, a.ease) } else { 0.4 * (1.0 - part(p, 0.5, 1.0, a.ease)) }),
        _ => None,
    }
}

/// How far a shimmer's double-width gradient has slid, in box widths.
pub(crate) fn slide(a: &Animation, t: f64) -> Option<f32> {
    let p = phase(a, t)?;
    // `background-position: p%` of a picture twice the box is -p box widths.
    (a.frames == Keyframes::AirdropShimmer).then(|| 2.0 - 4.0 * a.ease.at(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marquee_holds_at_both_ends() {
        let mut text = crate::css::Text::default();
        let mut vars = crate::css::Vars::default();
        vars.set("--marquee-distance", "-80px");
        text.vars = vars.into();
        let css = Style::initial(text.into());
        let a = Animation { frames: Keyframes::Marquee, secs: 10.0, delay: 0.0, ease: Curve(0.42, 0.0, 0.58, 1.0) };
        let x = |t| transform(&a, t, &css, 200.0, 20.0).0 .0;
        assert_eq!((x(0.0), x(2.0), x(5.0), x(9.0)), (0.0, 0.0, -80.0, 0.0));
        assert!((x(3.35) + 40.0).abs() < 0.5);
    }

    #[test]
    fn a_pulse_dips_to_half() {
        let a = Animation { frames: Keyframes::Pulse, secs: 2.0, delay: 0.0, ease: Curve(0.4, 0.0, 0.6, 1.0) };
        assert_eq!(opacity(&a, 0.0), Some(1.0));
        assert!((opacity(&a, 1.0).unwrap() - 0.5).abs() < 1e-3);
    }
}
