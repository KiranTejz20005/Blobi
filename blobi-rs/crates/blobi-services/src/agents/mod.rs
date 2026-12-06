//! Agents & AI workstream (port of `main/ipc/{agents,agentFiles,claudeIpc,runner,limits,github}.ts`).
//!
//! Claude Code sessions, live. Claude Code runs a "hook" command on its events; ours posts the
//! event to a small server here, on this machine only. A permission request is held open until
//! the notch answers it, and the answer goes back to Claude Code as the hook's output.
//!
//! Public API for `src-tauri` (named-pipe server and phone server wiring):
//! [`apply_agent_event`], [`apply_cursor_event`], [`resolve_pending_agent`],
//! [`get_agent_sessions_snapshot`], [`get_session_transcript`], [`send_agent_message`],
//! [`on_agent_broadcast`], [`AgentResponder`], [`runner::stop_runner`].
use blobi_core::{arg, json, Router, SharedHost, Store, Value};
use once_cell::sync::{Lazy, OnceCell};
use parking_lot::Mutex;
use serde::Serialize;
use serde_json::Map;
use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

pub mod bridge;
pub mod claude;
pub mod diff;
pub mod files;
pub mod github;
pub mod limits;
pub mod runner;
pub mod server;
pub mod setup;

use bridge::build_answer_reply;
use diff::{build_file_diff, now_ms, FileDiff};

pub const AGENTS_PORT: u16 = 47821;
/// Answer the terminal's own prompt after this long, so Claude Code is never left waiting on a closed notch.
const HOLD_MS: u64 = 9 * 60 * 1000;
const STALE_MS: i64 = 6 * 60 * 60 * 1000;
const QUIET_MS: i64 = 10 * 60 * 1000;
const WORKING_MS: i64 = 20_000;

// ---------------------------------------------------------------- shared helpers

/// A chat line in a session transcript (`AgentChatMessage`).
#[derive(Clone, Debug, Serialize)]
pub struct ChatMessage {
    pub id: String,
    pub role: String,
    pub text: String,
    pub timestamp: i64,
}

/// JS `String(x ?? '')` for the values in hook events.
pub(crate) fn js_str(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Object(_)) => "[object Object]".into(),
        Some(Value::Array(a)) => a.iter().map(|x| js_str(Some(x))).collect::<Vec<_>>().join(","),
        Some(other) => other.to_string(),
    }
}

/// Collapse whitespace, trim, and cut to `max` characters with an ellipsis.
pub(crate) fn clip(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() > max {
        let cut: String = flat.chars().take(max - 1).collect();
        format!("{cut}…")
    } else {
        flat
    }
}

fn clip_v(v: Option<&Value>, max: usize) -> String {
    clip(&js_str(v), max)
}

/// Node `path.basename` on Windows: either separator, trailing separators ignored.
pub(crate) fn basename(p: &str) -> String {
    let t = p.trim_end_matches(['\\', '/']);
    match t.rfind(['\\', '/']) {
        Some(i) => t[i + 1..].to_string(),
        None => t.to_string(),
    }
}

fn or_else(a: String, b: &str) -> String {
    if a.is_empty() {
        b.to_string()
    } else {
        a
    }
}

static FALLBACK_RT: Lazy<tokio::runtime::Runtime> = Lazy::new(|| {
    tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().thread_name("blobi-agents").build().expect("tokio runtime")
});

/// Spawn on the ambient runtime when there is one, otherwise on our own small one.
pub(crate) fn spawn<F>(f: F) -> tokio::task::JoinHandle<()>
where
    F: Future<Output = ()> + Send + 'static,
{
    match tokio::runtime::Handle::try_current() {
        Ok(h) => h.spawn(f),
        Err(_) => FALLBACK_RT.spawn(f),
    }
}

/// A process that never opens a console window (`windowsHide: true`).
pub(crate) fn command(program: impl AsRef<std::ffi::OsStr>) -> tokio::process::Command {
    let mut c = tokio::process::Command::new(program);
    #[cfg(windows)]
    c.creation_flags(0x0800_0000);
    c.stdin(std::process::Stdio::null());
    c
}

// ---------------------------------------------------------------- model

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct QuestionOption {
    pub label: String,
    pub description: String,
}

