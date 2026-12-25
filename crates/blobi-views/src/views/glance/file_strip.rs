//! The shelf (`widgets/FileStrip.tsx`): a slim tray to drop files on. The notch widens with each
//! one up to a limit, then the row scrolls sideways. A file dragged back out leaves it.
use crate::data::files::{drag_files, file_list, open_file, reveal_file, File};
use crate::data::stored;
use crate::kit::picture;
use crate::views::notch::chassis::CHROME_X;
use crate::views::panels::pick_up::pick_up;
use blobi_ui::ui::*;
use std::collections::HashMap;
use std::rc::Rc;

const CHIP: f32 = 74.0;
const GAP: f32 = 14.0;
/// Empty, it is a well this wide.
const EMPTY: f32 = 300.0;
const MAX: f32 = 640.0;
pub const SHELF_HEIGHT: f32 = 92.0;
/// The button at the row's end, with its gap.
const CLEAR: f32 = 28.0 + GAP;

/// How wide the notch is for so many files.
pub fn shelf_width(count: usize) -> f32 {
    if count == 0 {
        return EMPTY;
    }
    (CHROME_X + 16.0 + count as f32 * (CHIP + GAP) + if count > 1 { CLEAR } else { 0.0 }).clamp(EMPTY, MAX)
}

/// "8l4KKMut_40c9e.png" as "8l4KK…c9e.png": the start and the ending survive.
fn middle(name: &str, max: usize) -> String {
    let all: Vec<char> = name.chars().collect();
    if all.len() <= max {
        return name.into();
    }
    let ending = all.iter().rposition(|c| *c == '.').filter(|dot| *dot > 0 && all.len() - dot <= 6).unwrap_or(all.len());
    let (stem, ending) = all.split_at(ending);
    let keep = (max - ending.len() - 1) as f32;
    let (start, end) = ((keep * 0.6).ceil() as usize, (keep * 0.4).floor() as usize);
    // As in the original, no room for an end means all of it.
    let end = if end == 0 { stem } else { &stem[stem.len() - end..] };
    stem[..start].iter().chain(&['…']).chain(end).chain(ending).collect()
}

/// Where a chip flies to while everything is dragged out: across, down, and its place in the pile.
type Gather = (f32, f32, usize);

