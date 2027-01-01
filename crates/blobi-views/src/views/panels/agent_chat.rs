//! A chat with a coding agent, and the changes it made (`widgets/AgentChatView.tsx`).
use super::agent_ask::{joined, toggled, Answers};
use super::diff_card::{apple_spring, diff_card};
use super::markdown::markdown;
use crate::data::agents::{Doing, FileDiff, Message, Pending, Role, Session, Source};
use crate::data::{now_ms, read};
use crate::kit::time::{local, say, Fmt};
use crate::views::companion::{claude_glyph, Burst};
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
    match s {
        Source::Claude => ("#FF9500", "Claude Code"),
        Source::Antigravity => ("#0A84FF", "Antigravity"),
        Source::Codex => ("#30D5A0", "Codex"),
        Source::Cursor => ("#BF5AF2", "Cursor"),
    }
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
    cx.effect((chat.messages.with(Vec::len), chat.tab.get()), {
        let chat = chat.clone();
        move || {
            if chat.tab.get() == Tab::Chat {
                chat.to_end();
            }
        }
    });

    let Some(session) = session else { return no_session(on_back) };
    let (on_decide, on_open_file): (Decide, OpenFile) = (Rc::new(on_decide), Rc::new(on_open_file));
    let (tab, (_, name)) = (chat.tab.get(), source(session.source));

    let page = if tab == Tab::Chat {
        div("flex-1 flex flex-col min-h-0 overflow-hidden")
            .key("tab-chat")
            .initial(pose().opacity(0).x(-8))
            .animate(pose().opacity(1).x(0))
            .exit(pose().opacity(0).x(-8))
            .transition(apple_spring())
            .child(feed(cx, &chat, &session, &on_decide))
            .child(presence(Leave::Sync).child(session.pending.as_ref().filter(|_| !chat.answering.get()).map(|p| banner(&cx.scope(format!("pending {}", p.id)), &chat, p, &on_decide))))
            .child(composer(&chat, name))
    } else {
        div("flex-1 flex flex-col min-h-0 overflow-hidden").key("tab-diff").initial(pose().opacity(0).x(8)).animate(pose().opacity(1).x(0)).exit(pose().opacity(0).x(8)).transition(apple_spring()).child(changes(
            &cx.scope(format!("changes {}", session.id)),
            &chat,
            name,
            on_open_file,
        ))
    };

    div("flex h-full w-full flex-col select-none overflow-hidden text-white bg-[#0e0e11]/98 backdrop-blur-3xl")
        .stop_clicks()
        .child(top_bar(cx, &chat, &session, on_back))
        .child((a.sessions.len() > 1).then(|| strip(a.sessions, &session.id, Rc::new(on_select_session))))
        .child(presence(Leave::Wait).skip_first().child(page))
}

fn no_session(on_back: impl Fn() + 'static) -> Node {
    div("flex h-full w-full flex-col select-none overflow-hidden text-white p-5")
        .stop_clicks()
        .child(
            div("flex shrink-0 items-center justify-between border-b border-white/[0.08] pb-3")
                .child(
                    button("group flex items-center gap-1.5 rounded-full bg-white/[0.08] hover:bg-white/[0.14] px-3 py-1.5 text-[12px] font-medium text-white/80 hover:text-white transition-colors cursor-pointer")
                        .on_click(move |_| on_back())
                        .while_tap(pose().scale(0.94))
                        .child(icon("ArrowLeft", 14.0).class("text-white/60 group-hover:text-white transition-colors"))
                        .child(span("").child("Back")),
                )
                .child(span("text-[12px] font-medium text-white/40").child("Agent Sessions")),
        )
        .child(
            div("flex flex-1 flex-col items-center justify-center gap-3 text-center px-4")
                .child(div("grid h-12 w-12 place-items-center rounded-2xl bg-white/[0.06] border border-white/[0.08] text-white/50").child(icon("MessageSquare", 24.0)))
                .child(
                    div("")
                        .child(h3("text-[14px] font-semibold text-white/90").child("No Active Agent Sessions"))
                        .child(p("mt-1.5 max-w-[340px] text-[12px] leading-relaxed text-white/50").child("Start a session in Claude Code, Antigravity, Cursor, or Codex to interact and review diffs from the notch.")),
                ),
        )
}

