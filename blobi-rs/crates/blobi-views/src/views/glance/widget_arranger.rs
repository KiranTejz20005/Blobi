//! Where the user arranges the widgets (`renderer/components/widgets/WidgetArranger.tsx`): the ones
//! on Home above, every widget below. Drag a row from the lower list up into Home to put it there;
//! drag rows within either list to reorder.
use super::widget_icons::widget_glyph;
use super::widgets_view::size_word;
use crate::kit::widgets::{size_for, sizes_of, widget_label, SizeKey, WidgetSizes};
use blobi_ui::geom::{pt, Point};
use blobi_ui::ui::*;
use std::rc::Rc;

/// What the arranger shows, and whom it tells.
#[derive(Clone)]
pub struct Arranger {
    /// The widgets on Home, in order.
    pub home: Vec<String>,
    /// Every widget on offer, in the order the user keeps them.
    pub all: Vec<String>,
    /// The size picked for each widget in the Widgets tab.
    pub sizes: Option<WidgetSizes>,
    /// Home has no room for another card.
    pub full: Rc<dyn Fn(&str) -> bool>,
    pub unavailable: Rc<dyn Fn(&str) -> bool>,
    pub detail: Rc<dyn Fn(&str) -> Option<String>>,
    pub on_home: Rc<dyn Fn(Vec<String>)>,
    pub on_all: Rc<dyn Fn(Vec<String>)>,
    pub on_size: Rc<dyn Fn(&str, SizeKey)>,
}

const ROW: &str = "squircle flex min-h-[40px] items-center gap-2.5 rounded-[12px] bg-white/[0.1] px-3 py-2 text-[12.5px] text-white/90";
const HEADING: &str = "mb-1.5 px-1 text-[11.5px] font-medium text-white/50";

