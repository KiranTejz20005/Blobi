//! An agent needs an answer: the notch opens on this alone (`widgets/AgentAskView.tsx`).
use crate::data::agents::Session;
use crate::kit::*;
use crate::views::companion::{claude_glyph, Burst, ASKING};
use blobi_ui::ui::*;
use std::collections::HashMap;
use std::rc::Rc;

pub type Answers = HashMap<String, String>;

pub const AGENT_ASK_WIDTH: f32 = 448.0;

/// The notch's height for this request: a permission has its command and two buttons; a question
/// has its text and as many rows of answers as the longest of its questions offers.
pub fn agent_ask_height(session: &Session) -> f32 {
    let Some(questions) = session.pending.as_ref().and_then(|p| p.questions.as_ref()) else { return 140.0 };
    let rows = questions.iter().map(|q| if q.multi_select { 1 } else { q.options.len().min(4).div_ceil(2) }).max().unwrap_or(0);
    96.0 + rows as f32 * 34.0
}

/// A question lists the answers Claude offers as buttons (several questions go one at a time); a
/// permission shows what it wants to run, with Allow and Deny. Either way, one press and it is
/// sent, and the notch folds away. Later leaves it unanswered, with the circle still asking.
/// `others` is how many other sessions are also waiting.
pub fn agent_ask(cx: &Cx, session: &Session, others: usize, on_decide: impl Fn(&str, bool, Option<&Answers>) + 'static, on_later: impl Fn() + 'static) -> Node {
    let Some(request) = &session.pending else { return nothing() };
    // Another request starts over.
    let cx = &cx.scope("AgentAskView").scope(&request.id);
    let step = cx.state(|| 0usize);
    let answers = cx.state(Answers::new);
    let sent = cx.state(|| false);

    let questions = request.questions.as_deref().unwrap_or_default();
    let question = questions.get(step.get().min(questions.len().saturating_sub(1)));

    let send: Rc<dyn Fn(bool, Option<&Answers>)> = {
        let (id, sent) = (request.id.clone(), sent.clone());
        Rc::new(move |allow, given| {
            sent.set(true);
            on_decide(&id, allow, given);
        })
    };

    let glyph = div("mt-0.5 grid h-[40px] w-[40px] shrink-0 place-items-center rounded-full bg-white/[0.07]")
        .initial(pose().scale(0.4).opacity(0).rotate(-40))
        .animate(pose().scale(1).opacity(1).rotate(0))
        .transition(pop())
        .child(claude_glyph(cx, 24.0, Burst::Asking, None));
    let what = question.map_or(request.tool.as_str(), |q| if q.header.is_empty() { "Question" } else { &q.header });
    let head = div("flex items-center gap-1.5 text-[11px] leading-none")
        .child(span("truncate font-semibold").css(format!("color:{ASKING}")).child(&session.name))
        .child(span("shrink-0 text-white/45").child("· ").child(what))
        .child((others > 0).then(|| span("shrink-0 text-white/45").child("· +").child(others.to_string()).child(" more")))
        .child(button("ml-auto shrink-0 rounded-full px-1.5 py-1 font-medium text-white/45 transition-colors hover:text-white").on_click(move |_| on_later()).child("Later"));

    let ask = if sent.get() {
        div("flex flex-1 items-center gap-2")
            .key("sent")
            .initial(pose().opacity(0).scale(0.9))
            .animate(pose().opacity(1).scale(1))
            .transition(body())
            .child(span("grid h-[22px] w-[22px] place-items-center rounded-full bg-[#34C759]").child(icon_stroke("Check", 13.0, 3.4).class("text-black")))
            .child(span("text-[14px] font-semibold text-white").child("Sent to Claude"))
    } else if let Some(q) = question {
        let last = step.get() + 1 >= questions.len();
        let choose = |label: &str| {
            let (step, answers, send) = (step.clone(), answers.clone(), send.clone());
            let (question, label) = (q.question.clone(), label.to_string());
            move |_: &mut Ev| {
                answers.quiet(|a| a.insert(question.clone(), label.clone()));
                if last {
                    send(true, Some(&answers.get()))
                } else {
                    step.update(|s| *s += 1)
                }
            }
        };
        let choices = if q.multi_select || q.options.is_empty() {
            p("mt-2 text-[12px] leading-snug text-white/55").child(if q.multi_select { "Pick several in the terminal." } else { "Answer in the terminal." })
        } else {
            div("mt-auto grid grid-cols-2 gap-1.5 pt-2").children(q.options.iter().take(4).enumerate().map(|(i, o)| {
                let b = button("h-[28px] truncate rounded-[10px] bg-white/[0.1] px-3 text-left text-[12.5px] font-semibold text-white transition-colors hover:bg-white/[0.18]")
                    .key(&o.label)
                    .on_click(choose(&o.label))
                    .initial(pose().opacity(0).y(8).scale(0.95))
                    .animate(pose().opacity(1).y(0).scale(1))
                    .while_tap(pose().scale(0.96))
                    .transition(body().delay(0.06 + i as f32 * 0.04))
                    .child(&o.label);
                if o.description.is_empty() {
                    b
                } else {
                    b.title(o.description.clone())
                }
            }))
        };
        div("flex min-h-0 flex-1 flex-col")
            .key(format!("q{}", step.get()))
            .initial(pose().opacity(0).x(14))
            .animate(pose().opacity(1).x(0))
            .exit(pose().opacity(0).x(-14).with(tween(0.12)))
            .transition(body())
            .child(p("mt-1.5 line-clamp-3 break-words text-[15px] font-semibold leading-snug tracking-[-0.01em] text-white").child(&q.question))
            .child(choices)
    } else {
        let decide = |name: &str, allow: bool, class: &'static str| {
            let send = send.clone();
            button(class).while_tap(pose().scale(0.95)).transition(body()).on_click(move |_| send(allow, None)).child(name)
        };
        div("flex min-h-0 flex-1 flex-col")
            .key("permission")
            .initial(pose().opacity(0).y(6))
            .animate(pose().opacity(1).y(0))
            .transition(body())
            .child(p("mt-1.5 text-[14px] font-semibold leading-tight text-white").child("Wants to use ").child(&request.tool))
            .child(p("mt-1.5 line-clamp-3 break-all rounded-[10px] bg-white/[0.06] px-2.5 py-1.5 font-mono text-[11px] leading-snug text-white/70").child(&request.summary))
            .child(div("mt-auto flex gap-1.5 pt-2").child(decide("Allow", true, "h-[28px] rounded-full bg-white px-4 text-[12.5px] font-semibold text-black transition-colors hover:bg-white/90")).child(decide(
                "Deny",
                false,
                "h-[28px] rounded-full bg-white/[0.1] px-4 text-[12.5px] font-semibold text-white transition-colors hover:bg-white/[0.18]",
            )))
    };

    div("flex h-full gap-3.5").stop_clicks().child(glyph).child(div("flex min-w-0 flex-1 flex-col").child(head).child(presence(Leave::Wait).skip_first().child(ask)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::desk::Desk;
    use serde_json::{json, Value};
    use std::cell::RefCell;

    fn session(pending: Value) -> Session {
        serde_json::from_value(json!({ "id": "s", "name": "blobi", "state": "waiting", "pending": pending })).unwrap()
    }
    fn question(text: &str, options: &[&str], several: bool) -> Value {
        json!({ "question": text, "header": "", "multiSelect": several, "options": options.iter().map(|o| json!({ "label": o, "description": "" })).collect::<Vec<_>>() })
    }
    fn desk(s: Session) -> (Desk, Rc<RefCell<Vec<Value>>>) {
        let decided = Rc::new(RefCell::new(Vec::new()));
        let out = decided.clone();
        let d = Desk::new((AGENT_ASK_WIDTH, 200.0), json!({}), move |cx| {
            let out = out.clone();
            agent_ask(cx, &s, 0, move |id, allow, a| out.borrow_mut().push(json!([id, allow, a])), || {})
        });
        (d, decided)
    }

    #[test]
    fn the_height_follows_the_longest_question() {
        assert_eq!(agent_ask_height(&session(json!({ "id": "r", "tool": "Bash", "summary": "ls" }))), 140.0);
        let two = json!({ "id": "r", "questions": [question("a", &["1"], false), question("b", &["1", "2", "3"], false)] });
        assert_eq!(agent_ask_height(&session(two)), 164.0);
        let several = json!({ "id": "r", "questions": [question("a", &["1", "2", "3", "4"], true)] });
        assert_eq!(agent_ask_height(&session(several)), 130.0);
    }

    #[test]
    fn questions_come_one_at_a_time_and_are_sent_together() {
        let (mut d, decided) = desk(session(json!({ "id": "r", "questions": [question("Which one?", &["Left", "Right"], false), question("How many?", &["Few", "Lots"], false)] })));
        d.wait(1.0);
        assert!(d.says("Which one?") && !d.says("How many?"));
        d.press("Right");
        d.wait(1.0);
        assert!(d.says("How many?") && decided.borrow().is_empty());
        d.press("Few");
        d.wait(1.0);
        assert!(d.says("Sent to Claude"));
        assert_eq!(*decided.borrow(), [json!(["r", true, { "Which one?": "Right", "How many?": "Few" }])]);
    }

    #[test]
    fn a_permission_is_allowed_or_denied() {
        let (mut d, decided) = desk(session(json!({ "id": "r", "tool": "Bash", "summary": "npm test" })));
        d.wait(1.0);
        d.press("Deny");
        assert_eq!(*decided.borrow(), [json!(["r", false, null])]);
    }
}
