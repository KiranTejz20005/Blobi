//! The apps you live in, beside the notch or under it (`AppsRow.tsx`).
use crate::data::system::{all_apps, app_info, launch_app, top_apps, TopApp};
use crate::kit::picture;
use crate::kit::Side;
use blobi_ui::geom::{pt, Rect};
use blobi_ui::ui::*;
use std::rc::Rc;

/// The row's height; the desk sizes itself around it.
pub const APPS_ROW: f32 = 36.0;
/// How many apps are in view at once; the rest are a scroll away. Beside the notch the bar is a
/// column hanging from the screen's edge, so it shows fewer.
const VISIBLE: usize = 4;
const VISIBLE_SIDE: usize = 2;
/// One app's button, the gap between two, and the room kept round the edge for the favourites'
/// remove badge.
const SLOT: f32 = 34.0;
const GAP: f32 = 14.0;
const EDGE: f32 = 6.0;

fn lively() -> Trans {
    spring(420.0, 26.0)
}

/// Where an app's name shows, relative to its button: away from the notch.
fn label_at(side: Side, r: Rect) -> (&'static str, String) {
    match side {
        Side::Bottom => ("-translate-x-1/2", format!("left:{}px;top:{}px", r.x + r.w / 2.0, r.bottom() + 6.0)),
        Side::Right => ("-translate-y-1/2", format!("left:{}px;top:{}px", r.right() + 10.0, r.y + r.h / 2.0)),
        Side::Left => ("-translate-y-1/2", format!("right:calc(100% - {}px);top:{}px", r.x - 10.0, r.y + r.h / 2.0)),
    }
}
/// Where the picker opens: below a bar under the notch, beside a bar beside it.
fn picker_at(side: Side) -> &'static str {
    match side {
        Side::Bottom => "top:calc(100% + 8px);left:50%;translate:-50% 0",
        Side::Right => "left:calc(100% + 10px);top:0",
        Side::Left => "right:calc(100% + 10px);top:0",
    }
}

fn face(cx: &Cx, app: &TopApp, size: f32) -> Node {
    let box_ = format!("width:{size}px;height:{size}px");
    match app.icon.as_deref().filter(|i| !i.is_empty()) {
        Some(url) => img(picture(cx, url), "object-contain").css(box_),
        None => span("grid place-items-center rounded-[8px] bg-white/10 text-[11px] font-semibold text-white/70").css(box_).child(app.name.chars().next().map(String::from)),
    }
}

/// The installed apps that match, those beginning with the words first; not the ones already on
/// the row, and no more than fit.
fn matches(all: &[TopApp], query: &str, taken: &[String]) -> Vec<TopApp> {
    let q = query.trim().to_lowercase();
    let (first, then): (Vec<_>, Vec<_>) = all.iter().filter(|a| !taken.contains(&a.id) && a.name.to_lowercase().contains(&q)).partition(|a| a.name.to_lowercase().starts_with(&q));
    first.into_iter().chain(then).take(6).cloned().collect()
}

/// Picking a favourite: type a few letters of any installed app, pick it from the matches. Floats
/// beside the row; Escape or a press elsewhere closes it.
fn picker(cx: &Cx, side: Side, taken: &[String], on_pick: Rc<dyn Fn(&str)>, on_close: impl Fn() + Clone + 'static) -> Node {
    let cx = &cx.scope("Picker");
    let all = all_apps(cx);
    let query = cx.state(String::new);
    let found = matches(all.as_deref().unwrap_or_default(), &query.get(), taken);
    let described = app_info(cx, &found.iter().map(|a| a.id.clone()).collect::<Vec<_>>());
    let el = cx.handle();
    cx.on_press({
        let (el, close) = (el.clone(), on_close.clone());
        move |ev| {
            if !el.peek().is_some_and(|b| b.contains(pt(ev.x, ev.y))) {
                close();
            }
        }
    });
    let (typed, pick, first) = (query.clone(), on_pick.clone(), found.first().map(|a| a.id.clone()));
    let note = |words: &'static str| span("px-2 py-2 text-[11px] text-white/50").child(words);
    let list = div("flex flex-col");
    let list = match &all {
        None => list.child(note("Loading apps…")),
        Some(_) if found.is_empty() => list.child(note("No app called that")),
        Some(_) => list.children(found.iter().map(|app| {
            let (pick, id) = (on_pick.clone(), app.id.clone());
            button("flex h-[30px] items-center gap-2.5 rounded-[8px] px-2 text-left transition-colors hover:bg-white/[0.08]")
                .key(&app.id)
                .on_click(move |_| pick(&id))
                .child(match described.iter().find(|d| d.id == app.id) {
                    Some(d) => face(cx, d, 18.0),
                    None => span("h-[18px] w-[18px] rounded-[5px] bg-white/[0.06]"),
                })
                .child(span("min-w-0 truncate text-[12px] text-white/85").child(app.name.clone()))
        })),
    };
    div("absolute z-30 w-[250px] overflow-hidden rounded-[14px] bg-[#1c1c1f] p-1.5 shadow-[0_0_0_1px_rgba(255,255,255,0.1),0_18px_40px_-12px_rgba(0,0,0,0.9)]")
        .css(picker_at(side))
        .key("picker")
        .handle(&el)
        .part(true, true)
        .initial(pose().opacity(0).y(8).scale(0.96))
        .animate(pose().opacity(1).y(0).scale(1))
        .exit(pose().opacity(0).y(6).scale(0.97).with(tween(0.12)))
        .transition(lively())
        .on_click(|ev| ev.stop())
        .child(div("flex items-center gap-2 px-2 pb-1.5 pt-1").child(icon_stroke("Search", 12.0, 2.2).class("shrink-0 text-white/50")).child(
            input(query.get(), "min-w-0 flex-1 bg-transparent text-[12px] text-white outline-none placeholder:text-white/50").autofocus().placeholder("Add an app").on_change(move |s| typed.set(s.to_string())).on_key(
                move |ev| {
                    if ev.is("Escape") {
                        // Closes this, not the notch around it.
                        ev.stop();
                        on_close();
                    } else if let (true, Some(id)) = (ev.is("Enter"), &first) {
                        pick(id);
                    }
                },
            ),
        ))
        .child(list)
}

