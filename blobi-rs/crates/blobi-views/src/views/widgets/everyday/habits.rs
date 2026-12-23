//! Habits: what to do every day, ticked off, with how long it has been kept up.
use super::super::WidgetData;
use crate::data::planner::{day_key, Habit, MAX_HABITS};
use crate::data::{new_id, stored};
use crate::kit::widgets::SizeKey;
use crate::kit::*;
use blobi_ui::ui::*;

pub fn habits(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("HabitsWidget");
    let size = widget_size(cx, SizeKey::M);
    let today = cx.now(Every::Minute).date_naive();
    let key = day_key(today);
    let kept = stored(cx, "habits", Vec::<Habit>::new);
    let habits = kept.get();
    let draft = cx.state(String::new);

    let small = size == SizeKey::S;
    let rows = match size {
        SizeKey::L => 7,
        SizeKey::M => 3,
        _ => 2,
    };

    let row = |habit: &Habit| {
        let done = habit.days.contains(&key);
        let run = habit.streak(today);
        let (tick, remove) = ((kept.clone(), habit.id.clone()), (kept.clone(), habit.id.clone()));
        let mark = span("grid place-items-center")
            .key("check")
            .initial(pose().opacity(0).scale(0.92))
            .animate(pose().opacity(1).scale(1))
            .exit(pose().opacity(0).scale(0.92))
            .transition(press())
            .child(icon_stroke("Check", 13.0, 3.2));
        div("group flex min-w-0 items-center gap-1.5")
            .key(&habit.id)
            .child(
                button("grid h-[22px] w-[22px] shrink-0 place-items-center rounded-full border-2 transition-[background-color,border-color,color,transform] duration-150 ease-out")
                    .class(if done { "border-ios-green bg-ios-green text-black" } else { "border-white/30 text-transparent hover:border-white/60" })
                    .label(format!("{}: {}", habit.name, if done { "done today, tap to undo" } else { "mark done today" }))
                    .pressed(done)
                    .while_tap(pose().scale(0.96))
                    .transition(press())
                    .on_click(move |_| tick.0.update(|l| l.iter_mut().filter(|h| h.id == tick.1).for_each(|h| h.toggle(today))))
                    .child(presence(Leave::Wait).skip_first().child(done.then_some(mark))),
            )
            .child(span("t-callout min-w-0 flex-1 truncate !font-medium").class(if done { "text-white/55" } else { "text-white" }).child(&habit.name))
            .child((!small).then(|| {
                span("flex shrink-0 gap-[3px]")
                    .children(habit.last_days(today, 7).into_iter().map(|(d, done)| span("h-[7px] w-[7px] rounded-full").class(if done { "bg-ios-green" } else { "bg-white/[0.16]" }).key(day_key(d))))
            }))
            .child(
                span("inline-flex w-[26px] shrink-0 items-center justify-end gap-0.5 text-[11px] font-semibold leading-none text-ios-orange")
                    .title(format!("{run} day streak"))
                    .child((run > 0).then(|| icon_stroke("Flame", 11.0, 2.4).attr("fill", "currentColor")))
                    .child((run > 0).then(|| run.to_string())),
            )
            .child((!small).then(|| {
                button("grid h-[16px] w-[16px] shrink-0 place-items-center rounded-full text-white/30 opacity-0 transition-opacity hover:text-white focus-visible:opacity-100 group-hover:opacity-100")
                    .label(format!("Remove {}", habit.name))
                    .on_click(move |_| remove.0.update(|l| l.retain(|h| h.id != remove.1)))
                    .child(icon_stroke("X", 11.0, 2.6))
            }))
    };

    let field = || {
        let add = {
            let (kept, draft) = (kept.clone(), draft.clone());
            move || {
                let name = draft.get().trim().to_string();
                if !name.is_empty() && kept.value_with(Vec::len) < MAX_HABITS {
                    kept.update(|l| l.push(Habit { id: new_id(), name, days: Vec::new() }));
                    draft.set(String::new());
                }
            }
        };
        let (enter, typed) = (add.clone(), draft.get());
        let empty = typed.trim().is_empty();
        let draft = draft.clone();
        form("flex items-center gap-1.5")
            .child(
                input(typed, "t-callout h-[24px] min-w-0 flex-1 rounded-[8px] bg-white/[0.08] px-2 !font-normal text-white outline-none placeholder:text-white/45 focus:bg-white/[0.12]")
                    .label("New habit")
                    .max_length(28)
                    .placeholder("New habit")
                    .on_change(move |s| draft.set(s))
                    .on_key(move |ev| {
                        ev.stop();
                        if ev.is("Enter") {
                            enter();
                        }
                    }),
            )
            .child(
                button("grid h-[24px] w-[24px] shrink-0 place-items-center rounded-full bg-white/[0.14] text-white transition-opacity disabled:opacity-35")
                    .label("Add habit")
                    .disabled(empty)
                    .on_click(move |_| add())
                    .child(icon_stroke("Plus", 13.0, 2.6)),
            )
    };

    let done = habits.iter().filter(|h| h.days.contains(&key)).count();
    frame(size).class(if small { "!p-2.5" } else { "" }).view(
        cx,
        div("flex h-full flex-col")
            .stop_clicks()
            .child(
                div("flex items-baseline justify-between")
                    .child(title("var(--color-ios-green)", "Habits"))
                    .child((!habits.is_empty()).then(|| span("t-caption").child(done.to_string()).child("/").child(habits.len().to_string()).child(" today"))),
            )
            .child(
                div("mt-1.5 flex min-h-0 flex-1 flex-col")
                    .class(if habits.len() > rows && size != SizeKey::L { "justify-start gap-1" } else { "justify-around" })
                    .class("overflow-hidden")
                    .child(habits.is_empty().then(|| span("t-callout !font-normal leading-snug text-white/65").child("Add something you want to do every day.")))
                    .children(habits.iter().take(rows).map(row)),
            )
            .child((habits.len() < MAX_HABITS && (!small || habits.len() < 2)).then(|| div("mt-1").child(field()))),
    )
}
