//! The Files page's Screenshots row, after CatNotch's (MIT): the newest captures and screen
//! recordings, picked the way Explorer picks (click, Ctrl, Shift, or all at once), opened with a
//! double-click, dragged out into any app. Picked ones can be copied, kept on the shelf, pinned
//! past the history limit, taken off the row, or sent to the Recycle Bin.
use crate::data::files::{drag_files, open_file, put_on_shelf, reveal_file, File};
use crate::data::screenshots::{screenshots, Selection, Shot};
use crate::kit::picture;
use crate::views::panels::pick_up::pick_up;
use blobi_ui::ui::*;

/// The row's own height: its header and its pictures.
pub const SHOTS_HEIGHT: f32 = 100.0;
/// The space between the shelf and the row.
pub const SHOTS_GAP: f32 = 10.0;
/// The Files page is at least this wide with the row on it.
pub const SHOTS_WIDTH: f32 = 520.0;
const THUMB_W: f32 = 96.0;
const THUMB_H: f32 = 64.0;

fn action(label: &'static str, glyph: &'static str, danger: bool, run: impl Fn() + 'static) -> Node {
    button("grid h-[22px] w-[22px] shrink-0 place-items-center rounded-full bg-white/[0.06] text-white/60 transition-colors")
        .class(if danger { "hover:bg-[#FF453A]/20 hover:text-[#FF453A]" } else { "hover:bg-white/[0.14] hover:text-white" })
        .label(label)
        .title(label)
        .while_tap(pose().scale(0.9))
        .on_click(move |ev| {
            ev.stop();
            run();
        })
        .child(icon_stroke(glyph, 11.0, 2.2))
}

fn thumb(cx: &Cx, shot: &Shot, file: &File, picked: bool, pinned: bool, accent: &str) -> Node {
    let look = match file.thumb.as_deref().or(file.icon.as_deref()) {
        Some(url) => img(picture(cx, url), "h-full w-full object-cover"),
        None => div("h-full w-full bg-white/10"),
    };
    div("relative shrink-0 cursor-grab overflow-hidden rounded-[10px] active:cursor-grabbing")
        .css(format!("width:{THUMB_W}px;height:{THUMB_H}px;box-shadow:{}", if picked { format!("0 0 0 2px {accent}") } else { "0 0 0 1px rgba(255,255,255,0.14)".into() }))
        .title(format!("{}\nDouble-click to open · drag into any app · right-click to show in folder", file.name))
        .initial(pose().opacity(0).scale(0.8))
        .animate(pose().opacity(1).scale(1))
        .exit(pose().opacity(0).scale(0.8))
        .transition(spring(420.0, 28.0))
        .child(look)
        .child(shot.video.then(|| {
            div("pointer-events-none absolute bottom-1 left-1 flex h-[16px] items-center gap-[3px] rounded-full bg-black/70 px-1.5 text-[9px] font-semibold text-white")
                .child(icon_stroke("Play", 8.0, 2.6).attr("fill", "currentColor"))
                .child("Recording")
        }))
        .child(pinned.then(|| div("pointer-events-none absolute right-1 top-1 grid h-[16px] w-[16px] place-items-center rounded-full text-black").css(format!("background:{accent}")).child(icon_stroke("Pin", 9.0, 2.6))))
        .child(picked.then(|| div("pointer-events-none absolute inset-0").css(format!("background:color-mix(in srgb, {accent} 18%, transparent)"))))
}

