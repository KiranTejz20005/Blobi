//! The Widgets page and the Smart Stack (`renderer/components/widgets/WidgetsView.tsx`).
use crate::kit::widgets::{dims_for, is_small, size_for, sizes_of, span as units, widget_label, SizeKey, WidgetSizes, GAP, UNIT};
use crate::kit::{body, stagger, Alone, EASE_STRONG, TILE};
use crate::views::notch::chassis::{CHROME_X, CHROME_Y};
use crate::views::widgets::{widget, WidgetData};
use blobi_ui::ui::*;
use std::rc::Rc;

/// The widest the view gets, in units (five small widgets); and the tallest, past which it scrolls.
const MAX_COLUMNS: u32 = 10;
const MAX_ROWS: u32 = 4;

fn area(ids: &[String], sizes: Option<&WidgetSizes>) -> u32 {
    ids.iter().map(|id| dims_for(id, sizes)).map(|(w, h)| w * h).sum()
}

/// Columns and rows for the widgets on. As wide as the widest needs, and wide enough that they fit
/// in four rows of units, no wider than five small widgets. Packing leaves some gaps, so a row more
/// than the plain sum is allowed for; and it is never shorter than the tallest.
fn grid(ids: &[String], sizes: Option<&WidgetSizes>) -> (u32, u32) {
    let most = |f: fn((u32, u32)) -> u32| ids.iter().map(|id| f(dims_for(id, sizes))).max().unwrap_or(0).max(2);
    let area = area(ids, sizes);
    let columns = most(|d| d.0).max(area.div_ceil(MAX_ROWS)).min(MAX_COLUMNS);
    let rows = most(|d| d.1).max((area as f64 * 1.1 / columns as f64).ceil() as u32).min(MAX_ROWS);
    (columns, rows)
}

/// Exactly as big as what is switched on, the way the glance is: width and height of the notch.
pub fn widgets_size(ids: &[String], sizes: Option<&WidgetSizes>) -> (f32, f32) {
    if ids.is_empty() {
        return (320.0, CHROME_Y + TILE);
    }
    let (columns, rows) = grid(ids, sizes);
    (CHROME_X + units(columns), CHROME_Y + units(rows))
}

/// Told which widget was given which size.
pub type OnResize = Rc<dyn Fn(&str, SizeKey)>;

/// The Widgets tab: a home screen's worth of small, medium and bar widgets on one grid.
/// Every widget sits in its own cell, so none can run into another.
pub fn widgets_view(cx: &Cx, ids: &[String], data: &WidgetData, sizes: Option<&WidgetSizes>, on_resize: Option<OnResize>) -> Node {
    let cx = &cx.scope("WidgetsView");
    let calm = cx.calm();
    let at_end = cx.state(|| false);
    // The widget whose size picker is open (right-click).
    let picking = cx.state(|| None::<String>);
    if ids.is_empty() {
        return div("grid h-full place-items-center text-center text-[13px] leading-snug text-white/60").child(div("").child("No widgets on.").child(br()).child("Pick some in Settings."));
    }
    let (columns, rows) = grid(ids, sizes);
    // More than the view shows: the row at the edge fades, which is what says it scrolls.
    let fades = area(ids, sizes) > columns * rows && !at_end.get();
    let cells = ids.iter().enumerate().map(|(index, id)| {
        let cx = &cx.scope(id.as_str());
        let size = size_for(id, sizes);
        let (w, h) = size.dims();
        let resize = on_resize.clone().filter(|_| sizes_of(id).len() > 1);
        // min-w-0 and overflow hidden: whatever a widget holds stays inside its own cell.
        // The cell glides to its new place when widgets are added, removed or reordered;
        // position only, so a widget's contents are never stretched on the way.
        let cell = div("relative min-h-0 min-w-0 overflow-hidden")
            .key(id.as_str())
            .css(format!("grid-column:span {w};grid-row:span {h}"))
            .layout_position()
            .animate(pose().opacity(1).scale(1))
            .exit(pose().opacity(0).scale(0.92))
            .transition(if calm { spring(1000.0, 50.0) } else { body().delay(stagger(index, 0.028)) });
        let cell = if calm { cell.no_initial() } else { cell.initial(pose().opacity(0).scale(0.92)) };
        cell.on_menu({
            let (picking, id, offered) = (picking.clone(), id.clone(), resize.is_some());
            move |ev| {
                // Not inside a text field, which has its own menu.
                if ev.on_field {
                    return;
                }
                ev.prevent();
                if offered {
                    picking.set(Some(id.clone()));
                }
            }
        })
        .child(widget(cx, id, data, Some(size)))
        .child(presence(Leave::Sync).child(resize.filter(|_| picking.get().as_ref() == Some(id)).map(|resize| {
            let (of, close) = (id.clone(), picking.clone());
            let shut = move || close.set(None);
            let after = shut.clone();
            let pick = move |next| {
                resize(&of, next);
                after();
            };
            size_picker(cx, id, size, pick, shut).key("picker")
        })))
    });
    div("relative grid h-full justify-center overflow-y-auto [scrollbar-width:none]")
        .class_if(fades, "[mask-image:linear-gradient(to_bottom,black_calc(100%-24px),transparent)]")
        .css(format!("grid-template-columns:repeat({columns}, {UNIT}px);grid-auto-rows:{UNIT}px;grid-auto-flow:row dense;gap:{GAP}px"))
        .on_scroll(move |ev| at_end.set(ev.dy <= 1.0))
        .child(presence(Leave::Pop).skip_first().children(cells))
}