/// Back and who it is, Chat or Changes, and the branch.
fn top_bar(cx: &Cx, chat: &Chat, session: &Session, on_back: impl Fn() + 'static) -> Node {
    let (tint, name) = source(session.source);
    let waiting = session.state == Doing::Waiting || session.pending.is_some();
    let working = session.state == Doing::Working;
    let (dot, doing) = match (waiting, working) {
        (true, _) => ("bg-[#FF9500] animate-pulse", "Needs you"),
        (_, true) => ("bg-[#34C759] animate-pulse", "Working"),
        _ => ("bg-white/40", "Done"),
    };
    let who = div("flex items-center gap-2 min-w-0 overflow-hidden")
        .child(span("grid h-5 w-5 shrink-0 place-items-center rounded-full text-black shadow-xs ring-1 ring-white/20").css(format!("background:{tint}")).child(claude_glyph(
            cx,
            12.0,
            if waiting { Burst::Asking } else { Burst::Working },
            Some("#000000"),
        )))
        .child(
            div("flex flex-col min-w-0 overflow-hidden")
                .child(span("truncate text-[12px] font-semibold leading-tight text-white max-w-[170px]").child(if session.title.is_empty() { &session.name } else { &session.title }))
                .child(
                    span("flex items-center gap-1 text-[10px] text-white/50 leading-none mt-0.5 truncate")
                        .child(span("font-semibold").css(format!("color:{tint}")).child(name))
                        .child(span("").child("•"))
                        .child(span("flex items-center gap-1").child(span(format!("h-1.5 w-1.5 rounded-full {dot}"))).child(span("").child(doing))),
                ),
        );

    let now = chat.tab.get();
    let tab = |tab: Tab, inside: Node| {
        let set = chat.tab.clone();
        button(format!(
            "relative flex items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-semibold transition-colors cursor-pointer {}",
            if now == tab { "text-white" } else { "text-white/50 hover:text-white/80" }
        ))
        .on_click(move |_| set.set(tab))
        .child((now == tab).then(|| div("absolute inset-0 rounded-full bg-white/20 shadow-xs border border-white/10").shared("agentTabPill").transition(apple_spring())))
        .child(inside)
    };
    let (said, changed) = (chat.messages.with(Vec::len), chat.diffs.with(Vec::len));
    let tabs = div("flex items-center rounded-full bg-white/[0.08] p-0.5 border border-white/[0.1] shadow-inner")
        .child(tab(
            Tab::Chat,
            span("relative z-10 flex items-center gap-1")
                .child(icon("MessageSquare", 11.0))
                .child(span("").child("Chat"))
                .child((said > 0).then(|| span("rounded-full bg-white/15 px-1.5 py-0.2 text-[9px] font-bold text-white/80").child(said.to_string()))),
        ))
        .child(tab(
            Tab::Diff,
            span("relative z-10 flex items-center gap-1")
                .child(icon("FileCode", 11.0).class_if(changed > 0, "text-emerald-400"))
                .child(span("").child("Changes"))
                .child((changed > 0).then(|| span("rounded-full bg-emerald-500/20 border border-emerald-500/30 px-1.5 py-0.2 text-[9px] font-bold text-emerald-400").child(changed.to_string()))),
        ));

    div("flex shrink-0 items-center justify-between border-b border-white/[0.08] px-4 py-2.5 bg-black/50 backdrop-blur-2xl relative z-20")
        .child(
            div("flex items-center gap-2.5 min-w-0 flex-1")
                .child(
                    button("flex items-center gap-1.5 rounded-full bg-white/[0.08] hover:bg-white/[0.15] px-2.5 py-1 text-[11px] font-medium text-white/90 transition-all cursor-pointer shrink-0 shadow-xs")
                        .on_click(move |_| on_back())
                        .while_hover(pose().scale(1.04))
                        .while_tap(pose().scale(0.92))
                        .child(icon("ArrowLeft", 13.0).class("text-white/70"))
                        .child(span("").child("Back")),
                )
                .child(div("h-3.5 w-px bg-white/12 shrink-0"))
                .child(who),
        )
        .child(div("flex items-center justify-center shrink-0 mx-2 z-10").child(tabs))
        .child(div("flex items-center justify-end gap-1.5 flex-1 min-w-[60px] shrink-0").child(session.git.as_ref().filter(|g| !g.branch.is_empty()).map(|g| {
            span("flex items-center gap-1 rounded-full bg-white/[0.06] border border-white/[0.08] px-2.5 py-1 text-[10px] text-white/65 shadow-xs")
                .child(icon("GitBranch", 10.0).class("text-[#0A84FF]"))
                .child(span("truncate max-w-[90px]").child(&g.branch))
        })))
}

