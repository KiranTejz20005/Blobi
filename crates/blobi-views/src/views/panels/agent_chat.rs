//! A chat with a coding agent, and the changes it made (`widgets/AgentChatView.tsx`).
use super::agent_ask::{joined, toggled, Answers};
use super::diff_card::{apple_spring, diff_card};
use super::markdown::markdown;
use crate::data::agents::{FileDiff, Message, Pending, Role, Session, Source};
use crate::data::{now_ms, read};
use crate::kit::time::{local, say, Fmt};
use crate::views::companion::{arrives, blobling, bubble, busy, request, tint_of, Blobling, Mood, ASKING, ASKING_DIM};
use blobi_ui::ui::*;
use serde_json::{json, Value};
use std::rc::Rc;

pub const AGENT_CHAT_WIDTH: f32 = 620.0;
pub const AGENT_CHAT_HEIGHT: f32 = 460.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Chat,
    Diff,
}

/// The agent's colour and name.
fn source(s: Source) -> (&'static str, &'static str) {
    (tint_of(s), if s == Source::Claude { "Claude Code" } else { s.name() })
}

/// What the original passed down as callbacks.
type Decide = Rc<dyn Fn(&str, bool, Option<&Answers>)>;
type OpenFile = Rc<dyn Fn(&str, Option<i64>)>;

pub struct AgentChat {
    pub session: Option<Session>,
    pub sessions: Vec<Session>,
    pub initial_tab: Tab,
}

/// What the chat remembers, shared by its parts.
#[derive(Clone)]
struct Chat {
    app: App,
    tab: State<Tab>,
    messages: State<Vec<Message>>,
    diffs: State<Vec<FileDiff>>,
    picked: State<usize>,
    typed: State<String>,
    loading: State<bool>,
    sending: State<bool>,
    answering: State<bool>,
    /// The session as the last build of the view had it.
    session: State<Session>,
    feed: Handle,
}

impl Chat {
    fn id(&self) -> String {
        self.session.with(|s| s.id.clone())
    }

    /// Reads the chat and the changes again. An answer that comes after another session was picked is dropped.
    fn fetch(&self) {
        let id = self.id();
        let (me, asked) = (self.clone(), id.clone());
        self.app.ask("agents:transcript", vec![json!(id)], move |v| {
            if me.id() != asked {
                return;
            }
            let mut all: Vec<Message> = read(&v).unwrap_or_default();
            if all.is_empty() {
                me.session.with(|s| {
                    for (id, role, text) in [("init-0", Role::User, &s.title), ("init-1", Role::Assistant, &s.detail)] {
                        if !text.is_empty() {
                            all.push(Message { id: id.into(), role, text: text.clone(), timestamp: s.updated });
                        }
                    }
                });
            }
            me.messages.set(all);
            me.loading.set(false);
        });
        let (me, asked) = (self.clone(), id.clone());
        self.app.ask("agents:get-diffs", vec![json!(id)], move |v| {
            if me.id() != asked {
                return;
            }
            let found: Vec<FileDiff> = read(&v).unwrap_or_default();
            let own = || me.session.with(|s| s.diffs.clone().filter(|d| !d.is_empty()).or_else(|| s.latest_diff.clone().map(|d| vec![d])));
            if let Some(d) = Some(found).filter(|d| !d.is_empty()).or_else(own) {
                me.diffs.set(d);
            }
        });
    }

    fn to_end(&self) {
        self.feed.scroll_to(0.0, f32::MAX, true);
    }

    fn send(&self) {
        let text = self.typed.with(|t| t.trim().to_string());
        let id = self.id();
        if text.is_empty() || self.sending.get() || id.is_empty() {
            return;
        }
        self.typed.set(String::new());
        self.sending.set(true);
        let asked = self.session.with(|s| s.pending.is_some());
        if asked {
            self.answering.set(true);
        }
        let now = now_ms(&self.app);
        self.messages.update(|m| m.push(Message { id: format!("local-u-{now}"), role: Role::User, text: text.clone(), timestamp: now as f64 }));
        let me = self.clone();
        self.app.ask("agents:send", vec![json!(id), json!(text)], move |_| {
            me.sending.set(false);
            if asked {
                let answering = me.answering.clone();
                me.app.after(1.0, move || answering.set(false));
            }
            let end = me.clone();
            me.app.after(0.06, move || end.to_end());
        });
    }
}

