//! Arranging Home: the cards, which can be dragged about, and the tray of those not on it yet
//! (`HomeEditor.tsx`).
use crate::kit::widgets::widget_label;
use crate::kit::TILE;
use blobi_ui::ui::*;
use std::collections::HashMap;
use std::rc::Rc;

/// Room under the cards for the tray.
pub const DOCK_HEIGHT: f32 = 64.0;
const GAP: f32 = 10.0;
/// A press that has moved this far is a drag, no longer a tap: on a card's grip, and in the tray.
const CARD_SLOP: f32 = 4.0;
const CHIP_SLOP: f32 = 3.0;

fn lively(calm: bool) -> Trans {
    if calm {
        spring(1000.0, 50.0)
    } else {
        spring(380.0, 38.0).mass(0.9)
    }
}

/// Past an edge, the card follows less and less: real things slow before they stop.
fn rubberband(overshoot: f32) -> f32 {
    const DIMENSION: f32 = 120.0;
    const CONSTANT: f32 = 0.55;
    (overshoot * DIMENSION * CONSTANT) / (DIMENSION + CONSTANT * overshoot.abs())
}
/// How much further a release at this speed would carry, as a scroll view would.
fn project(velocity: f32) -> f32 {
    const RATE: f32 = 0.99;
    velocity / 1000.0 * RATE / (1.0 - RATE)
}

type Widths = HashMap<String, f32>;

/// Where each card would sit, from the row's left edge, in this order.
fn lefts(keys: &[String], widths: &Widths) -> HashMap<String, f32> {
    let mut at = 0.0;
    keys.iter()
        .map(|key| {
            let left = at;
            at += widths.get(key).copied().unwrap_or(0.0) + GAP;
            (key.clone(), left)
        })
        .collect()
}

/// The order a card dropped with its left edge here would make. A neighbour gives way as soon as
/// the card has covered a third of it, so the two never sit on each other for long.
fn order_for(ids: &[String], key: &str, left: f32, widths: &Widths) -> Vec<String> {
    let natural = lefts(ids, widths);
    let mine = ids.iter().position(|id| id == key).unwrap_or(0);
    let own = widths.get(key).copied().unwrap_or(0.0);
    // Cards ahead of the dragged one stay ahead until it has crossed back over them; cards behind
    // it move ahead once it has covered a third of them.
    let (ahead, behind): (Vec<_>, Vec<_>) = ids.iter().enumerate().filter(|(_, id)| *id != key).partition(|(i, id)| {
        let (start, width) = (natural.get(*id).copied().unwrap_or(0.0), widths.get(*id).copied().unwrap_or(0.0));
        if *i < mine {
            left > start + width * 0.67
        } else {
            left + own > start + width * 0.33
        }
    });
    let names = |list: Vec<(usize, &String)>| list.into_iter().map(|(_, id)| id.clone()).collect::<Vec<_>>();
    let mut order = names(ahead);
    order.push(key.to_string());
    order.extend(names(behind));
    order
}

/// `key` moved to place `to`.
fn moved(ids: &[String], key: &str, to: usize) -> Vec<String> {
    let mut next: Vec<String> = ids.iter().filter(|id| *id != key).cloned().collect();
    next.insert(to.min(next.len()), key.to_string());
    next
}

/// Where the pointer was over its last moments, for the speed a card is let go at.
#[derive(Default)]
struct Trail(Vec<(f64, f32)>);
impl Trail {
    fn add(&mut self, now: f64, x: f32) {
        self.0.push((now, x));
        if self.0.len() > 12 {
            self.0.remove(0);
        }
    }
    /// Pixels a second.
    fn speed(&self) -> f32 {
        let Some(last) = self.0.last() else { return 0.0 };
        let first = self.0.iter().find(|s| last.0 - s.0 <= 0.09).unwrap_or(last);
        if last.0 > first.0 {
            (last.1 - first.1) / (last.0 - first.0) as f32
        } else {
            0.0
        }
    }
}