/// A question Claude asks (the AskUserQuestion tool): what it asks, and the answers it offers.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    pub question: String,
    pub header: String,
    pub options: Vec<QuestionOption>,
    pub multi_select: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Pending {
    pub id: String,
    pub tool: String,
    /// One line on what it wants to do.
    pub summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub questions: Option<Vec<Question>>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GitState {
    pub branch: String,
    pub changed: usize,
    /// The first few changed files, as git prints them: status then path.
    pub files: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Session {
    pub id: String,
    /// "claude" | "cursor" | "codex" | "antigravity".
    pub source: String,
    pub name: String,
    pub cwd: String,
    /// "idle" | "working" | "waiting" | "done".
    pub state: String,
    pub title: String,
    pub detail: String,
    pub updated: i64,
    pub pending: Option<Pending>,
    pub git: Option<GitState>,
}

impl Session {
    fn new(id: &str, source: &str, name: String, cwd: String) -> Self {
        Session { id: id.into(), source: source.into(), name, cwd, state: "idle".into(), title: String::new(), detail: String::new(), updated: 0, pending: None, git: None }
    }
}

/// Where a hook event's reply goes. For the HTTP hook server it answers the held request;
/// the named-pipe server provides its own.
#[derive(Clone)]
pub struct AgentResponder {
    pub reply: Arc<dyn Fn(Value) + Send + Sync>,
    /// Registers a callback to run when the caller goes away before being answered.
    pub on_close: Option<Arc<dyn Fn(Box<dyn FnOnce() + Send>) + Send + Sync>>,
}

impl AgentResponder {
    pub fn new(reply: impl Fn(Value) + Send + Sync + 'static) -> Self {
        AgentResponder { reply: Arc::new(reply), on_close: None }
    }
    pub fn with_on_close(mut self, f: impl Fn(Box<dyn FnOnce() + Send>) + Send + Sync + 'static) -> Self {
        self.on_close = Some(Arc::new(f));
        self
    }
    fn send(&self, body: Value) {
        (self.reply)(body)
    }
}

struct Held {
    responder: AgentResponder,
    timer: tokio::task::JoinHandle<()>,
    hook_event_name: Option<String>,
    session_id: String,
}

#[derive(Default)]
struct State {
    sessions: HashMap<String, Session>,
    session_diffs: HashMap<String, Vec<FileDiff>>,
    messages: HashMap<String, Vec<ChatMessage>>,
    held: HashMap<String, Held>,
    /// What each held request asked to run, so an answer can be handed back as part of it.
    held_input: HashMap<String, Value>,
    git_checked: HashMap<String, i64>,
}

static STATE: Lazy<Mutex<State>> = Lazy::new(Default::default);
static HOST: OnceCell<SharedHost> = OnceCell::new();
type Listener = Arc<dyn Fn(&[Value]) + Send + Sync>;
static LISTENERS: Lazy<Mutex<Vec<(u64, Listener)>>> = Lazy::new(Default::default);
static NEXT_LISTENER: Lazy<Mutex<u64>> = Lazy::new(Default::default);

/// Called with the full session list on every change (the phone server uses this).
pub fn on_agent_broadcast(cb: impl Fn(&[Value]) + Send + Sync + 'static) -> u64 {
    let mut n = NEXT_LISTENER.lock();
    *n += 1;
    LISTENERS.lock().push((*n, Arc::new(cb)));
    *n
}

pub fn remove_agent_broadcast_listener(id: u64) {
    LISTENERS.lock().retain(|(i, _)| *i != id);
}

pub(crate) fn add_session_diff(diffs: &mut HashMap<String, Vec<FileDiff>>, session_id: &str, diff: FileDiff) {
    let list = diffs.entry(session_id.to_string()).or_default();
    list.insert(0, diff);
    if list.len() > 40 {
        list.pop();
    }
}

fn add_session_message(messages: &mut HashMap<String, Vec<ChatMessage>>, session_id: &str, role: &str, text: &str) {
    if text.trim().is_empty() {
        return;
    }
    let list = messages.entry(session_id.to_string()).or_default();
    let r = uuid::Uuid::new_v4().simple().to_string();
    list.push(ChatMessage { id: format!("{session_id}-{}-{}", now_ms(), &r[..4]), role: role.into(), text: text.trim().to_string(), timestamp: now_ms() });
    if list.len() > 80 {
        list.remove(0);
    }
}

// ---------------------------------------------------------------- summaries

/// The questions in an AskUserQuestion request, in the shape the notch shows.
pub(crate) fn questions_of(input: Option<&Value>) -> Option<Vec<Question>> {
    let raw = input?.get("questions")?.as_array()?;
    let qs: Vec<Question> = raw
        .iter()
        .filter_map(|q| {
            let item = q.as_object()?;
            let options = item
                .get("options")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|o| {
                            let o = o.as_object()?;
                            o.get("label")?.as_str()?;
                            Some(QuestionOption { label: clip_v(o.get("label"), 60), description: clip_v(o.get("description"), 100) })
                        })
                        .collect()
                })
                .unwrap_or_default();
            item.get("question")?.as_str()?;
            Some(Question { question: clip_v(item.get("question"), 240), header: clip_v(item.get("header"), 24), options, multi_select: item.get("multiSelect") == Some(&Value::Bool(true)) })
        })
        .collect();
    if qs.is_empty() {
        None
    } else {
        Some(qs)
    }
}

pub(crate) fn summarise(tool: &str, input: Option<&Value>) -> String {
    let empty = json!({});
    let i = input.filter(|v| !v.is_null()).unwrap_or(&empty);
    if tool == "AskUserQuestion" {
        if let Some(arr) = i.get("questions").and_then(Value::as_array).filter(|a| !a.is_empty()) {
            let text = match &arr[0] {
                Value::String(s) => s.clone(),
                q => q.get("question").and_then(Value::as_str).unwrap_or("").to_string(),
            };
            if !text.is_empty() {
                return format!("Question: {}", clip(&text, 120));
            }
        }
    }
    let pick = ["command", "file_path", "path", "url", "pattern", "description", "prompt"].iter().find_map(|k| i.get(*k).filter(|v| !v.is_null()));
    let s = match pick {
        Some(p) => clip(&js_str(Some(p)), 160),
        None => clip(&i.to_string(), 160),
    };
    or_else(s, tool)
}

pub(crate) fn parse_git_status(stdout: &str) -> GitState {
    let mut lines: Vec<&str> = stdout.split('\n').map(|l| l.trim_end_matches('\r')).filter(|l| !l.is_empty()).collect();
    let head = if lines.is_empty() { "" } else { lines.remove(0) };
    let h = head.strip_prefix("## ").unwrap_or(head);
    let h = h.strip_prefix("No commits yet on ").unwrap_or(h);
    let branch = h.split("...").next().unwrap_or("").to_string();
    GitState { branch, changed: lines.len(), files: lines.iter().take(6).map(|l| l.trim().to_string()).collect() }
}

/// git status for a session's folder, at most once every few seconds per session.
fn refresh_git(id: &str, cwd: &str) {
    if cwd.is_empty() {
        return;
    }
    {
        let mut st = STATE.lock();
        if now_ms() - st.git_checked.get(id).copied().unwrap_or(0) < 4000 {
            return;
        }
        st.git_checked.insert(id.to_string(), now_ms());
    }
    let (id, cwd) = (id.to_string(), cwd.to_string());
    spawn(async move {
        let mut cmd = command("git");
        cmd.args(["-C", &cwd, "status", "--porcelain=v1", "-b"]).kill_on_drop(true);
        let out = tokio::time::timeout(Duration::from_secs(5), cmd.output()).await;
        let next = match out {
            Ok(Ok(o)) if o.status.success() => Some(parse_git_status(&String::from_utf8_lossy(&o.stdout))),
            _ => None,
        };
        {
            let mut st = STATE.lock();
            let Some(s) = st.sessions.get_mut(&id) else { return };
            if s.git == next {
                return;
            }
            s.git = next;
        }
        broadcast();
    });
}

// ---------------------------------------------------------------- snapshot / broadcast