/// The other sessions, when there are any.
fn strip(sessions: Vec<Session>, now: &str, select: Rc<dyn Fn(&Session)>) -> Node {
    div("flex items-center gap-1.5 px-4 py-1.5 border-b border-white/[0.06] bg-black/30 overflow-x-auto [scrollbar-width:none]")
        .child(span("text-[10px] font-semibold uppercase tracking-wider text-white/35 mr-1 shrink-0").child("Sessions:"))
        .children(sessions.into_iter().map(|s| {
            let look = if s.id == now { "bg-white text-black font-semibold shadow-xs" } else { "bg-white/[0.06] text-white/60 hover:bg-white/[0.12] hover:text-white" };
            let select = select.clone();
            button(format!("rounded-full px-2.5 py-0.5 text-[10.5px] font-medium transition-all cursor-pointer shrink-0 {look}")).key(&s.id).child(&s.name).on_click(move |_| select(&s))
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
    if !starts(&["edited ", "edit ", "write ", "created "]) {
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

fn feed(cx: &Cx, chat: &Chat, session: &Session, on_decide: &Decide) -> Node {
    let list = div("flex-1 overflow-y-auto px-4 py-3 space-y-2.5 scroll-smooth overscroll-contain select-text [scrollbar-width:thin] [scrollbar-color:rgba(255,255,255,0.15)_transparent]").handle(&chat.feed);
    let messages = chat.messages.get();
    if messages.is_empty() && chat.loading.get() {
        return list.child(
            div("flex h-full items-center justify-center gap-2 text-white/40 text-[12px]")
                .child(div("").animate(pose().rotate([0, 360])).transition(tween(1.0).ease(LINEAR).forever()).child(icon("RefreshCw", 14.0)))
                .child(span("").child("Connecting to agent session...")),
        );
    }
    if messages.is_empty() {
        return list.child(div("flex h-full flex-col items-center justify-center gap-2 text-white/40").child(icon_stroke("MessageSquare", 24.0, 1.5)).child(p("text-[12px]").child("No messages in this session yet.")));
    }
    let diffs = chat.diffs.get();
    let enter = |n: Node, scale: f32| n.initial(pose().opacity(0).y(6).scale(scale)).animate(pose().opacity(1).y(0).scale(1)).transition(apple_spring());
    let time = |m: &Message, side: &str| (m.timestamp > 0.0).then(|| span(format!("mt-0.5 text-[9px] text-white/35 {side} font-mono")).child(say(&local(m.timestamp as i64), Fmt::Time2)));
    list.children(messages.iter().enumerate().map(|(i, m)| {
        let key = if m.id.is_empty() { i.to_string() } else { m.id.clone() };
        let node = match m.role {
            Role::User => enter(div("flex flex-col items-end"), 0.98)
                .child(div("max-w-[85%] rounded-[18px] rounded-br-[4px] bg-gradient-to-tr from-[#007AFF] to-[#0A84FF] px-3.5 py-2 text-[12.5px] font-normal leading-relaxed text-white shadow-sm").child(&m.text))
                .child(time(m, "mr-1")),
            Role::Assistant => enter(div("flex flex-col items-start"), 0.98)
                .child(
                    div("max-w-[88%] rounded-[18px] rounded-bl-[4px] border border-white/[0.08] bg-white/[0.06] backdrop-blur-md px-3.5 py-2.5 text-[12.5px] leading-relaxed text-white/90 shadow-sm break-words")
                        .child(markdown(&cx.scope(format!("message {key}")), &m.text, "")),
                )
                .child(time(m, "ml-1")),
            Role::Tool => match asked(&m.text) {
                Some(q) => enter(question_card(chat, session, q, on_decide), 0.99),
                None => match kind_of(&messages, i, &diffs) {
                    Line::Minor => div("flex items-center gap-1.5 text-[10px] text-white/35 font-mono px-1").child(icon("Terminal", 10.0).class("text-white/25")).child(span("truncate").child(&m.text)),
                    Line::Again => nothing(),
                    Line::Edit(n) => enter(edited(chat, &diffs[n], n), 0.99),
                    Line::Plain => enter(div("flex flex-col items-start w-full max-w-[92%]"), 0.99).child(
                        div("flex items-center gap-2 w-full rounded-[12px] border border-white/[0.08] bg-black/40 px-3 py-1.5 text-[11px] font-mono text-white/70")
                            .child(icon("Terminal", 11.0).class("shrink-0 text-white/40"))
                            .child(span("truncate flex-1").child(&m.text)),
                    ),
                },
            },
        };
        node.key(key)
    }))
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
            let (request, question, answer) = (request.clone(), q.question.clone(), label.clone());
            let (decide, app, id) = (on_decide.clone(), chat.app.clone(), session.id.clone());
            button("rounded-[9px] bg-white/[0.14] hover:bg-white/[0.24] active:bg-white/[0.3] px-2.5 py-1 text-[11px] font-medium text-white transition-all cursor-pointer shadow-xs text-left")
                .key(label)
                .while_hover(pose().scale(1.03))
                .while_tap(pose().scale(0.94))
                .on_click(move |_| match &request {
                    Some(r) => decide(r, true, Some(&Answers::from([(question.clone(), answer.clone())]))),
                    None => app.invoke("agents:send", vec![json!(id), json!(answer)]),
                })
                .child(span("font-semibold").child(label))
                .child((!about.is_empty()).then(|| span("ml-1 text-white/50 text-[10px]").child("· ").child(about)))
        }))
    });
    div("flex flex-col items-start w-full max-w-[94%] rounded-[16px] border border-[#FF9500]/35 bg-gradient-to-b from-[#FF9500]/15 to-[#FF9500]/05 p-3 shadow-md backdrop-blur-md")
        .child(
            div("flex items-center justify-between w-full")
                .child(div("flex items-center gap-1.5 text-[11px] font-semibold text-[#FF9500]").child(icon("AlertCircle", 14.0).class("shrink-0")).child(span("").child(if q.header.is_empty() {
                    "Question from Agent"
                } else {
                    &q.header
                })))
                .child(span("rounded-full bg-[#FF9500]/20 px-2 py-0.5 text-[9.5px] font-bold text-[#FF9500]").child(if several { "Answer below" } else { "Tap to answer" })),
        )
        .child(p("mt-1.5 text-[12.5px] font-medium text-white leading-snug").child(&q.question))
        .child(options)
}

