//! An agent needs an answer: the notch opens on this alone (`widgets/AgentAskView.tsx`).
use crate::data::agents::{Question, Session};
use crate::kit::*;
use crate::views::companion::{blobling, bubble, request as in_words, Blobling, Mood, ASKING, ASKING_DIM};
use blobi_ui::ui::*;
use std::collections::HashMap;
use std::rc::Rc;

pub type Answers = HashMap<String, String>;

pub const AGENT_ASK_WIDTH: f32 = 448.0;
/// More than anyone types into one line, and less than would choke the hook that carries it.
const MAX_TYPED: usize = 2000;

/// What is sent for a question: the labels picked, in the order they are offered, then the words
/// typed. Claude Code takes several as one line with ", " between them. None while there is nothing.
pub fn joined(q: &Question, picked: &[String], typed: &str) -> Option<String> {
    let labels = q.options.iter().map(|o| &*o.label).filter(|l| picked.iter().any(|p| p == l));
    let all: Vec<&str> = labels.chain([typed.trim()]).filter(|w| !w.is_empty()).collect();
    (!all.is_empty()).then(|| all.join(", "))
}
/// Picks `label`, or lets it go.
pub fn toggled(picked: &mut Vec<String>, label: &str) {
    match picked.iter().position(|p| p == label) {
        Some(i) => drop(picked.remove(i)),
        None => picked.push(label.into()),
    }
}

/// The notch's height for this request: a permission has its command and two buttons; a question
/// has its text, as many rows of answers as the longest of its questions offers, and the line to
/// type another.
pub fn agent_ask_height(session: &Session) -> f32 {
    let Some(questions) = session.pending.as_ref().and_then(|p| p.questions.as_ref()) else { return 152.0 };
    let rows = questions.iter().map(|q| q.options.len().min(4).div_ceil(2)).max().unwrap_or(0);
    138.0 + rows as f32 * 34.0
}