pub fn agent_chat(
    cx: &Cx,
    a: AgentChat,
    on_select_session: impl Fn(&Session) + 'static,
    on_back: impl Fn() + 'static,
    on_decide: impl Fn(&str, bool, Option<&Answers>) + 'static,
    on_open_file: impl Fn(&str, Option<i64>) + 'static,
) -> Node {
    let cx = &cx.scope("AgentChatView");
    // The one picked may be as it was when it was picked; the list has it as it is now.
    let session = a.session.map(|s| a.sessions.iter().find(|o| o.id == s.id).cloned().unwrap_or(s));
    let chat = Chat {
        app: cx.app(),
        tab: cx.state(|| a.initial_tab),
        messages: cx.state(Vec::new),
        diffs: cx.state(Vec::new),
        picked: cx.state(|| 0),
        typed: cx.state(String::new),
        loading: cx.state(|| true),
        sending: cx.state(|| false),
        answering: cx.state(|| false),
        session: cx.state(Session::default),
        feed: cx.handle(),
    };
    chat.session.quiet(|s| *s = session.clone().unwrap_or_default());
    cx.effect(a.initial_tab, {
        let tab = chat.tab.clone();
        move || tab.set(a.initial_tab)
    });
    let id = session.as_ref().map(|s| s.id.clone()).unwrap_or_default();
    cx.effect(id.clone(), {
        let (chat, id) = (chat.clone(), id.clone());
        move || {
            chat.diffs.set(Vec::new());
            chat.picked.set(0);
            chat.loading.set(!id.is_empty());
            if !id.is_empty() {
                chat.fetch();
            }
        }
    });
    if !id.is_empty() {
        let chat = chat.clone();
        cx.scope("poll").interval(id, 1.5, move || chat.fetch());
    }
    let working = session.as_ref().is_some_and(|s| Mood::of(s) == Mood::Working);
    cx.effect((chat.messages.with(Vec::len), chat.tab.get(), working), {
        let chat = chat.clone();
        move || {
            if chat.tab.get() == Tab::Chat {
                chat.to_end();
            }
        }
    });

    let Some(session) = session else { return no_session(on_back, cx) };
    let (on_decide, on_open_file): (Decide, OpenFile) = (Rc::new(on_decide), Rc::new(on_open_file));
    let (tab, (tint, name)) = (chat.tab.get(), source(session.source));

    let page = if tab == Tab::Chat {
        div("flex-1 flex flex-col min-h-0 overflow-hidden")
            .key("tab-chat")
            .initial(pose().opacity(0).x(-8))
            .animate(pose().opacity(1).x(0))
            .exit(pose().opacity(0).x(-8))
            .transition(apple_spring())
            .child(feed(cx, &chat, &session, &on_decide))
            .child(presence(Leave::Sync).child(session.pending.as_ref().filter(|_| !chat.answering.get()).map(|p| banner(&cx.scope(format!("pending {}", p.id)), &chat, session.source, p, &on_decide))))
            .child(composer(&chat, name, tint))
    } else {
        div("flex-1 flex flex-col min-h-0 overflow-hidden").key("tab-diff").initial(pose().opacity(0).x(8)).animate(pose().opacity(1).x(0)).exit(pose().opacity(0).x(8)).transition(apple_spring()).child(changes(
            &cx.scope(format!("changes {}", session.id)),
            &chat,
            &session,
            on_open_file,
        ))
    };

    div("relative flex h-full w-full flex-col select-none text-white")
        // Its light falls into the room, past the edges of this part.
        .child(div("pointer-events-none absolute").css(format!("left:-120px;top:-150px;width:460px;height:380px;background:radial-gradient(50% 50% at 50% 50%, {tint}38, {tint}14 45%, {tint}00)")))
        .stop_clicks()
        .child(top_bar(cx, &chat, &session, on_back))
        .child((a.sessions.len() > 1).then(|| strip(cx, a.sessions, &session.id, Rc::new(on_select_session))))
        .child(presence(Leave::Wait).skip_first().child(page))
}

fn no_session(on_back: impl Fn() + 'static, cx: &Cx) -> Node {
    let calm = cx.calm();
    // All four of them, asleep until somebody has work for them.
    let crew = [Source::Codex, Source::Claude, Source::Cursor, Source::Antigravity]
        .into_iter()
        .enumerate()
        .map(|(i, source)| arrives(span("block"), calm, i as f32 * 0.07).child(blobling(&cx.scope(format!("crew {i}")), Blobling { source, mood: Mood::Asleep, size: 58.0, alive: true })));
    div("flex h-full w-full flex-col select-none overflow-hidden text-white").stop_clicks().child(div("flex shrink-0 items-center px-4 py-3").child(back_button(on_back))).child(
        div("flex flex-1 flex-col items-center justify-center gap-5 text-center px-4 pb-8").child(div("flex items-end gap-4").children(crew)).child(
            div("")
                .child(h3("text-[15px] font-semibold text-white").child("Everyone is asleep"))
                .child(p("mt-1.5 max-w-[340px] text-[12px] leading-relaxed text-white/55").child("Start a session in Claude Code, Codex, Cursor or Antigravity, and its blobling wakes up here.")),
        ),
    )
}

fn back_button(on_back: impl Fn() + 'static) -> Node {
    button("grid h-[28px] w-[28px] shrink-0 cursor-pointer place-items-center rounded-full bg-white/[0.08] text-white/80 transition-colors hover:bg-white/[0.16] hover:text-white")
        .label("Back")
        .on_click(move |_| on_back())
        .while_tap(pose().scale(0.92))
        .child(icon_stroke("ArrowLeft", 14.0, 2.4))
}