struct Chip<'a> {
    item: &'a File,
    gather: Option<Gather>,
    /// Kept at the front, through Clear and the clean-up.
    pinned: bool,
    place: &'a Handle,
    main: &'a Handle,
}
fn chip(cx: &Cx, c: Chip, on_pin: impl Fn() + 'static, on_remove: impl Fn() + Clone + 'static) -> Node {
    let (app, path) = (cx.app(), c.item.path.clone());
    let look = match (&c.item.thumb, &c.item.icon) {
        (Some(u), _) => img(picture(cx, u), "h-[52px] w-[52px] rounded-[12px] object-cover shadow-[0_0_0_1px_rgba(255,255,255,0.14),0_8px_18px_-8px_rgba(0,0,0,0.8)]"),
        (_, Some(u)) => img(picture(cx, u), "h-[40px] w-[40px] drop-shadow-[0_6px_10px_rgba(0,0,0,0.5)]"),
        _ => icon_stroke(if c.item.is_dir { "Folder" } else { "File" }, 34.0, 1.5).class("text-white/70"),
    };
    let to = match c.gather {
        // Into a small, slightly fanned pile at the handle.
        Some((x, y, i)) => pose().x(x).y(y).scale(0.5).rotate((i % 3) as f32 * 7.0 - 7.0).opacity(0.95),
        None => pose().x(0).y(0).scale(1).rotate(0).opacity(1),
    };
    let node = div("group relative flex w-[74px] shrink-0 cursor-grab flex-col items-center gap-1.5 active:cursor-grabbing")
        .handle(c.place)
        .title(format!("{}\nClick to open · drag out to move · right-click to show in folder", c.item.name))
        .layout()
        .initial(pose().opacity(0).scale(0.6).y(10))
        .animate(to)
        .exit(pose().opacity(0).scale(0.6).y(-8))
        .transition(spring(420.0, 26.0).delay(c.gather.map_or(0.0, |g| g.2 as f32 * 0.025)))
        .on_click({
            let (app, path) = (app.clone(), path.clone());
            move |ev| {
                ev.stop();
                open_file(&app, &path);
            }
        })
        .on_menu({
            let (app, path) = (app.clone(), path.clone());
            move |ev| {
                ev.prevent();
                reveal_file(&app, &path);
            }
        })
        .child(
            div("relative grid h-[52px] w-[52px] place-items-center").child(look).child(
                button("absolute -right-1.5 -top-1.5 grid h-[17px] w-[17px] place-items-center rounded-full bg-[#2a2a2e] text-white/80 opacity-0 shadow-[0_0_0_1px_rgba(255,255,255,0.12)] transition-opacity hover:bg-[#3a3a3f] hover:text-white group-hover:opacity-100")
                    .label(format!("Remove {}", c.item.name))
                    .on_click({
                        let remove = on_remove.clone();
                        move |ev| {
                            ev.stop();
                            remove();
                        }
                    })
                    .child(icon_stroke("X", 9.0, 2.8)),
            )
            .child(
                button("absolute -left-1.5 -top-1.5 grid h-[17px] w-[17px] place-items-center rounded-full shadow-[0_0_0_1px_rgba(255,255,255,0.12)] transition-opacity")
                    .class(if c.pinned { "bg-white text-black opacity-100" } else { "bg-[#2a2a2e] text-white/80 opacity-0 hover:bg-[#3a3a3f] hover:text-white group-hover:opacity-100" })
                    .label(format!("{} {}", if c.pinned { "Unpin" } else { "Pin" }, c.item.name))
                    .title(if c.pinned { "Unpin" } else { "Pin: kept at the front, and through Clear" })
                    .on_click(move |ev| {
                        ev.stop();
                        on_pin();
                    })
                    .child(icon_stroke("Pin", 9.0, 2.6)),
            ),
        )
        .child(span("w-full overflow-hidden whitespace-nowrap text-center text-[11px] font-medium leading-tight text-white/70").child(middle(&c.item.name, 12)));
    let node = match c.gather {
        Some((.., i)) => node.css(format!("z-index:{}", 10 + i)),
        None => node,
    };
    let main = c.main.clone();
    pick_up(cx, node, move |_| {
        let gone = on_remove.clone();
        drag_files(&app, std::slice::from_ref(&path), main.peek(), move |out| {
            if out {
                gone();
            }
        })
    })
}

/// `dragging` while files are held anywhere over the notch; `on_drop` when they land here. `main` is
/// the notch: what is let go over it has not left.
/// The pinned ones first, in the order they were pinned, then the rest as they came.
fn pinned_first(items: Vec<File>, pins: &[String]) -> Vec<File> {
    let (mut front, rest): (Vec<File>, Vec<File>) = items.into_iter().partition(|f| pins.contains(&f.path));
    front.sort_by_key(|f| pins.iter().position(|p| *p == f.path));
    front.extend(rest);
    front
}

/// Those that are not pinned and have been on the shelf longer than `days`: due to leave it.
fn expired(items: &[File], pins: &[String], added: &HashMap<String, u64>, days: u32, now: u64) -> Vec<String> {
    if days == 0 {
        return Vec::new();
    }
    let age = u64::from(days) * 86_400_000;
    items.iter().filter(|f| !pins.contains(&f.path) && added.get(&f.path).is_some_and(|at| now.saturating_sub(*at) > age)).map(|f| f.path.clone()).collect()
}