/// A file it changed, with the way to its changes.
fn edited(chat: &Chat, d: &FileDiff, n: usize) -> Node {
    let (tab, picked) = (chat.tab.clone(), chat.picked.clone());
    div("flex items-center justify-between gap-3 w-full rounded-[14px] bg-white/[0.05] hover:bg-white/[0.08] border border-white/[0.1] px-3.5 py-2 transition-all shadow-xs")
        .child(
            div("flex items-center gap-2.5 min-w-0").child(div("grid h-7 w-7 place-items-center rounded-xl bg-emerald-500/15 border border-emerald-500/25 text-emerald-400 shrink-0").child(icon("FileCode", 14.0))).child(
                div("flex flex-col min-w-0").child(span("text-[12.5px] font-semibold text-white truncate").child(&d.file_name)).child(
                    span("text-[10px] text-white/50 font-mono")
                        .child(span("text-emerald-400 font-semibold").child("+").child(d.added.to_string()))
                        .child(" ")
                        .child(span("text-rose-400 font-semibold").child("−").child(d.removed.to_string()))
                        .child(" lines"),
                ),
            ),
        )
        .child(
            button("flex items-center gap-1 rounded-full bg-white/10 hover:bg-white/20 active:bg-white/25 px-2.5 py-1 text-[11px] font-semibold text-white transition-all shadow-xs cursor-pointer")
                .while_hover(pose().scale(1.04))
                .while_tap(pose().scale(0.94))
                .on_click(move |_| {
                    picked.set(n);
                    tab.set(Tab::Diff);
                })
                .child(span("").child("Review Diff"))
                .child(icon("ChevronRight", 12.0)),
        )
}

