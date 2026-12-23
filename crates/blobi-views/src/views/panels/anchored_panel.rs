//! A panel hung from the button that opened it, away from the notch's cards (`notch/NotchAnchoredPanel.tsx`).
use crate::kit::*;
use blobi_ui::geom::Rect;
use blobi_ui::ui::*;

const MARGIN: f32 = 10.0;

pub struct Panel<'a> {
    /// What screen readers call it.
    pub label: &'static str,
    /// The button it hangs from.
    pub anchor: &'a Handle,
    pub dock_side: Side,
    pub width: f32,
}

#[derive(Debug, PartialEq)]
struct Place {
    top: f32,
    left: f32,
    width: f32,
    max_height: f32,
    origin: &'static str,
}
fn place(anchor: Option<Rect>, (vw, vh): (f32, f32), dock: Side, width: f32) -> Place {
    let width = width.min(vw - 24.0);
    // Not measured: top right, rather than nowhere.
    let Some(a) = anchor else {
        return Place { top: 40.0, left: (vw - width - 12.0).max(12.0), width, max_height: 400.0, origin: "top right" };
    };
    let left = (a.right() - width).min(vw - width - 12.0).max(12.0);
    let (below, above) = (vh - a.bottom() - MARGIN, a.y - MARGIN);
    if dock != Side::Bottom || below >= 120.0 || below >= above {
        return Place { top: a.bottom() + MARGIN, left, width, max_height: (below - MARGIN).min(420.0).max(160.0), origin: "top right" };
    }
    let max_height = (above - MARGIN).min(420.0).max(160.0);
    Place { top: (a.y - max_height - MARGIN).max(MARGIN), left, width, max_height, origin: "bottom right" }
}

/// `children` are there while it is open.
pub fn anchored_panel(cx: &Cx, panel: Panel, on_close: impl Fn() + 'static, children: Option<impl IntoIterator<Item = Node>>) -> Node {
    let cx = &cx.scope("NotchAnchoredPanel");
    let down = panel.dock_side == Side::Bottom;
    let shown = children.map(|children| {
        let at = place(panel.anchor.rect(), cx.viewport(), panel.dock_side, panel.width);
        let back = button("fixed inset-0 z-[9998] cursor-default bg-black/20")
            .key("back")
            .label("Close panel")
            .part(true, true)
            .initial(pose().opacity(0))
            .animate(pose().opacity(1))
            .exit(pose().opacity(0))
            .transition(tween(0.12).ease(EASE_STRONG))
            .on_click(move |_| on_close());
        let (from, to) = if down { (-6, -4) } else { (6, 4) };
        let card = aside("pointer-events-auto fixed z-[9999] flex flex-col overflow-hidden border shadow-[0_28px_80px_-16px_rgba(0,0,0,0.88)] backdrop-blur-2xl rounded-2xl border-white/[0.1] bg-[#121214]/95")
            .css(format!("top:{}px;left:{}px;width:{}px;max-height:{}px;transform-origin:{}", at.top, at.left, at.width, at.max_height, at.origin))
            .key("panel")
            .label(panel.label)
            .part(true, true)
            .initial(pose().opacity(0).y(from).scale(0.97))
            .animate(pose().opacity(1).y(0).scale(1))
            .exit(pose().opacity(0).y(to).scale(0.97).with(tween(0.14).ease(EASE_STRONG)))
            .transition(if cx.calm() { calm_tween() } else { content_reveal() })
            .stop_clicks()
            .children(children);
        [back, card]
    });
    presence(Leave::Sync).children(shown.into_iter().flatten())
}

#[cfg(test)]
mod tests {
    use super::*;
    use blobi_ui::geom::rect;

    #[test]
    fn it_opens_where_there_is_room() {
        let button = rect(944.0, 168.0, 24.0, 24.0);
        let below = place(Some(button), (1920.0, 640.0), Side::Bottom, 320.0);
        assert_eq!(below, Place { top: 202.0, left: 648.0, width: 320.0, max_height: 420.0, origin: "top right" });
        // No room under it: above, as tall as that allows.
        let above = place(Some(rect(944.0, 540.0, 24.0, 24.0)), (1920.0, 640.0), Side::Bottom, 320.0);
        assert_eq!((above.top, above.max_height, above.origin), (110.0, 420.0, "bottom right"));
        // Never off the window's edge, and never wider than it.
        assert_eq!(place(Some(rect(20.0, 0.0, 20.0, 20.0)), (300.0, 640.0), Side::Left, 340.0).width, 276.0);
        assert_eq!(place(None, (1920.0, 640.0), Side::Bottom, 340.0).left, 1568.0);
    }
}