/// `cleanup_days`: files that are not pinned leave after so many days (0 never); the files themselves stay.
pub fn file_strip(cx: &Cx, accent: &str, dragging: bool, main: &Handle, cleanup_days: u32, on_count: impl Fn(usize) + 'static, on_drop: impl Fn() + 'static) -> Node {
    let cx = &cx.scope("FileStrip");
    let app = cx.app();
    let shelf = file_list(cx, "shelf");
    let pins = stored(cx, "pins", Vec::<String>::new);
    // When each file came onto the shelf, for the clean-up.
    let added = stored(cx, "shelfAdded", HashMap::<String, u64>::new);
    let pinned_now = pins.get();
    let items = pinned_first(shelf.items(), &pinned_now);
    let count = items.len();
    let ready = shelf.loaded() && pins.loaded() && added.loaded();
    cx.effect((items.iter().map(|f| f.path.clone()).collect::<Vec<_>>(), cleanup_days, ready), {
        let (shelf, pins, added, items) = (shelf.clone(), pins.clone(), added.clone(), items.clone());
        move || {
            if !ready {
                return;
            }
            let now = chrono::Utc::now().timestamp_millis().max(0) as u64;
            let mut stamps = added.get();
            let before = stamps.clone();
            stamps.retain(|p, _| items.iter().any(|f| f.path == *p));
            for f in &items {
                stamps.entry(f.path.clone()).or_insert(now);
            }
            if stamps != before {
                added.set(stamps.clone());
            }
            // A pinned file that left the shelf is no longer pinned.
            if pins.value_with(|p| p.iter().any(|p| !items.iter().any(|f| f.path == *p))) {
                pins.update(|p| p.retain(|p| items.iter().any(|f| f.path == *p)));
            }
            for path in expired(&items, &pins.get(), &stamps, cleanup_days, now) {
                shelf.remove(&path);
            }
        }
    });
    let over = cx.state(|| false);
    let (row, grip) = (cx.handle(), cx.handle());
    let gathered = cx.state(|| None::<Rc<HashMap<String, Gather>>>);
    cx.effect(count, {
        let row = row.clone();
        move || {
            on_count(count);
            // A new file lands at the end of the row.
            row.scroll_to(f32::MAX, 0.0, true);
        }
    });

    let places: Vec<(String, Handle)> = items.iter().map(|f| (f.path.clone(), cx.scope(format!("place {}", f.path)).handle())).collect();
    let lit = over.get() || dragging;
    let wide = shelf_width(count) >= MAX;
    let now = gathered.get();
    let chips = items.iter().zip(&places).map(|(f, (_, place))| {
        let (shelf, path) = (shelf.clone(), f.path.clone());
        let pinned = pinned_now.contains(&f.path);
        let pin = {
            let (pins, path) = (pins.clone(), f.path.clone());
            move || {
                pins.update(|list| {
                    if list.contains(&path) {
                        list.retain(|p| *p != path);
                    } else {
                        list.push(path.clone());
                    }
                })
            }
        };
        let c = Chip { item: f, gather: now.as_ref().and_then(|g| g.get(&f.path).copied()), pinned, place, main };
        chip(&cx.scope(format!("chip {}", f.path)), c, pin, move || shelf.remove(&path)).key(f.path.clone())
    });
    let hint = (count == 0).then(|| {
        div("pointer-events-none absolute inset-0 flex flex-col items-center justify-center gap-1")
            .initial(pose().opacity(0))
            .animate(pose().opacity(1))
            .transition(tween(0.2))
            .child(icon("ArrowDownToLine", 16.0).css(format!("color:{}", if lit { accent } else { "rgba(255,255,255,0.35)" })))
            .child(span("text-[11.5px] font-medium").css(format!("color:{}", if lit { "white" } else { "rgba(255,255,255,0.4)" })).child(if lit { "Drop to keep it here" } else { "Drop files here" }))
    });
    let edge = if lit { format!("color-mix(in srgb, {accent} 80%, transparent)") } else { "rgba(255,255,255,0.18)".into() };
    let mut css = format!("height:{SHELF_HEIGHT}px;gap:{GAP}px;justify-content:{};background:transparent;border:1.5px dashed {edge}", if wide { "flex-start" } else { "center" });
    if wide {
        css += ";mask-image:linear-gradient(to right, transparent, black 16px, black calc(100% - 32px), transparent)";
    }
    let well = div("relative flex min-w-0 flex-1 items-center overflow-x-auto overflow-y-hidden rounded-[24px] px-2 transition-[background,box-shadow] duration-200 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden")
        .css(css)
        .handle(&row)
        .on_drag_over({
            let over = over.clone();
            move |ev| {
                ev.prevent();
                over.set(true);
            }
        })
        .on_drag_leave({
            let over = over.clone();
            move |_| over.set(false)
        })
        .on_drop({
            let shelf = shelf.clone();
            move |ev| {
                // The notch puts what lands elsewhere on it on the shelf: once is enough.
                ev.stop();
                over.set(false);
                on_drop();
                let paths: Vec<String> = ev.files.iter().map(|p| p.to_string_lossy().into_owned()).collect();
                if !paths.is_empty() {
                    shelf.add(paths);
                }
            }
        })
        // Up and down reads the row sideways.
        .on_wheel({
            let row = row.clone();
            move |ev| {
                if ev.dy.abs() > ev.dx.abs() {
                    row.scroll_to(row.scroll().0 + ev.dy, 0.0, false);
                }
            }
        })
        .child(presence(Leave::Pop).skip_first().children(chips))
        .child(hint);

    // Beside the row, so that they stay put however far it scrolls.
    let controls = (count > 1).then(|| {
        let drag_all = {
            let (shelf, grip, main) = (shelf.clone(), grip.clone(), main.clone());
            move |_: &mut Ev| {
                let Some(to) = grip.peek().map(|r| r.center()) else { return };
                let pile = places.iter().filter_map(|(path, place)| Some((path.clone(), place.peek()?))).enumerate();
                // The picture, at the top of the chip, goes to the handle's middle.
                gathered.put(Some(Rc::new(pile.map(|(i, (path, r))| (path, (to.x - (r.x + r.w / 2.0), to.y - (r.y + 26.0), i))).collect())));
                let paths: Vec<String> = places.iter().map(|p| p.0.clone()).collect();
                let (shelf, gathered) = (shelf.clone(), gathered.clone());
                drag_files(&app, &paths, main.peek(), move |out| {
                    if out {
                        shelf.clear();
                    }
                    gathered.put(None);
                });
            }
        };
        let handle = div("relative grid h-[28px] w-[28px] cursor-grab place-items-center rounded-full text-black shadow-[0_4px_12px_-4px_rgba(0,0,0,0.8)] transition-transform duration-150 hover:scale-110 active:cursor-grabbing")
            .css(format!("background:{accent}"))
            .handle(&grip)
            .title(format!("Drag all {count} files anywhere"))
            .label(format!("Drag all {count} files"))
            .child(icon_stroke("Files", 13.0, 2.3))
            .child(span("absolute -right-1 -top-1 grid h-[16px] min-w-[16px] place-items-center rounded-full bg-white px-[3px] text-[11px] font-bold tabular-nums text-black").child(count.to_string()));
        let (clear, keep) = (shelf.clone(), pinned_now.clone());
        let unpinned = items.iter().any(|f| !pinned_now.contains(&f.path));
        div("ml-2 flex shrink-0 flex-col items-center gap-1.5")
            .key("controls")
            .layout()
            .initial(pose().opacity(0).scale(0.6))
            .animate(pose().opacity(1).scale(1))
            .exit(pose().opacity(0).scale(0.6))
            .transition(spring(400.0, 32.0))
            .child(
                button("grid h-[28px] w-[28px] place-items-center rounded-full bg-white/[0.06] text-white/50 transition-[color,background] duration-150 hover:bg-white/[0.12] hover:text-white group-hover/shelf:text-white/70 disabled:opacity-35")
                    .label("Clear the shelf")
                    .title(if keep.is_empty() { "Clear all" } else { "Clear all but the pinned ones" })
                    .disabled(!unpinned)
                    .on_click(move |_| clear.clear_except(&keep))
                    .child(icon_stroke("Trash2", 12.0, 2.2)),
            )
            .child(pick_up(&cx.scope("all"), handle, drag_all))
    });
    div("group/shelf relative flex h-full min-w-0 items-center").stop_clicks().child(well).child(presence(Leave::Sync).skip_first().child(controls))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::desk::Desk;
    use blobi_ui::geom::pt;
    use serde_json::{json, Value};
    use std::cell::Cell;
    use std::path::PathBuf;

    #[test]
    fn it_grows_with_its_files_up_to_a_point() {
        assert_eq!([0, 1, 2, 3, 5, 20].map(shelf_width), [300.0, 300.0, 300.0, 346.0, 522.0, 640.0]);
    }

    #[test]
    fn pinned_files_come_first_and_stay_through_the_clean_up() {
        let file = |p: &str| File { path: p.into(), ..Default::default() };
        let items = vec![file("a"), file("b"), file("c")];
        let pins = vec!["c".to_string(), "b".to_string()];
        assert_eq!(pinned_first(items.clone(), &pins).iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["c", "b", "a"]);
        let day = 86_400_000;
        let added: HashMap<String, u64> = [("a", 0), ("b", 0), ("c", 9 * day)].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        // Seven days on: a and b are old, but b is pinned; c is new. Never cleans up nothing.
        assert_eq!(expired(&items, &pins, &added, 7, 10 * day), ["a"]);
        assert!(expired(&items, &[], &added, 0, 10 * day).is_empty());
    }

    #[test]
    fn long_names_keep_both_ends() {
        assert_eq!(middle("notes.txt", 12), "notes.txt");
        assert_eq!(middle("8l4KKMut_40c9e.png", 13), "8l4KK…c9e.png");
        assert_eq!(middle("a folder with a long name", 12), "a folde…name");
    }

    fn desk() -> (Desk, Rc<Cell<usize>>) {
        let file = |n: &str| json!({ "path": format!("C:\\{n}"), "name": n, "isDir": false });
        let count = Rc::new(Cell::new(99));
        let heard = count.clone();
        let mut d = Desk::new((346.0, 92.0), json!({ "store:get": ["C:\\a.txt", "C:\\b.txt"], "files:describe": [file("a.txt"), file("b.txt")] }), move |cx| {
            let (main, count) = (cx.handle(), count.clone());
            div("h-full").handle(&main).child(file_strip(cx, "#ffffff", false, &main, 0, move |n| count.set(n), || {}))
        });
        d.wait(1.0);
        (d, heard)
    }
    fn drag(d: &mut Desk, name: &str) {
        let at = d.page.find(name).map(|r| r.center()).unwrap_or_else(|| d.page.lines().into_iter().find(|l| l.0 == name).unwrap().1.center());
        d.page.down(at, Button::Left, Mods::default());
        d.page.pointer(Some(pt(at.x, at.y - 10.0)), Mods::default());
        d.page.cancel();
        d.wait(1.5);
    }

    #[test]
    fn a_file_dragged_out_leaves_and_one_brought_back_stays() {
        let (mut d, count) = desk();
        assert_eq!(count.get(), 2);
        d.answer("files:drag", json!({ "at": { "x": 100, "y": 50 }, "blocked": true }));
        drag(&mut d, "a.txt");
        assert_eq!((d.calls("files:drag"), count.get()), (vec![json!([["C:\\a.txt"]])], 2));
        d.answer("files:drag", json!({ "at": { "x": 900, "y": 50 }, "blocked": false }));
        drag(&mut d, "a.txt");
        let shelf: Vec<Value> = d.calls("store:set").into_iter().filter(|c| c[0] == "shelf").collect();
        assert_eq!((shelf, count.get()), (vec![json!(["shelf", ["C:\\b.txt"]])], 1));
        assert!(d.calls("files:open").is_empty());
    }

    #[test]
    fn dragging_them_all_out_empties_it() {
        let (mut d, count) = desk();
        d.answer("files:drag", Value::Null);
        drag(&mut d, "Drag all 2 files");
        assert_eq!(count.get(), 2);
        d.answer("files:drag", json!({ "at": { "x": 900, "y": 50 }, "blocked": false }));
        drag(&mut d, "Drag all 2 files");
        assert_eq!((d.calls("files:drag").len(), count.get()), (2, 0));
        assert!(d.says("Drop files here"));
    }

    #[test]
    fn files_dropped_on_it_join_at_the_end() {
        let (mut d, count) = desk();
        d.answer("files:describe", json!([{ "path": "C:\\c.txt", "name": "c.txt" }]));
        d.page.drag_over(pt(30.0, 40.0), &[PathBuf::from("C:\\c.txt")], "");
        d.page.drop(pt(30.0, 40.0), vec![PathBuf::from("C:\\c.txt")], String::new());
        d.wait(1.0);
        assert_eq!(count.get(), 3);
        // When each came is kept too, for the clean-up.
        let saved: Vec<Value> = d.calls("store:set");
        assert_eq!(saved.iter().filter(|c| c[0] == "shelf").collect::<Vec<_>>(), [&json!(["shelf", ["C:\\a.txt", "C:\\b.txt", "C:\\c.txt"]])]);
        assert!(saved.last().is_some_and(|c| c[0] == "shelfAdded" && c[1].get("C:\\c.txt").is_some()));
        // Click opens, the cross takes it off.
        d.press("c.txt");
        d.press("Remove a.txt");
        d.wait(1.0);
        assert_eq!((d.calls("files:open"), count.get()), (vec![json!(["C:\\c.txt"])], 2));
    }
}