/// Who it is and what it is about, and Chat or Changes.
fn top_bar(cx: &Cx, chat: &Chat, session: &Session, on_back: impl Fn() + 'static) -> Node {
    let (tint, name) = source(session.source);
    let mood = Mood::of(session);
    let (colour, doing) = match mood {
        Mood::Asking => (ASKING, "Needs you"),
        Mood::Working => (tint, "Working"),
        Mood::Happy => (tint, "Done"),
        _ => ("rgba(255,255,255,0.5)", "Resting"),
    };
    let title = if session.title.is_empty() { &session.name } else { &session.title };
    let branch = session.git.as_ref().filter(|g| !g.branch.is_empty()).map(|g| {
        group().child(span("shrink-0 text-white/30").child("·")).child(span("flex min-w-0 items-center gap-1 text-white/50").child(icon("GitBranch", 10.0).class("shrink-0")).child(span("truncate").child(&g.branch)))
    });
    let who = div("flex min-w-0 flex-1 items-center gap-3").child(blobling(&cx.scope("who"), Blobling { source: session.source, mood, size: 34.0, alive: true })).child(
        div("min-w-0 flex-1").child(span("block truncate text-[13px] font-semibold text-white").css("line-height:18px").title(title.clone()).child(title)).child(
            span("flex min-w-0 items-center gap-1.5 whitespace-nowrap text-[11px]")
                .css("line-height:15px")
                .child(span("shrink-0 text-white/50").child(name))
                .child(span("shrink-0 text-white/30").child("·"))
                .child(span("shrink-0 font-semibold").css(format!("color:{colour}")).child(doing))
                .child(branch),
        ),
    );

    let now = chat.tab.get();
    let tab = |tab: Tab, name: &str, count: usize| {
        let (set, on) = (chat.tab.clone(), now == tab);
        button(format!("relative flex cursor-pointer items-center rounded-full px-3 text-[11.5px] font-semibold transition-colors {}", if on { "text-black" } else { "text-white/60 hover:text-white" }))
            .css("height:24px")
            .label(name.to_string())
            .on_click(move |_| set.set(tab))
            .child(on.then(|| div("absolute inset-0 rounded-full").css(format!("background:{tint}")).shared("agentTabPill").transition(apple_spring())))
            .child(span("relative z-10 flex items-center gap-1.5").child(span("").child(name)).child((count > 0).then(|| span("tabular-nums opacity-60").child(count.to_string()))))
    };
    let tabs = div("flex shrink-0 items-center rounded-full bg-white/[0.08] p-0.5").child(tab(Tab::Chat, "Chat", 0)).child(tab(Tab::Diff, "Changes", chat.diffs.with(Vec::len)));

    div("relative z-20 flex shrink-0 items-center gap-3 px-4 py-3").child(back_button(on_back)).child(who).child(tabs)
}

/// The other sessions, when there are any, each with its blobling.
fn strip(cx: &Cx, sessions: Vec<Session>, now: &str, select: Rc<dyn Fn(&Session)>) -> Node {
    div("flex shrink-0 items-center gap-1.5 px-4 pb-2 overflow-x-auto [scrollbar-width:none]").children(sessions.into_iter().map(|s| {
        let on = s.id == now;
        let face = Blobling { source: s.source, mood: Mood::of(&s), size: 18.0, alive: !on && s.pending.is_some() };
        let select = select.clone();
        button(format!(
            "flex shrink-0 cursor-pointer items-center gap-1.5 rounded-full py-1 pl-1.5 pr-3 text-[11.5px] font-medium transition-colors {}",
            if on { "bg-white/[0.14] text-white" } else { "bg-white/[0.05] text-white/55 hover:bg-white/[0.1] hover:text-white" }
        ))
        .key(&s.id)
        .label(s.name.clone())
        .while_tap(pose().scale(0.95))
        .child(blobling(&cx.scope(format!("strip {}", s.id)), face))
        .child(span("").child(&s.name))
        .on_click(move |_| select(&s))
    }))
}

/// A question the agent asked, as its tool line in the chat carries it.
#[derive(Debug, PartialEq)]
struct Asked {
    question: String,
    header: String,
    /// What to press, and what it means.
    options: Vec<(String, String)>,
}

fn asked(text: &str) -> Option<Asked> {
    let from = text.find("{\"questions\":")?;
    let to = text.rfind("]}")? + 2;
    let all: Value = serde_json::from_str(text.get(from..to)?).ok()?;
    let q = &all["questions"][0];
    let word = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let options = q["options"].as_array().into_iter().flatten().map(|o| (word(&o["label"]), word(&o["description"]))).collect();
    Some(Asked { question: word(&q["question"]), header: word(&q["header"]), options }).filter(|a| !a.question.is_empty())
}

/// How a line about a tool is shown.
#[derive(Debug, PartialEq)]
enum Line {
    /// Looking around: not worth a box.
    Minor,
    /// It changed this one of the files there are changes of.
    Edit(usize),
    /// The same file as the line above.
    Again,
    Plain,
}