struct Held {
    key: String,
    /// Where the pointer took it.
    pointer: f32,
    /// The card's place when it was picked up, and the order a drop here would make.
    left: f32,
    order: Vec<String>,
    moved: bool,
}
struct Drop {
    key: String,
    /// Where it was let go.
    at: f32,
    velocity: f32,
}

/// Home's box and the cards in it: what the tray needs to know to say where a widget will land.
#[derive(Clone)]
pub struct HomeStage {
    /// Give this to the element that holds both the row and the tray.
    pub holder: Handle,
    cards: State<Vec<Handle>>,
}
impl HomeStage {
    #[track_caller]
    pub fn new(cx: &Cx) -> HomeStage {
        HomeStage { holder: cx.handle(), cards: cx.state(Vec::new) }
    }
    /// Where a drop at this x would land among the cards, and where to draw the line that says so.
    fn slot(&self, x: f32) -> Slot {
        let rects: Vec<_> = self.cards.with(|c| c.iter().filter_map(Handle::peek).collect());
        let left = self.holder.peek().map_or(0.0, |b| b.x);
        let index = rects.iter().filter(|r| r.x + r.w / 2.0 < x).count();
        // In the gap before the card the drop lands ahead of, or after the last.
        let edge = match (rects.get(index), rects.last()) {
            (Some(next), _) => next.x - 5.0 - left,
            (None, Some(last)) => last.right() + 5.0 - left,
            _ => 0.0,
        };
        Slot { index, edge }
    }
}
#[derive(Clone, Copy, PartialEq)]
struct Slot {
    index: usize,
    edge: f32,
}

/// What the row shows and what it may do.
pub struct Cards<'a> {
    pub ids: &'a [String],
    pub editing: bool,
    /// Only widgets can be taken off; the built-in cards have their own switches in Settings.
    pub removable: &'a dyn Fn(&str) -> bool,
    pub render: &'a dyn Fn(&Cx, &str) -> Node,
}

/// What the row remembers between one movement and the next.
#[derive(Default)]
struct Memory {
    held: Option<Held>,
    trail: Trail,
    drop: Option<Drop>,
    /// Where each neighbour is already heading: a spring is only started again when that changes.
    aims: HashMap<String, f32>,
    /// Where each card sat after the last change, so the next one can glide from there.
    sat: HashMap<String, f32>,
}

#[derive(Clone)]
struct Card {
    id: String,
    el: Handle,
    x: Mv,
}

/// What the handlers of every card share.
#[derive(Clone)]
struct Row {
    app: App,
    calm: bool,
    ids: Vec<String>,
    cards: Vec<Card>,
    el: Handle,
    mem: State<Memory>,
    lifted: State<Option<String>>,
    dragged: State<bool>,
    reorder: Rc<dyn Fn(Vec<String>)>,
}
impl Row {
    fn card(&self, id: &str) -> Option<&Card> {
        self.cards.iter().find(|c| c.id == id)
    }
    /// Its place on the row, wherever it is drawn.
    fn left(&self, c: &Card) -> Option<f32> {
        Some(c.el.laid()?.x - self.el.laid()?.x)
    }
    fn widths(&self) -> Widths {
        self.cards.iter().map(|c| (c.id.clone(), c.el.laid().map_or(0.0, |r| r.w))).collect()
    }
    fn slide(&self, c: &Card, to: f32, velocity: f32) {
        self.app.fling(&c.x, to, if self.calm { c.x.velocity() } else { velocity }, &lively(self.calm));
    }

    fn pick(&self, id: &str, x: f32) {
        let left = self.card(id).and_then(|c| self.left(c)).unwrap_or(0.0);
        self.mem.quiet(|m| m.held = Some(Held { key: id.into(), pointer: x, left, order: self.ids.clone(), moved: false }));
    }

