//! The card everything in the glance sits on (`renderer/components/ui/tile.tsx`).
use super::motion::{body, calm_tween};
use super::size::fit_box;
use super::widgets::{MEDIUM, UNIT};
use blobi_ui::ui::*;
use std::rc::Rc;

/// Every card in the glance is this tall; widths vary by what it holds.
pub const TILE: f32 = 136.0;
pub const TILE_GAP: f32 = 10.0;

const THIN: &str = "linear-gradient(var(--card-bg, #18181a), var(--card-bg, #18181a))";
const THIN_HOVER: &str = "linear-gradient(var(--card-hover, #212123), var(--card-hover, #212123))";
const TINTED: &str = "linear-gradient(var(--card-bg-tint, #1c1c1e), var(--card-bg-tint, #1c1c1e))";
const TINTED_HOVER: &str = "linear-gradient(var(--card-hover-tint, #252527), var(--card-hover-tint, #252527))";

/// Given as `true` when a card is the only one: a frame around one thing inside the notch is a box
/// in a box, so the card drops it and becomes the notch.
#[derive(Clone, Copy, PartialEq)]
pub struct Alone(pub bool);

pub struct Tile {
    width: f32,
    height: f32,
    glow: Option<String>,
    tinted: bool,
    click: Option<(Str, Rc<dyn Fn()>)>,
    class: Str,
    clip: bool,
}

/// One surface for everything in the glance: the identical frame is what makes a cover, a bot and
/// an orb read as one set. The width springs, so a card that grows pushes its neighbours smoothly.
pub fn tile(width: f32) -> Tile {
    Tile { width, height: TILE, glow: None, tinted: false, click: None, class: "".into(), clip: true }
}

impl Tile {
    pub fn height(mut self, h: f32) -> Tile {
        self.height = h;
        self
    }
    /// A CSS background laid under the face, for a card that takes colour from what it shows.
    pub fn glow(mut self, css: Option<String>) -> Tile {
        self.glow = css;
        self
    }
    /// A shade lighter, for a card with its own colour under it.
    pub fn tinted(mut self, on: bool) -> Tile {
        self.tinted = on;
        self
    }
    /// The whole card is a button called `label`.
    pub fn on_click(mut self, label: impl Into<Str>, f: impl Fn() + 'static) -> Tile {
        self.click = Some((label.into(), Rc::new(f)));
        self
    }
    pub fn class(mut self, c: impl Into<Str>) -> Tile {
        self.class = c.into();
        self
    }
    /// Lets its content spill past its edge (a ring wider than the card).
    pub fn spills(mut self) -> Tile {
        self.clip = false;
        self
    }

    pub fn view(self, cx: &Cx, children: impl IntoNodes) -> Node {
        let cx = &cx.scope("Tile");
        let alone = cx.given::<Alone>().is_some_and(|a| a.0);
        let calm = cx.calm();
        // In the Widgets tab the cell decides the size, whatever the widget asked for.
        let (width, height) = fit_box(cx).unwrap_or((self.width, self.height));
        let hovered = cx.state(|| false);
        let lit = hovered.get() && self.click.is_some();
        let face = if alone {
            "transparent".to_string()
        } else {
            let base = match (self.tinted, lit) {
                (true, true) => TINTED_HOVER,
                (true, false) => TINTED,
                (false, true) => THIN_HOVER,
                (false, false) => THIN,
            };
            self.glow.map_or(base.to_string(), |g| format!("{g}, {base}"))
        };
        let (over, out) = (hovered.clone(), hovered);
        let mut n = div(format!(
            "squircle shrink-0 {} rounded-card p-3.5 text-left border {} {} {}",
            if self.clip { "overflow-hidden" } else { "overflow-visible" },
            // No frame of its own, but its room: what is in it stays where it was.
            if alone { "relative border-transparent" } else { "frost border-[var(--card-border,rgba(255,255,255,0.08))]" },
            if self.click.is_some() { "cursor-pointer" } else { "" },
            self.class,
        ))
        .css(format!("height:{height}px;background:{face};transition-property:background;transition-duration:200ms;transition-timing-function:ease"))
        .on_enter(move |_| over.set(true))
        .on_leave(move |_| out.set(false))
        // Enters the way the Island's pills do: a small rise and settle, then the width springs.
        .animate(pose().width(width).opacity(1).scale(1).y(0))
        .transition(if calm { calm_tween() } else { body().on(Prop::Opacity, tween(0.18)) });
        n = if calm { n.no_initial() } else { n.initial(pose().opacity(0).scale(0.94).y(6)) };
        if let Some((label, click)) = self.click {
            let keyed = click.clone();
            n = n
                .label(label)
                .focusable(true)
                .on_key(move |ev| {
                    // Only the card's own keys: never one typed in something inside it.
                    if ev.target_is_self && (ev.is("Enter") || ev.is(" ")) {
                        ev.prevent();
                        keyed();
                    }
                })
                .on_click(move |ev| {
                    ev.stop();
                    click();
                });
            if !calm {
                n = n.while_tap(pose().scale(0.97)).while_hover(pose().scale(1.015));
            }
        }
        n.child(children)
    }
}

/// A bar: four units wide, one tall, the shape of a Mac's timer or search widget.
pub fn bar(cx: &Cx, children: impl IntoNodes) -> Node {
    tile(MEDIUM).height(UNIT).class("!p-2.5").view(cx, children)
}

/// The caption every card uses: sentence case and semibold, as a widget's title is.
pub fn tile_label(class: &str, children: impl IntoNodes) -> Node {
    span(format!("t-caption block !font-semibold !leading-none {class}")).child(children)
}

#[cfg(test)]
mod tests {
    use super::*;
    use blobi_ui::gfx::{Device, Driver, Gfx, Offscreen};
    use serde_json::Value;

    struct Nobody;
    impl Bridge for Nobody {
        fn invoke(&self, _: &str, _: Vec<Value>, _: u64) {}
        fn send(&self, _: &str, _: Value) {}
    }

    #[test]
    fn a_card_alone_has_no_frame() {
        let ink = |alone: bool| {
            let gfx = Gfx::new().unwrap();
            let mut p = Page::new(gfx.clone(), Rc::new(Nobody), Rc::new(SystemClock), move |cx| tile(100.0).view(&cx.give(Alone(alone)), nothing()));
            p.resize(120.0, 150.0);
            p.step(0.0);
            p.step(3.0);
            let drawn = Offscreen::render(&Device::new(&gfx, Driver::Software).unwrap(), &gfx, 120, 150, 1.0, |c| p.paint(c)).unwrap();
            drawn.data.chunks(4).filter(|c| c[3] > 0).count()
        };
        assert!(ink(false) > 1000);
        assert_eq!(ink(true), 0);
    }
}