fn kind_of(messages: &[Message], i: usize, diffs: &[FileDiff]) -> Line {
    let text = messages[i].text.to_lowercase();
    let starts = |all: &[&str]| all.iter().any(|w| text.starts_with(w));
    if starts(&["bash: cd ", "bash: ls ", "bash: pwd"]) {
        return Line::Minor;
    }
    if !starts(&["edited ", "edit ", "write ", "created ", "edit: ", "multiedit: ", "write: "]) {
        return Line::Plain;
    }
    let Some(n) = diffs.iter().position(|d| text.contains(&d.file_name.to_lowercase())) else { return Line::Plain };
    let file = diffs[n].file_name.to_lowercase();
    let above = i.checked_sub(1).map(|i| &messages[i]);
    if above.is_some_and(|m| m.role == Role::Tool && m.text.to_lowercase().contains(&file)) {
        Line::Again
    } else {
        Line::Edit(n)
    }
}

/// What a tool line says: a glyph, what was done, and with what.
fn step(text: &str) -> (&'static str, &'static str, &str) {
    let (tool, rest) = text.split_once(": ").unwrap_or(("", text));
    // Nothing is known of it but its name.
    if tool == rest {
        return ("Zap", "Used", rest);
    }
    match tool {
        "Bash" | "PowerShell" | "Shell" => ("Terminal", "Ran", rest),
        "Read" => ("FileText", "Read", rest),
        "Grep" | "Glob" | "Search" => ("Search", "Looked for", rest),
        "WebFetch" | "WebSearch" => ("Globe", "Looked up", rest),
        "Edit" | "MultiEdit" | "Write" => ("Pencil", "Changed", rest),
        "Task" | "Agent" => ("Sparkles", "Sent a helper", rest),
        "Question" => ("MessageSquare", "Asked", rest),
        _ => ("Zap", "", text),
    }
}

/// The end of a path, where its file is.
fn short(path: &str) -> String {
    let parts: Vec<&str> = path.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    parts[parts.len().saturating_sub(3)..].join("/")
}

/// The room on the left that the blobling speaks from, and that its steps run down.
const GUTTER: f32 = 30.0;
fn gutter() -> Node {
    div("relative flex shrink-0 justify-center").css(format!("width:{GUTTER}px"))
}

fn feed(cx: &Cx, chat: &Chat, session: &Session, on_decide: &Decide) -> Node {
    let list = div("flex-1 overflow-y-auto px-4 py-3 space-y-2.5 scroll-smooth overscroll-contain select-text [scrollbar-width:thin] [scrollbar-color:rgba(255,255,255,0.15)_transparent]").handle(&chat.feed);
    let (messages, calm) = (chat.messages.get(), cx.calm());
    let (tint, name) = source(session.source);
    let mood = Mood::of(session);
    if messages.is_empty() {
        let (mood, words) = if chat.loading.get() { (Mood::Working, "Looking for where we were".to_string()) } else { (Mood::Awake, format!("Say hi to {name}")) };
        return list.child(
            div("flex h-full flex-col items-center justify-center gap-3")
                .child(arrives(span("block"), calm, 0.0).child(blobling(&cx.scope("nobody"), Blobling { source: session.source, mood, size: 76.0, alive: true })))
                .child(p("text-[13px] font-medium text-white/60").child(words)),
        );
    }
    let diffs = chat.diffs.get();
    let enter = |n: Node, scale: f32| n.initial(pose().opacity(0).y(6).scale(scale)).animate(pose().opacity(1).y(0).scale(1)).transition(apple_spring());
    let time = |m: &Message| (m.timestamp > 0.0).then(|| span("mt-1 block text-[10px] tabular-nums text-white/35").child(say(&local(m.timestamp as i64), Fmt::Time2)));
    let tool = |i: usize| messages.get(i).is_some_and(|m| m.role == Role::Tool && asked(&m.text).is_none());
    let rows = messages.iter().enumerate().map(|(i, m)| {
        let key = if m.id.is_empty() { i.to_string() } else { m.id.clone() };
        // Its face is beside the first thing it says or does after you.
        let speaks = i == 0 || messages[i - 1].role == Role::User;
        let face = || blobling(&cx.scope(format!("face {key}")), Blobling { source: session.source, mood: Mood::Awake, size: 26.0, alive: false });
        // With no chat to read yet, what it is doing stands in for one; the live line says it already.
        if m.id == "init-1" && mood == Mood::Working {
            return nothing().key(key);
        }
        let node = match m.role {
            Role::User => enter(div("flex flex-col items-end"), 0.98)
                .child(div("break-words rounded-[18px] rounded-br-[4px] px-3.5 py-2 text-[12.5px] font-medium leading-relaxed text-black").css(format!("max-width:80%;background:{tint}")).child(&m.text))
                .child(time(m)),
            Role::Assistant => enter(div("flex items-start gap-2.5"), 0.99)
                .child(gutter().child(speaks.then(face)))
                .child(div("min-w-0 flex-1 break-words pt-1 text-[12.5px] leading-relaxed text-white/90").child(markdown(&cx.scope(format!("message {key}")), &m.text, "")).child(time(m))),
            Role::Tool => match asked(&m.text) {
                Some(q) => enter(div("flex items-start gap-2.5"), 0.99)
                    .child(gutter().child(blobling(&cx.scope(format!("face {key}")), Blobling { source: session.source, mood: Mood::Asking, size: 26.0, alive: false })))
                    .child(question_card(chat, session, q, on_decide)),
                None => {
                    let kind = kind_of(&messages, i, &diffs);
                    if kind == Line::Again {
                        return nothing().key(key);
                    }
                    let minor = kind == Line::Minor;
                    let (glyph, verb, rest) = step(&m.text);
                    let what = match kind {
                        Line::Edit(n) => edited(chat, &diffs[n], n),
                        _ => div("flex min-w-0 flex-1 items-baseline gap-1.5 text-[11.5px]")
                            .css("line-height:22px")
                            .child((!verb.is_empty()).then(|| span(if minor { "shrink-0 text-white/35" } else { "shrink-0 font-medium text-white/70" }).child(verb)))
                            .child(
                                span(if minor { "truncate font-mono text-[11px] text-white/35" } else { "truncate font-mono text-[11px] text-white/55" })
                                    .title(rest.to_string())
                                    .child(if matches!(verb, "Read" | "Changed") { short(rest) } else { rest.to_string() }),
                            ),
                    };
                    // A bead for every step, on a thread that runs on for as long as the steps do.
                    let bead = if minor {
                        span("relative block h-[6px] w-[6px] rounded-full bg-white/25").css("margin-top:8px")
                    } else {
                        span("relative grid h-[22px] w-[22px] place-items-center rounded-full")
                            .css(format!("background:{tint}26;color:{tint}"))
                            .child(icon(if matches!(kind, Line::Edit(_)) { "Pencil" } else { glyph }, 11.0))
                    };
                    let tall = if matches!(kind, Line::Edit(_)) { 5.0 } else { 0.0 };
                    let thread = (i > 0 && tool(i - 1)).then(|| span("absolute bg-white/[0.12]").css(format!("width:1.5px;top:-12px;height:{}px;left:{}px", if minor { 20.0 } else { 12.0 + tall }, GUTTER / 2.0 - 0.75)));
                    let below = tool(i + 1).then(|| span("absolute bg-white/[0.12]").css(format!("width:1.5px;top:{}px;bottom:0;left:{}px", if minor { 14.0 } else { 22.0 + tall }, GUTTER / 2.0 - 0.75)));
                    enter(div("flex items-stretch gap-2.5"), 0.99).child(gutter().child(thread).child(below).child(div("").css(format!("padding-top:{tall}px")).child(bead))).child(what)
                }
            },
        };
        node.key(key)
    });
    // While it works, it sits at the end of the chat and says what it is busy with.
    let live = (mood == Mood::Working).then(|| {
        let words = if session.detail.is_empty() { "Thinking" } else { &session.detail };
        arrives(div("flex items-center gap-2.5 pt-1"), calm, 0.0).key("live").child(gutter().child(blobling(&cx.scope("live"), Blobling { source: session.source, mood, size: 30.0, alive: true }))).child(
            bubble("inline-flex min-w-0 max-w-[88%] items-center gap-2 rounded-[13px] px-3 py-1.5", "#212126", 8.0)
                .child(span("min-w-0 truncate text-[12px] text-white/90").css("line-height:17px").child(words))
                .child(busy(tint, calm)),
        )
    });
    let list = list.children(rows);
    list.child(live)
}

