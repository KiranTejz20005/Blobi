//! What a surface shows through under the Glass style: a live view of the screen behind, blurred
//! (`Backdrop.tsx`).
//!
//! The app captures the screen (with Blobi left out of the picture) and sends it as the film
//! `behind` for as long as a surface here holds on to it. Every picture carries its place in the
//! window, so each surface is a window onto the right part of the screen, even while it springs
//! between sizes. Without pictures the surface keeps its own solid colour.
use blobi_ui::css::{Env, Filter, Gradient};
use blobi_ui::geom::{rect, Color, Rect};
use blobi_ui::gfx::{Canvas, Matrix, Paint, Shape};
use blobi_ui::ui::*;

pub const BEHIND: &str = "behind";
/// The glass when there is nothing to see through it.
pub const SMOKE: &str = "rgb(20, 20, 24)";
/// Smoked, so it reads as a surface over anything and its text stays legible, darker toward the
/// bottom where most text sits.
const TINT: &str = "linear-gradient(180deg, rgba(8, 8, 12, 0.34) 0%, rgba(8, 8, 12, 0.5) 100%)";

/// The corners of the surface it fills.
pub enum Corners<'a> {
    /// The lower two follow this value.
    Bottom(&'a Mv),
    Css(&'static str),
}

/// The part of the screen that is behind `to`.
fn show(c: &mut Canvas, film: &Film, to: Rect) {
    let (Some((image, place)), Some(back)) = (film.frame(), c.matrix().invert()) else { return };
    // Small surfaces blur less, so what is behind them stays recognisable instead of smearing into
    // one colour. Dimmed a touch rather than brightened: a brighter copy of the background is
    // exactly what would make the notch vanish into it.
    let (blur, saturate) = if to.w.min(to.h) < 60.0 { (8.0, 1.5) } else { (16.0, 1.6) };
    let filter = Filter { blur, saturate, brightness: 0.85, ..Default::default() };
    let whole = Matrix::scale(c.scale(), c.scale()).then(back);
    c.with(whole, |c| c.filtered(&filter, |c| c.image(&image, place, None)));
}

/// Goes first inside a surface that is `isolate`.
pub fn backdrop(cx: &Cx, corners: Corners) -> Node {
    let film = cx.film(BEHIND);
    let live = film.rolling();
    let shaped = |n: Node| match corners {
        Corners::Bottom(r) => n.bind(Prop::RadiusBottom, r),
        Corners::Css(css) => n.css(css),
    };
    shaped(div("pointer-events-none absolute inset-0 -z-10 overflow-hidden"))
        .child(canvas("absolute inset-0 transition-opacity duration-300", false, move |c, to, _| show(c, &film, to)).css(if live { "opacity:1" } else { "opacity:0" }))
        .child(live.then(|| {
            group()
                .child(div("absolute inset-0").css(format!("background:{TINT}")))
                // A hairline catching the light on the sides and bottom, where the glass ends; none
                // on top, which meets the screen's edge.
                .child(shaped(div("absolute inset-0").css("box-shadow:inset 1px 0 0 rgba(255,255,255,0.16), inset -1px 0 0 rgba(255,255,255,0.16), inset 0 -1px 0 rgba(255,255,255,0.2)")))
        }))
}

/// The same, cut to a shape given as path data from the element's corner.
pub fn backdrop_in(cx: &Cx, d: String) -> Node {
    let film = cx.film(BEHIND);
    let tint = Gradient::parse(TINT, &Env::default());
    canvas("absolute inset-0", false, move |c, to, _| {
        if !film.rolling() {
            return;
        }
        let path = c.gfx().path(&d);
        c.with(Matrix::translate(to.x, to.y), |c| {
            c.clip(&Shape::Path(path), |c| {
                let all = rect(0.0, 0.0, to.w, to.h);
                show(c, &film, all);
                if let Some(t) = &tint {
                    c.fill(&Shape::Rect(all), Paint::Gradient(t, all));
                }
                for (edge, a) in [(rect(0.0, 0.0, 1.0, to.h), 0.16), (rect(to.w - 1.0, 0.0, 1.0, to.h), 0.16), (rect(0.0, to.h - 1.0, to.w, 1.0), 0.2)] {
                    c.fill(&Shape::Rect(edge), Color::white(a));
                }
            });
        });
    })
}