    fn track(&self, x: f32) {
        let now = self.app.seconds();
        let took = self.mem.quiet(|m| {
            let h = m.held.as_mut()?;
            if !h.moved && (x - h.pointer).abs() < CARD_SLOP {
                return None;
            }
            m.trail.add(now, x);
            let began = !std::mem::replace(&mut h.moved, true);
            if began {
                m.aims.clear();
            }
            Some((h.key.clone(), h.left, x - h.pointer, began))
        });
        let Some((key, left, raw, began)) = took else { return };
        if began {
            self.dragged.quiet(|d| *d = true);
            self.lifted.set(Some(key.clone()));
        }
        let widths = self.widths();
        let from = lefts(&self.ids, &widths);
        let of = |map: &HashMap<String, f32>, id: &str| map.get(id).copied().unwrap_or(0.0);
        // The row's ends resist: the card follows less the further past them it is dragged.
        let end = self.ids.last().map_or(0.0, |id| of(&from, id) + of(&widths, id));
        let reach = (end - of(&widths, &key)).max(0.0);
        let free = left + raw;
        let at = if free < 0.0 {
            -rubberband(-free)
        } else if free > reach {
            reach + rubberband(free - reach)
        } else {
            free
        };
        if let Some(c) = self.card(&key) {
            c.x.set(at - left);
        }
        let order = order_for(&self.ids, &key, at, &widths);
        let to = lefts(&order, &widths);
        for c in self.cards.iter().filter(|c| c.id != key) {
            let aim = of(&to, &c.id) - of(&from, &c.id);
            if self.mem.quiet(|m| m.aims.insert(c.id.clone(), aim)) != Some(aim) {
                self.slide(c, aim, 0.0);
            }
        }
        self.mem.quiet(|m| {
            if let Some(h) = &mut m.held {
                h.order = order;
            }
        });
    }

    fn let_go(&self) {
        let Some(h) = self.mem.quiet(|m| m.held.take()).filter(|h| h.moved) else { return };
        self.lifted.set(None);
        // The click that follows a drag is swallowed; forget the drag once it has passed.
        let dragged = self.dragged.clone();
        self.app.after(0.0, move || dragged.quiet(|d| *d = false));
        let velocity = self.mem.quiet(|m| std::mem::take(&mut m.trail)).speed();
        // A flick carries on: land where the card would have come to rest, not where it was let go.
        let at = h.left + self.card(&h.key).map_or(0.0, |c| c.x.get());
        let order = if velocity.abs() > 300.0 { order_for(&self.ids, &h.key, at + project(velocity), &self.widths()) } else { h.order };
        if order == self.ids {
            for c in &self.cards {
                self.mem.quiet(|m| m.aims.insert(c.id.clone(), 0.0));
                self.slide(c, 0.0, if c.id == h.key { velocity } else { 0.0 });
            }
            return;
        }
        self.mem.quiet(|m| {
            m.aims.clear();
            m.drop = Some(Drop { key: h.key, at, velocity });
        });
        (self.reorder)(order);
    }

    /// After a drop that changed the order, every card's place is where it was drawn: the offsets
    /// go, and the dropped card glides from where it was let go. After any other change of order
    /// or membership (a card added or taken off, the arrow keys) every card glides from where it
    /// sat to where it now is, instead of jumping.
    fn settle(&self) {
        let drop = self.mem.quiet(|m| m.drop.take());
        for c in &self.cards {
            let Some(now) = self.left(c) else { continue };
            match &drop {
                Some(d) if d.key == c.id => {
                    c.x.set(d.at - now);
                    self.slide(c, 0.0, d.velocity);
                }
                Some(_) => c.x.set(0.0),
                None => {
                    let was = self.mem.with(|m| m.sat.get(&c.id).copied());
                    if let Some(was) = was.filter(|was| (was - now).abs() >= 1.0) {
                        c.x.set(was - now);
                        self.slide(c, 0.0, 0.0);
                    }
                }
            }
        }
    }
}

