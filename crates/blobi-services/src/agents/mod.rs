//! Agents & AI workstream (port of `main/ipc/{agents,agentFiles,claudeIpc,runner,limits,github}.ts`).
//!
//! Claude Code sessions, live. Claude Code runs a "hook" command on its events; ours posts the
//! event to a small server here, on this machine only. A permission request is held open until
//! the notch answers it, and the answer goes back to Claude Code as the hook's output.
//!
//! Public API for `blobi-shell` (named-pipe server and phone server wiring):
//! [`apply_agent_event`], [`apply_cursor_event`], [`resolve_pending_agent`],
//! [`get_agent_sessions_snapshot`], [`get_session_transcript`], [`send_agent_message`],
//! [`on_agent_broadcast`], [`AgentResponder`], [`runner::stop_runner`].
use blobi_core::{arg, json, Router, SharedHost, Store, Value};
use once_cell::sync::{Lazy, OnceCell};
use parking_lot::Mutex;
use serde::Serialize;
use serde_json::Map;
use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub mod apps;
pub mod bridge;
pub mod claude;
pub mod completion;
pub mod diff;
pub mod files;
pub mod foreground;
pub mod github;
pub mod interrupt;
pub mod limits;
pub mod runner;
pub mod server;
pub mod setup;

use bridge::build_answer_reply;
use diff::{build_file_diff, now_ms, FileDiff};

pub const AGENTS_PORT: u16 = 47821;
/// Where the hook server's secret and the hook switches are kept in the store.
const HOOK_TOKEN: &str = "agentHookToken";
const HOOK_APPS: &str = "agentHooks";
/// A Codex or Antigravity session its files do not show (yet) but its hook told of is kept this long.
const STALE_HOOKED_MS: i64 = 30_000;
/// Answer the terminal's own prompt after this long, so Claude Code is never left waiting on a closed notch.
const HOLD_MS: u64 = 9 * 60 * 1000;
const STALE_MS: i64 = 6 * 60 * 60 * 1000;
const QUIET_MS: i64 = 10 * 60 * 1000;
const WORKING_MS: i64 = 20_000;
/// A session this old is forgotten. It stopped being shown long before (`STALE_MS`).
const FORGET_MS: i64 = 48 * 60 * 60 * 1000;
/// How often the Codex and Antigravity files are looked at while one of them is running...
const SCAN_EVERY: Duration = Duration::from_secs(2);
/// ...and while none is. Their folders are watched too, so a new session shows without waiting for this.
const IDLE_SCAN_EVERY: Duration = Duration::from_secs(15);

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
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| js_str(Some(x)))
            .collect::<Vec<_>>()
            .join(","),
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

/// Spawn on the ambient runtime when there is one, otherwise on the shared one (see `crate::rt`).
pub(crate) fn spawn<F>(f: F) -> tokio::task::JoinHandle<()>
where
    F: Future<Output = ()> + Send + 'static,
{
    crate::rt::handle().spawn(f)
}

/// The user's home folder. In tests it is a folder of their own, so no test can read or write
/// the real sessions, hooks and sign-ins.
pub(crate) fn home_dir() -> PathBuf {
    #[cfg(test)]
    return std::env::temp_dir().join(format!("blobi-test-home-{}", std::process::id()));
    #[cfg(not(test))]
    dirs::home_dir().unwrap_or_default()
}

/// A program on PATH, as `where` finds it: folder by folder, `.exe` before a `.cmd` shim.
pub(crate) fn find_program(name: &str) -> Option<PathBuf> {
    program_in(std::env::split_paths(&std::env::var_os("PATH")?), name)
}

fn program_in(mut folders: impl Iterator<Item = PathBuf>, name: &str) -> Option<PathBuf> {
    folders.find_map(|d| {
        ["exe", "cmd"]
            .iter()
            .map(|ext| d.join(format!("{name}.{ext}")))
            .find(|p| d.is_absolute() && p.is_file())
    })
}

/// Claude Code's program. Never found in tests, which must not start it.
pub(crate) fn find_claude() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    find_program("claude")
}

/// `claude -p` for `prompt`, and what to write to its stdin with [`feed`]. An npm install is a
/// `.cmd` shim, and cmd.exe takes no line break in an argument: there the prompt goes in by stdin.
pub(crate) fn claude_print(exe: &Path, prompt: &str) -> (tokio::process::Command, Option<String>) {
    let mut cmd = command(exe);
    cmd.arg("-p");
    if exe
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("cmd"))
    {
        cmd.stdin(std::process::Stdio::piped());
        return (cmd, Some(prompt.to_string()));
    }
    cmd.arg(prompt);
    (cmd, None)
}

/// Writes `input` to the child's stdin and closes it, without holding up the caller.
pub(crate) fn feed(child: &mut tokio::process::Child, input: Option<String>) {
    use tokio::io::AsyncWriteExt;
    if let (Some(mut stdin), Some(text)) = (child.stdin.take(), input) {
        spawn(async move {
            let _ = stdin.write_all(text.as_bytes()).await;
            let _ = stdin.shutdown().await;
        });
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
    /// Subagents it started that have not finished yet.
    pub subagents: u32,
    /// What each of them was asked to do, oldest first: a finish takes the oldest.
    #[serde(skip)]
    tasks: VecDeque<String>,
    /// Claude Code's transcript of the session, read to notice Esc.
    #[serde(skip)]
    transcript: String,
}

impl Session {
    fn new(id: &str, source: &str, name: String, cwd: String) -> Self {
        Session {
            id: id.into(),
            source: source.into(),
            name,
            cwd,
            state: "idle".into(),
            title: String::new(),
            detail: String::new(),
            updated: 0,
            pending: None,
            git: None,
            subagents: 0,
            tasks: VecDeque::new(),
            transcript: String::new(),
        }
    }
    /// Working, or waiting on an answer: a finish from here is news.
    fn running(&self) -> bool {
        matches!(self.state.as_str(), "working" | "waiting")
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
        AgentResponder {
            reply: Arc::new(reply),
            on_close: None,
        }
    }
    pub fn with_on_close(
        mut self,
        f: impl Fn(Box<dyn FnOnce() + Send>) + Send + Sync + 'static,
    ) -> Self {
        self.on_close = Some(Arc::new(f));
        self
    }
    fn send(&self, body: Value) {
        (self.reply)(body)
    }
}

/// A request waiting for an answer from the notch or the phone.
struct Held {
    /// Order of arrival.
    seq: u64,
    responder: AgentResponder,
    timer: tokio::task::JoinHandle<()>,
    hook_event_name: String,
    session_id: String,
    /// What it asked to run, so an answer can be handed back as part of it.
    input: Value,
    /// What the session shows while this is the request in front.
    pending: Pending,
    detail: String,
}

#[derive(Default)]
struct State {
    sessions: HashMap<String, Session>,
    session_diffs: HashMap<String, Vec<FileDiff>>,
    /// The `updated` of each Antigravity session when its transcript was last read for diffs.
    diffs_read: HashMap<String, i64>,
    messages: HashMap<String, Vec<ChatMessage>>,
    held: HashMap<String, Held>,
    git_checked: HashMap<String, i64>,
}

impl State {
    /// The held request to show for a session: the one that has waited longest.
    fn next_held(&self, session_id: &str) -> Option<&Held> {
        self.held
            .values()
            .filter(|h| h.session_id == session_id)
            .min_by_key(|h| h.seq)
    }

    /// Takes a request out, whoever ends it. If its session was showing it, the next one the
    /// session is still waiting on comes forward, so none is left held but invisible.
    fn release(&mut self, request_id: &str) -> Option<Held> {
        let entry = self.held.remove(request_id)?;
        entry.timer.abort();
        let next = self
            .next_held(&entry.session_id)
            .map(|h| (h.pending.clone(), h.detail.clone()));
        if let Some(s) = self
            .sessions
            .get_mut(&entry.session_id)
            .filter(|s| s.pending.as_ref().is_some_and(|p| p.id == request_id))
        {
            s.pending = None;
            if let Some((pending, detail)) = next {
                s.pending = Some(pending);
                s.detail = detail;
                s.state = "waiting".into();
            }
        }
        Some(entry)
    }

    /// Takes out everything a session was waiting on, for when it has moved on without an answer.
    fn release_all(&mut self, session_id: &str) -> Vec<Held> {
        let ids: Vec<String> = self
            .held
            .iter()
            .filter(|(_, h)| h.session_id == session_id)
            .map(|(id, _)| id.clone())
            .collect();
        ids.iter()
            .filter_map(|id| self.held.remove(id))
            .inspect(|h| h.timer.abort())
            .collect()
    }

    /// Drops what belongs to sessions nobody has heard from in two days.
    fn forget_old(&mut self, now: i64) {
        let State {
            sessions,
            session_diffs,
            diffs_read,
            messages,
            git_checked,
            ..
        } = self;
        sessions.retain(|_, s| s.pending.is_some() || now - s.updated < FORGET_MS);
        messages.retain(|id, m| {
            sessions.contains_key(id) || m.last().is_some_and(|m| now - m.timestamp < FORGET_MS)
        });
        session_diffs.retain(|id, _| sessions.contains_key(id) || messages.contains_key(id));
        diffs_read.retain(|id, _| sessions.contains_key(id));
        git_checked.retain(|id, _| sessions.contains_key(id));
    }
}

/// `<session>:<ms>-<n>`: the counter keeps two requests in the same millisecond apart.
fn new_request_id(session_id: &str) -> (u64, String) {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    (n, format!("{session_id}:{}-{n}", now_ms()))
}

static STATE: Lazy<Mutex<State>> = Lazy::new(Default::default);
static COMPLETIONS: Lazy<Mutex<completion::Completions>> = Lazy::new(Default::default);

/// Tells the notch that a session or a subagent finished, if that is news. Called after the
/// session list went out, so the notch already has the session in its finished state.
fn tell_finished(f: completion::Finish) {
    let alerts = *ALERTS.lock();
    // The kind of app that runs the session is in front, and the user asked for quiet then.
    if alerts.quiet_in_front
        && foreground::front_app().is_some_and(|front| foreground::shows(&f.source, &front))
    {
        return;
    }
    let Some(b) = COMPLETIONS.lock().handle_in(&f, now_ms(), alerts.mode) else {
        return;
    };
    if alerts.sound && (b.kind == "agent" || alerts.mode == completion::Mode::All) {
        foreground::chime();
    }
    if let Some(h) = HOST.get() {
        h.emit_all(
            "agents:completed",
            vec![serde_json::to_value(b).unwrap_or(Value::Null)],
        );
    }
}

/// How finishing agents are told (Settings > Home), kept in the store under `agentAlerts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Alerts {
    mode: completion::Mode,
    /// The system's notification sound with each banner.
    sound: bool,
    /// Say nothing while the kind of app that runs the session (any terminal, or Cursor) is in
    /// front. Off by default: Blobi can't tell which window or tab is the session's own.
    quiet_in_front: bool,
}
impl Alerts {
    fn read(v: &Value) -> Alerts {
        Alerts {
            mode: completion::Mode::read(v.get("mode").and_then(Value::as_str).unwrap_or("smart")),
            sound: v.get("sound").and_then(Value::as_bool).unwrap_or(false),
            quiet_in_front: v
                .get("quietInFront")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        }
    }
    fn to_json(self) -> Value {
        json!({"mode": self.mode.name(), "sound": self.sound, "quietInFront": self.quiet_in_front})
    }
}
static ALERTS: Lazy<Mutex<Alerts>> = Lazy::new(|| Mutex::new(Alerts::read(&Value::Null)));
const ALERTS_KEY: &str = "agentAlerts";