fn snapshot() -> Vec<Value> {
    let mut st = STATE.lock();
    let now = now_ms();
    let State { sessions, session_diffs, .. } = &mut *st;
    let mut rows: Vec<(bool, i64, Value)> = vec![];
    for s in sessions.values().filter(|s| now - s.updated < STALE_MS) {
        let mut d_list = session_diffs.get(&s.id).cloned().unwrap_or_default();
        if d_list.is_empty() && s.source == "antigravity" {
            d_list = files::get_agent_diffs(&s.id);
            if !d_list.is_empty() {
                session_diffs.insert(s.id.clone(), d_list.clone());
            }
        }
        let mut v = serde_json::to_value(s).unwrap_or(Value::Null);
        // A session that stopped reporting mid-work (its terminal was closed) is not running.
        if s.state == "working" && s.pending.is_none() && s.source != "codex" && s.source != "antigravity" && now - s.updated > QUIET_MS {
            v["state"] = json!("idle");
        }
        v["latestDiff"] = d_list.first().map(|d| serde_json::to_value(d).unwrap()).unwrap_or(Value::Null);
        v["diffs"] = serde_json::to_value(&d_list).unwrap_or(json!([]));
        rows.push((s.pending.is_some(), s.updated, v));
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    rows.into_iter().map(|r| r.2).collect()
}

pub(crate) fn broadcast() {
    let list = snapshot();
    if let Some(h) = HOST.get() {
        h.emit_all("agents:update", vec![Value::Array(list.clone())]);
    }
    let listeners: Vec<Listener> = LISTENERS.lock().iter().map(|(_, l)| l.clone()).collect();
    for cb in listeners {
        let list = list.clone();
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cb(&list)));
    }
}

pub fn get_agent_sessions_snapshot() -> Vec<Value> {
    snapshot()
}

fn settle(request_id: &str, body: Value) {
    let entry = {
        let mut st = STATE.lock();
        st.held.remove(request_id)
    };
    if let Some(e) = entry {
        e.timer.abort();
        e.responder.send(body);
    }
}

fn hold(st: &mut State, request_id: String, responder: &AgentResponder, event_name: &str, session_id: &str, input: Option<&Value>) {
    st.held_input.insert(request_id.clone(), input.cloned().filter(|v| !v.is_null()).unwrap_or_else(|| json!({})));
    let rid = request_id.clone();
    let timer = spawn(async move {
        tokio::time::sleep(Duration::from_millis(HOLD_MS)).await;
        settle(&rid, json!({}));
        STATE.lock().held_input.remove(&rid);
    });
    st.held.insert(request_id, Held { responder: responder.clone(), timer, hook_event_name: Some(event_name.into()), session_id: session_id.into() });
}

/// If Claude Code gives up first (its own timeout, or the user answered in the terminal), forget it.
fn register_close(responder: &AgentResponder, request_id: String, session_id: String) {
    let Some(on_close) = &responder.on_close else { return };
    on_close(Box::new(move || {
        let removed = {
            let mut st = STATE.lock();
            match st.held.remove(&request_id) {
                None => false,
                Some(h) => {
                    h.timer.abort();
                    st.held_input.remove(&request_id);
                    if let Some(s) = st.sessions.get_mut(&session_id) {
                        if s.pending.as_ref().map(|p| p.id == request_id).unwrap_or(false) {
                            s.pending = None;
                        }
                    }
                    true
                }
            }
        };
        if removed {
            broadcast();
        }
    }));
}

// ---------------------------------------------------------------- hook events

/// A Claude Code hook event (`apply` in agents.ts).
pub fn apply_agent_event(event: &Value, responder: AgentResponder) {
    let id = js_str(event.get("session_id"));
    let name = js_str(event.get("hook_event_name"));
    if id.is_empty() {
        return responder.send(json!({}));
    }
    if name == "SessionEnd" {
        STATE.lock().sessions.remove(&id);
        broadcast();
        return responder.send(json!({}));
    }
    let tool_input = event.get("tool_input");
    let mut hold_request: Option<String> = None;
    let cwd;
    let handled = {
        let mut st = STATE.lock();
        let State { sessions, session_diffs, messages, .. } = &mut *st;
        cwd = match event.get("cwd").filter(|v| !v.is_null()) {
            Some(v) => js_str(Some(v)),
            None => sessions.get(&id).map(|s| s.cwd.clone()).unwrap_or_default(),
        };
        let mut session = sessions.remove(&id).unwrap_or_else(|| Session::new(&id, "claude", or_else(basename(&cwd), "Claude Code"), cwd.clone()));
        session.cwd = cwd.clone();
        session.name = or_else(basename(&cwd), &session.name);
        session.updated = now_ms();

        let mut handled = true;
        match name.as_str() {
            "SessionStart" => {
                session.state = "idle".into();
                session.detail = "Ready".into();
            }
            "UserPromptSubmit" => {
                session.state = "working".into();
                session.detail = clip_v(event.get("prompt"), 140);
                if session.title.is_empty() {
                    session.title = clip_v(event.get("prompt"), 60);
                }
                session.pending = None;
                add_session_message(messages, &id, "user", &js_str(event.get("prompt")));
            }
            "PreToolUse" => {
                let tool_name = js_str(event.get("tool_name"));
                if tool_name == "AskUserQuestion" {
                    let request_id = format!("{id}:{}", now_ms());
                    session.state = "waiting".into();
                    let questions = questions_of(tool_input);
                    let first_q = questions.as_ref().and_then(|q| q.first()).map(|q| q.question.clone()).filter(|q| !q.is_empty());
                    session.pending = Some(Pending {
                        id: request_id.clone(),
                        tool: tool_name.clone(),
                        summary: first_q.clone().unwrap_or_else(|| summarise(&tool_name, tool_input)),
                        questions,
                    });
                    session.detail = match &first_q {
                        Some(q) => clip(q, 60),
                        None => "Has a question".into(),
                    };
                    let msg = match &first_q {
                        Some(q) => format!("AskUserQuestion: {q}"),
                        None => format!("AskUserQuestion: {}", summarise(&tool_name, tool_input)),
                    };
                    add_session_message(messages, &id, "tool", &msg);
                    hold_request = Some(request_id);
                    // `hold` needs the whole state; done below once the session is back in the map.
                } else {
                    // Normal tool execution.
                    session.state = "working".into();
                    session.pending = None;
                    session.detail = format!("{} · {}", or_else(tool_name.clone(), "Working"), summarise(&tool_name, tool_input));
                    let diff = build_file_diff(&tool_name, tool_input, &id);
                    let msg = match &diff {
                        Some(d) => format!("Edited {} (+{} -{})", d.file_name, d.added, d.removed),
                        None => format!("{}: {}", or_else(tool_name.clone(), "Tool"), summarise(&tool_name, tool_input)),
                    };
                    if let Some(d) = diff {
                        add_session_diff(session_diffs, &id, d);
                    }
                    add_session_message(messages, &id, "tool", &msg);
                }
            }
            "PostToolUse" => {
                session.state = "working".into();
                session.pending = None;
                let tool_name = js_str(event.get("tool_name"));
                session.detail = format!("{} · {}", or_else(tool_name.clone(), "Working"), summarise(&tool_name, tool_input));
                if let Some(d) = build_file_diff(&tool_name, tool_input, &id) {
                    add_session_diff(session_diffs, &id, d);
                }
            }
            "Notification" => {
                session.state = "waiting".into();
                session.detail = or_else(clip_v(event.get("message"), 140), "Needs your attention");
            }
            "Stop" => {
                session.state = "done".into();
                session.pending = None;
                session.detail = or_else(clip_v(event.get("last_assistant_message"), 140), "Done");
                let last = js_str(event.get("last_assistant_message"));
                if !last.is_empty() {
                    add_session_message(messages, &id, "assistant", &last);
                }
            }
            "PermissionRequest" => {
                let tool = match event.get("tool_name").filter(|v| !v.is_null()) {
                    Some(v) => js_str(Some(v)),
                    None => "Tool".into(),
                };
                let request_id = format!("{id}:{}", now_ms());
                session.state = "waiting".into();
                let questions = if tool == "AskUserQuestion" { questions_of(tool_input) } else { None };
                let first_q = questions.as_ref().and_then(|q| q.first()).map(|q| q.question.clone()).filter(|q| !q.is_empty());
                session.pending = Some(Pending {
                    id: request_id.clone(),
                    tool: tool.clone(),
                    summary: first_q.clone().unwrap_or_else(|| summarise(&tool, tool_input)),
                    questions,
                });
                session.detail = match &first_q {
                    Some(q) => clip(q, 60),
                    None => format!("Wants to use {tool}"),
                };
                hold_request = Some(request_id);
            }
            _ => handled = false,
        }
        sessions.insert(id.clone(), session);
        if let Some(rid) = &hold_request {
            hold(&mut st, rid.clone(), &responder, &name, &id, tool_input);
        }
        handled
    };
    refresh_git(&id, &cwd);
    if !handled {
        return responder.send(json!({}));
    }
    if let Some(rid) = hold_request {
        register_close(&responder, rid, id);
        broadcast();
        return;
    }
    broadcast();
    responder.send(json!({}));
}