/// An answer that can be pressed; white where it is one of several picked.
fn answer(label: &str, on: bool) -> Node {
    button("cursor-pointer rounded-full px-3 py-1.5 text-left text-[11.5px] font-semibold transition-colors")
        .class(if on { "bg-white text-black hover:bg-white/90" } else { "bg-white/[0.12] text-white hover:bg-white/[0.24]" })
        .key(label)
        .while_tap(pose().scale(0.95))
}

fn question_card(chat: &Chat, session: &Session, q: Asked, on_decide: &Decide) -> Node {
    // Only the request that asks this very question is answered by its buttons. An old question
    // must not say yes to whatever is being asked now.
    let asked = |p: &&Pending| p.questions.iter().flatten().any(|a| a.question == q.question);
    let request = session.pending.as_ref().filter(asked).map(|p| p.id.clone());
    // Several answers are picked and sent under the chat; one press here would send only one.
    let several = session.pending.iter().flat_map(|p| p.questions.iter().flatten()).any(|a| a.multi_select && a.question == q.question);
    let options = (!q.options.is_empty() && !several).then(|| {
        div("mt-2.5 flex flex-wrap gap-1.5").children(q.options.iter().take(6).map(|(label, about)| {
            let (request, question, chosen) = (request.clone(), q.question.clone(), label.clone());
            let (decide, app, id) = (on_decide.clone(), chat.app.clone(), session.id.clone());
            answer(label, false)
                .on_click(move |_| match &request {
                    Some(r) => decide(r, true, Some(&Answers::from([(question.clone(), chosen.clone())]))),
                    None => app.invoke("agents:send", vec![json!(id), json!(chosen)]),
                })
                .child(span("").child(label))
                .child((!about.is_empty()).then(|| span("ml-1.5 font-normal text-white/55").child(about)))
        }))
    });
    bubble("min-w-0 max-w-[88%] rounded-[16px] px-3.5 py-3", ASKING_DIM, 9.0)
        .child((!q.header.is_empty()).then(|| span("block text-[11px] font-semibold text-white/55").child(&q.header)))
        .child(p("text-[13px] font-semibold leading-snug").css(format!("color:{ASKING}")).child(&q.question))
        .child(several.then(|| span("mt-1 block text-[11px] font-medium text-white/55").child("Answer below")))
        .child(options)
}

