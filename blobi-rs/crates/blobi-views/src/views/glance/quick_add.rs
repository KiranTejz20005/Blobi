//! A task typed straight into a card (`QuickAdd.tsx`).
use crate::data::planner::Tasks;
use blobi_ui::ui::*;

/// Enter adds it, Escape or clicking away closes it, so the card is never left in an editing state.
/// The field grows line by line as the words wrap (a task is one thought, so there are no new
/// lines in it), and scrolls past a few.
pub fn quick_add(cx: &Cx, tasks: &Tasks, class: &str, done: impl Fn() + Clone + 'static) -> Node {
    let cx = &cx.scope("QuickAdd");
    let draft = cx.state(String::new);
    let (typed, tasks, left) = (draft.clone(), tasks.clone(), done.clone());
    textarea(draft.get(), 1, format!("max-h-[64px] w-full min-w-0 resize-none overflow-y-auto break-words bg-transparent text-[13px] font-medium leading-snug text-white outline-none [field-sizing:content] [scrollbar-width:none] placeholder:text-white/50 {class}"))
        .grows()
        .autofocus()
        .max_length(200)
        .placeholder("Add a task")
        .on_change(move |s| typed.set(s.replace('\n', " ")))
        .on_click(|ev| ev.stop())
        .on_blur(move |_| left())
        .on_key(move |ev| {
            if ev.is("Enter") {
                ev.prevent();
                tasks.add(&draft.get());
                done();
            } else if ev.is("Escape") {
                // Closes this, not the notch around it.
                ev.stop();
                done();
            }
        })
}