/// A Cursor hook event. Cursor names the session `conversation_id` and its folders `workspace_roots`.
pub fn apply_cursor_event(event: &Value, responder: AgentResponder) {
    // Never block Cursor: every reply lets it carry on.
    responder.send(json!({"continue": true, "permission": "allow"}));
    let raw = match event.get("conversation_id").filter(|v| !v.is_null()) {
        Some(v) => js_str(Some(v)),
        None => js_str(event.get("session_id")),
    };
    if raw.is_empty() {
        return;
    }
    let id = format!("cursor:{raw}");
    let name = js_str(event.get("hook_event_name"));
    let root0 = event.get("workspace_roots").and_then(Value::as_array).and_then(|a| a.first()).filter(|v| !v.is_null());
    let cwd;
    {
        let mut st = STATE.lock();
        let State { sessions, messages, .. } = &mut *st;
        cwd = match root0 {
            Some(v) => js_str(Some(v)),
            None => sessions.get(&id).map(|s| s.cwd.clone()).unwrap_or_default(),
        };
        let mut session = sessions.remove(&id).unwrap_or_else(|| Session::new(&id, "cursor", "Cursor".into(), cwd.clone()));
        session.cwd = cwd.clone();
        session.name = or_else(basename(&cwd), &session.name);
        session.updated = now_ms();
        match name.as_str() {
            "beforeSubmitPrompt" => {
                session.state = "working".into();
                session.detail = or_else(clip_v(event.get("prompt"), 140), "Working");
                if session.title.is_empty() {
                    session.title = clip_v(event.get("prompt"), 60);
                }
                add_session_message(messages, &id, "user", &js_str(event.get("prompt")));
            }
            "afterFileEdit" => {
                session.state = "working".into();
                let f = basename(&js_str(event.get("file_path")));
                session.detail = format!("Edit · {f}");
                add_session_message(messages, &id, "tool", &format!("Edit {f}"));
            }
            "afterShellExecution" | "beforeShellExecution" => {
                session.state = "working".into();
                let c = clip_v(event.get("command"), 120);
                session.detail = format!("Shell · {c}");
                if name == "beforeShellExecution" {
                    add_session_message(messages, &id, "tool", &format!("Shell: {c}"));
                }
            }
            "afterAgentResponse" => {
                let t = clip_v(event.get("text"), 140);
                if !t.is_empty() {
                    session.detail = t;
                }
                add_session_message(messages, &id, "assistant", &js_str(event.get("text")));
            }
            "stop" => {
                session.state = "done".into();
                session.detail = or_else(session.detail.clone(), "Done");
            }
            _ => {}
        }
        sessions.insert(id.clone(), session);
    }
    refresh_git(&id, &cwd);
    broadcast();
}

/// Codex and Antigravity: sessions inferred from the files they write (see files.rs).
pub(crate) fn sync_file_agents() {
    let agents = files::scan_file_agents();
    let mut changed = false;
    {
        let mut st = STATE.lock();
        let mut seen = std::collections::HashSet::new();
        for a in agents {
            seen.insert(a.id.clone());
            let state = if now_ms() - a.mtime < WORKING_MS { "working" } else { "done" };
            let detail = if state == "working" { "Working" } else { "Finished" };
            let prev = st.sessions.get(&a.id);
            if let Some(p) = prev {
                let title_now = if a.title.is_empty() { p.title.clone() } else { a.title.clone() };
                if p.state == state && p.updated == a.mtime && p.title == title_now {
                    continue;
                }
            }
            let label = if a.source == "codex" { "Codex" } else { "Antigravity" };
            let title = if !a.title.is_empty() {
                a.title.clone()
            } else {
                match prev.map(|p| p.title.clone()).filter(|t| !t.is_empty()) {
                    Some(t) => t,
                    None => label.to_string(),
                }
            };
            let git = prev.and_then(|p| p.git.clone());
            st.sessions.insert(
                a.id.clone(),
                Session {
                    id: a.id.clone(),
                    source: a.source.into(),
                    name: or_else(a.name.clone(), label),
                    cwd: a.cwd.clone(),
                    state: state.into(),
                    title,
                    detail: detail.into(),
                    updated: a.mtime,
                    pending: None,
                    git,
                },
            );
            changed = true;
        }
        let stale: Vec<String> = st.sessions.values().filter(|s| (s.source == "codex" || s.source == "antigravity") && !seen.contains(&s.id)).map(|s| s.id.clone()).collect();
        for id in stale {
            st.sessions.remove(&id);
            changed = true;
        }
    }
    if changed {
        broadcast();
    }
}