/// One size, drawn as the box it makes: wider and taller as the widget gets.
fn size_glyph(size: SizeKey) -> Node {
    let (w, h) = size.dims();
    span("block rounded-[3px] border-[1.5px] border-current").css(format!("width:{}px;height:{}px", w * 5 + 2, h * 5 + 2))
}

/// Over a widget, the way iOS offers sizes: a scrim and one button per size it draws, the current
/// one lit. Picking one changes the widget at once; a click elsewhere or Esc leaves it as it was.
fn size_picker(cx: &Cx, id: &str, current: SizeKey, on_pick: impl Fn(SizeKey) + Clone + 'static, on_close: impl Fn() + Clone + 'static) -> Node {
    let cx = &cx.scope("SizePicker");
    let shrink = if cx.calm() { 1.0 } else { 0.92 };
    cx.on_key({
        let close = on_close.clone();
        move |ev| {
            if ev.is("Escape") {
                close();
            }
        }
    });
    let sizes = sizes_of(id).into_iter().map(|size| {
        let pick = on_pick.clone();
        let b = button("flex flex-col items-center gap-1 rounded-[10px] px-2 py-1.5 transition-colors duration-150")
            .class(if size == current { "bg-white text-black" } else { "bg-white/[0.12] text-white hover:bg-white/[0.2]" })
            .key(size.key())
            .label(size.name())
            .pressed(size == current)
            .title(size.name())
            .while_tap(pose().scale(shrink))
            .transition(body())
            .on_click(move |ev| {
                ev.stop();
                pick(size);
            })
            .child(size_glyph(size))
            .child(span("text-[10px] font-semibold leading-none").child(size_word(size)));
        if size == current {
            b.autofocus()
        } else {
            b
        }
    });
    div("squircle absolute inset-0 z-20 flex flex-col items-center justify-center gap-2 rounded-card bg-black/80 p-2")
        .initial(pose().opacity(0))
        .animate(pose().opacity(1))
        .exit(pose().opacity(0).with(tween(0.12)))
        .transition(tween(0.16).ease(EASE_STRONG))
        .on_click(move |ev| {
            ev.stop();
            on_close();
        })
        .label(format!("{} size", widget_label(id)))
        .child(span("t-caption max-w-full truncate").child(widget_label(id)))
        .child(div("flex items-end gap-1.5").children(sizes))
}

/// What a button for a size says.
pub(super) fn size_word(size: SizeKey) -> &'static str {
    if size == SizeKey::B {
        "Bar"
    } else {
        size.key()
    }
}

/// One tile on the glance.
pub const STACK_WIDTH: f32 = TILE;

/// A gap between wheel notches this long means a new gesture, not the same flick.
const WHEEL_REST: f64 = 0.28;