/// The Home cards. Take one by the grip at its top and drag it sideways: the others slide aside to
/// show where it will land, and it settles there when you let go. The grip takes the arrow keys too,
/// for anyone who can't drag. While editing, the cards also jiggle and show a minus.
pub fn card_row(cx: &Cx, stage: &HomeStage, what: Cards, on_reorder: impl Fn(Vec<String>) + 'static, on_remove: impl Fn(&str) + Clone + 'static) -> Node {
    let cx = &cx.scope("CardRow");
    let calm = cx.calm();
    let Cards { ids, editing, removable, render } = what;
    let scopes: Vec<Cx> = ids.iter().map(|id| cx.scope(id.as_str())).collect();
    let cards: Vec<Card> = ids.iter().zip(&scopes).map(|(id, cx)| Card { id: id.clone(), el: cx.handle(), x: cx.motion(0.0) }).collect();
    stage.cards.quiet(|c| *c = cards.iter().map(|c| c.el.clone()).collect());
    let row = Row { app: cx.app(), calm, ids: ids.to_vec(), cards, el: cx.handle(), mem: cx.state(Memory::default), lifted: cx.state(|| None), dragged: cx.state(|| false), reorder: Rc::new(on_reorder) };
    cx.effect(ids.to_vec(), {
        let row = row.clone();
        move || row.settle()
    });
    // After every build, where each card sits: the starting point of the next glide.
    let build = cx.state(|| 0u64).quiet(|n| {
        *n += 1;
        *n
    });
    cx.effect(build, {
        let row = row.clone();
        move || {
            let sat: Vec<_> = row.cards.iter().filter_map(|c| Some((c.id.clone(), row.left(c)?))).collect();
            row.mem.quiet(|m| m.sat.extend(sat));
        }
    });
    let lifted = row.lifted.get();
    // Cards there from the start do not animate in; later ones do.
    let later = build > 1;

    div("relative flex items-start").css(format!("gap:{GAP}px")).handle(&row.el).children(row.cards.iter().zip(&scopes).enumerate().map(|(i, (c, cx))| {
        let id = &c.id;
        let dragging = lifted.as_ref() == Some(id);
        let turn = if editing && !calm && !dragging { pose().rotate([0.0, if i % 2 == 1 { -0.5 } else { 0.5 }, 0.0]) } else { pose().rotate(0) };
        // Each card jiggles on its own beat, so the row does not move as one.
        let beat = if editing { tween(0.28).ease(EASE_IN_OUT).forever().delay((i % 3) as f32 * 0.06) } else { tween(0.15) };
        let (took, went, dropped, nudged, swallowed) = ((row.clone(), id.clone()), row.clone(), row.clone(), (row.clone(), id.clone()), row.dragged.clone());
        let grip = button("group/grip absolute left-1/2 top-0 z-20 grid h-[14px] w-[56px] -translate-x-1/2 cursor-grab touch-none place-items-center outline-none active:cursor-grabbing")
            .label(format!("Move {}. Press the left or right arrow key.", widget_label(id)))
            .title("Drag to rearrange")
            .focusable(row.ids.len() > 1)
            .on_down(move |ev| {
                if ev.button == Button::Left {
                    ev.capture();
                    took.0.pick(&took.1, ev.x);
                }
            })
            .on_move(move |ev| went.track(ev.x))
            .on_up(move |_| dropped.let_go())
            .on_key(move |ev| {
                let to = match ev.key.as_str() {
                    "ArrowLeft" => i.saturating_sub(1),
                    "ArrowRight" => i + 1,
                    _ => return,
                };
                ev.prevent();
                let next = moved(&nudged.0.ids, &nudged.1, to);
                if next != nudged.0.ids {
                    (nudged.0.reorder)(next);
                }
            })
            .child(span("h-[4px] w-[26px] rounded-full bg-white/25 transition-[background-color,width] duration-150 group-hover/card:bg-white/40 group-hover/grip:w-[32px] group-hover/grip:bg-white/75 group-focus-visible/grip:bg-white"));
        let minus = (editing && removable(id)).then(|| {
            let (remove, id) = (on_remove.clone(), id.clone());
            button("absolute -left-1.5 -top-1.5 z-30 grid h-5 w-5 place-items-center rounded-full bg-[#3a3a3c] text-white shadow-[0_1px_4px_rgba(0,0,0,0.5)] transition-transform hover:scale-110 active:scale-90")
                .label(format!("Remove {} from Home", widget_label(&id)))
                .on_down(|ev| ev.stop())
                .on_click(move |_| remove(&id))
                .child(icon_stroke("Minus", 12.0, 3.0))
        });
        let card = div("group/card relative shrink-0 touch-none will-change-transform")
            .class(if dragging { "cursor-grabbing" } else { "" })
            .key(id)
            .handle(&c.el)
            .css(format!(
                "z-index:{};border-radius:22px;box-shadow:{};transition-property:box-shadow;transition-duration:250ms",
                if dragging { 20 } else { 0 },
                if dragging { "0 18px 40px rgba(0,0,0,0.5)" } else { "0 0 0 rgba(0,0,0,0)" }
            ))
            .bind(Prop::X, &c.x)
            // A card that was dragged does not also count as clicked.
            .on_click_capture(move |ev| {
                if swallowed.get() {
                    ev.stop();
                    ev.prevent();
                }
            })
            .animate(turn.opacity(1).scale(if dragging { 1.05 } else { 1.0 }))
            .transition(lively(calm).on(Prop::Rotate, beat))
            .child(div(if editing { "pointer-events-none" } else { "" }).child(render(cx, id)))
            .child(grip)
            .child(minus);
        // Joins the way a card does on a home screen: from a little smaller, settling into its place.
        if later && !calm { card.initial(pose().opacity(0).scale(0.88)) } else { card.no_initial() }
    }))
}