// ---------------------------------------------------------------- answering

/// `Object.values(answers).flat().join(', ')`.
fn choice_text(answers: &Map<String, Value>) -> String {
    let mut parts: Vec<String> = vec![];
    for v in answers.values() {
        match v {
            Value::Array(a) => parts.extend(a.iter().map(|x| js_str(Some(x)))),
            other => parts.push(js_str(Some(other))),
        }
    }
    parts.join(", ")
}

fn forward_to_claude(session_id: &str, cwd: Option<&str>, text: String) {
    if let Some(active) = claude::find_active_claude_session(Some(session_id), cwd) {
        spawn(async move {
            claude::send_to_claude_socket(&active, &text).await;
        });
    }
}

fn find_held(st: &State, session_id: &str) -> Option<String> {
    let prefix = format!("{session_id}:");
    st.held.iter().find(|(rid, e)| rid.starts_with(&prefix) || rid.as_str() == session_id || e.session_id == session_id).map(|(rid, _)| rid.clone())
}

/// The notch (or the phone) answers a held permission request or question.
pub fn resolve_pending_agent(session_id: &str, decision: &str, response_input: Option<&Value>) -> bool {
    let (req_id, entry, input) = {
        let mut st = STATE.lock();
        let Some(rid) = find_held(&st, session_id) else { return false };
        let entry = st.held.remove(&rid).unwrap();
        let input = st.held_input.remove(&rid);
        (rid, entry, input)
    };
    let _ = req_id;
    entry.timer.abort();
    let event_name = entry.hook_event_name.clone().filter(|e| !e.is_empty()).unwrap_or_else(|| "PermissionRequest".into());
    let allow = decision == "allow";
    let raw_answers: Map<String, Value> = match response_input {
        Some(v) => match v.get("answers").filter(|a| !a.is_null() && *a != &json!(false) && *a != &json!("")) {
            Some(Value::Object(m)) => m.clone(),
            Some(_) => Map::new(),
            None => v.as_object().cloned().unwrap_or_default(),
        },
        None => Map::new(),
    };
    entry.responder.send(build_answer_reply(&event_name, allow, input.as_ref(), &raw_answers, None));
    let cwd = {
        let mut st = STATE.lock();
        st.sessions.get_mut(session_id).map(|s| {
            s.pending = None;
            s.state = if allow { "working".into() } else { "idle".into() };
            s.updated = now_ms();
            s.cwd.clone()
        })
    };
    broadcast();
    // Forward choice to the active Claude Code session socket.
    let text = or_else(choice_text(&raw_answers), if allow { "Approved" } else { "Denied" });
    forward_to_claude(session_id, cwd.as_deref(), text);
    true
}

/// `agents:decide`.
fn decide(request_id: &str, allow: bool, given: Map<String, Value>) {
    let (input, event_name) = {
        let mut st = STATE.lock();
        let input = st.held_input.remove(request_id);
        let ev = st.held.get(request_id).and_then(|h| h.hook_event_name.clone()).filter(|e| !e.is_empty()).unwrap_or_else(|| "PermissionRequest".into());
        (input, ev)
    };
    settle(request_id, build_answer_reply(&event_name, allow, input.as_ref(), &given, None));
    let matched = {
        let mut st = STATE.lock();
        let prefix_of = |sid: &str| request_id.starts_with(&format!("{sid}:"));
        let key = st.sessions.values().find(|s| s.pending.as_ref().map(|p| p.id == request_id).unwrap_or(false) || prefix_of(&s.id)).map(|s| s.id.clone());
        key.and_then(|k| {
            st.sessions.get_mut(&k).map(|s| {
                s.pending = None;
                s.state = if allow { "working".into() } else { "idle".into() };
                s.updated = now_ms();
                (s.id.clone(), s.cwd.clone())
            })
        })
    };
    broadcast();
    // Forward decision / answers to the active Claude Code socket.
    if let Some((sid, cwd)) = matched {
        forward_to_claude(&sid, Some(&cwd), or_else(choice_text(&given), if allow { "Approved" } else { "Denied" }));
    }
}

// ---------------------------------------------------------------- transcript / send

pub fn get_session_transcript(session_id: &str) -> Vec<ChatMessage> {
    let file_msgs = if session_id.starts_with("antigravity:") || session_id.starts_with("codex:") {
        files::get_agent_transcript(session_id)
    } else {
        claude::get_claude_transcript(session_id)
    };
    let st = STATE.lock();
    let tracked = st.messages.get(session_id).cloned().unwrap_or_default();
    if !file_msgs.is_empty() && !tracked.is_empty() {
        let last = file_msgs.last().map(|m| m.timestamp).unwrap_or(0);
        let mut out = file_msgs;
        out.extend(tracked.into_iter().filter(|t| t.timestamp >= last));
        return out;
    }
    if !file_msgs.is_empty() {
        return file_msgs;
    }
    if !tracked.is_empty() {
        return tracked;
    }
    if let Some(s) = st.sessions.get(session_id) {
        let mut fallback = vec![];
        if !s.title.is_empty() {
            fallback.push(ChatMessage { id: format!("{session_id}-0"), role: "user".into(), text: s.title.clone(), timestamp: s.updated });
        }
        if !s.detail.is_empty() {
            fallback.push(ChatMessage { id: format!("{session_id}-1"), role: "assistant".into(), text: s.detail.clone(), timestamp: s.updated });
        }
        return fallback;
    }
    vec![]
}

fn finish_session(session_id: &str, detail: Option<&str>) {
    {
        let mut st = STATE.lock();
        if let Some(s) = st.sessions.get_mut(session_id) {
            s.state = "done".into();
            s.updated = now_ms();
            if let Some(d) = detail {
                s.detail = d.into();
            }
        } else {
            return;
        }
    }
    broadcast();
}

fn say(session_id: &str, role: &str, text: &str) {
    add_session_message(&mut STATE.lock().messages, session_id, role, text);
}