/// Windows' own "most used" (by time in focus) or the favourites you picked, with a + to add more.
/// Four are in view (two beside the notch); more scroll, sideways under the notch and up and down
/// beside it.
pub fn apps_row(cx: &Cx, most: bool, favorites: &[String], side: Side, on_favorites: impl Fn(Vec<String>) + 'static) -> Node {
    let cx = &cx.scope("AppsRow");
    let on_favorites: Rc<dyn Fn(Vec<String>)> = Rc::new(on_favorites);
    let top = top_apps(cx, most);
    let known = app_info(cx, if most { &[] } else { favorites });
    let picking = cx.state(|| false);
    let hover = cx.state(|| None::<(String, Rect)>);
    let (root, scroller) = (cx.handle(), cx.handle());
    let across = side == Side::Bottom;
    let visible = if across { VISIBLE } else { VISIBLE_SIDE };
    // The chosen order, not the order the lookup came back in.
    let apps: Vec<TopApp> = if most { top.clone().unwrap_or_default() } else { favorites.iter().filter_map(|id| known.iter().find(|a| a.id == *id).cloned()).collect() };
    let viewport = visible as f32 * SLOT + (visible - 1) as f32 * GAP + EDGE * 2.0;

    let app_button = |i: usize, app: &TopApp| {
        let (over, out, at, name) = (hover.clone(), hover.clone(), root.clone(), app.name.clone());
        let (to, id) = (cx.app(), app.id.clone());
        let remove = (!most).then(|| {
            let (all, id, save) = (favorites.to_vec(), app.id.clone(), on_favorites.clone());
            button("absolute -right-1.5 -top-1.5 grid h-[14px] w-[14px] place-items-center rounded-full bg-[#2a2a2e] text-white/80 opacity-0 shadow-[0_0_0_1px_rgba(255,255,255,0.12)] transition-opacity hover:text-white group-hover/app:opacity-100")
                .label(format!("Remove {}", app.name))
                .on_click(move |ev| {
                    ev.stop();
                    save(all.iter().filter(|a| **a != id).cloned().collect());
                })
                .child(icon_stroke("X", 8.0, 3.0))
        });
        div("group/app relative shrink-0")
            .key(&app.id)
            .layout()
            .initial(pose().opacity(0).y(6).scale(0.8))
            .animate(pose().opacity(1).y(0).scale(1))
            .exit(pose().opacity(0).scale(0.6))
            .transition(lively().delay(i as f32 * 0.035))
            .on_enter(move |ev| {
                if let Some(b) = at.peek() {
                    over.set(Some((name.clone(), Rect { x: ev.rect.x - b.x, y: ev.rect.y - b.y, ..ev.rect })));
                }
            })
            .on_leave(move |_| out.set(None))
            .child(
                button("grid h-[34px] w-[34px] place-items-center")
                    .label(format!("Open {}", app.name))
                    .while_hover(pose().y(-2))
                    .while_tap(pose().scale(0.88))
                    .on_click(move |ev| {
                        ev.stop();
                        launch_app(&to, &id);
                    })
                    .child(face(cx, app, 32.0)),
            )
            .child(remove)
    };

    let (dir, limit) = if across { ("right", "max-width") } else { ("bottom", "max-height") };
    let mut css = format!("gap:{GAP}px;padding:{EDGE}px;margin:-{EDGE}px;{limit}:{viewport}px");
    if apps.len() > visible {
        // Fades at the ends once there is more than fits.
        let fade = EDGE + 4.0;
        css += &format!(";mask-image:linear-gradient(to {dir}, transparent, black {fade}px, black calc(100% - {fade}px), transparent)");
    }
    let (moved, wheeled) = (hover.clone(), scroller.clone());
    let list = div("flex shrink-0 items-center [scrollbar-width:none]")
        .class(if across { "overflow-x-auto overflow-y-hidden" } else { "flex-col overflow-y-auto overflow-x-hidden" })
        .css(css)
        .handle(&scroller)
        .on_scroll(move |_| moved.set(None))
        // Under the notch, a vertical wheel scrolls the row sideways.
        .on_wheel(move |ev| {
            if across && ev.dy.abs() > ev.dx.abs() {
                let (x, y) = wheeled.scroll();
                wheeled.scroll_to((x + ev.dy).max(0.0), y, false);
            }
        });
    let list = if most && top.is_none() {
        list.children((0..visible).map(|i| span("h-[32px] w-[32px] shrink-0 rounded-[9px] bg-white/[0.05]").key(i)))
    } else {
        list.child(presence(Leave::Sync).skip_first().children(apps.iter().enumerate().map(|(i, a)| app_button(i, a))))
    };

    let add = (!most).then(|| {
        let on = picking.get();
        let flip = picking.clone();
        let open = on.then(|| {
            let (all, save, shut, app, list) = (favorites.to_vec(), on_favorites.clone(), picking.clone(), cx.app(), scroller.clone());
            let pick = Rc::new(move |id: &str| {
                save(all.iter().cloned().chain([id.to_string()]).collect());
                shut.set(false);
                // The new one joins the end: bring it into view.
                let list = list.clone();
                app.after(0.0, move || list.scroll_to(1.0e6, 1.0e6, true));
            });
            let close = picking.clone();
            picker(cx, side, favorites, pick, move || close.set(false))
        });
        div("relative shrink-0")
            .child(
                button("flex h-[30px] items-center gap-1 rounded-full text-[11px] font-medium transition-colors")
                    .class(if favorites.is_empty() { "px-3" } else { "w-[30px] justify-center" })
                    .class(if on { "bg-white/[0.16] text-white" } else { "bg-white/[0.07] text-white/55 hover:bg-white/[0.12] hover:text-white" })
                    .label("Add a favourite app")
                    .while_tap(pose().scale(0.9))
                    .on_click(move |ev| {
                        ev.stop();
                        flip.toggle();
                    })
                    .child(icon_stroke("Plus", 12.0, 2.4))
                    .child((favorites.is_empty() && across).then_some("Add your apps")),
            )
            .child(presence(Leave::Sync).child(open))
    });

    // The hovered app's name, outside the scrolling list so it is never clipped.
    let name = hover.get().map(|(name, r)| {
        let (class, css) = label_at(side, r);
        span("pointer-events-none absolute z-20 whitespace-nowrap rounded-full bg-[#1c1c1f] px-2 py-[3px] text-[11px] font-medium text-white/85 shadow-[0_0_0_1px_rgba(255,255,255,0.08)]")
            .class(class)
            .css(css)
            .key(&name)
            .initial(pose().opacity(0))
            .animate(pose().opacity(1))
            .exit(pose().opacity(0).with(tween(0.08)))
            .transition(tween(0.12).delay(0.15))
            .child(name)
    });
    div("relative flex items-center justify-center gap-2")
        .class(if across { "" } else { "flex-col" })
        .css(if across { format!("height:{APPS_ROW}px") } else { format!("width:{APPS_ROW}px") })
        .handle(&root)
        .child(list)
        .child(add)
        .child(presence(Leave::Sync).child(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use blobi_ui::gfx::Gfx;
    use serde_json::{json, Value};
    use std::cell::RefCell;

    #[test]
    fn matches_begin_with_the_words_before_they_only_hold_them() {
        let all: Vec<TopApp> = ["Notepad", "Paint", "Notion", "OneNote", "Slack", "Teams", "Word", "Excel"].map(|n| TopApp { id: n.to_lowercase(), name: n.into(), icon: None }).to_vec();
        let names = |q, taken: &[&str]| matches(&all, q, &taken.iter().map(|s| s.to_string()).collect::<Vec<_>>()).iter().map(|a| a.name.clone()).collect::<Vec<_>>().join(" ");
        assert_eq!(names(" no", &[]), "Notepad Notion OneNote");
        assert_eq!(names("no", &["notepad"]), "Notion OneNote");
        assert_eq!(names("", &["paint"]), "Notepad Notion OneNote Slack Teams Word");
        assert_eq!(names("zzz", &[]), "");
    }

    /// Knows five apps, and notes what is launched.
    #[derive(Default)]
    struct Five {
        due: RefCell<Vec<(u64, Value)>>,
        launched: RefCell<Vec<Value>>,
    }
    impl Bridge for Five {
        fn invoke(&self, channel: &str, args: Vec<Value>, ticket: u64) {
            let apps = ["Chrome", "Slack", "Spotify", "Figma", "Notepad"].map(|n| json!({ "id": n.to_lowercase(), "name": n }));
            let answer = match channel {
                "apps:describe" => apps.into_iter().filter(|a| args[0].as_array().unwrap().contains(&a["id"])).collect(),
                "apps:launch" => {
                    self.launched.borrow_mut().extend(args);
                    Value::Null
                }
                _ => json!(apps),
            };
            self.due.borrow_mut().push((ticket, answer));
        }
        fn send(&self, _: &str, _: Value) {}
    }
    struct Window(Page, Rc<Five>, f64);
    impl Window {
        fn wait(&mut self, secs: f64) {
            for _ in 0..(secs / 0.05) as usize {
                for (ticket, answer) in self.1.due.take() {
                    self.0.reply(ticket, answer);
                }
                self.2 += 0.05;
                self.0.step(self.2);
            }
        }
        fn click(&mut self, x: f32, y: f32) {
            self.0.down(pt(x, y), Button::Left, Mods::default());
            self.0.up(pt(x, y), Button::Left, Mods::default());
            self.wait(1.0);
        }
        fn picking(&self) -> bool {
            self.0.lines().iter().any(|l| l.0 == "Notepad" || l.0 == "No app called that")
        }
    }
    fn favorites(saved: &Rc<RefCell<Vec<String>>>, closed: &Rc<RefCell<bool>>) -> Window {
        let (saved, closed, bridge) = (saved.clone(), closed.clone(), Rc::new(Five::default()));
        let p = Page::new(Gfx::new().unwrap(), bridge.clone(), Rc::new(SystemClock), move |cx| {
            let mine = cx.state(|| saved.borrow().clone());
            let (saved, closed, set) = (saved.clone(), closed.clone(), mine.clone());
            cx.on_key(move |ev| *closed.borrow_mut() |= ev.is("Escape"));
            div("flex justify-center").css("width:600px;height:400px").child(apps_row(cx, false, &mine.get(), Side::Bottom, move |ids| {
                saved.replace(ids.clone());
                set.set(ids);
            }))
        });
        let mut w = Window(p, bridge, 0.0);
        w.0.resize(600.0, 400.0);
        w.wait(1.5);
        w
    }

    #[test]
    fn a_favourite_is_picked_opened_and_taken_off() {
        let (saved, closed) = (Rc::new(RefCell::new(vec!["slack".to_string()])), Rc::default());
        let mut w = favorites(&saved, &closed);
        assert!(!w.picking());
        assert!(w.0.press("Add a favourite app"));
        w.wait(1.0);
        assert!(w.picking() && w.0.typing());
        w.0.text("fig");
        w.wait(0.5);
        w.0.key("Enter", false, Mods::default());
        w.wait(1.0);
        assert!(!w.picking());
        assert_eq!(*saved.borrow(), ["slack", "figma"]);
        assert!(w.0.press("Open Figma"));
        assert_eq!(*w.1.launched.borrow(), [json!("figma")]);
        assert!(w.0.press("Remove Slack"));
        w.wait(1.0);
        assert_eq!(*saved.borrow(), ["figma"]);
        assert!(w.0.find("Open Slack").is_none());
    }

    #[test]
    fn the_picker_closes_by_itself() {
        let (saved, closed) = (Rc::default(), Rc::default());
        let mut w = favorites(&saved, &closed);
        w.0.press("Add a favourite app");
        w.wait(1.0);
        // A press inside leaves it open, one elsewhere does not.
        let at = w.0.lines().into_iter().find(|l| l.0 == "Chrome").unwrap().1;
        w.click(at.x + 5.0, at.y - 23.0);
        assert!(w.picking());
        w.click(20.0, 380.0);
        assert!(!w.picking());
        w.0.press("Add a favourite app");
        w.wait(1.0);
        w.0.text("zzz");
        w.wait(0.5);
        assert!(w.picking());
        w.0.key("Escape", false, Mods::default());
        w.wait(1.0);
        assert!(!w.picking());
        // The notch around it did not hear of that.
        assert!(!*closed.borrow());
        assert!(saved.borrow().is_empty());
    }
}
