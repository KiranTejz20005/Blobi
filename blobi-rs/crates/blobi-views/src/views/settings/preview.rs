//! Home in miniature, and the chosen companion, above their settings (`SettingsPreview.tsx`).
use super::controls::glide;
use super::Ctx;
use crate::data::settings::{Settings, PALS};
use crate::kit::picture;
use crate::kit::widgets::{def, native_size};
use crate::views::companion::{companion as figure, PalState};
use blobi_ui::ui::*;
use std::rc::Rc;

/// A card on Home. `w` is its width in half-units: a small widget is 2, a bar 4.
#[derive(Clone, Debug, PartialEq)]
struct Piece {
    key: String,
    label: String,
    w: u32,
    tint: &'static str,
    icon: &'static str,
}

/// Home orders AI cards by tool ("ai:Claude"); here they are one piece.
fn place(saved: &[String], key: &str) -> usize {
    saved.iter().position(|k| k == key || key == "ai" && k.starts_with("ai:")).unwrap_or(usize::MAX)
}
/// The cards Home would show for these settings, in the order the notch shows them.
fn pieces(s: &Settings) -> Vec<Piece> {
    let piece = |on: bool, key: &str, label: &str, w, tint, icon| on.then(|| Piece { key: key.into(), label: label.into(), w, tint, icon });
    let mut list: Vec<Piece> = [
        piece(s.show_avatar, "companion", "Companion", 3, "--color-ios-green", "Bot"),
        piece(s.show_music, "media", "Now playing", 4, "--color-ios-pink", "Music"),
        piece(s.show_tasks && !s.show_focus, "tasks", "Tasks", 2, "--color-ios-blue", "ListTodo"),
        piece(s.show_stack, "stack", "Stack", 2, "--color-ios-indigo", "Layers"),
    ]
    .into_iter()
    .chain(s.home_widgets.iter().map(|id| piece(true, id, def(id)?.label, native_size(id).dims().0, "--color-ios-orange", "Shapes")))
    .chain([piece(s.show_status, "status", "Status", 2, "--color-ios-red", "Activity"), piece(s.show_ai_usage, "ai", "AI usage", 2, "--color-ios-purple", "Sparkles")])
    .flatten()
    .collect();
    let saved = s.card_order.as_deref().unwrap_or_default();
    list.sort_by_key(|p| place(saved, &p.key));
    list
}
/// What to save when the pieces stand in this order. Cards that are off keep their place at the end.
fn order_to_save(keys: &[String], saved: &[String], ai_tools: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for k in keys {
        if k == "ai" {
            out.extend(ai_tools.iter().map(|t| format!("ai:{t}")));
        } else {
            out.push(k.clone());
        }
    }
    for k in saved {
        if k != "ai" && !out.contains(k) {
            out.push(k.clone());
        }
    }
    out
}

/// A piece being dragged.
#[derive(Clone)]
struct Held {
    key: String,
    order: Vec<String>,
    /// Where on the piece it is held, and where the pointer was last.
    grip: f32,
    last: f32,
    /// It has moved far enough to be a drag and not a press.
    moving: bool,
}
const GAP: f32 = 8.0;
/// Where each piece starts, from their widths in this order.
fn starts(widths: &[f32]) -> Vec<f32> {
    widths.iter().scan(0.0, |x, w| Some(std::mem::replace(x, *x + w + GAP))).collect()
}
/// Which neighbour a piece trades places with once its leading edge is past the middle of it.
fn trades_with(widths: &[f32], i: usize, x: f32, forward: bool) -> Option<usize> {
    let at = starts(widths);
    let middle = |n: usize| at[n] + widths[n] / 2.0;
    if forward {
        (i + 1 < widths.len() && x + widths[i] > middle(i + 1)).then_some(i + 1)
    } else {
        (i > 0 && x < middle(i - 1)).then(|| i - 1)
    }
}

