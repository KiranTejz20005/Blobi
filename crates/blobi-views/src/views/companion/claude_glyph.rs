//! Claude's burst (`renderer/components/ui/ClaudeGlyph.tsx`).
use blobi_ui::ui::*;

/// Claude's own colour: vibrant warm coral.
pub const CLAUDE: &str = "#FF8A65";
/// An agent that needs an answer: high-contrast bright amber.
pub const ASKING: &str = "#FFB800";

/// Ray lengths, as a share of the radius: uneven on purpose, as the mark's are.
const RAYS: [f32; 10] = [1.0, 0.74, 0.92, 0.68, 1.0, 0.78, 0.94, 0.7, 0.98, 0.76];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Burst {
    Working,
    Asking,
}

/// Claude's burst, alive. Working, it turns slowly, as if the light passes round it: thought under
/// way. Asking, it stops turning and the whole burst swells and settles on a held beat, the way a
/// person leans in: attention, not alarm. `color` replaces the state's own.
pub fn claude_glyph(cx: &Cx, size: f32, state: Burst, color: Option<&str>) -> Node {
    let calm = cx.calm();
    let asking = state == Burst::Asking;
    let tint = color.unwrap_or(if asking { ASKING } else { CLAUDE });
    let r = 12.0;
    let glyph = span("inline-grid place-items-center").css(format!("width:{size}px;height:{size}px;filter:drop-shadow(0 0 5px {tint}88)")).child(svg("").view(0.0, 0.0, 24.0, 24.0).size(size, size).children(
        RAYS.iter().enumerate().map(|(i, length)| {
            let ray = shape::rect().attr("x", 10.9).attr("y", 12.0 - r * length).attr("width", 2.2).attr("height", r * length * 0.65).attr("rx", 1.1).attr("fill", tint);
            let ray =
                if calm { ray } else { ray.no_initial().animate(if asking { pose().opacity(1.0) } else { pose().opacity([0.85, 1.0, 0.85]) }).transition(tween(1.6).ease(EASE_IN_OUT).forever().delay(i as f32 * 0.16)) };
            shape::g().attr("transform", format!("rotate({} 12 12)", 360.0 / RAYS.len() as f32 * i as f32)).child(ray)
        }),
    ));
    if calm {
        glyph
    } else if asking {
        glyph.animate(pose().scale([1.0, 1.16, 1.0, 1.1, 1.0])).transition(tween(1.5).ease(EASE_IN_OUT).times(&[0.0, 0.2, 0.4, 0.6, 1.0]).forever())
    } else {
        glyph.animate(pose().rotate(360.0)).transition(tween(8.0).ease(LINEAR).forever())
    }
}