/// What the agent is waiting for, above the text field. `cx` belongs to this one request.
fn banner(cx: &Cx, chat: &Chat, pending: &Pending, on_decide: &Decide) -> Node {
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
            let answer: Rc<dyn Fn(String)> = {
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
                let (ready, answer) = (joined(q, &picked.get(), ""), answer.clone());
                button("rounded-[9px] px-3 py-1.5 text-[11.5px] font-semibold transition-colors")
                    .class(if ready.is_some() { "bg-[#FF9500] text-black hover:bg-[#FFA31F] cursor-pointer" } else { "bg-white/[0.06] text-white/30" })
                    .key("send the picked")
                    .label(if last { "Send picked" } else { "Next question" })
                    .disabled(ready.is_none())
                    .while_tap(pose().scale(0.95))
                    .on_click(move |_| {
                        if let Some(with) = &ready {
                            answer(with.clone())
                        }
                    })
                    .child(if last { "Send" } else { "Next" })
            });
            div("mt-2.5 flex flex-wrap gap-1.5")
                .children(q.options.iter().take(6).map(|o| {
                    let on = several && picked.with(|p| p.contains(&o.label));
                    let (answer, picked, label) = (answer.clone(), picked.clone(), o.label.clone());
                    let b = button("rounded-[9px] px-3 py-1.5 text-[11.5px] font-semibold transition-colors cursor-pointer")
                        .class(if on { "bg-white text-black hover:bg-white/90" } else { "bg-white/[0.12] hover:bg-white/[0.22] text-white" })
                        .key(&o.label)
                        .while_tap(pose().scale(0.95))
                        .on_click(move |_| if several { picked.update(|p| toggled(p, &label)) } else { answer(label.clone()) })
                        .child(&o.label);
                    if several {
                        b.pressed(on)
                    } else {
                        b
                    }
                }))
                .child(send)
        }
        None => {
            let choice = |allow: bool, name: &str, glyph: Node, class: &'static str| {
                let decide = decide.clone();
                button(class).on_click(move |_| decide(allow, None)).while_tap(pose().scale(0.94)).child(glyph).child(span("").child(name))
            };
            div("mt-2 flex items-center justify-between gap-2").child(p("truncate font-mono text-[11px] text-white/60 flex-1 bg-black/30 px-2 py-1 rounded-[6px]").child(&pending.summary)).child(
                div("flex items-center gap-1.5 shrink-0")
                    .child(choice(
                        true,
                        "Allow",
                        icon_stroke("Check", 12.0, 3.0),
                        "flex items-center gap-1 rounded-full bg-white px-3 py-1 text-[11.5px] font-semibold text-black transition-colors hover:bg-white/90 cursor-pointer",
                    ))
                    .child(choice(
                        false,
                        "Deny",
                        icon_stroke("X", 12.0, 2.5),
                        "flex items-center gap-1 rounded-full bg-white/[0.1] hover:bg-white/[0.18] px-3 py-1 text-[11.5px] font-semibold text-white transition-colors cursor-pointer",
                    )),
            )
        }
    };
    div("shrink-0 border-t border-white/[0.1] bg-[#141418]/95 p-3 backdrop-blur-xl")
        .key("pending")
        .initial(pose().opacity(0).y(12))
        .animate(pose().opacity(1).y(0))
        .exit(pose().opacity(0).y(12))
        .transition(spring(360.0, 26.0))
        .child(
            div("flex items-center justify-between gap-2")
                .child(
                    div("flex items-center gap-1.5 min-w-0")
                        .child(icon("AlertCircle", 14.0).class("shrink-0 text-[#FF9500]"))
                        .child(span("truncate text-[12px] font-semibold text-white").child(question.map_or(format!("Wants to execute: {}", pending.tool), |q| q.question.clone()))),
                )
                .child(span("shrink-0 rounded-full bg-[#FF9500]/20 px-2 py-0.5 text-[10px] font-bold text-[#FF9500]").child("Action Required")),
        )
        .child(below)
}