/// The Smart Stack: several small widgets in the space of one, so the glance keeps its few cards.
/// The wheel moves through them, as a swipe does on a phone, and the dots at the side say where you
/// are. The dots have a strip of their own beyond the widget's content, so they never sit on top of it.
pub fn smart_stack(cx: &Cx, ids: &[String], data: &WidgetData, sizes: Option<&WidgetSizes>) -> Node {
    let cx = &cx.scope("SmartStack");
    let small: Vec<&String> = ids.iter().filter(|id| is_small(id, sizes)).collect();
    // Which one is shown, and which way it came: 1 from below, -1 from above.
    let place = cx.state(|| (0usize, 1.0f32));
    let last_wheel = cx.state(|| f64::NEG_INFINITY);
    let (index, way) = place.get();
    // A widget switched off in Settings can leave the index past the end.
    let current = index.min(small.len().saturating_sub(1));
    let count = small.len() as i64;
    let go = move |next: i64| {
        if count > 0 {
            place.set((next.rem_euclid(count) as usize, if next >= current as i64 { 1.0 } else { -1.0 }));
        }
    };
    let app = cx.app();
    let wheel = go.clone();
    let many = small.len() > 1;
    // How a widget comes in, and the way the one before it goes.
    let aside = |way: f32| pose().y(way * TILE).opacity(0.4);
    let shown = small.get(current).map(|id| {
        // One face for the whole stack: the widget inside draws none of its own.
        let within = cx.scope(id.as_str()).give(Alone(true));
        div("absolute inset-0 [&>*]:!w-full").key(id.as_str()).initial(aside(way)).animate(pose().y(0).opacity(1)).exit(aside(-way)).transition(spring(380.0, 36.0)).child(widget(&within, id, data, Some(SizeKey::S)))
    });
    div("squircle relative shrink-0 overflow-hidden rounded-card bg-[#18181a] shadow-[inset_0_0_0_1px_rgba(255,255,255,0.05)]")
        .css(format!("width:{STACK_WIDTH}px;height:{TILE}px"))
        .on_wheel(move |ev| {
            // A long note scrolls itself first.
            if ev.on_field {
                return;
            }
            let at = app.seconds();
            let gesture = at - last_wheel.quiet(|t| std::mem::replace(t, at)) > WHEEL_REST;
            if gesture && ev.dy != 0.0 {
                wheel(current as i64 + ev.dy.signum() as i64);
            }
        })
        // The widget gives up its right edge to the dots, so nothing overlaps.
        .child(div("absolute inset-y-0 left-0").css(format!("right:{}px", if many { 12 } else { 0 })).child(presence(Leave::Sync).skip_first().exit(aside(-way)).child(shown)))
        .child(many.then(|| {
            div("absolute inset-y-0 right-0 flex w-[12px] flex-col justify-center py-[14px]").children(small.iter().enumerate().map(|(i, id)| {
                let (go, on) = (go.clone(), i == current);
                // Each dot's target fills its share of the strip, 20px while there is room.
                button("flex min-h-0 flex-[0_1_20px] items-center justify-center")
                    .key(id.as_str())
                    .label(widget_label(id).to_string())
                    .on_click(move |ev| {
                        ev.stop();
                        go(i as i64);
                    })
                    // The page you are on stretches into a pill, as a page control does.
                    .child(span("w-[5px] rounded-full").no_initial().animate(pose().height(if on { 14 } else { 5 }).background(if on { "rgba(255,255,255,1)" } else { "rgba(255,255,255,0.35)" })).transition(body()))
            }))
        }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::widgets::widget_data;
    use blobi_ui::geom::pt;
    use blobi_ui::gfx::Gfx;
    use serde_json::Value;
    use std::cell::RefCell;

    struct Nobody;
    impl Bridge for Nobody {
        fn invoke(&self, _: &str, _: Vec<Value>, _: u64) {}
        fn send(&self, _: &str, _: Value) {}
    }
    fn page(w: f32, h: f32, view: impl Fn(&Cx) -> Node + 'static) -> Page {
        let mut p = Page::new(Gfx::new().unwrap(), Rc::new(Nobody), Rc::new(SystemClock), view);
        p.resize(w, h);
        p.step(0.0);
        p.step(2.0);
        p
    }
    fn ids(of: &[&str]) -> Vec<String> {
        of.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_page_is_as_big_as_what_is_on() {
        let size = |of: &[&str]| widgets_size(&ids(of), None);
        assert_eq!(size(&[]), (320.0, 160.0));
        // One small widget: 2 x 2 units over 2 columns, 4 x 1.1 / 2 = 2.2 rows, so 3: 209 px, and 24 around it.
        assert_eq!(size(&["clock"]), (160.0, 233.0));
        // 4 x 2 + 2 x 2 + 4 x 1 = 16 units: 4 columns, and 16 x 1.1 / 4 = 4.4 rows, of which 4 show.
        assert_eq!(size(&["calendar", "clock", "agenda"]), (306.0, 306.0));
        let large = WidgetSizes::from([("clock".into(), "L".into())]);
        assert_eq!(widgets_size(&ids(&["clock"]), Some(&large)), (306.0, 306.0), "never shorter than the tallest");
        let all: Vec<&str> = crate::kit::widgets::WIDGETS.iter().map(|w| w.id).collect();
        assert_eq!(size(&all), (744.0, 306.0), "no wider than five small ones");
    }

    #[test]
    fn a_right_click_offers_the_sizes() {
        let told = Rc::new(RefCell::new(Vec::new()));
        let t = told.clone();
        let mut p = page(282.0, 282.0, move |cx| {
            let t = t.clone();
            widgets_view(cx, &ids(&["water", "converter"]), &widget_data(cx), None, Some(Rc::new(move |id, size| t.borrow_mut().push((id.to_string(), size)))))
        });
        let menu = |p: &mut Page, x: f32, y: f32, now: f64| {
            p.down(pt(x, y), Button::Right, Mods::default());
            p.up(pt(x, y), Button::Right, Mods::default());
            p.step(now);
            p.step(now + 1.0);
        };
        // The converter comes in one size only.
        menu(&mut p, 140.0, 180.0, 3.0);
        assert!(p.find("Converter size").is_none());
        menu(&mut p, 60.0, 5.0, 5.0);
        assert!(p.find("Water size").is_some() && p.find("Small").is_some() && p.find("Large").is_none());
        p.key("Escape", false, Mods::default());
        p.step(7.0);
        p.step(8.0);
        assert!(p.find("Water size").is_none() && told.borrow().is_empty());
        menu(&mut p, 60.0, 5.0, 9.0);
        assert!(p.press("Medium"));
        p.step(11.0);
        p.step(12.0);
        assert!(p.find("Water size").is_none());
        assert_eq!(*told.borrow(), [("water".to_string(), SizeKey::M)]);
    }

    #[test]
    fn the_stack_turns_one_page_a_gesture() {
        let mut p = page(136.0, 136.0, |cx| smart_stack(cx, &ids(&["water", "calendar", "tasks", "habits", "clock"]), &widget_data(cx), None));
        assert!(p.find("Calendar").is_none(), "only small ones have a dot");
        // The dot of the page on show is the tall one, and its target is as wide as the strip.
        let shown = |p: &Page| p.lines().iter().filter(|l| l.1.y > 0.0 && l.1.y < 40.0).map(|l| l.0.clone()).collect::<Vec<_>>().join(" ");
        let first = shown(&p);
        assert!(first.contains("Water"), "{first}");
        let wheel = |p: &mut Page, dy: f32| p.wheel(pt(60.0, 60.0), 0.0, dy, Mods::default());
        // Three notches in one flick.
        for i in 0..3 {
            wheel(&mut p, 100.0);
            p.step(2.05 + i as f64 * 0.05);
        }
        p.step(4.0);
        let second = shown(&p);
        assert!(second.contains("Tasks"), "{second}");
        // Back past the first is the last.
        for now in [6.0, 8.0] {
            wheel(&mut p, -100.0);
            p.step(now);
            p.step(now + 1.0);
        }
        let last = shown(&p);
        assert!(!last.contains("Water") && !last.contains("Tasks"), "{last}");
        assert!(p.press("Water"));
        p.step(10.0);
        p.step(11.0);
        assert_eq!(shown(&p), first);
    }
}