/// A file it changed, with the way to its changes.
fn edited(chat: &Chat, d: &FileDiff, n: usize) -> Node {
    let (tab, picked) = (chat.tab.clone(), chat.picked.clone());
    div("flex min-w-0 flex-1").child(
        button("group flex min-w-0 max-w-full cursor-pointer items-center gap-2.5 rounded-full bg-white/[0.07] pr-1.5 text-[12px] transition-colors hover:bg-white/[0.12]")
            .css("height:32px;padding-left:14px")
            .label(format!("Review {}", d.file_name))
            .while_tap(pose().scale(0.97))
            .on_click(move |_| {
                picked.set(n);
                tab.set(Tab::Diff);
            })
            .child(span("truncate font-semibold text-white").child(&d.file_name))
            .child(span("flex shrink-0 gap-1.5 text-[11px] font-semibold tabular-nums").child(span("text-emerald-400").child(format!("+{}", d.added))).child(span("text-rose-400").child(format!("−{}", d.removed))))
            .child(span("ml-1 flex h-[22px] shrink-0 items-center rounded-full bg-white/10 px-2.5 text-[11px] font-semibold text-white").child("Review")),
    )
}

/// What the agent is waiting for, above the text field. `cx` belongs to this one request.
fn banner(cx: &Cx, chat: &Chat, from: Source, pending: &Pending, on_decide: &Decide) -> Node {
    let step = cx.state(|| 0usize);
    let answers = cx.state(Answers::new);
    // Where a question takes several answers, those picked so far.
    let picked = cx.state(Vec::<String>::new);
    let questions = pending.questions.as_deref().unwrap_or_default();
    let question = questions.get(step.get().min(questions.len().saturating_sub(1)));
    let decide = {
        let (id, answering, app, on_decide) = (pending.id.clone(), chat.answering.clone(), chat.app.clone(), on_decide.clone());
        Rc::new(move |allow: bool, given: Option<&Answers>| {
            answering.set(true);
            on_decide(&id, allow, given);
            let answering = answering.clone();
            app.after(0.8, move || answering.set(false));
        })
    };
    let below = match question {
        Some(q) => {
            let last = step.get() + 1 >= questions.len();
            let reply: Rc<dyn Fn(String)> = {
                let (step, answers, picked, decide, question) = (step.clone(), answers.clone(), picked.clone(), decide.clone(), q.question.clone());
                Rc::new(move |with| {
                    answers.quiet(|a| a.insert(question.clone(), with));
                    if last {
                        return decide(true, Some(&answers.get()));
                    }
                    picked.put(Vec::new());
                    step.update(|s| *s += 1)
                })
            };
            let several = q.multi_select;
            let send = several.then(|| {
                let (ready, reply) = (joined(q, &picked.get(), ""), reply.clone());
                button("rounded-full px-3.5 py-1.5 text-[11.5px] font-semibold transition-colors")
                    .class(if ready.is_some() { "cursor-pointer text-black" } else { "bg-white/[0.06] text-white/30" })
                    .css(if ready.is_some() { format!("background:{ASKING}") } else { String::new() })
                    .key("send the picked")
                    .label(if last { "Send picked" } else { "Next question" })
                    .disabled(ready.is_none())
                    .while_tap(pose().scale(0.95))
                    .on_click(move |_| {
                        if let Some(with) = &ready {
                            reply(with.clone())
                        }
                    })
                    .child(if last { "Send" } else { "Next" })
            });
            div("mt-2.5 flex flex-wrap gap-1.5")
                .children(q.options.iter().take(6).map(|o| {
                    let on = several && picked.with(|p| p.contains(&o.label));
                    let (reply, picked, label) = (reply.clone(), picked.clone(), o.label.clone());
                    let b = answer(&o.label, on).on_click(move |_| if several { picked.update(|p| toggled(p, &label)) } else { reply(label.clone()) }).child(&o.label);
                    if several {
                        b.pressed(on)
                    } else {
                        b
                    }
                }))
                .child(send)
        }
        None => {
            let choice = |allow: bool, name: &str| {
                let decide = decide.clone();
                button("h-[28px] shrink-0 cursor-pointer rounded-full px-4 text-[12px] font-semibold transition-colors")
                    .class(if allow { "text-black" } else { "bg-white/[0.12] text-white hover:bg-white/[0.22]" })
                    .css(if allow { format!("background:{ASKING}") } else { String::new() })
                    .on_click(move |_| decide(allow, None))
                    .while_tap(pose().scale(0.95))
                    .child(name)
            };
            div("mt-2 flex items-center gap-1.5")
                .child(p("min-w-0 flex-1 truncate rounded-[9px] bg-black/30 px-2.5 font-mono text-[11px] text-white/80").css("line-height:28px").title(pending.summary.clone()).child(&pending.summary))
                .child(choice(true, "Allow"))
                .child(choice(false, "Deny"))
        }
    };
    div("flex shrink-0 items-start gap-3.5 px-4 pt-1 pb-2.5")
        .key("pending")
        .initial(pose().opacity(0).y(12))
        .animate(pose().opacity(1).y(0))
        .exit(pose().opacity(0).y(12))
        .transition(spring(360.0, 26.0))
        .child(div("shrink-0 pt-1").child(blobling(cx, Blobling { source: from, mood: Mood::Asking, size: 44.0, alive: true })))
        .child(
            bubble("min-w-0 flex-1 rounded-[16px] px-3.5 py-3", ASKING_DIM, 16.0)
                .child(span("block text-[13px] font-semibold leading-snug").css(format!("color:{ASKING}")).child(question.map_or_else(|| request(&pending.tool), |q| q.question.clone())))
                .child(below),
        )
}