pub fn widget_arranger(cx: &Cx, a: Arranger) -> Node {
    let cx = &cx.scope("WidgetArranger");
    let zone = cx.handle();
    let hot = cx.state(|| false);
    let a = Rc::new(a);
    let on_home = |id: &str| a.home.iter().any(|h| h == id);
    let pool: Vec<String> = a.all.iter().filter(|id| !on_home(id)).cloned().collect();

    let above = List::new(cx.scope("home"), &a.home, a.on_home.clone(), Rc::new(|_, _| {}));
    let order = {
        let a = a.clone();
        move |mut next: Vec<String>| {
            next.extend(a.all.iter().filter(|id| a.home.contains(id)).cloned());
            (a.on_all)(next);
        }
    };
    let dragged = {
        let (a, zone, hot) = (a.clone(), zone.clone(), hot.clone());
        move |id: &str, now| {
            let inside = |p: Point| zone.peek().is_some_and(|z| p.x >= z.x && p.x <= z.right() && p.y >= z.y - 12.0 && p.y <= z.bottom() + 12.0);
            match now {
                Dragged::To(p) => hot.set(inside(p)),
                Dragged::LetGo(p) => {
                    if inside(p) {
                        add(&a, id);
                    }
                    hot.set(false);
                }
            }
        }
    };
    let below = List::new(cx.scope("pool"), &pool, Rc::new(order), Rc::new(dragged));

    let home_rows = a.home.iter().enumerate().map(|(i, id)| {
        let (a, me) = (a.clone(), id.clone());
        let remove = move |_: &mut Ev| (a.on_home)(a.home.iter().filter(|x| **x != me).cloned().collect());
        above
            .row(i, "cursor-grab active:cursor-grabbing", 1.0, true)
            .child(icon_stroke("GripVertical", 14.0, 2.0).class("shrink-0 text-white/35"))
            .child(widget_glyph(id, 14.0))
            .child(span("min-w-0 flex-1 truncate text-balance").child(widget_label(id)))
            .child(
                button("grid h-7 w-7 shrink-0 place-items-center rounded-full bg-white/[0.14] text-white transition-transform hover:scale-105 active:scale-[0.96]")
                    .label(format!("Remove {} from Home", widget_label(id)))
                    .on_down(Ev::stop)
                    .on_click(remove)
                    .child(icon_stroke("Minus", 12.0, 3.0)),
            )
    });
    let pool_rows = pool.iter().enumerate().map(|(i, id)| {
        let off = (a.unavailable)(id);
        let detail = (a.detail)(id);
        let sizes = sizes_of(id);
        let adds = a.clone();
        let me = id.clone();
        below
            .row(i, if off { "opacity-50" } else { "cursor-grab active:cursor-grabbing" }, if off { 0.5 } else { 1.0 }, !off)
            .child(icon_stroke("GripVertical", 14.0, 2.0).class("shrink-0 text-white/35"))
            .child(widget_glyph(id, 14.0))
            .child(
                div("min-w-0 flex-1")
                    .child(div("truncate text-balance").child(widget_label(id)))
                    .child((off || detail.as_ref().is_some_and(|d| !d.is_empty())).then(|| div("mt-0.5 text-[11px] leading-snug text-white/50 text-pretty").child(detail))),
            )
            // The sizes it draws: the one in use is lit. Only widgets with a choice show it.
            .child((sizes.len() > 1).then(|| {
                let now = size_for(id, a.sizes.as_ref());
                div("flex shrink-0 gap-0.5 rounded-full bg-black/30 p-0.5").label(format!("{} size", widget_label(id))).on_down(Ev::stop).children(sizes.into_iter().map(|size| {
                    let (a, id) = (a.clone(), id.clone());
                    button("grid h-[20px] min-w-[22px] place-items-center rounded-full px-1.5 text-[10.5px] font-semibold leading-none transition-colors duration-150")
                        .class(if now == size { "bg-white text-black" } else { "text-white/60 hover:text-white" })
                        .key(size.key())
                        .label(size.name())
                        .pressed(now == size)
                        .title(size.name())
                        .on_click(move |_| (a.on_size)(&id, size))
                        .child(size_word(size))
                }))
            }))
            .child(
                button("shrink-0 rounded-full bg-white/[0.14] px-2.5 py-1.5 text-[11px] font-medium text-white transition-opacity disabled:opacity-35")
                    .label(format!("Add {} to Home", widget_label(id)))
                    .disabled(off || (a.full)(id))
                    .on_down(Ev::stop)
                    .on_click(move |_| add(&adds, &me))
                    .while_tap(pose().scale(0.96))
                    .child("Add"),
            )
    });

    let no_room = !a.home.is_empty() && pool.iter().any(|id| (a.full)(id));
    group()
        .child(h3(HEADING).child("On Home"))
        .child(
            div("squircle mb-4 min-h-[56px] rounded-[14px] p-1.5 transition-[background-color,box-shadow] duration-200")
                .class(if hot.get() { "bg-white/[0.12] shadow-[inset_0_0_0_1.5px_rgba(255,255,255,0.55)]" } else { "bg-white/[0.05] shadow-[inset_0_0_0_1px_rgba(255,255,255,0.08)]" })
                .handle(&zone)
                .child(a.home.is_empty().then(|| p("px-2 py-3.5 text-center text-[12px] text-white/50").child("Drag widgets here to put them on Home.")))
                .child(div("flex flex-col gap-1.5").child(presence(Leave::Sync).skip_first().children(home_rows)))
                .child(no_room.then(|| p("px-2 pb-1 pt-2 text-[11px] text-white/50").child("Home holds four cards. Remove one to add another."))),
        )
        .child(h3(HEADING).child("All widgets"))
        .child(div("mb-3 flex flex-col gap-1.5").child(presence(Leave::Sync).skip_first().children(pool_rows)))
}

/// Puts a widget on Home, if there is room and it is not there yet.
fn add(a: &Arranger, id: &str) {
    if !(a.full)(id) && !(a.unavailable)(id) && !a.home.iter().any(|h| h == id) {
        (a.on_home)(a.home.iter().cloned().chain([id.to_string()]).collect());
    }
}

// ---- rows dragged up and down their list, by the rules of Motion's `Reorder`

