//! The desk (`widgets/DeskView.tsx`): the companion, always in Focus since this is where the work
//! happens, beside the whole task list.
use crate::data::planner::{Task, Tasks};
use crate::kit::TILE;
use crate::views::notch::chassis::{CHROME_X, CHROME_Y};
use blobi_ui::ui::*;
use std::rc::Rc;

pub const DESK_WIDTH: f32 = 696.0 + CHROME_X;
pub const DESK_HEIGHT: f32 = CHROME_Y + TILE;

/// How each piece arrives, `delay` after the desk does.
fn rises(n: Node, delay: f32) -> Node {
    n.initial(pose().opacity(0).y(10).blur(4)).animate(shown().with(spring(320.0, 30.0).delay(delay)))
}
fn shown() -> Pose {
    pose().opacity(1).y(0).blur(0)
}

fn row(task: &Task, tasks: &Tasks, accent: &str) -> Node {
    let (all, id, done) = (tasks.clone(), task.id.clone(), task.done);
    let (del, del_id) = (tasks.clone(), task.id.clone());
    div("group -mx-2 flex min-h-[30px] cursor-pointer items-start gap-3 px-2 py-[7px]")
        .css(format!("--accent:{accent}"))
        .layout()
        .initial(pose().opacity(0).y(10).blur(4))
        .animate(shown().with(spring(320.0, 30.0)))
        .exit(pose().opacity(0).x(12))
        // The whole row ticks; its circle lights up while the pointer is anywhere on it.
        .on_click(move |_| all.toggle(&id))
        .child(
            span("mt-[1px] grid h-[15px] w-[15px] shrink-0 place-items-center rounded-full border transition-colors")
                .class(if done { "border-white/60 bg-white/60" } else { "border-white/30 group-hover:border-[var(--accent)] group-hover:bg-[color-mix(in_srgb,var(--accent)_25%,transparent)]" })
                .label(if done { "Mark as not done" } else { "Mark as done" })
                .child(done.then(|| icon_stroke("Check", 9.0, 3.0).class("text-black"))),
        )
        .child(
            span("min-w-0 flex-1 break-words text-[13.5px] leading-snug")
                .class(if done { "text-white/50 line-through" } else { "text-white/90" })
                .child(&task.label),
        )
        .child(
            button("mt-[-3px] -mr-1 grid h-[24px] w-[24px] place-items-center rounded-full opacity-0 transition-all hover:bg-white/[0.08] focus-visible:opacity-100 group-hover:opacity-100 group-focus-within:opacity-100 focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-1")
                .label("Delete task")
                .on_click(move |ev| {
                    ev.stop();
                    del.remove(&del_id);
                })
                .child(icon_stroke("X", 12.0, 2.0).class("text-white/60 hover:text-white")),
        )
}

fn list(cx: &Cx, tasks: &Tasks, accent: &str) -> Node {
    let cx = &cx.scope("Tasks");
    let draft = cx.state(String::new);
    let show_done = cx.state(|| false);
    let born = cx.state(|| cx.app().seconds());
    let (done, open): (Vec<Task>, Vec<Task>) = tasks.all().into_iter().partition(|t| t.done);
    let (typed, sent, store) = (draft.clone(), draft.clone(), tasks.clone());
    let line = div("flex min-h-[34px] items-start gap-2.5 border-b border-white/[0.1] py-[8px] transition-colors focus-within:border-white/40")
        .child(icon_stroke("Plus", 13.0, 2.2).class("mt-[3px] shrink-0 text-white/50"))
        .child(
            textarea(draft.get(), 1, "max-h-[80px] min-w-0 flex-1 resize-none overflow-y-auto break-words bg-transparent text-[13.5px] leading-snug text-white outline-none [field-sizing:content] [scrollbar-width:none] placeholder:text-white/50")
                .grows()
                .css(format!("caret-color:{accent}"))
                .max_length(200)
                .placeholder("What needs doing")
                .on_change(move |v| typed.set(v.replace('\n', " ")))
                .on_key(move |ev| {
                    if ev.is("Enter") {
                        ev.prevent();
                        store.add(&sent.get());
                        sent.set(String::new());
                    }
                }),
        )
        .child((!open.is_empty()).then(|| span("text-[11px] tabular-nums text-white/50").child(open.len().to_string())));

    let shown = show_done.get();
    let rows = open.iter().chain(done.iter().filter(|_| shown)).map(|t| row(t, tasks, accent).key(t.id.clone()));
    let none = (open.is_empty() && !shown).then(|| {
        // Third in line as the desk arrives; at once when the last task goes.
        let delay = if cx.app().seconds() - born.get() < 0.1 { 0.19 } else { 0.0 };
        rises(p("pt-2 text-[13px] text-white/65"), delay).child("Nothing left. Type the next thing above.")
    });
    let folded = (!done.is_empty()).then(|| {
        let (flip, store) = (show_done.clone(), tasks.clone());
        div("mt-1 flex items-center gap-3 text-[11px] text-white/65")
            .child(button("transition-colors hover:text-white").on_click(move |_| flip.toggle()).child(done.len().to_string()).child(" done").child(shown.then_some(" · hide")))
            .child(button("transition-colors hover:text-white").on_click(move |_| store.change(|t| t.retain(|t| !t.done))).child("clear"))
    });
    div("flex min-h-0 min-w-0 flex-1 flex-col")
        .stop_clicks()
        .child(rises(line, 0.145))
        // Fades out at its bottom edge rather than cutting a row.
        .child(div("mt-1.5 min-h-0 flex-1 overflow-y-auto pr-1 [mask-image:linear-gradient(to_bottom,black_calc(100%-18px),transparent)]").child(presence(Leave::Sync).skip_first().children(rows)).child(none))
        .child(folded)
}

/// `companion` is the companion's card, in Focus; it is told whether its lengths are open, and what
/// opens and closes them.
pub fn desk_view(cx: &Cx, tasks: &Tasks, accent: &str, companion: impl FnOnce(&Cx, bool, Rc<dyn Fn()>) -> Node) -> Node {
    let cx = &cx.scope("DeskView");
    let lengths = cx.state(|| false);
    let flip = lengths.clone();
    let card = companion(cx, lengths.get(), Rc::new(move || flip.toggle()));
    div("flex h-full flex-col").child(
        // The list fills the row so that it is what scrolls; the scene keeps its own height.
        div("flex min-h-0 flex-1 items-stretch gap-8").child(rises(div("shrink-0 self-start"), 0.05).child(card)).child(list(cx, tasks, accent)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::desk::Desk;
    use crate::data::planner::tasks;
    use serde_json::{json, Value};

    #[test]
    fn tasks_are_written_ticked_and_cleared() {
        let list = json!([{ "id": "a", "label": "Ship it", "done": false }, { "id": "b", "label": "Old one", "done": true }]);
        let mut d = Desk::new((696.0, 136.0), json!({ "store:get": list }), |cx| desk_view(cx, &tasks(cx), "#ffffff", |_, _, _| div("w-[236px]")));
        d.wait(1.0);
        assert!(d.says("Ship it") && !d.says("Old one"));
        d.press("Ship it");
        let saved = |d: &Desk| d.calls("store:set").pop().map(|c| c[1].clone()).unwrap_or(Value::Null);
        assert_eq!(saved(&d)[0]["done"], true);
        d.wait(1.0);
        assert!(d.says("Nothing left"));
        d.press("clear");
        assert_eq!(saved(&d), json!([]));
    }
}