fn composer(chat: &Chat, name: &str, tint: &str) -> Node {
    let ready = chat.typed.with(|t| !t.trim().is_empty()) && !chat.sending.get();
    let (typed, enter, press) = (chat.typed.clone(), chat.clone(), chat.clone());
    form("shrink-0 px-4 pt-1").css("padding-bottom:12px").child(
        div("flex items-center gap-2 rounded-full border border-white/[0.1] bg-white/[0.06] pr-1 focus-within:border-white/40 transition-colors")
            .css("height:38px;padding-left:16px")
            .child(
                input(chat.typed.get(), "min-w-0 flex-1 bg-transparent text-[12.5px] text-white placeholder-white/40 focus:outline-none").placeholder(format!("Message {name}")).on_change(move |v| typed.set(v)).on_key(
                    move |ev| {
                        if ev.is("Enter") && !ev.mods.shift {
                            ev.prevent();
                            enter.send();
                        }
                    },
                ),
            )
            .child(
                button("grid h-[28px] w-[28px] shrink-0 place-items-center rounded-full transition-colors")
                    .class(if ready { "cursor-pointer text-black" } else { "cursor-not-allowed bg-white/[0.08] text-white/30" })
                    .css(if ready { format!("background:{tint}") } else { String::new() })
                    .label("Send message")
                    .disabled(!ready)
                    .while_tap(pose().scale(0.92))
                    .on_click(move |_| press.send())
                    .child(icon_stroke("ArrowUp", 15.0, 2.6)),
            ),
    )
}