/// The tray of widgets below the cards. Press one and drag it up: a ghost follows the pointer, a
/// line shows the gap it will take, and it settles there on release. A plain tap adds it at the end,
/// for anyone who can't or won't drag.
///
/// `full` says whether Home has no room for a widget (a bar fits beside another bar). `on_add` hears
/// which one and its place, which may be past the end.
pub fn home_dock(cx: &Cx, stage: &HomeStage, options: &[String], full: impl Fn(&str) -> bool, on_add: impl Fn(&str, usize) + Clone + 'static) -> Node {
    struct Start {
        x: f32,
        y: f32,
        moved: bool,
    }
    let cx = &cx.scope("HomeDock");
    let calm = cx.calm();
    let (x, y) = (cx.motion(0.0), cx.motion(0.0));
    let (dragging, slot, start) = (cx.state(|| None::<String>), cx.state(|| None::<Slot>), cx.state(|| None::<Start>));
    let over = {
        let stage = stage.clone();
        move |y: f32| stage.holder.peek().is_some_and(|b| y < b.y + TILE + 8.0)
    };

    let chip = |id: &String| {
        let full = full(id);
        let name = widget_label(id);
        let took = start.clone();
        let track = {
            let (stage, start, dragging, slot, id, x, y, over) = (stage.clone(), start.clone(), dragging.clone(), slot.clone(), id.clone(), x.clone(), y.clone(), over.clone());
            move |ev: &mut Ev| {
                let Some(b) = stage.holder.peek() else { return };
                let began = start.quiet(|s| {
                    let s = s.as_mut()?;
                    if !s.moved && (ev.x - s.x).hypot(ev.y - s.y) < CHIP_SLOP {
                        return None;
                    }
                    Some(!std::mem::replace(&mut s.moved, true))
                });
                let Some(began) = began else { return };
                x.set(ev.x - b.x);
                y.set(ev.y - b.y);
                if began {
                    dragging.set(Some(id.clone()));
                }
                slot.set((!full && over(ev.y)).then(|| stage.slot(ev.x)));
            }
        };
        let release = {
            let (stage, start, dragging, slot, id, add, over) = (stage.clone(), start.clone(), dragging.clone(), slot.clone(), id.clone(), on_add.clone(), over.clone());
            move |ev: &mut Ev| {
                let Some(s) = start.quiet(Option::take) else { return };
                dragging.set(None);
                slot.set(None);
                if full {
                    return;
                }
                if !s.moved {
                    add(&id, usize::MAX);
                } else if over(ev.y) {
                    add(&id, stage.slot(ev.x).index);
                }
            }
        };
        let (add, key) = (on_add.clone(), id.clone());
        let held = dragging.with(|d| d.as_ref() == Some(id));
        let c = div("shrink-0 touch-none select-none whitespace-nowrap rounded-full bg-[#2c2c2e] px-3 py-1.5 text-[12px] font-medium text-white/90 transition-colors duration-150")
            .class(if full { "cursor-not-allowed" } else { "cursor-grab hover:bg-[#3a3a3c]" })
            .key(id)
            .layout_position()
            .animate(
                pose()
                    .opacity(if held {
                        0.3
                    } else if full {
                        0.4
                    } else {
                        1.0
                    })
                    .scale(1),
            )
            .exit(pose().opacity(0).scale(0.85))
            .transition(lively(calm))
            .focusable(true)
            .title(if full { "Home holds four cards. Remove one first".to_string() } else { format!("Drag {name} onto Home, or press Enter") })
            .on_key(move |ev| {
                if !full && (ev.is("Enter") || ev.is(" ")) {
                    ev.prevent();
                    add(&key, usize::MAX);
                }
            })
            .on_down(move |ev| {
                if ev.button == Button::Left {
                    ev.capture();
                    took.quiet(|s| *s = Some(Start { x: ev.x, y: ev.y, moved: false }));
                }
            })
            .on_move(track)
            .on_up(release)
            .child(name);
        let c = if full { c } else { c.while_tap(pose().scale(0.95)) };
        if calm {
            c.no_initial()
        } else {
            c.initial(pose().opacity(0).scale(0.85))
        }
    };

    let tray = div("absolute inset-x-0 flex items-center gap-2 overflow-x-auto [scrollbar-width:none]")
        .css(format!("top:{}px;height:{}px", TILE + 10.0, DOCK_HEIGHT - 10.0))
        .label("Widgets you can add to Home")
        .animate(pose().opacity(1).y(0))
        .transition(lively(calm))
        .child(options.is_empty().then(|| span("px-1 text-[12px] text-white/50").child("Every widget is on Home.")))
        .child(presence(Leave::Pop).skip_first().children(options.iter().map(chip)));
    let tray = if calm { tray.no_initial() } else { tray.initial(pose().opacity(0).y(10)) };

    group()
        .child(tray)
        // The line that says where it will land.
        .child(presence(Leave::Sync).child(slot.get().map(|s| {
            div("pointer-events-none absolute left-0 top-1 w-[3px] rounded-full bg-white")
                .key("slot")
                .css(format!("height:{}px", TILE - 8.0))
                .initial(pose().opacity(0).scale_y(0.6).x(s.edge))
                .animate(pose().opacity(1).scale_y(1).x(s.edge))
                .exit(pose().opacity(0))
                .transition(lively(calm))
        })))
        // The drag image: translucent, so the cards show through.
        .child(presence(Leave::Sync).child(dragging.get().map(|id| {
            div("pointer-events-none absolute left-0 top-0 z-50").key("ghost").bind(Prop::X, &x).bind(Prop::Y, &y).child(
                div("-translate-x-1/2 -translate-y-1/2 whitespace-nowrap rounded-[18px] bg-white/20 px-5 py-4 text-[13px] font-semibold text-white shadow-[0_18px_40px_rgba(0,0,0,0.5)] backdrop-blur-md")
                    .initial(pose().scale(0.85).opacity(0))
                    .animate(pose().scale(1.06).opacity(1))
                    .exit(pose().scale(0.9).opacity(0))
                    .transition(lively(calm))
                    .child(widget_label(&id)),
            )
        })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use blobi_ui::geom::{pt, Point};
    use blobi_ui::gfx::Gfx;
    use serde_json::Value;
    use std::cell::RefCell;

    struct Nobody;
    impl Bridge for Nobody {
        fn invoke(&self, _: &str, _: Vec<Value>, _: u64) {}
        fn send(&self, _: &str, _: Value) {}
    }

    /// Three cards of 100, 200 and 100 pixels over the tray; what was asked of them is written down.
    fn stage() -> (Page, Rc<RefCell<Vec<String>>>) {
        let told = Rc::new(RefCell::new(Vec::new()));
        let said = told.clone();
        let mut p = Page::new(Gfx::new().unwrap(), Rc::new(Nobody), Rc::new(SystemClock), move |cx| {
            let holder = HomeStage::new(cx);
            let order = cx.state(|| ids("a b c"));
            let shown = order.get();
            let (moves, taps, removes, adds) = (said.clone(), said.clone(), said.clone(), said.clone());
            let what = Cards {
                ids: &shown,
                editing: false,
                removable: &|_| false,
                render: &|_, id| {
                    let (taps, name) = (taps.clone(), id.to_string());
                    div("").css(format!("width:{}px;height:{TILE}px", widths()[id])).on_click(move |_| taps.borrow_mut().push(format!("tap {name}")))
                },
            };
            let row = card_row(
                cx,
                &holder,
                what,
                move |to| {
                    moves.borrow_mut().push(to.join(" "));
                    order.set(to);
                },
                move |id| removes.borrow_mut().push(format!("remove {id}")),
            );
            let tray = home_dock(cx, &holder, &ids("clock notes"), |id| id == "notes", move |id, at| adds.borrow_mut().push(if at > 99 { format!("{id} last") } else { format!("{id} {at}") }));
            div("relative flex h-full items-start").css("width:420px;height:210px").handle(&holder.holder).child(row).child(tray)
        });
        p.resize(420.0, 210.0);
        p.step(0.0);
        p.step(2.0);
        (p, told)
    }
    /// Pressed at one point, taken to another in steps, and held there long enough not to be a flick.
    fn drag(p: &mut Page, from: Point, to: Point, mut now: f64) {
        p.pointer(Some(from), Mods::default());
        p.down(from, Button::Left, Mods::default());
        for i in 1..=10 {
            let part = i as f32 / 10.0;
            now += 0.016;
            p.pointer(Some(pt(from.x + (to.x - from.x) * part, from.y + (to.y - from.y) * part)), Mods::default());
            p.step(now);
        }
        for _ in 0..2 {
            now += 0.2;
            p.pointer(Some(to), Mods::default());
            p.step(now);
        }
        p.up(to, Button::Left, Mods::default());
        p.step(now + 0.01);
        p.step(now + 2.0);
    }
    fn left(p: &Page, id: &str) -> f32 {
        p.find(&format!("Move {id}. Press the left or right arrow key.")).map_or(-1.0, |r| r.x + r.w / 2.0)
    }

    #[test]
    fn a_card_is_dragged_by_its_grip_and_settles() {
        let (mut p, told) = stage();
        assert_eq!([left(&p, "a"), left(&p, "b"), left(&p, "c")], [50.0, 210.0, 370.0]);
        // a's right edge goes 90 pixels on, a third into b.
        drag(&mut p, pt(50.0, 5.0), pt(140.0, 5.0), 3.0);
        assert_eq!(*told.borrow(), ["b a c"]);
        assert_eq!([left(&p, "b"), left(&p, "a"), left(&p, "c")], [100.0, 260.0, 370.0]);
        // Too short a way changes nothing, and it goes back.
        drag(&mut p, pt(260.0, 5.0), pt(270.0, 5.0), 7.0);
        assert_eq!((told.borrow().len(), left(&p, "a")), (1, 260.0));
        // A tap on the card itself is still a tap.
        p.down(pt(20.0, 80.0), Button::Left, Mods::default());
        p.up(pt(20.0, 80.0), Button::Left, Mods::default());
        assert_eq!(told.borrow().last().unwrap(), "tap b");
    }

    #[test]
    fn a_flick_carries_a_card_further() {
        let (mut p, told) = stage();
        p.pointer(Some(pt(50.0, 5.0)), Mods::default());
        p.down(pt(50.0, 5.0), Button::Left, Mods::default());
        for (i, x) in [60.0, 75.0, 95.0].into_iter().enumerate() {
            p.step(3.0 + 0.016 * i as f64);
            p.pointer(Some(pt(x, 5.0)), Mods::default());
        }
        p.up(pt(95.0, 5.0), Button::Left, Mods::default());
        p.step(3.1);
        assert_eq!(*told.borrow(), ["b a c"]);
    }

    #[test]
    fn the_tray_gives_a_widget_a_place() {
        let (mut p, told) = stage();
        let at = |p: &Page, id: &str| p.lines().into_iter().find(|l| l.0 == id).unwrap().1.center();
        let (clock, notes) = (at(&p, "Clock"), at(&p, "Notes"));
        // Over b's left half: before it.
        drag(&mut p, clock, pt(150.0, 60.0), 3.0);
        // Let go below the cards: nothing.
        drag(&mut p, clock, pt(150.0, 200.0), 7.0);
        assert_eq!(*told.borrow(), ["clock 1"]);
        for c in [clock, notes] {
            p.down(c, Button::Left, Mods::default());
            p.up(c, Button::Left, Mods::default());
        }
        // There is no room for the other one.
        assert_eq!(*told.borrow(), ["clock 1", "clock last"]);
        drag(&mut p, notes, pt(150.0, 60.0), 11.0);
        assert_eq!(told.borrow().len(), 2);
    }

    fn ids(s: &str) -> Vec<String> {
        s.split(' ').map(String::from).collect()
    }
    fn widths() -> Widths {
        [("a", 100.0), ("b", 200.0), ("c", 100.0)].into_iter().map(|(k, w)| (k.to_string(), w)).collect()
    }

    #[test]
    fn cards_sit_side_by_side() {
        let l = lefts(&ids("a b c"), &widths());
        assert_eq!((l["a"], l["b"], l["c"]), (0.0, 110.0, 320.0));
    }

    #[test]
    fn a_neighbour_gives_way_once_a_third_is_covered() {
        let order = |key, left| order_for(&ids("a b c"), key, left, &widths()).join(" ");
        // b begins at 110 and is 200 wide: a third of it is covered when a's right edge passes 176.
        assert_eq!(order("a", 75.0), "a b c");
        assert_eq!(order("a", 77.0), "b a c");
        assert_eq!(order("a", 400.0), "b c a");
        // Going back, b stays ahead of c until c's left edge is within b's first two thirds.
        assert_eq!(order("c", 245.0), "a b c");
        assert_eq!(order("c", 243.0), "a c b");
        assert_eq!(order("c", -10.0), "c a b");
    }

    #[test]
    fn arrows_stop_at_the_ends() {
        assert_eq!(moved(&ids("a b c"), "a", 0), ids("a b c"));
        assert_eq!(moved(&ids("a b c"), "a", 1), ids("b a c"));
        assert_eq!(moved(&ids("a b c"), "c", 3), ids("a b c"));
    }

    #[test]
    fn the_ends_of_the_row_resist() {
        assert_eq!(rubberband(0.0), 0.0);
        assert!((rubberband(60.0) - 25.882).abs() < 0.01);
        assert!(rubberband(1.0e6) < 120.0);
        assert!((project(500.0) - 49.5).abs() < 0.01);
    }

    #[test]
    fn speed_is_that_of_the_last_moments() {
        let mut t = Trail::default();
        assert_eq!(t.speed(), 0.0);
        t.add(0.0, 0.0);
        assert_eq!(t.speed(), 0.0);
        t.add(1.0, 0.0);
        t.add(1.05, 50.0);
        assert!((t.speed() - 1000.0).abs() < 1.0);
    }
}