fn working(session_id: &str, detail: String) -> bool {
    let found = {
        let mut st = STATE.lock();
        match st.sessions.get_mut(session_id) {
            Some(s) => {
                s.state = "working".into();
                s.detail = detail;
                s.updated = now_ms();
                true
            }
            None => false,
        }
    };
    if found {
        broadcast();
    }
    found
}

/// Send a message to a session: an Antigravity CLI, a held question, a running Claude Code, or `claude --resume`.
pub async fn send_agent_message(session_id: &str, text: &str) -> bool {
    if session_id.is_empty() || text.trim().is_empty() {
        return false;
    }
    let clean = text.trim().to_string();
    say(session_id, "user", &clean);
    let home = dirs::home_dir().unwrap_or_default();

    // 1. Antigravity session: dispatch the message straight to the Antigravity CLI/agent.
    if let Some(conversation_id) = session_id.strip_prefix("antigravity:") {
        let exe = home.join(".gemini").join("bin").join("agy.exe");
        let bat = home.join(".gemini").join("antigravity").join("bin").join("agentapi.bat");
        working(session_id, clip(&clean, 80));
        let (sid, conv, msg) = (session_id.to_string(), conversation_id.to_string(), clean.clone());
        if exe.exists() {
            spawn(async move {
                let out = command(&exe).args(["--conversation", &conv, "--print", &msg]).output().await;
                if let Ok(o) = out {
                    say(&sid, "assistant", String::from_utf8_lossy(&o.stdout).trim());
                }
                finish_session(&sid, None);
            });
            return true;
        } else if bat.exists() {
            spawn(async move {
                let out = command(&bat).args(["send-message", &conv, &msg]).output().await;
                if let Ok(o) = out {
                    say(&sid, "assistant", String::from_utf8_lossy(&o.stdout).trim());
                }
                finish_session(&sid, None);
            });
            return true;
        }
    }

    // 2. A held request for this session (PreToolUse AskUserQuestion or PermissionRequest).
    let held = {
        let mut st = STATE.lock();
        find_held(&st, session_id).map(|rid| {
            let entry = st.held.remove(&rid).unwrap();
            let input = st.held_input.remove(&rid);
            let pending_qs = st.sessions.get(session_id).and_then(|s| s.pending.as_ref()).and_then(|p| p.questions.clone());
            (entry, input, pending_qs)
        })
    };
    if let Some((entry, input, pending_qs)) = held {
        entry.timer.abort();
        let raw_questions: Vec<Value> = match input.as_ref().and_then(|i| i.get("questions")).filter(|q| !q.is_null() && **q != json!(false)) {
            Some(Value::Array(a)) => a.clone(),
            Some(_) => vec![],
            None => pending_qs.map(|q| q.iter().map(|x| serde_json::to_value(x).unwrap()).collect()).unwrap_or_default(),
        };
        let mut answers = Map::new();
        for q in &raw_questions {
            let q_text = match q {
                Value::String(s) => s.clone(),
                o => o.get("question").and_then(Value::as_str).unwrap_or("").to_string(),
            };
            if !q_text.is_empty() {
                answers.insert(q_text, json!(clean));
            }
        }
        if answers.is_empty() {
            answers.insert("response".into(), json!(clean));
        }
        let event_name = entry.hook_event_name.clone().filter(|e| !e.is_empty()).unwrap_or_else(|| "PreToolUse".into());
        entry.responder.send(build_answer_reply(&event_name, true, input.as_ref(), &answers, Some(&clean)));
        let cwd = {
            let mut st = STATE.lock();
            st.sessions.get_mut(session_id).map(|s| {
                s.pending = None;
                s.state = "working".into();
                s.detail = format!("Answered: {}", clip(&clean, 60));
                s.updated = now_ms();
                s.cwd.clone()
            })
        };
        broadcast();
        // Also deliver the message into the active Claude Code pipe.
        forward_to_claude(session_id, cwd.as_deref(), clean);
        return true;
    }

    // 3. No request held and it is a Claude Code session.
    let (source_claude, cwd) = {
        let st = STATE.lock();
        let s = st.sessions.get(session_id);
        (s.map(|s| s.source == "claude").unwrap_or(false) || !session_id.contains(':'), s.map(|s| s.cwd.clone()))
    };
    if source_claude {
        working(session_id, clip(&clean, 80));
        // Direct IPC to the running Claude Code instance (VS Code).
        if let Some(active) = claude::find_active_claude_session(Some(session_id), cwd.as_deref()) {
            if claude::send_to_claude_socket(&active, &clean).await {
                return true;
            }
        }
        // Fallback: resume the session through the CLI's print mode.
        let raw_id = session_id.strip_prefix("claude:").unwrap_or(session_id).to_string();
        let run_cwd = cwd.filter(|c| !c.is_empty()).map(std::path::PathBuf::from).or_else(|| std::env::current_dir().ok());
        let local = home.join(".local").join("bin").join("claude.exe");
        let exe = if local.exists() { local } else { "claude".into() };
        let sid = session_id.to_string();
        spawn(async move {
            let mut cmd = command(&exe);
            cmd.args(["--resume", &raw_id, "-p", &clean]);
            if let Some(d) = run_cwd {
                cmd.current_dir(d);
            }
            match cmd.output().await {
                Err(e) => say(&sid, "assistant", &format!("Error: {e}")),
                Ok(o) if !o.status.success() => {
                    let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                    let msg = or_else(err, &format!("Command failed with {}", o.status));
                    say(&sid, "assistant", &format!("Error: {msg}"));
                }
                Ok(o) => say(&sid, "assistant", String::from_utf8_lossy(&o.stdout).trim()),
            }
            finish_session(&sid, Some("Done"));
        });
        return true;
    }

    let found = {
        let mut st = STATE.lock();
        st.sessions.get_mut(session_id).map(|s| {
            s.updated = now_ms();
            s.detail = format!("Prompt: {}", clip(&clean, 80));
        })
    };
    if found.is_some() {
        broadcast();
    }
    true
}

// ---------------------------------------------------------------- IPC

fn open_diff_file(file_path: String, line: Option<f64>) {
    let target = match line.filter(|l| *l != 0.0) {
        Some(l) if l.fract() == 0.0 => format!("{file_path}:{}", l as i64),
        Some(l) => format!("{file_path}:{l}"),
        None => file_path.clone(),
    };
    spawn(async move {
        let ok = command("code").args(["-g", &target]).status().await.map(|s| s.success()).unwrap_or(false);
        if !ok {
            let _ = open::that(&file_path);
        }
    });
}