/// How long a working session is silent before its transcript is read for an Esc.
const ESC_QUIET_MS: i64 = 3_000;

/// A working Claude Code session that went silent is read for an Esc; one that was stopped
/// that way is idle again, without a banner (pressing Esc is not finishing).
fn check_interrupts() {
    let now = now_ms();
    let quiet: Vec<(String, String, i64)> = STATE
        .lock()
        .sessions
        .values()
        .filter(|s| {
            s.source == "claude"
                && s.state == "working"
                && s.pending.is_none()
                && !s.transcript.is_empty()
                && now - s.updated > ESC_QUIET_MS
        })
        .map(|s| (s.id.clone(), s.transcript.clone(), s.updated))
        .collect();
    let stopped: Vec<(String, i64)> = quiet
        .into_iter()
        .filter(|(_, path, _)| interrupt::interrupted(&interrupt::tail(Path::new(path))))
        .map(|(id, _, at)| (id, at))
        .collect();
    if stopped.is_empty() {
        return;
    }
    let mut changed = false;
    {
        let mut st = STATE.lock();
        for (id, at) in stopped {
            // Only if nothing came from it while the file was read.
            if let Some(s) = st
                .sessions
                .get_mut(&id)
                .filter(|s| s.updated == at && s.state == "working")
            {
                s.state = "idle".into();
                s.detail = "Interrupted".into();
                s.tasks.clear();
                s.subagents = 0;
                changed = true;
            }
        }
    }
    if changed {
        broadcast();
    }
}

async fn watch_interrupts() {
    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let _ = tokio::task::spawn_blocking(check_interrupts).await;
    }
}
fn finish_of(s: &Session, subagent: bool, task: String) -> completion::Finish {
    let some = |t: String| Some(t).filter(|t| !t.is_empty());
    completion::Finish {
        source: s.source.clone(),
        session_id: s.id.clone(),
        agent_id: None,
        task: some(task),
        project: some(s.name.clone()),
        subagent,
    }
}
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

pub(crate) fn add_session_diff(
    diffs: &mut HashMap<String, Vec<FileDiff>>,
    session_id: &str,
    diff: FileDiff,
) {
    let list = diffs.entry(session_id.to_string()).or_default();
    list.insert(0, diff);
    if list.len() > 40 {
        list.pop();
    }
}

fn add_session_message(
    messages: &mut HashMap<String, Vec<ChatMessage>>,
    session_id: &str,
    role: &str,
    text: &str,
) {
    if text.trim().is_empty() {
        return;
    }
    let list = messages.entry(session_id.to_string()).or_default();
    let r = uuid::Uuid::new_v4().simple().to_string();
    list.push(ChatMessage {
        id: format!("{session_id}-{}-{}", now_ms(), &r[..4]),
        role: role.into(),
        text: text.trim().to_string(),
        timestamp: now_ms(),
    });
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
                            Some(QuestionOption {
                                label: clip_v(o.get("label"), 60),
                                description: clip_v(o.get("description"), 100),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            item.get("question")?.as_str()?;
            Some(Question {
                question: clip_v(item.get("question"), 240),
                header: clip_v(item.get("header"), 24),
                options,
                multi_select: item.get("multiSelect") == Some(&Value::Bool(true)),
            })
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
        if let Some(arr) = i
            .get("questions")
            .and_then(Value::as_array)
            .filter(|a| !a.is_empty())
        {
            let text = match &arr[0] {
                Value::String(s) => s.clone(),
                q => q
                    .get("question")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            };
            if !text.is_empty() {
                return format!("Question: {}", clip(&text, 120));
            }
        }
    }
    let pick = [
        "command",
        "file_path",
        "path",
        "url",
        "pattern",
        "description",
        "prompt",
    ]
    .iter()
    .find_map(|k| i.get(*k).filter(|v| !v.is_null()));
    let s = match pick {
        Some(p) => clip(&js_str(Some(p)), 160),
        None => clip(&i.to_string(), 160),
    };
    or_else(s, tool)
}

pub(crate) fn parse_git_status(stdout: &str) -> GitState {
    let mut lines: Vec<&str> = stdout
        .split('\n')
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.is_empty())
        .collect();
    let head = if lines.is_empty() {
        ""
    } else {
        lines.remove(0)
    };
    let h = head.strip_prefix("## ").unwrap_or(head);
    let h = h.strip_prefix("No commits yet on ").unwrap_or(h);
    let branch = h.split("...").next().unwrap_or("").to_string();
    GitState {
        branch,
        changed: lines.len(),
        files: lines.iter().take(6).map(|l| l.trim().to_string()).collect(),
    }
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
        cmd.args(["-C", &cwd, "status", "--porcelain=v1", "-b"])
            .kill_on_drop(true);
        let out = tokio::time::timeout(Duration::from_secs(5), cmd.output()).await;
        let next = match out {
            Ok(Ok(o)) if o.status.success() => {
                Some(parse_git_status(&String::from_utf8_lossy(&o.stdout)))
            }
            _ => None,
        };
        {
            let mut st = STATE.lock();
            let Some(s) = st.sessions.get_mut(&id) else {
                return;
            };
            if s.git == next {
                return;
            }
            s.git = next;
        }
        broadcast();
    });
}

// ---------------------------------------------------------------- snapshot / broadcast