/// A question lists the answers Claude offers as buttons (several questions go one at a time), over
/// a line to type an answer of one's own; a permission shows what it wants to run, with Allow and
/// Deny. One press and it is sent, and the notch folds away; only where several answers may be
/// picked does it wait for Send. Later leaves it unanswered, with the circle still asking.
/// `others` is how many other sessions are also waiting.
pub fn agent_ask(cx: &Cx, session: &Session, others: usize, on_decide: impl Fn(&str, bool, Option<&Answers>) + 'static, on_later: impl Fn() + 'static) -> Node {
    let Some(request) = &session.pending else { return nothing() };
    // Another request starts over.
    let cx = &cx.scope("AgentAskView").scope(&request.id);
    let step = cx.state(|| 0usize);
    let answers = cx.state(Answers::new);
    let sent = cx.state(|| false);
    // For the question on show: what is picked, where several may be, and what is typed.
    let picked = cx.state(Vec::<String>::new);
    let typed = cx.state(String::new);
    let field = cx.handle();

    let questions = request.questions.as_deref().unwrap_or_default();
    let question = questions.get(step.get().min(questions.len().saturating_sub(1)));

    let send: Rc<dyn Fn(bool, Option<&Answers>)> = {
        let (id, sent) = (request.id.clone(), sent.clone());
        Rc::new(move |allow, given| {
            sent.set(true);
            on_decide(&id, allow, given);
        })
    };

    // The one that asks, until it has its answer.
    let mood = if sent.get() { Mood::Happy } else { Mood::Asking };
    let glyph = div("relative shrink-0")
        .css("align-self:center")
        .initial(pose().scale(0.3).opacity(0).y(20))
        .animate(pose().scale(1).opacity(1).y(0))
        .transition(pop())
        .child(span("absolute rounded-full").css(format!("left:-16px;top:-16px;right:-16px;bottom:-16px;background:radial-gradient(circle, {ASKING}33 0%, {ASKING}00 68%)")))
        .child(blobling(cx, Blobling { source: session.source, mood, size: 68.0, alive: true }));
    let what = question.map_or(request.tool.as_str(), |q| if q.header.is_empty() { "Question" } else { &q.header });
    let head = div("flex items-center gap-1.5 text-[11px] leading-none")
        .child(span("truncate font-semibold").css(format!("color:{ASKING}")).child(&session.name))
        .child(span("shrink-0 text-white/45").child("· ").child(what))
        .child((others > 0).then(|| span("shrink-0 text-white/45").child("· +").child(others.to_string()).child(" more")))
        .child((!sent.get()).then(|| button("ml-auto shrink-0 rounded-full px-1.5 py-1 font-medium text-white/45 transition-colors hover:text-white").on_click(move |_| on_later()).child("Later")));

    let ask = if sent.get() {
        div("flex flex-1 items-center")
            .key("sent")
            .initial(pose().opacity(0).scale(0.9))
            .animate(pose().opacity(1).scale(1))
            .transition(body())
            .child(bubble("rounded-[16px] px-3.5 py-2.5", "#212126", 14.0).child(span("block text-[14px] font-semibold text-white").child(format!("Sent to {}", session.source.name()))))
    } else if let Some(q) = question {
        let last = step.get() + 1 >= questions.len();
        let answer: Rc<dyn Fn(String)> = {
            let (step, answers, send, question) = (step.clone(), answers.clone(), send.clone(), q.question.clone());
            let (picked, typed) = (picked.clone(), typed.clone());
            Rc::new(move |with| {
                answers.quiet(|a| a.insert(question.clone(), with));
                if last {
                    return send(true, Some(&answers.get()));
                }
                picked.put(Vec::new());
                typed.put(String::new());
                step.update(|s| *s += 1)
            })
        };
        let several = q.multi_select;
        let choices = (!q.options.is_empty()).then(|| {
            div("grid grid-cols-2 gap-1.5").children(q.options.iter().take(4).enumerate().map(|(i, o)| {
                let on = several && picked.with(|p| p.contains(&o.label));
                let (answer, picked, label) = (answer.clone(), picked.clone(), o.label.clone());
                let b = button("h-[28px] truncate rounded-full px-3.5 text-left text-[12.5px] font-semibold transition-colors")
                    .class(if on { "bg-white text-black hover:bg-white/90" } else { "bg-white/[0.1] text-white hover:bg-white/[0.18]" })
                    .key(&o.label)
                    .on_click(move |_| if several { picked.update(|p| toggled(p, &label)) } else { answer(label.clone()) })
                    .initial(pose().opacity(0).y(8).scale(0.95))
                    .animate(pose().opacity(1).y(0).scale(1))
                    .while_tap(pose().scale(0.96))
                    .transition(body().delay(0.06 + i as f32 * 0.04))
                    .child(&o.label);
                let b = if several { b.pressed(on) } else { b };
                if o.description.is_empty() {
                    b
                } else {
                    b.title(o.description.clone())
                }
            }))
        });
        let ready = joined(q, &picked.get(), &typed.get());
        let submit = {
            let (q, picked, typed) = (q.clone(), picked.clone(), typed.clone());
            move || {
                if let Some(with) = joined(&q, &picked.get(), &typed.get()) {
                    answer(with);
                }
            }
        };
        let own = {
            let (typed, submit, leave) = (typed.clone(), submit.clone(), field.clone());
            // It does not take the keyboard by itself: the notch opened over whatever is being typed.
            input(
                typed.get(),
                "h-[28px] min-w-0 flex-1 rounded-full border border-white/[0.1] bg-white/[0.05] px-3.5 text-[12px] font-medium text-white outline-none transition-colors placeholder:text-white/40 focus:border-white/35",
            )
            .handle(&field)
            .label("Your own answer")
            .placeholder(match (q.options.is_empty(), several) {
                (true, _) => "Type your answer",
                (_, true) => "Add your own answer",
                _ => "Or type your own answer",
            })
            .max_length(MAX_TYPED)
            .on_change(move |v| typed.set(v))
            .on_key(move |ev| {
                if ev.is("Enter") {
                    ev.prevent();
                    submit();
                } else if ev.is("Escape") {
                    // Leaves the line, not the notch around it.
                    ev.stop();
                    leave.blur();
                }
            })
        };
        let go = button("h-[28px] shrink-0 rounded-full px-4 text-[12.5px] font-semibold transition-colors")
            .class(if ready.is_some() { "text-black" } else { "bg-white/[0.08] text-white/30" })
            .css(if ready.is_some() { format!("background:{ASKING}") } else { String::new() })
            .disabled(ready.is_none())
            .while_tap(pose().scale(0.95))
            .transition(body())
            .on_click(move |_| submit())
            .child(if last { "Send" } else { "Next" });
        let choices = div("mt-auto flex flex-col gap-1.5 pt-2").child(choices).child(div("flex items-center gap-1.5").child(own).child(go));
        div("flex min-h-0 flex-1 flex-col")
            .key(format!("q{}", step.get()))
            .initial(pose().opacity(0).x(14))
            .animate(pose().opacity(1).x(0))
            .exit(pose().opacity(0).x(-14).with(tween(0.12)))
            .transition(body())
            .child(bubble("mt-2 rounded-[16px] px-3.5 py-2.5", ASKING_DIM, 20.0).child(span("line-clamp-3 break-words text-[14px] font-semibold text-white").css("line-height:19px").child(&q.question)))
            .child(choices)
    } else {
        let decide = |name: &str, allow: bool, class: &'static str| {
            let send = send.clone();
            button(class).css(if allow { format!("background:{ASKING}") } else { String::new() }).while_tap(pose().scale(0.95)).transition(body()).on_click(move |_| send(allow, None)).child(name)
        };
        div("flex min-h-0 flex-1 flex-col")
            .key("permission")
            .initial(pose().opacity(0).y(6))
            .animate(pose().opacity(1).y(0))
            .transition(body())
            .child(bubble("mt-2 rounded-[16px] p-2.5", ASKING_DIM, 20.0).child(span("block px-1 text-[14px] font-semibold text-white").css("line-height:18px").child(in_words(&request.tool))).child(
                (!request.summary.is_empty()).then(|| p("mt-1.5 line-clamp-2 break-all rounded-[9px] bg-black/30 px-2.5 py-1.5 font-mono text-[11px] text-white/80").css("line-height:15px").child(&request.summary)),
            ))
            .child(div("mt-auto flex gap-1.5 pt-2").child(decide("Allow", true, "h-[28px] rounded-full px-5 text-[12.5px] font-semibold text-black transition-colors")).child(decide(
                "Deny",
                false,
                "h-[28px] rounded-full bg-white/[0.1] px-4 text-[12.5px] font-semibold text-white transition-colors hover:bg-white/[0.18]",
            )))
    };

    div("flex h-full gap-5").css("padding-left:10px").stop_clicks().child(glyph).child(div("flex min-w-0 flex-1 flex-col").child(head).child(presence(Leave::Wait).skip_first().child(ask)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::desk::Desk;
    use blobi_ui::ui::Mods;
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
        assert_eq!(agent_ask_height(&session(json!({ "id": "r", "tool": "Bash", "summary": "ls" }))), 152.0);
        let two = json!({ "id": "r", "questions": [question("a", &["1"], false), question("b", &["1", "2", "3"], false)] });
        assert_eq!(agent_ask_height(&session(two)), 206.0);
        let several = json!({ "id": "r", "questions": [question("a", &["1", "2", "3", "4"], true)] });
        assert_eq!(agent_ask_height(&session(several)), 206.0);
        let open = json!({ "id": "r", "questions": [question("a", &[], false)] });
        assert_eq!(agent_ask_height(&session(open)), 138.0);
    }

    #[test]
    fn several_are_picked_and_sent_in_the_order_offered() {
        let (mut d, decided) = desk(session(json!({ "id": "r", "questions": [question("Which ones?", &["Red", "Green", "Blue"], true)] })));
        d.wait(1.0);
        // Nothing picked, nothing to send.
        d.press("Send");
        assert!(decided.borrow().is_empty());
        for label in ["Blue", "Green", "Red", "Green"] {
            d.press(label);
        }
        assert!(decided.borrow().is_empty());
        d.focus("Your own answer");
        d.page.text("  and teal ");
        d.wait(0.1);
        d.press("Send");
        d.wait(1.0);
        assert_eq!(*decided.borrow(), [json!(["r", true, { "Which ones?": "Red, Blue, and teal" }])]);
    }

    #[test]
    fn typed_words_answer_and_do_not_follow_to_the_next_question() {
        let (mut d, decided) = desk(session(json!({ "id": "r", "questions": [question("Which one?", &["Left", "Right"], false), question("Why?", &[], false)] })));
        d.wait(1.0);
        d.focus("Your own answer");
        d.page.text("Straight on");
        d.page.key("Enter", false, Mods::default());
        d.wait(1.0);
        assert!(d.says("Why?") && !d.says("Straight on"));
        d.focus("Your own answer");
        d.page.key("Enter", false, Mods::default());
        d.wait(0.2);
        assert!(decided.borrow().is_empty());
        d.page.text("It is shorter");
        d.page.key("Enter", false, Mods::default());
        d.wait(1.0);
        assert_eq!(*decided.borrow(), [json!(["r", true, { "Which one?": "Straight on", "Why?": "It is shorter" }])]);
    }

    #[test]
    fn the_keyboard_is_only_taken_by_a_click_and_escape_gives_it_back() {
        let (mut d, decided) = desk(session(json!({ "id": "r", "questions": [question("Which one?", &["Left"], false)] })));
        d.wait(1.0);
        assert!(!d.page.typing());
        d.focus("Your own answer");
        assert!(d.page.typing());
        d.page.text("Hm");
        d.page.key("Escape", false, Mods::default());
        d.wait(0.1);
        assert!(!d.page.typing() && decided.borrow().is_empty());
        // What was typed is still there to send.
        d.press("Send");
        assert_eq!(*decided.borrow(), [json!(["r", true, { "Which one?": "Hm" }])]);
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
