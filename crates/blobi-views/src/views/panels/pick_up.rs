//! Things that can be dragged out of the window, as `draggable` elements are in a browser.
use blobi_ui::geom::{pt, Point};
use blobi_ui::ui::*;

/// How far the pointer goes before a press becomes a drag: Windows' own distance.
const FAR: f32 = 4.0;

/// `on_start` is told once, when it is dragged. That press is then no click.
pub fn pick_up(cx: &Cx, node: Node, on_start: impl Fn(&mut Ev) + 'static) -> Node {
    let cx = &cx.scope("pick up");
    let from = cx.state(|| None::<Point>);
    let dragged = cx.state(|| false);
    node.on_down({
        let (from, dragged) = (from.clone(), dragged.clone());
        move |ev| {
            dragged.quiet(|d| *d = false);
            if ev.button == Button::Left {
                ev.capture();
                from.quiet(|f| *f = Some(pt(ev.x, ev.y)));
            }
        }
    })
    .on_move({
        let (from, dragged) = (from.clone(), dragged.clone());
        move |ev| {
            if from.get().is_some_and(|f| (ev.x - f.x).abs() > FAR || (ev.y - f.y).abs() > FAR) {
                from.quiet(|f| *f = None);
                dragged.quiet(|d| *d = true);
                on_start(ev);
            }
        }
    })
    .on_up(move |_| from.quiet(|f| *f = None))
    .on_click_capture(move |ev| {
        if dragged.quiet(std::mem::take) {
            ev.stop();
        }
    })
}
