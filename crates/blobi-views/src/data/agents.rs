//! Coding agents: their sessions, what they ask, their chats and the changes they made.
use super::{on_event, read};
use blobi_ui::ui::{App, Cx, State};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Choice {
    pub label: String,
    pub description: String,
}
/// A question the agent asks, with the answers it offers.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Question {
    pub question: String,
    pub header: String,
    pub options: Vec<Choice>,
    pub multi_select: bool,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Pending {
    pub id: String,
    pub tool: String,
    pub summary: String,
    pub questions: Option<Vec<Question>>,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Git {
    pub branch: String,
    pub changed: u32,
    pub files: Vec<String>,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Context,
    Added,
    Removed,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct DiffLine {
    pub kind: Kind,
    pub text: String,
    /// From one; -1 for a line that was added.
    pub orig_line: i64,
    /// From one; -1 for a line that was removed.
    pub new_line: i64,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Hunk {
    pub orig_start: i64,
    pub new_start: i64,
    pub lines: Vec<DiffLine>,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct FileDiff {
    pub id: String,
    pub session_id: String,
    pub path: String,
    pub file_name: String,
    pub added: u32,
    pub removed: u32,
    pub hunks: Vec<Hunk>,
    pub too_large: bool,
    pub is_new_file: bool,
    pub timestamp: f64,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    Claude,
    Cursor,
    Codex,
    Antigravity,
}
impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Claude => "Claude",
            Source::Cursor => "Cursor",
            Source::Codex => "Codex",
            Source::Antigravity => "Antigravity",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Doing {
    #[default]
    Idle,
    Working,
    Waiting,
    Done,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub source: Source,
    pub name: String,
    /// Its first prompt: what the session is about.
    pub title: String,
    pub cwd: String,
    pub state: Doing,
    pub detail: String,
    pub updated: f64,
    pub pending: Option<Pending>,
    pub git: Option<Git>,
    pub diffs: Option<Vec<FileDiff>>,
    pub latest_diff: Option<FileDiff>,
    /// Subagents it started that are still at work.
    pub subagents: u32,
}
impl Session {
    /// Working, or waiting on you. Done and idle ones are not counted.
    pub fn running(&self) -> bool {
        matches!(self.state, Doing::Working | Doing::Waiting)
    }
}
/// `agentsActive`
pub fn active(sessions: &[Session]) -> bool {
    sessions.iter().any(Session::running)
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    #[default]
    User,
    Assistant,
    Tool,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Message {
    pub id: String,
    pub role: Role,
    pub text: String,
    pub timestamp: f64,
}

/// A session or its subagents finished (`agents:completed`). The app has already decided it is
/// news: repeats are dropped, and subagents finishing together arrive as one, counting up.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Completion {
    /// Stays the same while a group of subagents grows.
    pub id: String,
    /// "agent" or "subagents".
    pub kind: String,
    pub count: u32,
    pub title: String,
    pub subtitle: Option<String>,
    pub source: Source,
    pub session_id: String,
    pub dismiss_ms: f64,
}
impl Completion {
    pub fn subagents(&self) -> bool {
        self.kind == "subagents"
    }
    /// Seconds on the bar.
    pub fn seconds(&self) -> f64 {
        if self.dismiss_ms > 0.0 {
            self.dismiss_ms / 1000.0
        } else if self.subagents() {
            2.4
        } else {
            3.2
        }
    }
}

/// How long the finish moment lasts, in seconds: the circle's "done" beat before it lets go.
pub const FINISH: f64 = 3.2;

/// `useFinishedAgent`: the session that just finished, for a moment.
pub fn finished(cx: &Cx, sessions: &[Session]) -> Option<Session> {
    let cx = &cx.scope("finished agent");
    let shown = cx.state(|| None::<Session>);
    let turn = cx.state(|| 0u32);
    let before = cx.state(HashMap::<String, Doing>::new);
    let sessions = sessions.to_vec();
    cx.effect(sessions.clone(), {
        let (shown, app) = (shown.clone(), cx.app());
        move || {
            let mut just = None;
            before.quiet(|b| {
                for s in sessions {
                    let was = b.insert(s.id.clone(), s.state);
                    if s.state == Doing::Done && matches!(was, Some(Doing::Working | Doing::Waiting)) {
                        just = Some(s);
                    }
                }
            });
            let Some(s) = just else { return };
            shown.put(Some(s));
            turn.quiet(|t| *t += 1);
            let now = turn.get();
            app.after(FINISH, move || {
                if turn.get() == now {
                    shown.put(None);
                }
            });
        }
    });
    shown.get()
}

/// `useAgents`
#[derive(Clone)]
pub struct Agents {
    sessions: State<Vec<Session>>,
    connected: State<Option<bool>>,
    app: App,
}
impl Agents {
    pub fn sessions(&self) -> Vec<Session> {
        self.sessions.get()
    }
    /// None until the app has said.
    pub fn connected(&self) -> Option<bool> {
        self.connected.get()
    }
    pub fn connect(&self) {
        let c = self.connected.clone();
        self.app.ask("agents:connect", Vec::new(), move |v| c.put(v.as_bool()));
    }
    /// Allow or deny a request. For a question, `answers` has the option chosen for each.
    pub fn decide(&self, request: &str, allow: bool, answers: Option<&HashMap<String, String>>) {
        let mut args = vec![json!(request), json!(allow)];
        args.extend(answers.map(|a| json!(a)));
        self.app.invoke("agents:decide", args);
    }
    pub fn transcript(&self, session: &str, then: impl FnOnce(Vec<Message>) + 'static) {
        self.app.ask("agents:transcript", vec![json!(session)], move |v| then(read(&v).unwrap_or_default()));
    }
    pub fn diffs(&self, session: &str, then: impl FnOnce(Vec<FileDiff>) + 'static) {
        self.app.ask("agents:get-diffs", vec![json!(session)], move |v| then(read(&v).unwrap_or_default()));
    }
    /// In VS Code, or whatever opens the file.
    pub fn open_file(&self, path: &str, line: Option<i64>) {
        self.app.invoke("agents:open-diff-file", vec![json!(path), line.map_or(Value::Null, |l| json!(l))]);
    }
}
pub fn agents(cx: &Cx) -> Agents {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Now {
        sessions: Vec<Session>,
        connected: Option<bool>,
    }
    let cx = &cx.scope("agents");
    let a = Agents { sessions: cx.state(Vec::new), connected: cx.state(|| None), app: cx.app() };
    cx.effect((), {
        let a = a.clone();
        move || {
            let app = a.app.clone();
            app.ask("agents:get", Vec::new(), move |v| {
                if let Some(n) = read::<Now>(&v) {
                    a.sessions.put(n.sessions);
                    a.connected.put(n.connected);
                }
            });
        }
    });
    on_event::<Vec<Session>>(cx, "agents:update", {
        let s = a.sessions.clone();
        move |v| {
            if let Some(v) = v {
                s.set(v);
            }
        }
    });
    a
}