/// `main` is the notch: pictures let go over it have not gone anywhere.
pub fn shot_strip(cx: &Cx, accent: &str, limit: u32, main: &Handle) -> Node {
    let cx = &cx.scope("ShotStrip");
    let app = cx.app();
    let shots = screenshots(cx, true, limit);
    let order = shots.paths();
    let selection = cx.state(Selection::default);
    // A word on what was just done, in place of the count for a moment.
    let status = cx.state(|| None::<&'static str>);
    let say = {
        let (status, app) = (status.clone(), app.clone());
        move |words: &'static str| {
            status.set(Some(words));
            let status = status.clone();
            app.after(1.8, move || {
                if status.get() == Some(words) {
                    status.set(None);
                }
            });
        }
    };
    cx.effect(order.clone(), {
        let (selection, order) = (selection.clone(), order.clone());
        move || selection.update(|s| s.prune(&order))
    });

    let picked = selection.with(|s| s.picked.clone());
    let all_picked = selection.with(|s| s.all(&order));
    let count = order.len();

    let actions = (!picked.is_empty()).then(|| {
        let s = shots.clone();
        let pinned_all = picked.iter().all(|p| s.is_pinned(p));
        let copy = {
            let (s, p, say) = (s.clone(), picked.clone(), say.clone());
            move || {
                let say = say.clone();
                s.copy(&p, move |ok| say(if ok { "Copied" } else { "Could not copy" }));
            }
        };
        let shelf = {
            let (app, p, say) = (app.clone(), picked.clone(), say.clone());
            move || {
                put_on_shelf(&app, p.clone(), |_| {});
                say("Saved to the shelf");
            }
        };
        let pin = {
            let (s, p) = (s.clone(), picked.clone());
            move || s.toggle_pins(&p)
        };
        let hide = {
            let (s, p, sel) = (s.clone(), picked.clone(), selection.clone());
            move || {
                s.hide(&p);
                sel.update(Selection::clear);
            }
        };
        let recycle = {
            let (s, p, sel, say) = (s.clone(), picked.clone(), selection.clone(), say.clone());
            move || {
                s.recycle(&p);
                sel.update(Selection::clear);
                say("Moved to the Recycle Bin");
            }
        };
        div("flex items-center gap-1")
            .key("actions")
            .initial(pose().opacity(0).x(6))
            .animate(pose().opacity(1).x(0))
            .exit(pose().opacity(0).x(6))
            .transition(tween(0.15))
            .child(action("Copy", "Copy", false, copy))
            .child(action("Save to Shelf", "Inbox", false, shelf))
            .child(action(if pinned_all { "Unpin" } else { "Pin" }, "Pin", false, pin))
            .child(action("Remove from list", "X", false, hide))
            .child(action("Move to Recycle Bin", "Trash2", true, recycle))
    });
    let toggle_all = (count > 0).then(|| {
        let (selection, order) = (selection.clone(), order.clone());
        button("h-[22px] shrink-0 whitespace-nowrap rounded-full bg-white/[0.06] px-2.5 text-[11px] font-medium text-white/60 transition-colors hover:bg-white/[0.12] hover:text-white")
            .label(if all_picked { "Deselect all" } else { "Select all" })
            .on_click(move |ev| {
                ev.stop();
                selection.update(|s| s.toggle_all(&order));
            })
            .child(if all_picked { "Deselect all" } else { "Select all" })
    });
    let clear = (count > 0 && picked.is_empty() && order.iter().any(|p| !shots.is_pinned(p))).then(|| {
        let s = shots.clone();
        button("h-[22px] shrink-0 whitespace-nowrap rounded-full px-2 text-[11px] font-medium text-white/40 transition-colors hover:bg-white/[0.08] hover:text-white/80")
            .label("Clear unpinned")
            .title("Takes them off this list; the files stay")
            .on_click(move |ev| {
                ev.stop();
                s.clear_unpinned();
            })
            .child("Clear")
    });
    let header = div("flex h-[22px] items-center justify-between gap-2")
        .child(div("flex min-w-0 items-baseline gap-1.5").child(span("text-[12px] font-semibold text-white/85").child("Screenshots")).child(span("truncate text-[11px] text-white/40").child(match status.get() {
            Some(words) => words.to_string(),
            None if !picked.is_empty() => format!("{} of {count} picked", picked.len()),
            None => count.to_string(),
        })))
        .child(div("flex shrink-0 items-center gap-1.5").child(presence(Leave::Sync).child(actions)).child(clear).child(toggle_all));

    let thumbs = shots.items.iter().map(|(shot, file)| {
        let path = shot.path.clone();
        let is_picked = picked.contains(&path);
        let node = thumb(&cx.scope(format!("thumb {path}")), shot, file, is_picked, shots.is_pinned(&path), accent)
            .key(path.clone())
            .on_click({
                let (selection, order, path) = (selection.clone(), order.clone(), path.clone());
                move |ev| {
                    ev.stop();
                    let (ctrl, shift) = (ev.mods.ctrl || ev.mods.meta, ev.mods.shift);
                    selection.update(|s| s.click(&path, ctrl, shift, &order));
                }
            })
            .on_double({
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
            });
        // A picked one carries every picked one with it.
        let carried = if is_picked { picked.clone() } else { vec![path.clone()] };
        let (app, main) = (app.clone(), main.clone());
        pick_up(&cx.scope(format!("drag {path}")), node, move |_| drag_files(&app, &carried, main.peek(), |_| {}))
    });
    let row = cx.handle();
    let strip = div("relative mt-2 flex min-w-0 items-center gap-2 overflow-x-auto overflow-y-hidden [scrollbar-width:none]")
        .css(format!("height:{}px", SHOTS_HEIGHT - 30.0))
        .handle(&row)
        .on_wheel({
            let row = row.clone();
            move |ev| {
                // Up and down reads the row sideways.
                if ev.dy.abs() > ev.dx.abs() {
                    row.scroll_to(row.scroll().0 + ev.dy, 0.0, false);
                }
            }
        })
        .child(presence(Leave::Pop).skip_first().children(thumbs))
        .child((count == 0).then(|| {
            div("pointer-events-none absolute inset-0 flex items-center justify-center gap-2 rounded-[14px] border border-dashed border-white/[0.12] text-[11.5px] font-medium text-white/40")
                .child(icon("Camera", 14.0))
                .child("Screenshots and recordings you take show up here")
        }));
    div("flex w-full flex-col")
        .css(format!("height:{SHOTS_HEIGHT}px"))
        .on_click(move |ev| {
            // A click beside the pictures picks none, and goes no further.
            ev.stop();
            selection.update(Selection::clear);
        })
        .child(header)
        .child(strip)
}
