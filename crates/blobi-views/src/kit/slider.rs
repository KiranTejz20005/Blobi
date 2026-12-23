//! The Control Center's capsule slider (`renderer/components/ui/AppleSlider.tsx`): a thick track
//! that fills with white, with room for an icon inside.
use super::js;
use blobi_ui::ui::*;

pub struct Slider {
    /// What it sets, for screen readers.
    pub label: Str,
    /// 0 to 1.
    pub value: f64,
    pub disabled: bool,
    /// Sits inside the track, at its left.
    pub icon: Option<Node>,
}
impl Slider {
    pub fn new(label: impl Into<Str>, value: f64) -> Slider {
        Slider { label: label.into(), value, disabled: false, icon: None }
    }
    pub fn disabled(self, disabled: bool) -> Slider {
        Slider { disabled, ..self }
    }
    pub fn icon(self, icon: Node) -> Slider {
        Slider { icon: Some(icon), ..self }
    }
}

/// How far along the track the pointer is, 0 to 1.
fn share(ev: &Ev, before: f64) -> f64 {
    if ev.rect.w <= 0.0 {
        before
    } else {
        ((ev.x - ev.rect.x) as f64 / ev.rect.w as f64).clamp(0.0, 1.0)
    }
}

/// `on_change` hears every value while it is dragged, `on_commit` the one it is let go at. An arrow
/// key is both at once.
pub fn slider(cx: &Cx, s: Slider, on_change: impl Fn(f64) + Clone + 'static, on_commit: impl Fn(f64) + Clone + 'static) -> Node {
    let cx = &cx.scope("AppleSlider");
    let Slider { label, value, disabled, icon } = s;
    let dragging = cx.state(|| false);
    let held = dragging.get();
    let percent = js::round(value * 100.0);
    let mut track = div("group relative h-[22px] min-w-0 flex-1 select-none overflow-hidden rounded-full bg-white/[0.12] border border-white/[0.08] shadow-inner transition-opacity")
        .class(if disabled { "opacity-40 cursor-not-allowed" } else { "cursor-pointer active:scale-[0.99]" })
        .label(label)
        .focusable(!disabled);
    if !disabled {
        track = track
            .on_down({
                let (dragging, change) = (dragging.clone(), on_change.clone());
                move |ev| {
                    ev.prevent();
                    ev.stop();
                    ev.capture();
                    dragging.set(true);
                    change(share(ev, value));
                }
            })
            .on_move({
                let (dragging, change) = (dragging.clone(), on_change.clone());
                move |ev| {
                    if dragging.get() {
                        ev.prevent();
                        ev.stop();
                        change(share(ev, value));
                    }
                }
            })
            .on_key({
                let commit = on_commit.clone();
                move |ev| {
                    let next = match ev.key.as_str() {
                        "ArrowRight" | "ArrowUp" => (value + 0.05).min(1.0),
                        "ArrowLeft" | "ArrowDown" => (value - 0.05).max(0.0),
                        _ => return,
                    };
                    ev.prevent();
                    on_change(next);
                    commit(next);
                }
            });
    }
    track
        .on_up(move |ev| {
            if dragging.get() {
                ev.prevent();
                ev.stop();
                dragging.set(false);
                on_commit(share(ev, value));
            }
        })
        .child(div("absolute inset-y-0 left-0 rounded-full bg-white shadow-sm").initial(pose().width("0%")).animate(pose().width(format!("{percent}%"))).transition(if held {
            spring(1000.0, 50.0)
        } else {
            spring(450.0, 35.0)
        }))
        .child(icon.map(|i| span("pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 transition-colors").class(if percent > 12.0 { "text-black" } else { "text-white/60" }).child(i)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use blobi_ui::geom::pt;
    use blobi_ui::gfx::Gfx;
    use serde_json::Value;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct Nobody;
    impl Bridge for Nobody {
        fn invoke(&self, _: &str, _: Vec<Value>, _: u64) {}
        fn send(&self, _: &str, _: Value) {}
    }

    #[test]
    fn it_follows_the_pointer_and_writes_when_let_go() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let l = log.clone();
        let mut p = Page::new(Gfx::new().unwrap(), Rc::new(Nobody), Rc::new(SystemClock), move |cx| {
            let value = cx.state(|| 0.5);
            let (set, moved, done) = (value.clone(), l.clone(), l.clone());
            let change = move |v: f64| {
                moved.borrow_mut().push(("moved", js::round(v * 100.0)));
                set.set(v);
            };
            div("flex").css("width:200px").child(slider(cx, Slider::new("Volume", value.get()), change, move |v| done.borrow_mut().push(("done", js::round(v * 100.0)))))
        });
        p.resize(200.0, 40.0);
        p.step(0.0);
        let none = Mods::default();
        p.down(pt(50.0, 10.0), Button::Left, none);
        p.step(0.1);
        // Past its end and off to the side, it still has the pointer.
        p.pointer(Some(pt(900.0, 300.0)), none);
        p.step(0.2);
        p.up(pt(100.0, 300.0), Button::Left, none);
        p.step(1.0);
        p.pointer(Some(pt(20.0, 10.0)), none);
        assert_eq!(*log.borrow(), [("moved", 25.0), ("moved", 100.0), ("done", 50.0)]);

        log.borrow_mut().clear();
        p.key("Tab", false, none);
        p.key("ArrowLeft", false, none);
        assert_eq!(*log.borrow(), [("moved", 95.0), ("done", 95.0)]);
    }
}