pub fn register(r: &mut Router, host: SharedHost, store: Arc<Store>) {
    let _ = HOST.set(host.clone());
    // The runner, limits and github channels live in their own modules.
    runner::register(r, host.clone(), store.clone());
    limits::register(r, host.clone(), store.clone());
    github::register(r, host.clone(), store.clone());

    // Auto-connect hooks so the AskUserQuestion matcher and permissions are ready.
    setup::connect();
    server::start();

    sync_file_agents();
    spawn(async {
        let mut tick = tokio::time::interval(Duration::from_secs(2));
        tick.tick().await;
        loop {
            tick.tick().await;
            let _ = tokio::task::spawn_blocking(sync_file_agents).await;
        }
    });

    r.handle_sync("agents:transcript", |_, a| match arg::<String>(&a, 0) {
        Some(id) => Ok(serde_json::to_value(get_session_transcript(&id)).unwrap_or(json!([]))),
        None => Ok(json!([])),
    });
    r.handle("agents:send", |_, a| async move {
        match (arg::<String>(&a, 0), arg::<String>(&a, 1)) {
            (Some(id), Some(text)) => Ok(json!(send_agent_message(&id, &text).await)),
            _ => Ok(json!(false)),
        }
    });
    r.handle_sync("agents:get", |_, _| Ok(json!({"sessions": snapshot(), "connected": setup::connected()})));
    r.handle_sync("agents:connect", |_, _| {
        setup::connect();
        Ok(json!(setup::connected()))
    });
    r.handle_sync("agents:disconnect", |_, _| {
        setup::disconnect();
        Ok(json!(setup::connected()))
    });
    r.handle_sync("agents:decide", |_, a| {
        let Some(request_id) = arg::<String>(&a, 0) else { return Ok(Value::Null) };
        let allow = a.get(1).map(|v| !matches!(v, Value::Null | Value::Bool(false)) && *v != json!(0) && *v != json!("")).unwrap_or(false);
        let given = a.get(2).and_then(Value::as_object).cloned().unwrap_or_default();
        decide(&request_id, allow, given);
        Ok(Value::Null)
    });
    r.handle_sync("agents:get-diffs", |_, a| {
        let Some(id) = arg::<String>(&a, 0) else { return Ok(json!([])) };
        let from_mem = STATE.lock().session_diffs.get(&id).cloned().filter(|d| !d.is_empty());
        if let Some(d) = from_mem {
            return Ok(serde_json::to_value(d).unwrap());
        }
        if id.starts_with("antigravity:") {
            let diffs = files::get_agent_diffs(&id);
            if !diffs.is_empty() {
                STATE.lock().session_diffs.insert(id, diffs.clone());
            }
            return Ok(serde_json::to_value(diffs).unwrap());
        }
        Ok(json!([]))
    });
    r.handle_sync("agents:open-diff-file", |_, a| {
        let Some(path) = arg::<String>(&a, 0).filter(|p| !p.is_empty()) else { return Ok(json!(false)) };
        open_diff_file(path, arg::<f64>(&a, 1));
        Ok(json!(true))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static N: AtomicUsize = AtomicUsize::new(0);
    fn sid(tag: &str) -> String {
        format!("t-{tag}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))
    }

    fn capture() -> (AgentResponder, Arc<Mutex<Vec<Value>>>) {
        let got = Arc::new(Mutex::new(vec![]));
        let g = got.clone();
        (AgentResponder::new(move |v| g.lock().push(v)), got)
    }

    fn session_json(id: &str) -> Option<Value> {
        get_agent_sessions_snapshot().into_iter().find(|s| s["id"] == id)
    }

    #[test]
    fn clip_summarise_and_questions() {
        assert_eq!(clip("  a \n b  ", 10), "a b");
        assert_eq!(clip("abcdefghij", 5), "abcd…");
        assert_eq!(summarise("Bash", Some(&json!({"command":"ls -la"}))), "ls -la");
        assert_eq!(summarise("X", Some(&json!({"zzz":1}))), "{\"zzz\":1}");
        assert_eq!(summarise("AskUserQuestion", Some(&json!({"questions":[{"question":"Which one?"}]}))), "Question: Which one?");
        assert_eq!(summarise("Tool", None), "{}");
        let q = questions_of(Some(&json!({"questions":[{"question":"Pick","header":"H","multiSelect":true,"options":[{"label":"A","description":"da"},{"nolabel":1}]},"junk"]}))).unwrap();
        assert_eq!(q.len(), 1);
        assert_eq!((q[0].options.len(), q[0].multi_select, q[0].header.as_str()), (1, true, "H"));
        assert!(questions_of(Some(&json!({"questions":[]}))).is_none());
    }

    #[test]
    fn git_status_parsing() {
        let g = parse_git_status("## main...origin/main [ahead 1]\r\n M a.ts\r\n?? b.ts\r\n");
        assert_eq!(g, GitState { branch: "main".into(), changed: 2, files: vec!["M a.ts".into(), "?? b.ts".into()] });
        assert_eq!(parse_git_status("## No commits yet on dev\n").branch, "dev");
    }

    #[tokio::test]
    async fn session_lifecycle_through_events() {
        let id = sid("life");
        let (r, got) = capture();
        apply_agent_event(&json!({"session_id": id, "hook_event_name": "UserPromptSubmit", "cwd": "C:\\work\\proj", "prompt": "do   the thing"}), r);
        assert_eq!(*got.lock(), vec![json!({})]);
        let s = session_json(&id).unwrap();
        assert_eq!((s["state"].as_str(), s["name"].as_str(), s["title"].as_str(), s["source"].as_str()), (Some("working"), Some("proj"), Some("do the thing"), Some("claude")));
        assert!(s["pending"].is_null() && s["latestDiff"].is_null() && s["diffs"] == json!([]));

        let (r, _) = capture();
        apply_agent_event(&json!({"session_id": id, "hook_event_name": "PreToolUse", "tool_name": "Edit", "tool_input": {"file_path": "a.txt", "old_string": "x", "new_string": "y"}}), r);
        let s = session_json(&id).unwrap();
        assert!(s["detail"].as_str().unwrap().starts_with("Edit · a.txt"));
        assert_eq!(s["diffs"].as_array().unwrap().len(), 1);
        assert_eq!(s["latestDiff"]["added"], 1);
        assert!(get_session_transcript(&id).iter().any(|m| m.text == "Edited a.txt (+1 -1)"));

        let (r, _) = capture();
        apply_agent_event(&json!({"session_id": id, "hook_event_name": "Stop", "last_assistant_message": "All done"}), r);
        let s = session_json(&id).unwrap();
        assert_eq!((s["state"].as_str(), s["detail"].as_str()), (Some("done"), Some("All done")));

        let (r, got) = capture();
        apply_agent_event(&json!({"session_id": id, "hook_event_name": "SessionEnd"}), r);
        assert_eq!(*got.lock(), vec![json!({})]);
        assert!(session_json(&id).is_none());
        // Unknown events and missing ids just get an empty reply.
        let (r, got) = capture();
        apply_agent_event(&json!({"hook_event_name": "Stop"}), r);
        assert_eq!(*got.lock(), vec![json!({})]);
    }

    #[test]
    fn cursor_events_never_block() {
        let raw = sid("cur");
        let (r, got) = capture();
        apply_cursor_event(&json!({"conversation_id": raw, "hook_event_name": "afterFileEdit", "file_path": "C:\\p\\f.rs", "workspace_roots": ["C:\\p"]}), r);
        assert_eq!(*got.lock(), vec![json!({"continue": true, "permission": "allow"})]);
        let s = session_json(&format!("cursor:{raw}")).unwrap();
        assert_eq!((s["detail"].as_str(), s["name"].as_str(), s["source"].as_str()), (Some("Edit · f.rs"), Some("p"), Some("cursor")));
    }

    #[tokio::test]
    async fn held_permission_is_answered_by_the_notch() {
        let id = sid("perm");
        let (r, got) = capture();
        apply_agent_event(&json!({"session_id": id, "hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "rm x"}}), r);
        assert!(got.lock().is_empty(), "held open until answered");
        let s = session_json(&id).unwrap();
        assert_eq!(s["state"], "waiting");
        assert_eq!(s["pending"]["tool"], "Bash");
        assert_eq!(s["pending"]["summary"], "rm x");
        assert!(s["pending"].get("questions").is_none());

        assert!(resolve_pending_agent(&id, "allow", None));
        assert_eq!(
            *got.lock(),
            vec![json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow", "updatedInput": {"command": "rm x"}}}})]
        );
        let s = session_json(&id).unwrap();
        assert!(s["pending"].is_null());
        assert_eq!(s["state"], "working");
        assert!(!resolve_pending_agent(&id, "allow", None));
    }

    #[tokio::test]
    async fn ask_user_question_is_held_and_answered_with_text() {
        let id = sid("ask");
        let (r, got) = capture();
        let input = json!({"questions": [{"question": "Which db?", "options": [{"label": "pg"}, {"label": "sqlite"}]}]});
        apply_agent_event(&json!({"session_id": id, "hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion", "tool_input": input}), r);
        let s = session_json(&id).unwrap();
        assert_eq!(s["pending"]["questions"][0]["options"][1]["label"], "sqlite");
        assert_eq!(s["detail"], "Which db?");
        assert!(send_agent_message(&id, "  sqlite ").await);
        let reply = got.lock()[0].clone();
        assert_eq!(reply["hookSpecificOutput"]["permissionDecision"], "allow");
        assert_eq!(reply["hookSpecificOutput"]["updatedInput"]["answers"], json!({"Which db?": "sqlite"}));
        assert_eq!(reply["hookSpecificOutput"]["updatedInput"]["answer"], "sqlite");
        assert!(session_json(&id).unwrap()["pending"].is_null());
    }

    #[tokio::test]
    async fn decide_channel_denies_with_the_event_specific_shape() {
        let id = sid("dec");
        let (r, got) = capture();
        apply_agent_event(&json!({"session_id": id, "hook_event_name": "PermissionRequest", "tool_name": "Write", "tool_input": {}}), r);
        let rid = session_json(&id).unwrap()["pending"]["id"].as_str().unwrap().to_string();
        decide(&rid, false, Map::new());
        assert_eq!(got.lock()[0]["hookSpecificOutput"]["decision"], json!({"behavior": "deny", "message": "Denied from Blobi"}));
        assert_eq!(session_json(&id).unwrap()["state"], "idle");
    }

    #[tokio::test]
    async fn http_hook_server_holds_the_request_until_answered() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, server::router()).await.unwrap() });
        let client = reqwest::Client::new();
        let id = sid("http");

        // Wrong path / method -> 404.
        assert_eq!(client.get(format!("http://{addr}/hook")).send().await.unwrap().status(), 404);
        assert_eq!(client.post(format!("http://{addr}/nope")).body("{}").send().await.unwrap().status(), 404);
        // Bad JSON -> 400.
        assert_eq!(client.post(format!("http://{addr}/hook")).body("not json").send().await.unwrap().status(), 400);

        let c2 = client.clone();
        let url = format!("http://{addr}/hook");
        let body = json!({"session_id": id, "hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "ls"}}).to_string();
        let pending = tokio::spawn(async move { c2.post(url).body(body).send().await.unwrap() });
        for _ in 0..100 {
            if session_json(&id).map(|s| !s["pending"].is_null()).unwrap_or(false) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(!pending.is_finished());
        assert!(resolve_pending_agent(&id, "deny", None));
        let resp = pending.await.unwrap();
        assert_eq!(resp.status(), 200);
        assert_eq!(resp.headers()["content-type"], "application/json");
        let v: Value = resp.json().await.unwrap();
        assert_eq!(v["hookSpecificOutput"]["decision"]["behavior"], "deny");

        // Cursor endpoint replies at once.
        let v: Value = client
            .post(format!("http://{addr}/cursor"))
            .body(json!({"conversation_id": sid("c"), "hook_event_name": "stop"}).to_string())
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(v, json!({"continue": true, "permission": "allow"}));
    }

    #[tokio::test]
    async fn caller_going_away_forgets_the_pending_request() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, server::router()).await.unwrap() });
        let id = sid("gone");
        let client = reqwest::Client::builder().timeout(Duration::from_millis(300)).build().unwrap();
        let body = json!({"session_id": id, "hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {}}).to_string();
        let res = client.post(format!("http://{addr}/hook")).body(body).send().await;
        assert!(res.is_err(), "timed out while held");
        for _ in 0..100 {
            if session_json(&id).map(|s| s["pending"].is_null()).unwrap_or(false) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        panic!("pending was not cleared after the caller disconnected");
    }
}