/// The pointer, while it drags a row and when it lets go.
enum Dragged {
    To(Point),
    LetGo(Point),
}

/// How far the pointer goes before a press becomes a drag.
const SLOP: f32 = 3.0;

/// A row under way.
struct Drag {
    /// Where the pointer took hold and every place since, with the time. Scrolling moves the first.
    trail: Vec<(f64, Point)>,
    started: bool,
    /// How far aside the row was when the drag began.
    origin: f32,
    /// Its place in the layout, when last seen.
    laid: f32,
    scroll: f32,
    /// The list was told of a new order and has not been drawn in it yet.
    asked: bool,
    /// Scrolling because the pointer is near the edge: up or down, and no further than this.
    edge: Option<(bool, f32)>,
}

impl Drag {
    /// Pixels a second over the last tenth, upwards negative.
    fn speed(&self) -> f32 {
        let Some(last) = self.trail.last().filter(|_| self.trail.len() > 1) else { return 0.0 };
        let mut i = self.trail.iter().rposition(|p| last.0 - p.0 > 0.1).unwrap_or(0);
        // Held for long before it moved: that rest is not part of the flick.
        if i == 0 && self.trail.len() > 2 && last.0 - self.trail[0].0 > 0.2 {
            i = 1;
        }
        let (at, p) = self.trail[i];
        if last.0 > at {
            (last.1.y - p.y) / (last.0 - at) as f32
        } else {
            0.0
        }
    }
}

/// The new order when a row that is `offset` out of its place, moving at `speed`, has passed the
/// middle of its neighbour. `places` are the top and bottom of each row where the layout has it.
fn passed(places: &[(f32, f32)], at: usize, offset: f32, speed: f32) -> Option<usize> {
    if speed == 0.0 {
        return None;
    }
    let next = if speed > 0.0 { at + 1 } else { at.checked_sub(1)? };
    let (top, bottom) = *places.get(next)?;
    let (middle, me) = ((top + bottom) / 2.0, places.get(at)?);
    let past = if speed > 0.0 { me.1 + offset > middle } else { me.0 + offset < middle };
    past.then_some(next)
}

/// How far to scroll in one frame for a pointer this near an edge of what scrolls: up is negative.
fn edge_scroll(y: f32, top: f32, bottom: f32) -> f32 {
    const NEAR: f32 = 50.0;
    const FASTEST: f32 = 25.0;
    let pull = |d: f32| FASTEST * (1.0 - d / NEAR).powi(2);
    if y - top < NEAR {
        -pull(y - top)
    } else if bottom - y < NEAR {
        pull(bottom - y)
    } else {
        0.0
    }
}

struct List {
    ids: Rc<Vec<String>>,
    /// What each row remembers by, and where it is.
    rows: Vec<Cx>,
    places: Rc<Vec<Handle>>,
    reorder: Rc<dyn Fn(Vec<String>)>,
    /// Hears of every move of a dragged row.
    dragged: Rc<dyn Fn(&str, Dragged)>,
}

impl List {
    fn new(cx: Cx, ids: &[String], reorder: Rc<dyn Fn(Vec<String>)>, dragged: Rc<dyn Fn(&str, Dragged)>) -> List {
        let rows: Vec<Cx> = ids.iter().map(|id| cx.scope(id)).collect();
        let places = Rc::new(rows.iter().map(|cx| cx.handle()).collect());
        List { ids: Rc::new(ids.to_vec()), rows, places, reorder, dragged }
    }