/// Every card the settings turn on, in the order the notch shows them. Drag one, or focus it and
/// press the arrow keys, to move it; the order is saved once, on letting go.
pub fn home(cx: &Cx, c: &Ctx) -> Node {
    let cx = &cx.scope("HomePreview");
    let calm = cx.calm();
    let cards = pieces(&c.s);
    let keys: Vec<String> = cards.iter().map(|p| p.key.clone()).collect();
    let (held, strip) = (cx.state(|| None::<Held>), cx.handle());
    let order = held.with(|h| h.as_ref().map(|h| h.order.clone())).unwrap_or_else(|| keys.clone());
    let save: Rc<dyn Fn(&[String])> = Rc::new({
        let (chosen, tools) = (c.chosen.clone(), c.ai_tools.clone());
        move |keys| chosen.change(|s| s.card_order = Some(order_to_save(keys, s.card_order.as_deref().unwrap_or_default(), &tools)))
    });
    let boxes: Rc<Vec<(String, Handle)>> = Rc::new(keys.iter().map(|k| (k.clone(), cx.scope(format!("tile {k}")).handle())).collect());
    let tile = |key: &String| {
        let cx = &cx.scope(format!("tile {key}"));
        let (p, x) = (cards.iter().find(|p| p.key == *key)?, cx.motion(0.0));
        let dragged = held.with(|h| h.as_ref().is_some_and(|h| h.key == *key && h.moving));
        let n = div("squircle flex h-[72px] min-w-[68px] cursor-grab flex-col items-center justify-center gap-1.5 rounded-[14px] bg-[#1c1c1e] px-2 outline-none shadow-[inset_0_0_0_1px_rgba(255,255,255,0.06)] transition-colors hover:bg-[#232326] focus-visible:shadow-[inset_0_0_0_2px_var(--color-ios-blue)]")
            .key(key)
            .handle(&boxes.iter().find(|b| b.0 == *key)?.1)
            .css(format!("flex:{} 1 0", p.w))
            .label(format!("{}. Drag, or press the left or right arrow, to move it.", p.label))
            .focusable(true);
        // One that is held, or on its way home after that, moves by itself; the others glide aside.
        let n = if dragged || x.get() != 0.0 { n.bind(Prop::X, &x).css("position:relative;z-index:1") } else { n.layout_position() };
        let n = if dragged { n.css("z-index:20;cursor:grabbing;box-shadow:0 14px 30px rgba(0,0,0,0.55)") } else { n };
        let n = if calm { n.no_initial() } else { n.initial(pose().opacity(0).scale(0.8)) };
        Some(
            n.on_down({
                let (held, order, key) = (held.clone(), order.clone(), key.clone());
                move |ev| {
                    if ev.button == Button::Left {
                        ev.capture();
                        held.put(Some(Held { key: key.clone(), order: order.clone(), grip: ev.x - ev.rect.x, last: ev.x, moving: false }));
                    }
                }
            })
            .on_move({
                let (held, x, strip, boxes) = (held.clone(), x.clone(), strip.clone(), boxes.clone());
                move |ev| {
                    let Some(mut h) = held.get() else { return };
                    if ev.x == h.last || !h.moving && (ev.x - h.last).abs() < 3.0 {
                        return;
                    }
                    let forward = ev.x > h.last;
                    (h.moving, h.last) = (true, ev.x);
                    let at = ev.x - h.grip - strip.peek().map_or(0.0, |r| r.x);
                    let widths = |order: &[String]| -> Vec<f32> { order.iter().map(|k| boxes.iter().find(|b| b.0 == *k).map_or(0.0, |b| b.1.size().0)).collect() };
                    let Some(mut i) = h.order.iter().position(|k| *k == h.key) else { return };
                    if let Some(to) = trades_with(&widths(&h.order), i, at, forward) {
                        h.order.swap(i, to);
                        i = to;
                    }
                    x.set(at - starts(&widths(&h.order))[i]);
                    held.put(Some(h));
                }
            })
            .on_up({
                let (held, keys, save, app) = (held.clone(), keys.clone(), save.clone(), cx.app());
                move |_| {
                    let Some(h) = held.get() else { return };
                    if h.moving {
                        app.glide(&x, 0.0, &spring(200.0, 40.0));
                    }
                    if h.order != keys {
                        save(&h.order);
                    }
                    held.put(None);
                }
            })
            .on_key({
                let (keys, key, save) = (keys.clone(), key.clone(), save.clone());
                move |ev| {
                    let back = ev.is("ArrowLeft");
                    if !back && !ev.is("ArrowRight") {
                        return;
                    }
                    ev.prevent();
                    let Some(i) = keys.iter().position(|k| *k == key) else { return };
                    let to = if back { i.saturating_sub(1) } else { (i + 1).min(keys.len() - 1) };
                    if to != i {
                        let mut next = keys.clone();
                        next.swap(i, to);
                        save(&next);
                    }
                }
            })
            .animate(pose().opacity(1).scale(if dragged { 1.06 } else { 1.0 }))
            .exit(pose().opacity(0).scale(0.8))
            .transition(if calm { spring(1000.0, 50.0) } else { glide() })
            .child(span("grid h-[28px] w-[28px] place-items-center rounded-[9px]").css(format!("background:color-mix(in srgb, var({0}) 22%, transparent);color:var({0})", p.tint)).child(icon_stroke(p.icon, 15.0, 2.2)))
            .child(span("w-full truncate text-center text-[10.5px] font-medium leading-none text-white/80").child(&p.label)),
        )
    };
    let n = cards.len();
    div("mb-4")
        .child(div("squircle rounded-[20px] bg-black p-2.5 shadow-[inset_0_0_0_1px_rgba(255,255,255,0.08),0_10px_30px_-12px_rgba(0,0,0,0.9)]").child(if n == 0 {
            div("grid h-[72px] place-items-center text-[12px] text-white/50").child("Nothing on Home. Switch a card on below.")
        } else {
            div("flex gap-2").label("Cards on Home, in order").handle(&strip).child(presence(Leave::Sync).skip_first().children(order.iter().filter_map(tile)))
        }))
        .child(p("mt-1.5 px-1 text-[11.5px] text-white/50").child((n > 1).then_some("Drag to rearrange. ")).child(n.to_string()).child(" ").child(if n == 1 { "card" } else { "cards" }).child(" on Home."))
}

