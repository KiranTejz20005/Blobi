//! A looping glow along the bottom of the notch while music plays (`AmbientVideo.tsx`).
//!
//! The app plays the video for as long as a canvas here holds on to the film `glow`, and sends its
//! pictures. Masked to fade upward, so it lights the notch rather than sitting on it.
use blobi_ui::css::Filter;
use blobi_ui::geom::{rect, Color};
use blobi_ui::ui::*;

pub const GLOW: &str = "glow";
/// The video's own light sits around this hue, a teal-blue.
const VIDEO_HUE: f32 = 198.0;

/// How far to turn the video toward the companion's colour, and how much colour to keep. Blues and
/// near-whites already match its light and are left alone; warm and green companions get the video
/// turned round to their hue, and a little more colour so it shows.
fn shift(accent: &str) -> (f32, f32) {
    let as_is = (0.0, 0.35);
    let Some(c) = Color::parse(accent) else { return as_is };
    let (max, min) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b));
    let d = max - min;
    if d <= 0.0 {
        return as_is;
    }
    let sector = if max == c.r {
        ((c.g - c.b) / d) % 6.0
    } else if max == c.g {
        (c.b - c.r) / d + 2.0
    } else {
        (c.r - c.g) / d + 4.0
    };
    let (hue, saturation) = ((sector * 60.0 + 360.0) % 360.0, d / (1.0 - (max + min - 1.0).abs()));
    if (170.0..=275.0).contains(&hue) || saturation < 0.35 {
        as_is
    } else {
        ((hue - VIDEO_HUE).round(), 0.7)
    }
}

pub fn ambient(cx: &Cx, active: bool, accent: &str) -> Node {
    let cx = &cx.scope("AmbientVideo");
    let (hue, saturate) = shift(accent);
    let glow = active.then(|| {
        let film = cx.film(GLOW);
        let filter = Filter { hue, saturate, brightness: 0.95, contrast: 1.1, ..Default::default() };
        div("pointer-events-none absolute inset-x-0 bottom-0 h-[90%] overflow-hidden")
            .initial(pose().opacity(0))
            .animate(pose().opacity(1))
            .exit(pose().opacity(0))
            .transition(tween(0.8).ease(EASE_OUT))
            .css("mask-image:linear-gradient(to top, #000 0%, rgba(0,0,0,0.6) 45%, transparent 100%)")
            .child(canvas("absolute inset-0 h-full w-full", false, move |c, to, _| {
                let Some((image, _)) = film.frame() else { return };
                // `object-cover`
                let k = (to.w / image.width).max(to.h / image.height);
                let (w, h) = (image.width * k, image.height * k);
                let at = rect(to.x + (to.w - w) / 2.0, to.y + (to.h - h) / 2.0, w, h);
                c.group(0.32, |c| c.filtered(&filter, |c| c.image(&image, at, None)));
            }))
    });
    presence(Leave::Sync).child(glow)
}

#[cfg(test)]
mod tests {
    use super::shift;

    #[test]
    fn the_light_turns_only_for_warm_and_green_companions() {
        assert_eq!(shift("#A9D8FF"), (0.0, 0.35));
        assert_eq!(shift("#ffffff"), (0.0, 0.35));
        // Pip's yellow: hue 48, turned back from 198.
        assert_eq!(shift("#FFD84D"), (-151.0, 0.7));
    }
}