fn changes(cx: &Cx, chat: &Chat, session: &Session, on_open_file: OpenFile) -> Node {
    let tab = chat.tab.clone();
    let back = move || tab.set(Tab::Chat);
    let diffs = chat.diffs.get();
    if !diffs.is_empty() {
        return div("flex-1 flex flex-col min-h-0 overflow-hidden").child(diff_card(cx, &diffs, chat.picked.get(), back, Some(on_open_file)));
    }
    div("flex flex-1 flex-col items-center justify-center gap-4 text-center px-4 pb-8")
        .child(blobling(cx, Blobling { source: session.source, mood: Mood::Awake, size: 72.0, alive: true }))
        .child(
            div("")
                .child(h4("text-[15px] font-semibold text-white").child("No changes yet"))
                .child(p("mt-1 max-w-[340px] text-[12px] text-white/55").child("Every file ").child(source(session.source).1).child(" touches shows up here, line by line.")),
        )
        .child(
            button("cursor-pointer rounded-full bg-white/[0.1] px-4 py-1.5 text-[12px] font-semibold text-white transition-colors hover:bg-white/[0.18]")
                .while_tap(pose().scale(0.95))
                .on_click(move |_| back())
                .child("Back to the chat"),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::desk::Desk;
    use std::cell::RefCell;

    fn session(id: &str, pending: Value) -> Session {
        serde_json::from_value(json!({ "id": id, "name": id, "title": format!("work on {id}"), "state": "working", "pending": pending })).unwrap()
    }
    fn colours() -> Value {
        json!([{ "question": "Which colour?", "header": "Colour", "options": [{ "label": "Red", "description": "" }, { "label": "Blue", "description": "" }] }])
    }
    /// A chat whose last line is a question about colours, and what was decided in it.
    fn desk(pending: Value) -> (Desk, Rc<RefCell<Vec<Value>>>) {
        let said = json!([{ "id": "1", "role": "tool", "text": format!("AskUserQuestion: {}", json!({ "questions": colours() })), "timestamp": 1 }]);
        let decided = Rc::new(RefCell::new(Vec::new()));
        let out = decided.clone();
        let d = Desk::new((620.0, 460.0), json!({ "agents:transcript": said, "agents:get-diffs": [], "agents:send": true }), move |cx| {
            let all = vec![session("one", pending.clone()), session("two", Value::Null)];
            let (at, out) = (cx.state(|| 0usize), out.clone());
            let (pick, every) = (at.clone(), all.clone());
            let chat = AgentChat { session: Some(all[at.get()].clone()), sessions: all, initial_tab: Tab::Chat };
            agent_chat(cx, chat, move |s| pick.set(every.iter().position(|o| o.id == s.id).unwrap()), || {}, move |id, allow, a| out.borrow_mut().push(json!([id, allow, a])), |_, _| {})
        });
        (d, decided)
    }

    #[test]
    fn an_old_question_does_not_allow_what_is_asked_now() {
        let (mut d, decided) = desk(json!({ "id": "r1", "tool": "Bash", "summary": "rm -rf build" }));
        d.wait(1.0);
        d.press("Blue");
        assert_eq!(*decided.borrow(), [] as [Value; 0]);
        assert_eq!(d.calls("agents:send"), [json!(["one", "Blue"])]);
        d.press("Deny");
        assert_eq!(*decided.borrow(), [json!(["r1", false, null])]);
    }

    #[test]
    fn the_question_being_asked_is_answered_with_its_option() {
        let (mut d, decided) = desk(json!({ "id": "r2", "tool": "AskUserQuestion", "summary": "", "questions": colours() }));
        d.wait(1.0);
        d.press("Blue");
        assert_eq!(*decided.borrow(), [json!(["r2", true, { "Which colour?": "Blue" }])]);
        assert!(d.calls("agents:send").is_empty());
    }

    #[test]
    fn several_answers_are_picked_before_they_are_sent() {
        let mut questions = colours();
        questions[0]["multiSelect"] = json!(true);
        let (mut d, decided) = desk(json!({ "id": "r3", "tool": "AskUserQuestion", "summary": "", "questions": questions }));
        d.wait(1.0);
        d.press("Blue");
        d.press("Red");
        assert!(decided.borrow().is_empty() && d.says("Answer below"));
        d.press("Send picked");
        assert_eq!(*decided.borrow(), [json!(["r3", true, { "Which colour?": "Red, Blue" }])]);
        assert!(d.calls("agents:send").is_empty());
    }

    #[test]
    fn a_tool_line_reads_as_what_was_done() {
        assert_eq!(step("Bash: npm test -- --name: x"), ("Terminal", "Ran", "npm test -- --name: x"));
        assert_eq!(step("Grep: Grep"), ("Zap", "Used", "Grep"));
        assert_eq!(short(r"C:\work\blobi\src\kit\tile.rs"), "src/kit/tile.rs");
        assert_eq!(short("tile.rs"), "tile.rs");
        assert_eq!(step("Edited theme.ts"), ("Zap", "", "Edited theme.ts"));
        assert_eq!(step("mcp__github: list"), ("Zap", "", "mcp__github: list"));
    }

    #[test]
    fn a_file_claude_changed_can_be_reviewed() {
        let said = |text: &str| Message { role: Role::Tool, text: text.into(), ..Default::default() };
        let diffs = [FileDiff { file_name: "tile.rs".into(), ..Default::default() }];
        for text in ["Edit: C:/work/src/tile.rs", "Write: tile.rs", "Edited tile.rs"] {
            assert_eq!(kind_of(&[said(text)], 0, &diffs), Line::Edit(0), "{text}");
        }
        assert_eq!(kind_of(&[said("Read: tile.rs")], 0, &diffs), Line::Plain);
    }

    #[test]
    fn what_it_is_doing_is_said_once_when_there_is_no_chat_yet() {
        let s: Session = serde_json::from_value(json!({ "id": "one", "name": "one", "title": "Tidy up", "state": "working", "detail": "Reading main.rs" })).unwrap();
        let mut d = Desk::new((620.0, 460.0), json!({ "agents:transcript": [], "agents:get-diffs": [] }), move |cx| {
            agent_chat(cx, AgentChat { session: Some(s.clone()), sessions: vec![s.clone()], initial_tab: Tab::Chat }, |_| {}, || {}, |_, _, _| {}, |_, _| {})
        });
        d.wait(1.0);
        assert!(d.says("Tidy up"));
        assert_eq!(d.page.lines().iter().filter(|l| l.0 == "Reading main.rs").count(), 1);
    }

    #[test]
    fn with_nobody_there_it_says_so() {
        let mut d = Desk::new((620.0, 460.0), json!({}), |cx| agent_chat(cx, AgentChat { session: None, sessions: Vec::new(), initial_tab: Tab::Chat }, |_| {}, || {}, |_, _, _| {}, |_, _| {}));
        d.wait(1.0);
        assert!(d.says("Everyone is asleep"));
    }

    #[test]
    fn another_session_shows_its_own_chat_and_gets_what_is_typed() {
        let (mut d, _) = desk(Value::Null);
        d.wait(1.0);
        assert!(d.says("Which colour?"));
        d.answer("agents:transcript", json!([{ "id": "1", "role": "assistant", "text": "All good here", "timestamp": 2 }]));
        d.press("two");
        d.wait(1.0);
        assert!(d.says("All good here") && !d.says("Which colour?"));
        let at = blobi_ui::geom::pt(120.0, 435.0);
        d.page.down(at, Button::Left, Mods::default());
        d.page.up(at, Button::Left, Mods::default());
        d.wait(0.1);
        d.page.text("  carry on ");
        d.wait(0.1);
        d.page.key("Enter", false, Mods::default());
        assert_eq!(d.calls("agents:send"), [json!(["two", "carry on"])]);
    }
}