fn composer(chat: &Chat, name: &str) -> Node {
    let ready = chat.typed.with(|t| !t.trim().is_empty()) && !chat.sending.get();
    let (typed, enter, press) = (chat.typed.clone(), chat.clone(), chat.clone());
    form("shrink-0 flex items-center gap-2 border-t border-white/[0.08] bg-black/50 px-3.5 py-2.5 backdrop-blur-md")
        .child(div("flex flex-1 items-center rounded-full border border-white/[0.12] bg-white/[0.06] px-3 py-1.5 focus-within:border-[#0A84FF] focus-within:ring-2 focus-within:ring-[#0A84FF]/25 transition-all").child(
            input(chat.typed.get(), "w-full bg-transparent text-[12px] text-white placeholder-white/40 focus:outline-none").placeholder(format!("Message {name}...")).on_change(move |v| typed.set(v)).on_key(move |ev| {
                if ev.is("Enter") && !ev.mods.shift {
                    ev.prevent();
                    enter.send();
                }
            }),
        ))
        .child(
            button(format!(
                "grid h-[30px] w-[30px] shrink-0 place-items-center rounded-full transition-all {}",
                if ready { "bg-[#0A84FF] text-white shadow-sm hover:bg-[#0077ED] cursor-pointer" } else { "bg-white/[0.08] text-white/30 cursor-not-allowed" }
            ))
            .label("Send message")
            .disabled(!ready)
            .while_tap(pose().scale(0.92))
            .on_click(move |_| press.send())
            .child(icon_stroke("ArrowUp", 15.0, 2.6)),
        )
}

fn changes(cx: &Cx, chat: &Chat, name: &str, on_open_file: OpenFile) -> Node {
    let tab = chat.tab.clone();
    let back = move || tab.set(Tab::Chat);
    let diffs = chat.diffs.get();
    if !diffs.is_empty() {
        return div("flex-1 flex flex-col min-h-0 overflow-hidden").child(diff_card(cx, &diffs, chat.picked.get(), back, Some(on_open_file)));
    }
    div("flex flex-1 flex-col items-center justify-center gap-3 text-center px-4 py-8")
        .child(div("grid h-12 w-12 place-items-center rounded-2xl bg-white/[0.05] border border-white/[0.08] text-white/40").child(icon_stroke("FileCode", 24.0, 1.6)))
        .child(
            div("")
                .child(h4("text-[14px] font-semibold text-white/90").child("No Code Changes Yet"))
                .child(p("mt-1 text-[12px] text-white/50 max-w-[300px]").child("Files modified by ").child(name).child(" will automatically show up here with syntax-highlighted diffs.")),
        )
        .child(
            button("mt-2 flex items-center gap-1.5 rounded-full bg-white/[0.1] hover:bg-white/[0.18] px-3.5 py-1.5 text-[11.5px] font-semibold text-white transition-colors cursor-pointer")
                .on_click(move |_| back())
                .child(icon("MessageSquare", 12.0))
                .child(span("").child("Return to Chat")),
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
