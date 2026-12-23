//! The changes an agent made to its files, line by line (`widgets/DiffCardView.tsx`).
use crate::data::agents::{FileDiff, Kind};
use crate::data::flow::copy_text;
use blobi_ui::ui::*;
use std::rc::Rc;

pub(super) fn apple_spring() -> Trans {
    spring(420.0, 30.0)
}

/// `on_open_file` is given the path; without it there is nothing to open files with, and no button.
pub fn diff_card(cx: &Cx, diffs: &[FileDiff], initial: usize, on_back: impl Fn() + 'static, on_open_file: Option<Rc<dyn Fn(&str, Option<i64>)>>) -> Node {
    let cx = &cx.scope("DiffCardView");
    let selected = cx.state(|| initial.min(diffs.len().saturating_sub(1)));
    let copied = cx.state(|| false);
    let Some(diff) = diffs.get(selected.get()) else {
        return div("flex flex-col items-center justify-center h-64 text-center px-4")
            .child(icon("FileCode", 32.0).class("w-8 h-8 text-white/30 mb-2"))
            .child(p("text-sm font-medium text-white/70").child("No file diffs available"))
            .child(button("mt-4 px-3 py-1.5 text-xs bg-white/10 hover:bg-white/15 text-white rounded-full transition-colors").on_click(move |_| on_back()).child("Go Back"));
    };
    let open = |class: &'static str| {
        on_open_file.clone().map(|open| {
            let path = diff.path.clone();
            button(class).on_click(move |_| open(&path, None))
        })
    };
    let copy = {
        let (app, path, copied) = (cx.app(), diff.path.clone(), copied.clone());
        move |_: &mut Ev| {
            copy_text(&app, &path);
            copied.set(true);
            let copied = copied.clone();
            app.after(2.0, move || copied.set(false));
        }
    };

    let header = div("flex items-center justify-between gap-2 px-3 py-2.5 border-b border-white/[0.08] bg-[#141418]/90 backdrop-blur-2xl shrink-0")
        .child(
            div("flex items-center gap-2 min-w-0")
                .child(
                    button("flex items-center gap-1 px-2.5 py-1 rounded-full text-[11px] font-medium text-white/75 bg-white/[0.06] hover:bg-white/[0.12] hover:text-white active:scale-95 transition-all cursor-pointer")
                        .title("Back to Agent view")
                        .on_click(move |_| on_back())
                        .child(icon("ChevronLeft", 14.0).class("w-3.5 h-3.5"))
                        .child(span("").child("Back")),
                )
                .child(div("h-3.5 w-px bg-white/15"))
                .child(
                    div("flex items-center gap-1.5 min-w-0")
                        .child(div("w-5 h-5 rounded-md bg-blue-500/15 border border-blue-500/25 flex items-center justify-center shrink-0").child(icon("FileCode", 12.0).class("w-3 h-3 text-blue-400")))
                        .child(span("font-semibold text-[12px] tracking-tight truncate text-white").title(diff.path.clone()).child(&diff.file_name)),
                )
                .child(
                    div("flex items-center gap-1 shrink-0 font-mono text-[10.5px] font-semibold")
                        .child((diff.added > 0).then(|| span("px-1.5 py-0.2 rounded-full bg-emerald-500/15 text-emerald-400 border border-emerald-500/25").child("+").child(diff.added.to_string())))
                        .child((diff.removed > 0).then(|| span("px-1.5 py-0.2 rounded-full bg-rose-500/15 text-rose-400 border border-rose-500/25").child("−").child(diff.removed.to_string()))),
                ),
        )
        .child(
            div("flex items-center gap-1.5 shrink-0")
                .child(
                    button("flex items-center gap-1 px-2.5 py-1 rounded-full text-[11px] font-medium text-white/60 bg-white/[0.04] hover:bg-white/[0.1] hover:text-white transition-all cursor-pointer")
                        .title("Copy file path")
                        .on_click(copy)
                        .child(if copied.get() { icon("Check", 14.0).class("w-3.5 h-3.5 text-emerald-400") } else { icon("Copy", 14.0).class("w-3.5 h-3.5") })
                        .child(span("").child(if copied.get() { "Copied" } else { "Path" })),
                )
                .child(
                    open("flex items-center gap-1.5 px-3 py-1 rounded-full text-[11px] font-semibold bg-white text-black hover:bg-white/90 active:scale-95 transition-all shadow-xs cursor-pointer")
                        .map(|b| b.title("Open file in Visual Studio Code").child(span("").child("VS Code")).child(icon("ExternalLink", 12.0).class("w-3 h-3"))),
                ),
        );

    let tabs = (diffs.len() > 1).then(|| {
        div("flex items-center gap-1.5 px-2.5 py-1.5 overflow-x-auto border-b border-white/[0.06] bg-black/30 shrink-0 no-scrollbar").children(diffs.iter().enumerate().map(|(i, d)| {
            let look = if i == selected.get() { "bg-white/15 text-white shadow-xs border border-white/20" } else { "text-white/60 hover:text-white hover:bg-white/5 border border-transparent" };
            let select = selected.clone();
            let tab = button(format!("flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11px] font-medium transition-all shrink-0 cursor-pointer {look}")).on_click(move |_| select.set(i));
            let tab = if d.id.is_empty() { tab.key(i) } else { tab.key(&d.id) };
            tab.child(span("truncate max-w-[120px]").child(&d.file_name))
                .child(span("font-mono text-[10px] text-emerald-400").child("+").child(d.added.to_string()))
                .child(span("font-mono text-[10px] text-rose-400").child("−").child(d.removed.to_string()))
        }))
    });

    let content = if diff.too_large {
        div("flex flex-col items-center justify-center p-8 text-center")
            .child(span("text-white/90 font-medium mb-1").child("Large file diff"))
            .child(
                p("text-white/50 text-xs max-w-sm mb-3")
                    .child("This change exceeds the in-notch live viewer limit (")
                    .child(diff.added.to_string())
                    .child(" additions, ")
                    .child(diff.removed.to_string())
                    .child(" deletions)."),
            )
            .child(open("px-3.5 py-1.5 bg-white text-black rounded-full text-xs font-semibold hover:bg-white/90 active:scale-95 transition-all shadow-xs").map(|b| b.child("Open in Editor to view full diff")))
    } else if diff.hunks.iter().all(|h| h.lines.is_empty()) {
        div("flex items-center justify-center p-8 text-center text-white/50 text-xs").child("No line changes recorded for this file")
    } else {
        div("min-w-full").children(diff.hunks.iter().enumerate().map(|(i, h)| {
            div("mb-3 last:mb-0 rounded-[10px] overflow-hidden border border-white/[0.06]")
                .key(i)
                .child(div("px-2.5 py-1 bg-white/[0.04] text-white/40 text-[10px] font-mono select-none").child("@@ -").child(h.orig_start.to_string()).child(" +").child(h.new_start.to_string()).child(" @@"))
                .children(h.lines.iter().enumerate().map(|(i, l)| {
                    let (row, sign, color) = match l.kind {
                        Kind::Added => ("bg-emerald-500/12 text-emerald-200", "+", "text-emerald-400"),
                        Kind::Removed => ("bg-rose-500/12 text-rose-200", "−", "text-rose-400"),
                        Kind::Context => ("text-white/75 hover:bg-white/[0.02]", " ", "text-white/20"),
                    };
                    let number = |n: i64| span("w-8 shrink-0 text-right pr-2 text-white/25 select-none text-[10px]").child(if n > 0 { n.to_string() } else { String::new() });
                    div(format!("flex items-start px-2 py-0.5 transition-colors {row}"))
                        .key(i)
                        .child(number(l.orig_line))
                        .child(number(l.new_line))
                        .child(span(format!("w-4 shrink-0 text-center select-none font-bold {color}")).child(sign))
                        .child(span("flex-1 whitespace-pre-wrap break-all pr-2 font-mono").child(if l.text.is_empty() { " " } else { &l.text }))
                }))
        }))
    };

    div("flex flex-col h-full w-full max-h-[380px] text-white select-none overflow-hidden")
        .initial(pose().opacity(0).y(10).scale(0.98))
        .animate(pose().opacity(1).y(0).scale(1))
        .exit(pose().opacity(0).y(-10).scale(0.98))
        .transition(apple_spring())
        .child(header)
        .child(tabs)
        .child(div("flex-1 overflow-y-auto overflow-x-auto font-mono text-[11.5px] leading-relaxed p-2.5 select-text bg-[#0c0c0e] divide-y divide-white/[0.04]").child(content))
}