    /// The row at `i`, without its content. It can only be dragged if `moves`.
    fn row(&self, i: usize, class: &str, opacity: f32, moves: bool) -> Node {
        let (id, cx, me) = (self.ids[i].as_str(), &self.rows[i], self.places[i].clone());
        let drag = cx.state(|| None::<Drag>);
        let held = cx.state(|| false);
        // How far it is out of its place, and how far lifted: 0 to 1.
        let (y, lift) = (cx.motion(0.0), cx.motion(0.0));
        let trans = if cx.calm() { spring(1000.0, 50.0) } else { spring(420.0, 34.0) };
        let lifted = held.get();

        // The layout gave it another place while it is held: it stays under the pointer.
        let builds = cx.state(|| 0u64);
        let build = builds.quiet(|n| {
            *n += 1;
            *n
        });
        cx.effect(build, {
            let (drag, me, y) = (drag.clone(), me.clone(), y.clone());
            move || {
                drag.quiet(|d| {
                    let (Some(d), Some(at)) = (d.as_mut(), me.laid()) else { return };
                    d.asked = false;
                    let by = at.y - d.laid;
                    d.laid = at.y;
                    if d.started && by != 0.0 {
                        d.origin -= by;
                        y.set(y.get() - by);
                    }
                });
            }
        });

        let go: Rc<dyn Fn(Point)> = {
            let (ids, handles, reorder, dragged) = (self.ids.clone(), self.places.clone(), self.reorder.clone(), self.dragged.clone());
            let (app, me, drag, held, y, lift, trans) = (cx.app(), me.clone(), drag.clone(), held.clone(), y.clone(), lift.clone(), trans.clone());
            let id = id.to_string();
            Rc::new(move |p: Point| {
                // What to do once the drag is no longer borrowed: a new order, and how far to scroll.
                let mut order = None;
                let mut scroll = 0.0;
                let going = drag.quiet(|d| {
                    let Some(d) = d.as_mut() else { return false };
                    if let Some(a) = me.around() {
                        d.trail[0].1.y -= a.scroll - d.scroll;
                        d.scroll = a.scroll;
                    }
                    let from = d.trail[0].1;
                    if !d.started && (p.x - from.x).hypot(p.y - from.y) < SLOP {
                        return false;
                    }
                    let speed = d.speed();
                    let at = app.seconds();
                    match d.trail.last_mut() {
                        // Once a frame.
                        Some(last) if d.started && last.0 == at => last.1 = p,
                        _ => d.trail.push((at, p)),
                    }
                    if !d.started {
                        (d.started, d.origin) = (true, y.get());
                    }
                    let offset = d.origin + p.y - from.y;
                    y.set(offset);
                    if !d.asked {
                        let places: Vec<(f32, f32)> = handles.iter().map(|h| h.laid().map_or((0.0, 0.0), |r| (r.y, r.bottom()))).collect();
                        if let Some(to) = passed(&places, i, offset, speed) {
                            let mut next = ids.to_vec();
                            next.swap(i, to);
                            d.asked = true;
                            order = Some(next);
                        }
                    }
                    if let Some(a) = me.around() {
                        let by = edge_scroll(p.y, a.rect.y.max(0.0), a.rect.bottom().min(app.viewport().1));
                        let down = by > 0.0;
                        if by == 0.0 {
                            d.edge = None;
                        } else if d.edge.is_none_or(|e| e.0 != down) && speed != 0.0 && (speed > 0.0) == down {
                            d.edge = Some((down, a.most));
                        }
                        // Not past where it could go to begin with, however long the list gets.
                        if d.edge.is_some_and(|e| e.0 == down && if down { a.scroll < e.1.min(a.most) } else { a.scroll > 0.0 }) {
                            scroll = by;
                        }
                    }
                    true
                });
                if !going {
                    return;
                }
                if !held.get() {
                    held.set(true);
                    app.glide(&lift, 1.0, &trans);
                }
                if let Some(next) = order {
                    reorder(next);
                }
                if scroll != 0.0 {
                    me.scroll_around(scroll);
                }
                dragged(&id, Dragged::To(p));
            })
        };

        // Scrolled under a still pointer: the row keeps up, and goes on scrolling at the edge.
        let latest = cx.state(|| go.clone());
        latest.quiet(|l| *l = go.clone());
        if lifted {
            let (drag, me) = (drag.clone(), me.clone());
            cx.scope("held").interval((), 1.0 / 60.0, move || {
                let at = drag.with(|d| d.as_ref().filter(|d| me.around().is_some_and(|a| a.scroll != d.scroll)).and_then(|d| Some(d.trail.last()?.1)));
                if let Some(p) = at {
                    latest.get()(p);
                }
            });
        }

        let mut n = div(format!("{ROW} {class}"))
            .key(id)
            .handle(&me)
            .initial(pose().opacity(0).scale(0.94))
            .animate(pose().opacity(opacity).scale(if lifted { 1.03 } else { 1.0 }))
            .exit(pose().opacity(0).scale(0.94))
            .bind(Prop::Y, &y)
            .transition(trans.clone());
        if !lifted {
            n = n.layout();
        }
        if lifted || lift.moving() {
            let k = cx.follow(&lift);
            n = n.css(format!("background-color:rgba(255,255,255,{});box-shadow:0 {}px {}px rgba(0,0,0,{})", 0.1 + 0.08 * k, 12.0 * k, (28.0 * k).max(0.0), (0.45 * k).clamp(0.0, 1.0)));
        }
        if lifted {
            n = n.css("z-index:30");
        } else if y.moving() {
            cx.follow(&y);
            n = n.css("z-index:1");
        }
        if !moves {
            return n;
        }
        let app = cx.app();
        n.on_down({
            let (drag, me, y) = (drag.clone(), me.clone(), y.clone());
            let app = app.clone();
            move |ev| {
                if ev.button != Button::Left {
                    return;
                }
                ev.capture();
                // Caught on its way home, it stops there.
                y.set(y.get());
                let (laid, scroll) = (me.laid().map_or(0.0, |r| r.y), me.around().map_or(0.0, |a| a.scroll));
                drag.quiet(|d| *d = Some(Drag { trail: vec![(app.seconds(), pt(ev.x, ev.y))], started: false, origin: 0.0, laid, scroll, asked: false, edge: None }));
            }
        })
        .on_move(move |ev| go(pt(ev.x, ev.y)))
        .on_up({
            let (dragged, id) = (self.dragged.clone(), id.to_string());
            move |ev| {
                let Some(d) = drag.quiet(Option::take) else { return };
                // Back to its place, with some of the speed it was let go at.
                let speed = if d.started { d.speed() * 0.8 / 0.75 } else { 0.0 };
                if y.get() != 0.0 {
                    app.fling(&y, 0.0, speed, &spring(200.0, 40.0));
                }
                if d.started {
                    app.glide(&lift, 0.0, &trans);
                    held.set(false);
                    dragged(&id, Dragged::LetGo(pt(ev.x, ev.y)));
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blobi_ui::gfx::Gfx;
    use serde_json::Value;

    struct Nobody;
    impl Bridge for Nobody {
        fn invoke(&self, _: &str, _: Vec<Value>, _: u64) {}
        fn send(&self, _: &str, _: Value) {}
    }

    #[test]
    fn a_row_passes_its_neighbour_at_the_middle() {
        // Three rows of 40, 6 apart.
        let rows = [(0.0, 40.0), (46.0, 86.0), (92.0, 132.0)];
        assert_eq!(passed(&rows, 0, 26.0, 90.0), None, "its lower edge is at the middle, not past it");
        assert_eq!(passed(&rows, 0, 27.0, 90.0), Some(1));
        assert_eq!(passed(&rows, 0, 27.0, 0.0), None, "at rest");
        assert_eq!(passed(&rows, 1, -27.0, -90.0), Some(0));
        assert_eq!(passed(&rows, 2, 60.0, 90.0), None, "nothing below it");
        assert_eq!(passed(&rows, 0, -60.0, -90.0), None);
    }

    #[test]
    fn it_scrolls_faster_nearer_the_edge() {
        assert_eq!(edge_scroll(100.0, 0.0, 200.0), 0.0);
        // Half of the 50 px: a quarter of 25.
        assert_eq!((edge_scroll(25.0, 0.0, 200.0), edge_scroll(175.0, 0.0, 200.0)), (-6.25, 6.25));
        assert_eq!(edge_scroll(200.0, 0.0, 200.0), 25.0);
    }

    struct Shown {
        page: Page,
        now: f64,
    }
    impl Shown {
        fn step(&mut self, frames: usize) {
            for _ in 0..frames {
                self.now += 1.0 / 60.0;
                self.page.step(self.now);
            }
        }
        /// Where the widget's name stands.
        fn y(&self, name: &str) -> f32 {
            self.page.lines().iter().find(|l| l.0 == name).unwrap_or_else(|| panic!("{name} is not shown")).1.y
        }
        fn drag(&mut self, name: &str, by: f32) -> Point {
            let mut at = pt(80.0, self.y(name) + 5.0);
            self.page.down(at, Button::Left, Mods::default());
            for _ in 0..20 {
                at.y += by / 20.0;
                self.page.pointer(Some(at), Mods::default());
                self.step(1);
            }
            at
        }
        fn drop(&mut self, at: Point) {
            self.page.up(at, Button::Left, Mods::default());
            self.step(120);
        }
    }

    /// The arranger with four widgets, one of them on Home, in a window that scrolls if it is low.
    fn shown(height: f32) -> Shown {
        let page = Page::new(Gfx::new().unwrap(), Rc::new(Nobody), Rc::new(SystemClock), |cx| {
            let ids = |of: &[&str]| of.iter().map(|s| s.to_string()).collect::<Vec<_>>();
            let (home, all) = (cx.state(|| ids(&["clock"])), cx.state(|| ids(&["clock", "wind", "water", "notes"])));
            let a = Arranger {
                home: home.get(),
                all: all.get(),
                sizes: None,
                full: Rc::new(|_| false),
                unavailable: Rc::new(|_| false),
                detail: Rc::new(|_| None),
                on_home: Rc::new(move |v| home.set(v)),
                on_all: Rc::new(move |v| all.set(v)),
                on_size: Rc::new(|_, _| {}),
            };
            div("h-full overflow-y-auto").child(div("").child(widget_arranger(cx, a)))
        });
        let mut s = Shown { page, now: 0.0 };
        s.page.resize(400.0, height);
        s.step(120);
        s
    }

    #[test]
    fn dragging_a_row_past_another_swaps_them() {
        let mut s = shown(600.0);
        let (wind, water, notes) = (s.y("Wind"), s.y("Water"), s.y("Notes"));
        assert!(wind < water && water < notes);
        let at = s.drag("Wind", 40.0);
        // It has taken Water's place in the list, and is still under the pointer.
        assert!((s.y("Wind") + 5.0 - at.y).abs() < 1.5, "{} {}", s.y("Wind"), at.y);
        s.drop(at);
        assert_eq!([s.y("Water"), s.y("Wind"), s.y("Notes")].map(f32::round), [wind, water, notes].map(f32::round));
    }

    #[test]
    fn a_row_dropped_on_home_joins_it() {
        let mut s = shown(600.0);
        let up = s.y("Clock") - s.y("Water");
        let at = s.drag("Water", up);
        s.drop(at);
        assert!(s.page.find("Remove Water from Home").is_some() && s.page.find("Add Water to Home").is_none());
        // Let go of elsewhere, it goes back.
        let before = s.y("Notes");
        let at = s.drag("Notes", 30.0);
        s.drop(at);
        assert!(s.page.find("Remove Notes from Home").is_none());
        assert!((s.y("Notes") - before).abs() < 0.5);
        // A press on a button of the row does not take hold of it.
        assert!(s.page.press("Remove Water from Home"));
        s.step(120);
        assert!(s.page.find("Add Water to Home").is_some());
    }

    #[test]
    fn a_row_held_at_the_edge_scrolls_on() {
        let mut s = shown(200.0);
        let (from, before) = (s.y("Wind"), s.y("Clock"));
        let at = s.drag("Wind", 190.0 - from);
        s.step(60);
        assert!(s.y("Clock") < before - 5.0, "{before} {}", s.y("Clock"));
        assert!((s.y("Wind") + 5.0 - at.y).abs() < 1.5, "it stays under the pointer: {} {}", s.y("Wind"), at.y);
        s.drop(at);
    }
}