/// The chosen companion, large, and still poke-able: pick one below and it moves in.
pub fn companion(cx: &Cx, c: &Ctx) -> Node {
    let cx = &cx.scope("CompanionHero");
    let avatar = &*c.s.avatar;
    let pal = PALS.iter().find(|p| p.0 == avatar);
    let name = pal.map_or(if avatar == "photo" { "Your photo" } else { avatar }, |p| p.1);
    let who = if avatar == "photo" {
        let own = c.photo.get().and_then(|p| picture(cx, &p));
        own.map_or(nothing(), |p| img(Some(p), "h-[68px] w-[68px] rounded-full object-cover"))
    } else {
        figure(&cx.scope(avatar), avatar, 78.0, PalState::Default, true, false)
    };
    div("squircle relative mb-3 flex items-center gap-4 overflow-hidden rounded-[18px] bg-black px-5 py-3.5 shadow-[inset_0_0_0_1px_rgba(255,255,255,0.08)]")
        .child(
            div("grid h-[84px] w-[84px] shrink-0 place-items-center").child(
                presence(Leave::Wait)
                    .skip_first()
                    .child(div("").key(avatar).initial(pose().opacity(0).scale(0.5).y(10)).animate(pose().opacity(1).scale(1).y(0)).exit(pose().opacity(0).scale(0.6)).transition(glide()).child(who)),
            ),
        )
        .child(div("min-w-0").child(div("text-[17px] font-semibold capitalize leading-tight text-white").child(name)).child(div("mt-1 text-[11.5px] leading-snug text-white/55").child(if pal.is_some() {
            "Poke it. Poke it a few times."
        } else {
            "Your companion."
        })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(keys: &[&str]) -> Vec<String> {
        keys.iter().map(|k| k.to_string()).collect()
    }

    #[test]
    fn pieces_stand_in_the_saved_order_then_their_own() {
        let mut s = Settings { home_widgets: v(&["clock", "gone"]), ..Default::default() };
        let keys = |s: &Settings| pieces(s).into_iter().map(|p| p.key).collect::<Vec<_>>();
        assert_eq!(keys(&s), ["companion", "media", "tasks", "clock", "ai"]);
        s.card_order = Some(v(&["ai:Claude", "clock"]));
        assert_eq!(keys(&s), ["ai", "clock", "companion", "media", "tasks"]);
    }

    #[test]
    fn the_saved_order_names_each_ai_tool_and_keeps_the_rest() {
        let saved = order_to_save(&v(&["tasks", "ai", "media"]), &v(&["ai", "media", "stack"]), &v(&["Claude", "Codex"]));
        assert_eq!(saved, ["tasks", "ai:Claude", "ai:Codex", "media", "stack"]);
    }

    #[test]
    fn a_piece_trades_places_past_the_middle() {
        let w = [100.0, 60.0, 80.0];
        assert_eq!(starts(&w), [0.0, 108.0, 176.0]);
        assert_eq!((trades_with(&w, 0, 37.0, true), trades_with(&w, 0, 39.0, true)), (None, Some(1)));
        assert_eq!((trades_with(&w, 1, 49.0, false), trades_with(&w, 1, 51.0, false), trades_with(&w, 0, -9.0, false)), (Some(0), None, None));
    }
}
