//! What was copied lately, from the dock (`notch/ClipboardFlyout.tsx`).
use super::anchored_panel::{anchored_panel, Panel};
use super::pick_up::pick_up;
use crate::data::system::{Clipboard, ClipboardEntry};
use crate::kit::Side;
use blobi_ui::ui::*;
use serde_json::json;

/// The first `max` characters, counted as JavaScript counts them.
fn preview(text: &str, max: usize) -> String {
    if text.encode_utf16().count() <= max {
        return text.into();
    }
    let mut left = max;
    let cut: String = text
        .chars()
        .take_while(|c| {
            let fits = c.len_utf16() <= left;
            left = left.saturating_sub(c.len_utf16());
            fits
        })
        .collect();
    format!("{cut}…")
}

pub fn clipboard_flyout(cx: &Cx, open: bool, on_close: impl Fn() + Clone + 'static, clipboard: &Clipboard, anchor: &Handle, dock_side: Side) -> Node {
    let cx = &cx.scope("ClipboardFlyout");
    let copied = cx.state(|| None::<String>);
    let panel = Panel { label: "Clipboard history", anchor, dock_side, width: 320.0 };
    let shown = open.then(|| {
        let items = clipboard.items();
        let head = div("flex shrink-0 items-center justify-between border-b border-white/[0.06] px-4 py-3")
            .child(span("flex items-center gap-2 text-[13px] font-semibold text-white").child(icon("ClipboardList", 15.0).class("text-white/60")).child("Clipboard"))
            .child(
                div("flex items-center gap-1")
                    .child(items.iter().any(|i| !i.pinned).then(|| {
                        let c = clipboard.clone();
                        button("rounded-lg px-2 py-1 text-[11px] font-medium text-white/45 transition-colors hover:bg-white/[0.06] hover:text-white/70").on_click(move |_| c.clear()).child("Clear")
                    }))
                    .child({
                        let close = on_close.clone();
                        button("grid h-7 w-7 place-items-center rounded-lg text-white/45 hover:bg-white/[0.06] hover:text-white/80").label("Close").on_click(move |_| close()).child(icon("X", 14.0))
                    }),
            );
        let list = ul("min-h-0 flex-1 overflow-y-auto p-2 [scrollbar-width:thin]");
        let list = if items.is_empty() {
            list.child(li("px-3 py-8 text-center text-[12px] text-white/40").child("Nothing copied yet — history stays on this PC only."))
        } else {
            list.children(items.iter().map(|i| li("").key(i.id.clone()).child(entry(&cx.scope(i.id.clone()), i, clipboard, &copied))))
        };
        [head, list]
    });
    anchored_panel(cx, panel, on_close, shown)
}

fn entry(cx: &Cx, item: &ClipboardEntry, clipboard: &Clipboard, copied: &State<Option<String>>) -> Node {
    let (app, id) = (cx.app(), item.id.clone());
    let act = |f: fn(&Clipboard, &str)| {
        let (c, id) = (clipboard.clone(), id.clone());
        move |_: &mut Ev| f(&c, &id)
    };
    let copy = {
        let (c, copied, app, id) = (clipboard.clone(), copied.clone(), app.clone(), id.clone());
        move |_: &mut Ev| {
            c.copy(&id);
            copied.set(Some(id.clone()));
            let (copied, id) = (copied.clone(), id.clone());
            // Another one copied since keeps its own time.
            app.after(0.9, move || {
                if copied.with(|c| c.as_ref() == Some(&id)) {
                    copied.set(None)
                }
            });
        }
    };
    let row = div("group flex gap-2 rounded-xl px-2 py-2 transition-colors hover:bg-white/[0.05]")
        .child(
            button("min-w-0 flex-1 text-left")
                .title(item.text.clone())
                .on_click(copy)
                .child(p("line-clamp-2 text-[11.5px] leading-snug text-white/80").child(preview(&item.text, 120)))
                .child((copied.with(|c| c.as_ref() == Some(&id))).then(|| span("mt-1 inline-flex items-center gap-1 text-[10px] font-semibold text-[#34C759]").child(icon("Check", 11.0)).child("Copied"))),
        )
        .child(
            div("flex shrink-0 flex-col gap-0.5 opacity-0 transition-opacity group-hover:opacity-100")
                .child(
                    button("grid h-7 w-7 place-items-center rounded-lg hover:bg-white/[0.08]")
                        .class(if item.pinned { "text-[#FFD60A]" } else { "text-white/40 hover:text-white/70" })
                        .label(if item.pinned { "Unpin" } else { "Pin" })
                        .on_click(act(Clipboard::pin))
                        .child(icon("Pin", 13.0).class_if(item.pinned, "fill-current")),
                )
                .child(button("grid h-7 w-7 place-items-center rounded-lg text-white/35 hover:bg-white/[0.08] hover:text-white/70").label("Remove").on_click(act(Clipboard::remove)).child(icon("Trash2", 13.0))),
        );
    let text = item.text.clone();
    pick_up(cx, row, move |_| app.invoke("text:drag", vec![json!(text)]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::desk::Desk;
    use crate::data::system::clipboard;
    use blobi_ui::geom::pt;

    #[test]
    fn long_text_is_cut_where_it_was() {
        assert_eq!(preview("short", 5), "short");
        assert_eq!(preview("longer", 5), "longe…");
        assert_eq!(preview("ab😀cd", 3), "ab…");
    }

    fn desk() -> Desk {
        let list = json!([{ "id": "a", "text": "npm run build", "pinned": true, "at": 1 }, { "id": "b", "text": "hello", "pinned": false, "at": 2 }]);
        Desk::new((600.0, 600.0), json!({ "clipboard:list": list }), |cx| {
            let (c, open, anchor) = (clipboard(cx), cx.state(|| true), cx.handle());
            let shut = open.clone();
            div("h-full").child(div("absolute left-[300px] top-0 h-4 w-4").handle(&anchor)).child(clipboard_flyout(cx, open.get(), move || shut.set(false), &c, &anchor, Side::Bottom))
        })
    }

    #[test]
    fn a_press_copies_and_says_so_for_a_moment() {
        let mut d = desk();
        d.wait(1.0);
        d.press("hello");
        assert_eq!(d.calls("clipboard:copy"), [json!(["b"])]);
        assert!(d.says("Copied"));
        d.wait(1.0);
        assert!(!d.says("Copied"));
        d.press("Unpin");
        d.press("Clear");
        assert_eq!((d.calls("clipboard:pin").len(), d.calls("clipboard:clear").len()), (1, 1));
        d.press("Close");
        d.wait(1.0);
        assert!(!d.says("hello"));
    }

    #[test]
    fn dragging_a_row_takes_its_text_along_and_copies_nothing() {
        let mut d = desk();
        d.wait(1.0);
        let at = d.page.lines().into_iter().find(|l| l.0 == "hello").unwrap().1.center();
        d.page.down(at, Button::Left, Mods::default());
        d.page.pointer(Some(pt(at.x + 3.0, at.y)), Mods::default());
        assert!(d.calls("text:drag").is_empty());
        d.page.pointer(Some(pt(at.x + 9.0, at.y)), Mods::default());
        d.page.up(pt(at.x + 9.0, at.y), Button::Left, Mods::default());
        assert_eq!(d.calls("text:drag"), [json!(["hello"])]);
        assert!(d.calls("clipboard:copy").is_empty());
    }
}