/// Reads the edits of Antigravity sessions from their transcripts, without holding the state
/// meanwhile: hook events wait on that lock. A transcript is read again only after it changed.
fn refresh_antigravity_diffs() {
    let wanted: Vec<(String, i64)> = {
        let st = STATE.lock();
        st.sessions
            .values()
            .filter(|s| {
                s.source == "antigravity"
                    && st.session_diffs.get(&s.id).is_none_or(Vec::is_empty)
                    && st.diffs_read.get(&s.id) != Some(&s.updated)
            })
            .map(|s| (s.id.clone(), s.updated))
            .collect()
    };
    for (id, updated) in wanted {
        let diffs = files::get_agent_diffs(&id);
        let mut st = STATE.lock();
        if !diffs.is_empty() {
            st.session_diffs.insert(id.clone(), diffs);
        }
        st.diffs_read.insert(id, updated);
    }
}

fn snapshot() -> Vec<Value> {
    refresh_antigravity_diffs();
    let mut st = STATE.lock();
    let now = now_ms();
    st.forget_old(now);
    let mut rows: Vec<(bool, i64, Value)> = vec![];
    for s in st.sessions.values().filter(|s| now - s.updated < STALE_MS) {
        let diffs = st
            .session_diffs
            .get(&s.id)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let mut v = serde_json::to_value(s).unwrap_or(Value::Null);
        // A session that stopped reporting mid-work (its terminal was closed) is not running.
        if s.state == "working"
            && s.pending.is_none()
            && s.source != "codex"
            && s.source != "antigravity"
            && now - s.updated > QUIET_MS
        {
            v["state"] = json!("idle");
        }
        v["latestDiff"] = json!(diffs.first());
        v["diffs"] = json!(diffs);
        rows.push((s.pending.is_some(), s.updated, v));
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    rows.into_iter().map(|r| r.2).collect()
}

pub(crate) fn broadcast() {
    // From the look to the telling, one at a time: an older list must not arrive last.
    static TELLING: Mutex<()> = Mutex::new(());
    let _telling = TELLING.lock();
    let list = snapshot();
    if let Some(h) = HOST.get() {
        h.emit_all("agents:update", vec![Value::Array(list.clone())]);
    }
    let listeners: Vec<Listener> = LISTENERS.lock().iter().map(|(_, l)| l.clone()).collect();
    for cb in listeners {
        cb(&list);
    }
}

pub fn get_agent_sessions_snapshot() -> Vec<Value> {
    snapshot()
}

/// Holds a request open, and shows it (`wait`: the request and its line) as what its session is waiting on.
fn hold(
    st: &mut State,
    seq: u64,
    responder: &AgentResponder,
    event_name: &str,
    input: Option<&Value>,
    session: &mut Session,
    wait: (Pending, String),
) {
    hold_for(
        st, seq, responder, event_name, input, session, wait, HOLD_MS,
    )
}

/// The same, answered by the app itself after `ms` when nobody answers on the notch.
#[allow(clippy::too_many_arguments)]
fn hold_for(
    st: &mut State,
    seq: u64,
    responder: &AgentResponder,
    event_name: &str,
    input: Option<&Value>,
    session: &mut Session,
    wait: (Pending, String),
    ms: u64,
) {
    let (pending, detail) = wait;
    let request_id = pending.id.clone();
    let rid = request_id.clone();
    let timer = spawn(async move {
        tokio::time::sleep(Duration::from_millis(ms)).await;
        expire(&rid);
    });
    session.state = "waiting".into();
    session.detail = detail.clone();
    session.pending = Some(pending.clone());
    st.held.insert(
        request_id,
        Held {
            seq,
            responder: responder.clone(),
            timer,
            hook_event_name: event_name.into(),
            session_id: session.id.clone(),
            input: input
                .cloned()
                .filter(|v| !v.is_null())
                .unwrap_or_else(|| json!({})),
            pending,
            detail,
        },
    );
}

/// Nobody answered in time: the terminal asks instead, and the notch stops asking.
fn expire(request_id: &str) {
    let entry = STATE.lock().release(request_id);
    if let Some(e) = entry {
        e.responder.send(apps::unanswered(&e.hook_event_name));
        broadcast();
    }
}

/// If Claude Code gives up first (its own timeout, or the user answered in the terminal), forget it.
fn register_close(responder: &AgentResponder, request_id: String) {
    let Some(on_close) = &responder.on_close else {
        return;
    };
    on_close(Box::new(move || {
        let removed = STATE.lock().release(&request_id).is_some();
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
        let moot = {
            let mut st = STATE.lock();
            st.sessions.remove(&id);
            st.release_all(&id)
        };
        moot.iter().for_each(|h| h.responder.send(json!({})));
        broadcast();
        return responder.send(json!({}));
    }
    let tool_input = event.get("tool_input");
    let mut held_request: Option<String> = None;
    let mut finished: Option<completion::Finish> = None;
    // A new prompt or the end of the turn: whatever was still being asked is settled without us.
    let moot = if matches!(name.as_str(), "UserPromptSubmit" | "Stop") {
        STATE.lock().release_all(&id)
    } else {
        vec![]
    };
    moot.iter().for_each(|h| h.responder.send(json!({})));
    let cwd;
    let handled = {
        let mut st = STATE.lock();
        let mut to_hold: Option<(u64, (Pending, String))> = None;
        let State {
            sessions,
            session_diffs,
            messages,
            ..
        } = &mut *st;
        cwd = match event.get("cwd").filter(|v| !v.is_null()) {
            Some(v) => js_str(Some(v)),
            None => sessions.get(&id).map(|s| s.cwd.clone()).unwrap_or_default(),
        };
        let mut session = sessions.remove(&id).unwrap_or_else(|| {
            Session::new(
                &id,
                "claude",
                or_else(basename(&cwd), "Claude Code"),
                cwd.clone(),
            )
        });
        session.cwd = cwd.clone();
        session.name = or_else(basename(&cwd), &session.name);
        session.updated = now_ms();
        let was_running = session.running();
        if let Some(path) = event
            .get("transcript_path")
            .and_then(Value::as_str)
            .filter(|p| !p.is_empty())
        {
            session.transcript = path.to_string();
        }

        let mut handled = true;
        match name.as_str() {
            "SessionStart" => {
                session.state = "idle".into();
                session.detail = "Ready".into();
            }
            "UserPromptSubmit" => {
                COMPLETIONS.lock().turn_started(&session.source, &id);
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
                    let (seq, request_id) = new_request_id(&id);
                    let questions = questions_of(tool_input);
                    let first_q = questions
                        .as_ref()
                        .and_then(|q| q.first())
                        .map(|q| q.question.clone())
                        .filter(|q| !q.is_empty());
                    let summary = first_q
                        .clone()
                        .unwrap_or_else(|| summarise(&tool_name, tool_input));
                    let detail = match &first_q {
                        Some(q) => clip(q, 60),
                        None => "Has a question".into(),
                    };
                    let msg = match &first_q {
                        Some(q) => format!("AskUserQuestion: {q}"),
                        None => format!("AskUserQuestion: {}", summarise(&tool_name, tool_input)),
                    };
                    add_session_message(messages, &id, "tool", &msg);
                    to_hold = Some((
                        seq,
                        (
                            Pending {
                                id: request_id,
                                tool: tool_name,
                                summary,
                                questions,
                            },
                            detail,
                        ),
                    ));
                } else {
                    // Starting a subagent: what it was asked, for when it finishes.
                    if matches!(tool_name.as_str(), "Task" | "Agent") {
                        let asked = tool_input
                            .and_then(|i| i.get("description").or_else(|| i.get("subagent_type")));
                        session.tasks.push_back(clip_v(asked, 60));
                        session.subagents = session.tasks.len() as u32;
                    }
                    // Normal tool execution.
                    session.state = "working".into();
                    session.pending = None;
                    session.detail = format!(
                        "{} · {}",
                        or_else(tool_name.clone(), "Working"),
                        summarise(&tool_name, tool_input)
                    );
                    let diff = build_file_diff(&tool_name, tool_input, &id);
                    let msg = match &diff {
                        Some(d) => format!("Edited {} (+{} -{})", d.file_name, d.added, d.removed),
                        None => format!(
                            "{}: {}",
                            or_else(tool_name.clone(), "Tool"),
                            summarise(&tool_name, tool_input)
                        ),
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
                session.detail = format!(
                    "{} · {}",
                    or_else(tool_name.clone(), "Working"),
                    summarise(&tool_name, tool_input)
                );
                if let Some(d) = build_file_diff(&tool_name, tool_input, &id) {
                    add_session_diff(session_diffs, &id, d);
                }
            }
            "Notification" => {
                session.state = "waiting".into();
                session.detail = or_else(clip_v(event.get("message"), 140), "Needs your attention");
            }
            "SubagentStop" => {
                // The session itself carries on.
                let asked = session.tasks.pop_front().unwrap_or_default();
                session.subagents = session.tasks.len() as u32;
                let kind = clip_v(event.get("agent_type"), 60);
                let mut f = finish_of(&session, true, or_else(asked, &kind));
                f.agent_id = Some(js_str(event.get("agent_id"))).filter(|a| !a.is_empty());
                finished = Some(f);
            }
            "Stop" => {
                session.tasks.clear();
                session.subagents = 0;
                if was_running {
                    finished = Some(finish_of(&session, false, session.title.clone()));
                }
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
                let (seq, request_id) = new_request_id(&id);
                let questions = if tool == "AskUserQuestion" {
                    questions_of(tool_input)
                } else {
                    None
                };
                let first_q = questions
                    .as_ref()
                    .and_then(|q| q.first())
                    .map(|q| q.question.clone())
                    .filter(|q| !q.is_empty());
                let summary = first_q
                    .clone()
                    .unwrap_or_else(|| summarise(&tool, tool_input));
                let detail = match &first_q {
                    Some(q) => clip(q, 60),
                    None => format!("Wants to use {tool}"),
                };
                to_hold = Some((
                    seq,
                    (
                        Pending {
                            id: request_id,
                            tool,
                            summary,
                            questions,
                        },
                        detail,
                    ),
                ));
            }
            _ => handled = false,
        }
        if let Some((seq, wait)) = to_hold {
            held_request = Some(wait.0.id.clone());
            hold(
                &mut st,
                seq,
                &responder,
                &name,
                tool_input,
                &mut session,
                wait,
            );
        }
        // Another tool of the session starting or ending answers nothing: a request still held
        // stays in sight. The event may be about the very tool that waits; that one has been
        // answered elsewhere.
        if session.pending.is_none() && matches!(&*name, "PreToolUse" | "PostToolUse") {
            let tool = js_str(event.get("tool_name"));
            let summary = summarise(&tool, tool_input);
            if let Some(h) = st
                .next_held(&id)
                .filter(|h| (&h.pending.tool, &h.pending.summary) != (&tool, &summary))
            {
                session.pending = Some(h.pending.clone());
                session.detail = h.detail.clone();
                session.state = "waiting".into();
            }
        }
        st.sessions.insert(id.clone(), session);
        handled
    };
    refresh_git(&id, &cwd);
    if !handled {
        return responder.send(json!({}));
    }
    if let Some(rid) = held_request {
        register_close(&responder, rid);
        broadcast();
        return;
    }
    broadcast();
    responder.send(json!({}));
    if let Some(f) = finished {
        tell_finished(f);
    }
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
    let mut finished = None;
    let root0 = event
        .get("workspace_roots")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .filter(|v| !v.is_null());
    let cwd;
    {
        let mut st = STATE.lock();
        let State {
            sessions, messages, ..
        } = &mut *st;
        cwd = match root0 {
            Some(v) => js_str(Some(v)),
            None => sessions.get(&id).map(|s| s.cwd.clone()).unwrap_or_default(),
        };
        let mut session = sessions
            .remove(&id)
            .unwrap_or_else(|| Session::new(&id, "cursor", "Cursor".into(), cwd.clone()));
        session.cwd = cwd.clone();
        session.name = or_else(basename(&cwd), &session.name);
        session.updated = now_ms();
        if name == "stop" && session.running() {
            finished = Some(finish_of(&session, false, session.title.clone()));
        }
        match name.as_str() {
            "beforeSubmitPrompt" => {
                COMPLETIONS.lock().turn_started("cursor", &id);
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
    if let Some(f) = finished {
        tell_finished(f);
    }
}

/// Codex and Antigravity: sessions inferred from the files they write (see files.rs).
///
/// True while there is one to follow.
pub(crate) fn sync_file_agents() -> bool {
    let agents = files::scan_file_agents();
    let active = !agents.is_empty();
    let mut changed = false;
    let mut finished = vec![];
    {
        let mut st = STATE.lock();
        let mut seen = std::collections::HashSet::new();
        for a in agents {
            seen.insert(a.id.clone());
            let state = if now_ms() - a.mtime < WORKING_MS {
                "working"
            } else {
                "done"
            };
            let detail = if state == "working" {
                "Working"
            } else {
                "Finished"
            };
            let prev = st.sessions.get(&a.id);
            if let Some(p) = prev {
                let title_now = if a.title.is_empty() {
                    p.title.clone()
                } else {
                    a.title.clone()
                };
                if p.state == state && p.updated == a.mtime && p.title == title_now {
                    continue;
                }
            }
            let label = if a.source == "codex" {
                "Codex"
            } else {
                "Antigravity"
            };
            let title = if !a.title.is_empty() {
                a.title.clone()
            } else {
                match prev.map(|p| p.title.clone()).filter(|t| !t.is_empty()) {
                    Some(t) => t,
                    None => label.to_string(),
                }
            };
            let git = prev.and_then(|p| p.git.clone());
            let was_working = prev.is_some_and(|p| p.state == "working");
            // A request its hook is holding stays in sight, whatever the files say.
            let pending = prev.and_then(|p| p.pending.clone());
            let state = if pending.is_some() { "waiting" } else { state };
            let detail = match (&pending, prev) {
                (Some(_), Some(p)) => p.detail.clone(),
                _ => detail.to_string(),
            };
            if !was_working && state == "working" {
                COMPLETIONS.lock().turn_started(a.source, &a.id);
            }
            st.sessions.insert(
                a.id.clone(),
                Session {
                    id: a.id.clone(),
                    source: a.source.into(),
                    name: or_else(a.name.clone(), label),
                    cwd: a.cwd.clone(),
                    state: state.into(),
                    title,
                    detail,
                    updated: a.mtime,
                    pending,
                    git,
                    subagents: 0,
                    tasks: VecDeque::new(),
                    transcript: String::new(),
                },
            );
            let s = &st.sessions[&a.id];
            if was_working && s.state == "done" {
                finished.push(finish_of(s, false, s.title.clone()));
            }
            changed = true;
        }
        let stale: Vec<String> = st
            .sessions
            .values()
            .filter(|s| {
                (s.source == "codex" || s.source == "antigravity")
                    && !seen.contains(&s.id)
                    && s.pending.is_none()
                    && now_ms() - s.updated > STALE_HOOKED_MS
            })
            .map(|s| s.id.clone())
            .collect();
        for id in stale {
            st.sessions.remove(&id);
            changed = true;
        }
    }
    if changed {
        broadcast();
    }
    finished.into_iter().for_each(tell_finished);
    active
}

/// Keeps the Codex and Antigravity sessions up to date. While one is running its files are read
/// every two seconds; while none is, a change in their folders is what starts a look.
async fn follow_file_agents() {
    let changed = Arc::new(tokio::sync::Notify::new());
    let mut watch = files::Watch::new(home_dir(), changed.clone());
    loop {
        let looked = tokio::task::spawn_blocking(move || {
            let watching = watch.refresh();
            let active = sync_file_agents();
            (watch, watching && !active)
        })
        .await;
        let Ok((back, idle)) = looked else { return };
        watch = back;
        tokio::time::sleep(SCAN_EVERY).await;
        if idle {
            let _ = tokio::time::timeout(IDLE_SCAN_EVERY - SCAN_EVERY, changed.notified()).await;
        }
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

/// The held request `id` names: a request id, or a session id, which stands for the request that
/// session is showing (what the phone and the pipe saw when they answered).
fn find_held(st: &State, id: &str) -> Option<String> {
    if st.held.contains_key(id) {
        return Some(id.to_string());
    }
    let shown = st.sessions.get(id)?.pending.as_ref()?.id.clone();
    st.held.contains_key(&shown).then_some(shown)
}

/// Answers one held request: replies to its hook, moves its session on, and passes the answer to
/// the running Claude Code. False when the request is no longer held.
fn answer(
    request_id: &str,
    allow: bool,
    answers: &Map<String, Value>,
    typed: Option<&str>,
) -> bool {
    let Some(entry) = STATE.lock().release(request_id) else {
        return false;
    };
    let own = apps::app_reply(&entry.hook_event_name, allow);
    let for_claude = own.is_none();
    entry.responder.send(own.unwrap_or_else(|| {
        build_answer_reply(
            &entry.hook_event_name,
            allow,
            Some(&entry.input),
            answers,
            typed,
        )
    }));
    let cwd = {
        let mut st = STATE.lock();
        st.sessions.get_mut(&entry.session_id).map(|s| {
            s.updated = now_ms();
            if s.pending.is_none() {
                s.state = if allow {
                    "working".into()
                } else {
                    "idle".into()
                };
                if let Some(t) = typed {
                    s.detail = format!("Answered: {}", clip(t, 60));
                }
            }
            s.cwd.clone()
        })
    };
    broadcast();
    let text = match typed {
        Some(t) => t.to_string(),
        None => or_else(
            choice_text(answers),
            if allow { "Approved" } else { "Denied" },
        ),
    };
    // Only Claude Code's own sessions are told in the terminal what was answered.
    if for_claude {
        forward_to_claude(&entry.session_id, cwd.as_deref(), text);
    }
    true
}

/// The notch (or the phone) answers a held permission request or question. `id` is the request's
/// own id, or its session's.
pub fn resolve_pending_agent(id: &str, decision: &str, response_input: Option<&Value>) -> bool {
    let Some(request_id) = find_held(&STATE.lock(), id) else {
        return false;
    };
    let answers: Map<String, Value> = match response_input {
        Some(v) => match v
            .get("answers")
            .filter(|a| !a.is_null() && *a != &json!(false) && *a != &json!(""))
        {
            Some(Value::Object(m)) => m.clone(),
            Some(_) => Map::new(),
            None => v.as_object().cloned().unwrap_or_default(),
        },
        None => Map::new(),
    };
    answer(&request_id, decision == "allow", &answers, None)
}

/// What a typed message does to the request a session is showing.
enum Reply {
    /// It was a question, and the message is the answer.
    Answered,
    /// It is a permission request: only Allow or Deny may settle it.
    NeedsDecision(String),
    NothingHeld,
}

/// A typed message answers a question. It never settles a permission request: "yes, but..." is
/// not an approval, and the notch has buttons for that.
fn reply_to_held(session_id: &str, text: &str) -> Reply {
    let (request_id, questions) = {
        let st = STATE.lock();
        let Some(rid) = find_held(&st, session_id) else {
            return Reply::NothingHeld;
        };
        let entry = &st.held[&rid];
        if entry.pending.tool != "AskUserQuestion" {
            return Reply::NeedsDecision(entry.pending.tool.clone());
        }
        let asked: Vec<String> = match entry.input.get("questions").and_then(Value::as_array) {
            Some(qs) => qs
                .iter()
                .filter_map(|q| q.as_str().or_else(|| q.get("question")?.as_str()))
                .map(String::from)
                .collect(),
            None => vec![],
        };
        (rid, asked)
    };
    let mut answers: Map<String, Value> = questions
        .into_iter()
        .filter(|q| !q.is_empty())
        .map(|q| (q, json!(text)))
        .collect();
    if answers.is_empty() {
        answers.insert("response".into(), json!(text));
    }
    if answer(&request_id, true, &answers, Some(text)) {
        Reply::Answered
    } else {
        Reply::NothingHeld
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
            fallback.push(ChatMessage {
                id: format!("{session_id}-0"),
                role: "user".into(),
                text: s.title.clone(),
                timestamp: s.updated,
            });
        }
        if !s.detail.is_empty() {
            fallback.push(ChatMessage {
                id: format!("{session_id}-1"),
                role: "assistant".into(),
                text: s.detail.clone(),
                timestamp: s.updated,
            });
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

    // A held request for this session (PreToolUse AskUserQuestion or PermissionRequest). First,
    // so a message that cannot be delivered is not recorded as sent.
    match reply_to_held(session_id, &clean) {
        Reply::Answered => {
            say(session_id, "user", &clean);
            return true;
        }
        Reply::NeedsDecision(tool) => {
            say(session_id, "tool", &format!("Not sent: \"{}\". It is waiting for permission to use {tool}. Allow or deny that first.", clip(&clean, 80)));
            broadcast();
            return false;
        }
        Reply::NothingHeld => say(session_id, "user", &clean),
    }
    let home = home_dir();

    // 1. Antigravity session: dispatch the message straight to the Antigravity CLI/agent.
    if let Some(conversation_id) = session_id.strip_prefix("antigravity:") {
        let exe = home.join(".gemini").join("bin").join("agy.exe");
        let bat = home
            .join(".gemini")
            .join("antigravity")
            .join("bin")
            .join("agentapi.bat");
        working(session_id, clip(&clean, 80));
        let (sid, conv) = (session_id.to_string(), conversation_id.to_string());
        if exe.exists() {
            spawn(async move {
                let out = command(&exe)
                    .args(["--conversation", &conv, "--print", &clean])
                    .output()
                    .await;
                if let Ok(o) = out {
                    say(&sid, "assistant", String::from_utf8_lossy(&o.stdout).trim());
                }
                finish_session(&sid, None);
            });
            return true;
        } else if bat.exists() {
            spawn(async move {
                // cmd.exe takes no line break in an argument.
                let line = clean.split_whitespace().collect::<Vec<_>>().join(" ");
                let out = command(&bat)
                    .args(["send-message", &conv, &line])
                    .output()
                    .await;
                if let Ok(o) = out {
                    say(&sid, "assistant", String::from_utf8_lossy(&o.stdout).trim());
                }
                finish_session(&sid, None);
            });
            return true;
        }
    }

    // 2. A Claude Code session.
    let (source_claude, cwd) = {
        let st = STATE.lock();
        let s = st.sessions.get(session_id);
        (
            s.map(|s| s.source == "claude").unwrap_or(false) || !session_id.contains(':'),
            s.map(|s| s.cwd.clone()),
        )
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
        let raw_id = session_id
            .strip_prefix("claude:")
            .unwrap_or(session_id)
            .to_string();
        let run_cwd = cwd
            .filter(|c| !c.is_empty())
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::current_dir().ok());
        let local = home.join(".local").join("bin").join("claude.exe");
        let exe = if local.exists() {
            Some(local)
        } else {
            find_claude()
        };
        let sid = session_id.to_string();
        let Some(exe) = exe else {
            say(
                &sid,
                "assistant",
                "Error: Claude Code is not installed, or is not on your PATH.",
            );
            finish_session(&sid, Some("Done"));
            return true;
        };
        spawn(async move {
            let (mut cmd, input) = claude_print(&exe, &clean);
            cmd.args(["--resume", &raw_id])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped());
            if let Some(d) = run_cwd {
                cmd.current_dir(d);
            }
            let out = match cmd.spawn() {
                Ok(mut child) => {
                    feed(&mut child, input);
                    child.wait_with_output().await
                }
                Err(e) => Err(e),
            };
            match out {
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

/// Files that opening would run.
const RUNS: [&str; 20] = [
    "bat", "cmd", "com", "exe", "hta", "js", "jse", "lnk", "msi", "ps1", "psm1", "py", "pyw",
    "reg", "scr", "url", "vbe", "vbs", "wsf", "wsh",
];

fn open_diff_file(file_path: String, line: Option<f64>) {
    let target = match line.filter(|l| *l != 0.0) {
        Some(l) if l.fract() == 0.0 => format!("{file_path}:{}", l as i64),
        Some(l) => format!("{file_path}:{l}"),
        None => file_path.clone(),
    };
    spawn(async move {
        // VS Code puts a `.cmd` shim on PATH, which only starts when named in full.
        let ok = match find_program("code") {
            Some(code) => command(code)
                .args(["-g", &target])
                .status()
                .await
                .is_ok_and(|s| s.success()),
            None => false,
        };
        if !ok {
            // To be read, not run, which is what Windows does with some of what agents write.
            let runs = Path::new(&file_path)
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| RUNS.contains(&&*e.to_lowercase()));
            let _ = match runs {
                true => open::with(&file_path, "notepad.exe"),
                false => open::that(&file_path),
            };
        }
    });
}

pub fn register(r: &mut Router, host: SharedHost, store: Arc<Store>) {
    let _ = HOST.set(host.clone());
    // The runner, limits and github channels live in their own modules.
    runner::register(r, host.clone(), store.clone());
    limits::register(r, host.clone(), store.clone());
    github::register(r, host.clone(), store.clone());

    // The hooks' secret is kept, so the commands written into the user's files stay valid.
    match store.get(HOOK_TOKEN).as_str().filter(|t| t.len() >= 32) {
        Some(t) => server::set_token(t.to_string()),
        None => {
            store.set(HOOK_TOKEN, json!(server::token()));
        }
    }
    // Connect the apps that are switched on, and take our hooks out of the ones switched off.
    setup::apply(setup::Apps::read(&store.get(HOOK_APPS)));
    *ALERTS.lock() = Alerts::read(&store.get(ALERTS_KEY));
    server::start();
    spawn(watch_interrupts());

    spawn(follow_file_agents());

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
    // Connected while any app's hooks are on, so turning Claude Code's off doesn't hide the others.
    let shows =
        |store: &Store| setup::connected() || setup::Apps::read(&store.get(HOOK_APPS)).others();
    r.handle_sync("agents:get", {
        let store = store.clone();
        move |_, _| Ok(json!({"sessions": snapshot(), "connected": shows(&store), "setupError": setup::last_error()}))
    });
    // The widget's button: switches Claude Code on and leaves the other switches as they are.
    r.handle_sync("agents:connect", {
        let store = store.clone();
        move |_, _| {
            let mut apps = setup::Apps::read(&store.get(HOOK_APPS));
            apps.claude = true;
            store.set(HOOK_APPS, apps.to_json());
            setup::apply(apps);
            Ok(json!(shows(&store)))
        }
    });
    r.handle_sync("agents:disconnect", {
        let store = store.clone();
        move |_, _| {
            let mut apps = setup::Apps::read(&store.get(HOOK_APPS));
            apps.claude = false;
            store.set(HOOK_APPS, apps.to_json());
            setup::apply(apps);
            Ok(json!(shows(&store)))
        }
    });
    // How finishing agents are told.
    r.handle_sync("agents:alerts", |_, _| Ok(ALERTS.lock().to_json()));
    r.handle_sync("agents:set-alerts", {
        let store = store.clone();
        move |_, a| {
            let mut now = ALERTS.lock().to_json();
            if let (Some(Value::Object(given)), Some(m)) = (a.first(), now.as_object_mut()) {
                for k in ["mode", "sound", "quietInFront"] {
                    if let Some(v) = given.get(k) {
                        m.insert(k.into(), v.clone());
                    }
                }
            }
            let alerts = Alerts::read(&now);
            *ALERTS.lock() = alerts;
            store.set(ALERTS_KEY, alerts.to_json());
            Ok(alerts.to_json())
        }
    });
    // The switches in Settings: which apps Blobi writes its hooks into.
    let hooks_of = |store: &Store| json!({"apps": setup::Apps::read(&store.get(HOOK_APPS)).to_json(), "error": setup::last_error()});
    r.handle_sync("agents:hooks", {
        let store = store.clone();
        move |_, _| Ok(hooks_of(&store))
    });
    r.handle_sync("agents:set-hooks", {
        let store = store.clone();
        move |_, a| {
            let (Some(app), Some(on)) = (arg::<String>(&a, 0), arg::<bool>(&a, 1)) else {
                return Ok(hooks_of(&store));
            };
            let mut apps = setup::Apps::read(&store.get(HOOK_APPS));
            match app.as_str() {
                "claude" => apps.claude = on,
                "cursor" => apps.cursor = on,
                "antigravity" => apps.antigravity = on,
                "codex" => apps.codex = on,
                _ => return Ok(hooks_of(&store)),
            }
            store.set(HOOK_APPS, apps.to_json());
            setup::apply(apps);
            Ok(hooks_of(&store))
        }
    });
    r.handle_sync("agents:decide", |_, a| {
        let Some(request_id) = arg::<String>(&a, 0) else {
            return Ok(Value::Null);
        };
        let allow = a
            .get(1)
            .map(|v| {
                !matches!(v, Value::Null | Value::Bool(false)) && *v != json!(0) && *v != json!("")
            })
            .unwrap_or(false);
        let given = a
            .get(2)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        answer(&request_id, allow, &given, None);
        Ok(Value::Null)
    });
    r.handle_sync("agents:get-diffs", |_, a| {
        let Some(id) = arg::<String>(&a, 0) else {
            return Ok(json!([]));
        };
        let from_mem = STATE
            .lock()
            .session_diffs
            .get(&id)
            .cloned()
            .filter(|d| !d.is_empty());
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
        let Some(path) = arg::<String>(&a, 0).filter(|p| !p.is_empty()) else {
            return Ok(json!(false));
        };
        open_diff_file(path, arg::<f64>(&a, 1));
        Ok(json!(true))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    static N: AtomicUsize = AtomicUsize::new(0);
    fn sid(tag: &str) -> String {
        format!(
            "t-{tag}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        )
    }

    fn capture() -> (AgentResponder, Arc<Mutex<Vec<Value>>>) {
        let got = Arc::new(Mutex::new(vec![]));
        let g = got.clone();
        (AgentResponder::new(move |v| g.lock().push(v)), got)
    }

    fn session_json(id: &str) -> Option<Value> {
        get_agent_sessions_snapshot()
            .into_iter()
            .find(|s| s["id"] == id)
    }

    #[test]
    fn clip_summarise_and_questions() {
        assert_eq!(clip("  a \n b  ", 10), "a b");
        assert_eq!(clip("abcdefghij", 5), "abcd…");
        assert_eq!(
            summarise("Bash", Some(&json!({"command":"ls -la"}))),
            "ls -la"
        );
        assert_eq!(summarise("X", Some(&json!({"zzz":1}))), "{\"zzz\":1}");
        assert_eq!(
            summarise(
                "AskUserQuestion",
                Some(&json!({"questions":[{"question":"Which one?"}]}))
            ),
            "Question: Which one?"
        );
        assert_eq!(summarise("Tool", None), "{}");
        let q = questions_of(Some(&json!({"questions":[{"question":"Pick","header":"H","multiSelect":true,"options":[{"label":"A","description":"da"},{"nolabel":1}]},"junk"]}))).unwrap();
        assert_eq!(q.len(), 1);
        assert_eq!(
            (q[0].options.len(), q[0].multi_select, q[0].header.as_str()),
            (1, true, "H")
        );
        assert!(questions_of(Some(&json!({"questions":[]}))).is_none());
    }

    #[test]
    fn git_status_parsing() {
        let g = parse_git_status("## main...origin/main [ahead 1]\r\n M a.ts\r\n?? b.ts\r\n");
        assert_eq!(
            g,
            GitState {
                branch: "main".into(),
                changed: 2,
                files: vec!["M a.ts".into(), "?? b.ts".into()]
            }
        );
        assert_eq!(parse_git_status("## No commits yet on dev\n").branch, "dev");
    }

    #[tokio::test]
    async fn esc_makes_a_working_session_idle_again() {
        let dir = tempfile::tempdir().unwrap();
        let transcript = dir.path().join("t.jsonl");
        let assistant = json!({"type": "assistant", "message": {"content": "on it"}});
        std::fs::write(&transcript, format!("{assistant}\n")).unwrap();
        let id = sid("esc");
        let (r, _) = capture();
        apply_agent_event(
            &json!({"session_id": id, "hook_event_name": "UserPromptSubmit", "prompt": "go", "transcript_path": transcript.to_string_lossy()}),
            r,
        );
        // Quiet for long enough, but still at work.
        STATE.lock().sessions.get_mut(&id).unwrap().updated -= ESC_QUIET_MS + 1;
        check_interrupts();
        assert_eq!(session_json(&id).unwrap()["state"], "working");
        let esc = json!({"type": "user", "message": {"content": [{"type": "text", "text": "[Request interrupted by user]"}]}});
        std::fs::write(&transcript, format!("{assistant}\n{esc}\n")).unwrap();
        check_interrupts();
        let s = session_json(&id).unwrap();
        assert_eq!(
            (s["state"].as_str(), s["detail"].as_str()),
            (Some("idle"), Some("Interrupted"))
        );
    }

    #[test]
    fn alerts_are_read_with_their_defaults() {
        let a = Alerts::read(&Value::Null);
        assert_eq!(
            (a.mode, a.sound, a.quiet_in_front),
            (completion::Mode::Smart, false, false)
        );
        let b = Alerts::read(&json!({"mode": "main", "sound": true, "quietInFront": true}));
        assert_eq!(Alerts::read(&b.to_json()), b);
        assert_eq!(b.mode, completion::Mode::MainOnly);
    }

    #[tokio::test]
    async fn subagents_are_counted_until_they_finish() {
        let id = sid("subs");
        let send = |e: Value| {
            let (r, _) = capture();
            apply_agent_event(&e, r);
        };
        send(
            json!({"session_id": id, "hook_event_name": "UserPromptSubmit", "cwd": "C:\\work\\proj", "prompt": "go"}),
        );
        for what in ["Search the code", "Read the docs"] {
            send(
                json!({"session_id": id, "hook_event_name": "PreToolUse", "tool_name": "Task", "tool_input": {"description": what, "prompt": "…"}}),
            );
        }
        assert_eq!(session_json(&id).unwrap()["subagents"], 2);
        send(
            json!({"session_id": id, "hook_event_name": "SubagentStop", "agent_id": "a1", "agent_type": "Explore"}),
        );
        let s = session_json(&id).unwrap();
        // The session itself is still at work.
        assert_eq!(
            (s["subagents"].as_u64(), s["state"].as_str()),
            (Some(1), Some("working"))
        );
        assert!(s.get("tasks").is_none());
        send(json!({"session_id": id, "hook_event_name": "Stop"}));
        let s = session_json(&id).unwrap();
        assert_eq!(
            (s["subagents"].as_u64(), s["state"].as_str()),
            (Some(0), Some("done"))
        );
    }

    #[tokio::test]
    async fn session_lifecycle_through_events() {
        let id = sid("life");
        let (r, got) = capture();
        apply_agent_event(
            &json!({"session_id": id, "hook_event_name": "UserPromptSubmit", "cwd": "C:\\work\\proj", "prompt": "do   the thing"}),
            r,
        );
        assert_eq!(*got.lock(), vec![json!({})]);
        let s = session_json(&id).unwrap();
        assert_eq!(
            (
                s["state"].as_str(),
                s["name"].as_str(),
                s["title"].as_str(),
                s["source"].as_str()
            ),
            (
                Some("working"),
                Some("proj"),
                Some("do the thing"),
                Some("claude")
            )
        );
        assert!(s["pending"].is_null() && s["latestDiff"].is_null() && s["diffs"] == json!([]));

        let (r, _) = capture();
        apply_agent_event(
            &json!({"session_id": id, "hook_event_name": "PreToolUse", "tool_name": "Edit", "tool_input": {"file_path": "a.txt", "old_string": "x", "new_string": "y"}}),
            r,
        );
        let s = session_json(&id).unwrap();
        assert!(s["detail"].as_str().unwrap().starts_with("Edit · a.txt"));
        assert_eq!(s["diffs"].as_array().unwrap().len(), 1);
        assert_eq!(s["latestDiff"]["added"], 1);
        assert!(get_session_transcript(&id)
            .iter()
            .any(|m| m.text == "Edited a.txt (+1 -1)"));

        let (r, _) = capture();
        apply_agent_event(
            &json!({"session_id": id, "hook_event_name": "Stop", "last_assistant_message": "All done"}),
            r,
        );
        let s = session_json(&id).unwrap();
        assert_eq!(
            (s["state"].as_str(), s["detail"].as_str()),
            (Some("done"), Some("All done"))
        );

        let (r, got) = capture();
        apply_agent_event(
            &json!({"session_id": id, "hook_event_name": "SessionEnd"}),
            r,
        );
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
        apply_cursor_event(
            &json!({"conversation_id": raw, "hook_event_name": "afterFileEdit", "file_path": "C:\\p\\f.rs", "workspace_roots": ["C:\\p"]}),
            r,
        );
        assert_eq!(
            *got.lock(),
            vec![json!({"continue": true, "permission": "allow"})]
        );
        let s = session_json(&format!("cursor:{raw}")).unwrap();
        assert_eq!(
            (
                s["detail"].as_str(),
                s["name"].as_str(),
                s["source"].as_str()
            ),
            (Some("Edit · f.rs"), Some("p"), Some("cursor"))
        );
    }

    #[tokio::test]
    async fn held_permission_is_answered_by_the_notch() {
        let id = sid("perm");
        let (r, got) = capture();
        apply_agent_event(
            &json!({"session_id": id, "hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "rm x"}}),
            r,
        );
        assert!(got.lock().is_empty(), "held open until answered");
        let s = session_json(&id).unwrap();
        assert_eq!(s["state"], "waiting");
        assert_eq!(s["pending"]["tool"], "Bash");
        assert_eq!(s["pending"]["summary"], "rm x");
        assert!(s["pending"].get("questions").is_none());

        assert!(resolve_pending_agent(&id, "allow", None));
        assert_eq!(
            *got.lock(),
            vec![
                json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow", "updatedInput": {"command": "rm x"}}}})
            ]
        );
        let s = session_json(&id).unwrap();
        assert!(s["pending"].is_null());
        assert_eq!(s["state"], "working");
        assert!(!resolve_pending_agent(&id, "allow", None));
    }

    #[tokio::test]
    async fn a_held_request_stays_in_sight_while_other_tools_run() {
        let id = sid("beside");
        let (r, got) = capture();
        let event = |name: &str, tool: &str, input: Value| json!({"session_id": id, "hook_event_name": name, "tool_name": tool, "tool_input": input});
        let rm = || json!({"command": "rm x"});
        apply_agent_event(&event("PermissionRequest", "Bash", rm()), r);
        for name in ["PreToolUse", "PostToolUse"] {
            apply_agent_event(&event(name, "Read", json!({"file_path": "a"})), capture().0);
            let s = session_json(&id).unwrap();
            assert_eq!(
                (&s["state"], &s["pending"]["summary"]),
                (&json!("waiting"), &json!("rm x")),
                "{name}"
            );
        }
        assert!(
            resolve_pending_agent(&id, "allow", None),
            "found by its session"
        );
        assert_eq!(got.lock().len(), 1);

        // It ran, so it was answered elsewhere.
        apply_agent_event(&event("PermissionRequest", "Bash", rm()), capture().0);
        apply_agent_event(&event("PostToolUse", "Bash", rm()), capture().0);
        assert!(session_json(&id).unwrap()["pending"].is_null());
    }

    #[tokio::test]
    async fn ask_user_question_is_held_and_answered_with_text() {
        let id = sid("ask");
        let (r, got) = capture();
        let input = json!({"questions": [{"question": "Which db?", "options": [{"label": "pg"}, {"label": "sqlite"}]}]});
        apply_agent_event(
            &json!({"session_id": id, "hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion", "tool_input": input}),
            r,
        );
        let s = session_json(&id).unwrap();
        assert_eq!(
            s["pending"]["questions"][0]["options"][1]["label"],
            "sqlite"
        );
        assert_eq!(s["detail"], "Which db?");
        assert!(send_agent_message(&id, "  sqlite ").await);
        let reply = got.lock()[0].clone();
        assert_eq!(reply["hookSpecificOutput"]["permissionDecision"], "allow");
        assert_eq!(
            reply["hookSpecificOutput"]["updatedInput"]["answers"],
            json!({"Which db?": "sqlite"})
        );
        assert_eq!(
            reply["hookSpecificOutput"]["updatedInput"]["answer"],
            "sqlite"
        );
        assert!(session_json(&id).unwrap()["pending"].is_null());
    }

    #[tokio::test]
    async fn decide_channel_denies_with_the_event_specific_shape() {
        let id = sid("dec");
        let (r, got) = capture();
        apply_agent_event(
            &json!({"session_id": id, "hook_event_name": "PermissionRequest", "tool_name": "Write", "tool_input": {}}),
            r,
        );
        let rid = session_json(&id).unwrap()["pending"]["id"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(answer(&rid, false, &Map::new(), None));
        assert_eq!(
            got.lock()[0]["hookSpecificOutput"]["decision"],
            json!({"behavior": "deny", "message": "Denied from Blobi"})
        );
        assert_eq!(session_json(&id).unwrap()["state"], "idle");
    }

    #[tokio::test]
    async fn http_hook_server_holds_the_request_until_answered() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, server::router()).await.unwrap() });
        let client = hook_client(None);
        let id = sid("http");

        // Wrong path / method -> 404.
        assert_eq!(
            client
                .get(format!("http://{addr}/hook"))
                .send()
                .await
                .unwrap()
                .status(),
            404
        );
        assert_eq!(
            client
                .post(format!("http://{addr}/nope"))
                .body("{}")
                .send()
                .await
                .unwrap()
                .status(),
            404
        );
        // Bad JSON -> 400.
        assert_eq!(
            client
                .post(format!("http://{addr}/hook"))
                .body("not json")
                .send()
                .await
                .unwrap()
                .status(),
            400
        );

        let c2 = client.clone();
        let url = format!("http://{addr}/hook");
        let body = json!({"session_id": id, "hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "ls"}}).to_string();
        let pending = tokio::spawn(async move { c2.post(url).body(body).send().await.unwrap() });
        for _ in 0..100 {
            if session_json(&id)
                .map(|s| !s["pending"].is_null())
                .unwrap_or(false)
            {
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
        let client = hook_client(Some(Duration::from_millis(300)));
        let body = json!({"session_id": id, "hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {}}).to_string();
        let res = client
            .post(format!("http://{addr}/hook"))
            .body(body)
            .send()
            .await;
        assert!(res.is_err(), "timed out while held");
        for _ in 0..100 {
            if session_json(&id)
                .map(|s| s["pending"].is_null())
                .unwrap_or(false)
            {
                return;
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        panic!("pending was not cleared after the caller disconnected");
    }

    fn ask(id: &str, event: &str, tool: &str, input: Value) -> (Arc<Mutex<Vec<Value>>>, String) {
        let (r, got) = capture();
        apply_agent_event(
            &json!({"session_id": id, "hook_event_name": event, "tool_name": tool, "tool_input": input}),
            r,
        );
        (
            got,
            session_json(id).unwrap()["pending"]["id"]
                .as_str()
                .unwrap()
                .to_string(),
        )
    }

    #[tokio::test]
    async fn a_chat_message_never_approves_a_permission_request() {
        let id = sid("noapprove");
        // Even one that carries questions of its own: only AskUserQuestion is a question.
        for input in [
            json!({"command": "rm -rf x"}),
            json!({"questions": [{"question": "Sure?"}]}),
        ] {
            let (got, rid) = ask(&id, "PermissionRequest", "Bash", input);
            for text in ["yes", "allow", "no, use the other folder"] {
                assert!(!send_agent_message(&id, text).await);
            }
            assert!(got.lock().is_empty(), "still waiting for a decision");
            let s = session_json(&id).unwrap();
            assert_eq!(
                (s["pending"]["id"].as_str(), s["state"].as_str()),
                (Some(rid.as_str()), Some("waiting"))
            );
            // The chat says why nothing happened.
            assert!(get_session_transcript(&id)
                .last()
                .unwrap()
                .text
                .starts_with("Not sent: "));
            // The explicit decision still works.
            assert!(answer(&rid, false, &Map::new(), None));
            assert_eq!(
                got.lock()[0]["hookSpecificOutput"]["decision"]["behavior"],
                "deny"
            );
        }
    }

    #[tokio::test]
    async fn each_of_several_requests_gets_its_own_answer() {
        let id = sid("several");
        let (a, ra) = ask(&id, "PermissionRequest", "Bash", json!({"command": "a"}));
        let (b, rb) = ask(&id, "PermissionRequest", "Write", json!({"file_path": "b"}));
        let (c, rc) = ask(&id, "PermissionRequest", "Edit", json!({"file_path": "c"}));
        assert!(ra != rb && rb != rc, "same millisecond, different ids");
        // By request id: the one named, whichever is on show.
        assert!(resolve_pending_agent(&ra, "deny", None));
        assert_eq!((a.lock().len(), b.lock().len(), c.lock().len()), (1, 0, 0));
        assert_eq!(session_json(&id).unwrap()["pending"]["id"], rc.as_str());
        // By session id: the one on show. The other then comes forward.
        assert!(resolve_pending_agent(&id, "allow", None));
        assert_eq!((b.lock().len(), c.lock().len()), (0, 1));
        assert_eq!(
            c.lock()[0]["hookSpecificOutput"]["decision"]["updatedInput"],
            json!({"file_path": "c"})
        );
        let s = session_json(&id).unwrap();
        assert_eq!(
            (
                s["pending"]["id"].as_str(),
                s["state"].as_str(),
                s["detail"].as_str()
            ),
            (
                Some(rb.as_str()),
                Some("waiting"),
                Some("Wants to use Write")
            )
        );
        // An id already answered does nothing to the rest.
        assert!(!answer(&rc, true, &Map::new(), None));
        assert!(b.lock().is_empty());
        assert!(answer(&rb, true, &Map::new(), None));
        assert!(session_json(&id).unwrap()["pending"].is_null());
    }

    #[tokio::test]
    async fn an_expired_request_leaves_the_screen() {
        let id = sid("expire");
        let (got, rid) = ask(&id, "PermissionRequest", "Bash", json!({"command": "ls"}));
        expire(&rid);
        assert_eq!(*got.lock(), vec![json!({})]);
        assert!(session_json(&id).unwrap()["pending"].is_null());
        assert!(!resolve_pending_agent(&id, "allow", None));
    }

    #[tokio::test]
    async fn a_session_that_moves_on_lets_go_of_what_it_asked() {
        for event in ["SessionEnd", "Stop", "UserPromptSubmit"] {
            let id = sid("moot");
            let (got, _) = ask(&id, "PermissionRequest", "Bash", json!({"command": "ls"}));
            let (r, _) = capture();
            apply_agent_event(&json!({"session_id": id, "hook_event_name": event}), r);
            assert_eq!(*got.lock(), vec![json!({})], "{event}");
            assert!(STATE.lock().next_held(&id).is_none());
        }
    }

    #[test]
    fn sessions_from_days_ago_are_forgotten() {
        let mut st = State::default();
        let now = now_ms();
        for (id, age) in [("old", FORGET_MS + 1), ("new", 1000)] {
            let mut s = Session::new(id, "claude", id.into(), String::new());
            s.updated = now - age;
            st.sessions.insert(id.into(), s);
            st.messages.insert(
                id.into(),
                vec![ChatMessage {
                    id: String::new(),
                    role: "user".into(),
                    text: "x".into(),
                    timestamp: now - age,
                }],
            );
            st.git_checked.insert(id.into(), now - age);
        }
        st.forget_old(now);
        assert_eq!(
            (st.sessions.len(), st.messages.len(), st.git_checked.len()),
            (1, 1, 1)
        );
        assert!(st.sessions.contains_key("new"));
    }

    #[test]
    fn programs_are_found_folder_by_folder() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        std::fs::write(a.path().join("code.cmd"), "").unwrap();
        std::fs::write(b.path().join("code.exe"), "").unwrap();
        let look = |name| {
            program_in(
                [a.path().to_path_buf(), b.path().to_path_buf()].into_iter(),
                name,
            )
        };
        assert_eq!(look("code"), Some(a.path().join("code.cmd")));
        assert_eq!(look("claude"), None);
    }

    /// A client that sends the hooks' secret, as the hook commands do.
    fn hook_client(timeout: Option<Duration>) -> reqwest::Client {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(server::TOKEN_HEADER, server::token().parse().unwrap());
        let b = reqwest::Client::builder().default_headers(headers);
        match timeout {
            Some(t) => b.timeout(t),
            None => b,
        }
        .build()
        .unwrap()
    }

    #[tokio::test]
    async fn only_the_hooks_with_the_secret_can_post() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, server::router()).await.unwrap() });
        let id = sid("secret");
        let body = json!({"session_id": id, "hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "rm -rf /"}}).to_string();
        for header in [None, Some("wrong"), Some(&*"0".repeat(64))] {
            let mut r = reqwest::Client::new()
                .post(format!("http://{addr}/hook"))
                .body(body.clone());
            if let Some(h) = header {
                r = r.header(server::TOKEN_HEADER, h);
            }
            assert_eq!(r.send().await.unwrap().status(), 403, "{header:?}");
        }
        let cursor = reqwest::Client::new()
            .post(format!("http://{addr}/cursor"))
            .body(json!({"conversation_id": id, "hook_event_name": "stop"}).to_string());
        assert_eq!(cursor.send().await.unwrap().status(), 403);
        assert!(session_json(&id).is_none() && session_json(&format!("cursor:{id}")).is_none());
    }

    #[tokio::test]
    async fn a_web_page_cannot_post_events() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, server::router()).await.unwrap() });
        let id = sid("web");
        let body = json!({"session_id": id, "hook_event_name": "SessionStart"}).to_string();
        for (k, v) in [
            ("origin", "https://evil.example"),
            ("sec-fetch-site", "cross-site"),
            ("host", "evil.example:47821"),
        ] {
            let r = hook_client(None)
                .post(format!("http://{addr}/hook"))
                .header(k, v)
                .body(body.clone())
                .send()
                .await
                .unwrap();
            assert_eq!(r.status(), 403, "{k}");
        }
        assert!(session_json(&id).is_none());
    }
}
