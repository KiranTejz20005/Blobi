//! A screenshot, just taken (`widgets/CaptureView.tsx`): the corner thumbnail of a Mac, in the notch.
//! Drag it into a chat or a folder, keep it on the shelf, or open it; left alone, the notch folds
//! away and the file stays where Windows saved it.
use super::pick_up::pick_up;
use crate::data::files::{drag_files, open_file, put_on_shelf, File};
use crate::data::read;
use crate::kit::picture;
use blobi_ui::ui::*;
use serde_json::json;
use std::rc::Rc;

pub const CAPTURE_HEIGHT: f32 = 96.0;
pub const CAPTURE_WIDTH: f32 = 404.0;

/// The file's name without its folder and extension.
fn stem(path: &str) -> &str {
    let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
    name.rsplit_once('.').filter(|(_, ext)| !ext.is_empty()).map_or(name, |(s, _)| s)
}

/// `main` is the notch: a picture dropped back on it has not gone anywhere. `on_done` hears that it
/// was dealt with.
pub fn capture_view(cx: &Cx, item: &File, accent: &str, main: &Handle, on_done: impl Fn() + Clone + 'static) -> Node {
    let cx = &cx.scope("CaptureView");
    let app = cx.app();
    let kept = cx.state(|| false);
    // Renaming moves the file, so everything below goes by this path.
    let path = cx.state(|| item.path.clone());
    let name = cx.state(|| stem(&item.path).to_string());
    let editing = cx.state(|| false);
    // Leaving the field saves what it holds, unless Esc was what left it.
    let finish = {
        let (app, path, name, editing) = (app.clone(), path.clone(), name.clone(), editing.clone());
        move |save: bool| {
            if !editing.quiet(std::mem::take) {
                return;
            }
            editing.put(false);
            let (from, wanted) = (path.get(), name.get());
            name.set(stem(&from).into());
            if !save || wanted.trim() == stem(&from) {
                return;
            }
            name.set(wanted.clone());
            let (path, name) = (path.clone(), name.clone());
            app.ask("screenshot:rename", vec![json!(from), json!(wanted)], move |v| {
                // Taken, empty or refused: the old name comes back.
                if let Some(next) = read::<String>(&v).filter(|n| !n.is_empty()) {
                    path.set(next);
                }
                name.set(stem(&path.get()).into());
            });
        }
    };
    let open: Rc<dyn Fn()> = {
        let (app, path, done) = (app.clone(), path.clone(), on_done.clone());
        Rc::new(move || {
            open_file(&app, &path.get());
            done();
        })
    };

    let shot = div("relative shrink-0 cursor-grab overflow-hidden rounded-[12px] shadow-[0_0_0_1px_rgba(255,255,255,0.16),0_10px_24px_-10px_rgba(0,0,0,0.9)] active:cursor-grabbing")
        .css(format!("height:{CAPTURE_HEIGHT}px"))
        .title("Click to open, or drag it into an app")
        .initial(pose().scale(0.7).rotate(-4).opacity(0))
        .animate(pose().scale(1).rotate(0).opacity(1))
        .transition(spring(420.0, 26.0))
        .on_click({
            let open = open.clone();
            move |_| open()
        })
        .child(match item.thumb.as_deref() {
            Some(url) => img(picture(cx, url), "h-full w-auto max-w-[160px] object-cover"),
            None => div("h-full w-[150px] bg-white/10"),
        })
        // The shutter: a white flash that fades as the picture settles.
        .child(div("pointer-events-none absolute inset-0 bg-white").initial(pose().opacity(0.85)).animate(pose().opacity(0)).transition(tween(0.45).ease(EASE_OUT)));
    let shot = {
        let (app, path, main, done) = (app.clone(), path.clone(), main.clone(), on_done.clone());
        pick_up(cx, shot, move |_| {
            let done = done.clone();
            drag_files(&app, &[path.get()], main.peek(), move |out| {
                if out {
                    done();
                }
            })
        })
    };

    let title = if editing.get() {
        let field = cx.scope("name").handle();
        cx.scope("name").effect((), {
            let field = field.clone();
            move || {
                field.focus();
                field.select_all();
            }
        });
        let (leave, typed) = (finish.clone(), name.clone());
        div("flex items-center gap-1")
            .child(
                input(name.get(), "h-[26px] w-full min-w-0 rounded-[8px] border border-white/20 bg-white/[0.08] px-2 text-[12px] font-medium text-white outline-none focus:border-white/40")
                    .handle(&field)
                    .label("New name")
                    .on_change(move |v| typed.set(v))
                    .on_blur(move |_| leave(true))
                    .on_key(move |ev| {
                        if ev.is("Enter") || ev.is("Escape") {
                            ev.stop();
                            finish(ev.is("Enter"));
                        }
                    }),
            )
            // Pressing it takes the keyboard from the field, and that saves.
            .child(button("grid h-[26px] w-[26px] shrink-0 place-items-center rounded-full text-black").css(format!("background:{accent}")).label("Save name").title("Save (Enter)").child(icon_stroke("Check", 13.0, 2.6)))
    } else {
        let start = editing.clone();
        div("flex h-[26px] min-w-0 items-center gap-1.5").child(span("min-w-0 truncate text-[13px] font-semibold text-white").title(name.get()).child(name.get())).child(
            button("grid h-[22px] w-[22px] shrink-0 place-items-center rounded-full text-white/50 transition-colors hover:bg-white/[0.1] hover:text-white")
                .label("Rename")
                .title("Rename")
                .on_click(move |_| start.set(true))
                .child(icon_stroke("Pencil", 11.0, 2.2)),
        )
    };

    let is_kept = kept.get();
    let keep = {
        let (app, path, done) = (app.clone(), path.clone(), on_done.clone());
        move |_: &mut Ev| {
            if !kept.get() {
                kept.set(true);
                put_on_shelf(&app, vec![path.get()], |_| {});
                // A beat to see it land, then out of the way.
                app.after(0.65, done.clone());
            }
        }
    };
    let save = button("flex h-[26px] shrink-0 items-center gap-1.5 whitespace-nowrap rounded-full px-3 text-[11px] font-medium transition-colors")
        .css(if is_kept { format!("background:{accent};color:#000") } else { "background:rgba(255,255,255,0.1);color:rgba(255,255,255,0.85)".into() })
        .while_tap(pose().scale(0.94))
        .on_click(keep)
        .child(if is_kept { icon_stroke("Check", 12.0, 2.6) } else { icon_stroke("Inbox", 12.0, 2.2) })
        .child(if is_kept { "Saved" } else { "Save to Shelf" });
    let discard = (!is_kept).then(|| {
        // Not wanted: into the Recycle Bin before it clutters the folder.
        button("grid h-[26px] w-[26px] shrink-0 place-items-center rounded-full bg-white/[0.06] text-white/50 transition-colors hover:bg-[#FF453A]/20 hover:text-[#FF453A]")
            .label("Discard screenshot")
            .title("Discard")
            .while_tap(pose().scale(0.9))
            .on_click(move |_| {
                app.invoke("screenshot:discard", vec![json!(path.get())]);
                on_done();
            })
            .child(icon_stroke("Trash2", 12.0, 2.2))
    });
    div("flex h-full items-center gap-4").stop_clicks().child(shot).child(
        div("flex min-w-0 flex-1 flex-col")
            .initial(pose().opacity(0).x(-6))
            .animate(pose().opacity(1).x(0))
            .transition(tween(0.2).delay(0.1))
            .child(title)
            .child(span("mt-0.5 truncate text-[11px] text-white/50").child(if is_kept { "Saved. Find it anytime on the Shelf" } else { "Save it to the Shelf to use later" }))
            .child(
                div("mt-2.5 flex gap-1.5")
                    .child(save)
                    .child(
                        button("h-[26px] shrink-0 whitespace-nowrap rounded-full bg-white/[0.06] px-3 text-[11px] font-medium text-white/60 transition-colors hover:bg-white/[0.12] hover:text-white")
                            .while_tap(pose().scale(0.94))
                            .on_click(move |_| open())
                            .child("Open"),
                    )
                    .child(discard),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::desk::Desk;
    use serde_json::Value;
    use std::cell::Cell;

    fn desk(renamed: Value) -> (Desk, Rc<Cell<u32>>) {
        let done = Rc::new(Cell::new(0));
        let heard = done.clone();
        let d = Desk::new((404.0, 96.0), json!({ "screenshot:rename": renamed, "store:get": ["C:\\a.txt"] }), move |cx| {
            let (item, main, done) = (File { path: "C:\\Shots\\Screenshot 1.png".into(), ..Default::default() }, cx.handle(), done.clone());
            div("h-full").handle(&main).child(capture_view(cx, &item, "#ffffff", &main, move || done.set(done.get() + 1)))
        });
        (d, heard)
    }

    #[test]
    fn names_lose_their_folder_and_ending() {
        assert_eq!(["C:\\a\\Shot 1.2.png", "/x/none", "C:\\a\\.png"].map(stem), ["Shot 1.2", "none", ""]);
    }

    #[test]
    fn enter_renames_and_what_follows_goes_by_the_new_name() {
        let (mut d, done) = desk(json!("C:\\Shots\\Invoice.png"));
        d.press("Rename");
        d.page.text("Invoice");
        d.page.key("Enter", false, Mods::default());
        d.wait(0.2);
        assert_eq!(d.calls("screenshot:rename"), [json!(["C:\\Shots\\Screenshot 1.png", "Invoice"])]);
        assert!(d.says("Invoice") && !d.says("Screenshot 1"));
        d.press("Save to Shelf");
        assert_eq!(d.calls("store:set"), [json!(["shelf", ["C:\\a.txt", "C:\\Shots\\Invoice.png"]])]);
        assert_eq!(done.get(), 0);
        d.wait(1.0);
        assert_eq!(done.get(), 1);
    }

    #[test]
    fn escape_keeps_the_old_name_and_a_refusal_brings_it_back() {
        let (mut d, _) = desk(Value::Null);
        d.press("Rename");
        d.page.text("Nope");
        d.page.key("Escape", false, Mods::default());
        d.wait(0.2);
        assert!(d.calls("screenshot:rename").is_empty() && d.says("Screenshot 1"));
        d.press("Rename");
        d.page.text("Nope");
        // Leaving the field saves too, once.
        let save = d.page.find("Save name").unwrap().center();
        d.page.down(save, Button::Left, Mods::default());
        d.page.up(save, Button::Left, Mods::default());
        d.wait(0.2);
        assert_eq!(d.calls("screenshot:rename").len(), 1);
        assert!(d.says("Screenshot 1"));
    }
}
