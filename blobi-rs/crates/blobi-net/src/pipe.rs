//! Named pipe relay `\\.\pipe\blobi` (port of `main/services/namedPipeServer.ts` and
//! `shared/pipe.ts`). Newline-delimited JSON: one request per line, replies are one
//! JSON object per line.
//!
//! The agents workstream plugs in by implementing [`PipeHandlers`] and calling
//! [`configure_pipe_handlers`] (or passing it to [`start_named_pipe_server`]).

use blobi_core::{Router, SharedHost, Store};
use parking_lot::Mutex;
use serde_json::{json, Map, Value};
use std::sync::Arc;

pub const PIPE_PATH: &str = r"\\.\pipe\blobi";
pub const PIPE_VERSION: &str = "1.0.6";

/// Port of `PipeAgentResponder`: lets a handler answer later (a hook waiting on a
/// user decision) and learn when the client hangs up.
pub trait PipeAgentResponder: Send + Sync {
    fn reply(&self, body: Value);
    fn on_close(&self, cb: Box<dyn FnOnce() + Send>);
}

/// Port of `PipeServerHandlers`. Every method has the same default as the TS
/// "handler not configured" branch.
pub trait PipeHandlers: Send + Sync + 'static {
    /// Return `false` when not configured (the relay answers `{"status":"received"}`).
    fn apply_agent_event(
        &self,
        _event: &Map<String, Value>,
        _responder: &Arc<dyn PipeAgentResponder>,
    ) -> bool {
        false
    }
    /// `false` = not configured (the relay answers `{"continue":true,"permission":"allow"}`).
    fn apply_cursor_event(
        &self,
        _event: &Map<String, Value>,
        _responder: &Arc<dyn PipeAgentResponder>,
    ) -> bool {
        false
    }
    /// `None` = not configured (counts as unresolved).
    fn resolve_pending_agent(
        &self,
        _session_id: &str,
        _decision: &str,
        _input: Option<&Map<String, Value>>,
    ) -> Option<bool> {
        None
    }
    /// `None` = not configured (empty list).
    fn agent_sessions_snapshot(&self) -> Option<Vec<Value>> {
        None
    }
}

static HANDLERS: Mutex<Option<Arc<dyn PipeHandlers>>> = Mutex::new(None);

/// Port of `configurePipeHandlers`.
pub fn configure_pipe_handlers(h: Arc<dyn PipeHandlers>) {
    *HANDLERS.lock() = Some(h);
}

struct NoHandlers;
impl PipeHandlers for NoHandlers {}

fn active() -> Arc<dyn PipeHandlers> {
    HANDLERS
        .lock()
        .clone()
        .unwrap_or_else(|| Arc::new(NoHandlers))
}

fn line(v: Value) -> String {
    let mut s = v.to_string();
    s.push('\n');
    s
}

/// Port of `handlePipeMessage`. `write` is the socket write (direct replies);
/// `responder` is the deferred-reply handle given to agent handlers.
pub fn handle_pipe_message(
    payload: &Value,
    handlers: &dyn PipeHandlers,
    write: &mut dyn FnMut(String),
    responder: &Arc<dyn PipeAgentResponder>,
) {
    let empty = Map::new();
    let obj = payload.as_object().unwrap_or(&empty);
    let truthy = |k: &str| match obj.get(k) {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_f64().map(|f| f != 0.0).unwrap_or(true),
        _ => true,
    };
    // `payload.action ?? payload.type`: only null/undefined fall through.
    let action = match obj.get("action") {
        Some(v) if !v.is_null() => Some(v),
        _ => obj.get("type").filter(|v| !v.is_null()),
    };
    let action = action.and_then(Value::as_str).unwrap_or("");

    match action {
        "ping" => write(line(json!({
            "status": "ok", "service": "blobi-pipe", "pipe": PIPE_PATH, "version": PIPE_VERSION
        }))),
        "list" | "get_sessions" => {
            let sessions = handlers.agent_sessions_snapshot().unwrap_or_default();
            write(line(json!({ "success": true, "sessions": sessions })));
        }
        "approve" | "decision" => {
            let text = |k: &str| match obj.get(k) {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(s)) => s.clone(),
                Some(v) => v.to_string(),
            };
            let session_id = text("session_id");
            // The request's own id, when given, goes before "whatever this session is showing".
            let id = Some(text("request_id"))
                .filter(|r| !r.is_empty())
                .unwrap_or_else(|| session_id.clone());
            // Approving takes saying so: "allow", or the action "approve" on its own.
            let decision = match obj.get("decision").filter(|d| !d.is_null()) {
                None if action == "approve" => Some("allow"),
                Some(Value::String(s)) if s == "allow" => Some("allow"),
                Some(Value::String(s)) if s == "deny" => Some("deny"),
                _ => None,
            };
            let input = obj.get("input").and_then(Value::as_object);
            let resolved = decision.is_some_and(|d| {
                handlers
                    .resolve_pending_agent(&id, d, input)
                    .unwrap_or(false)
            });
            let mut reply =
                json!({ "success": resolved, "sessionId": session_id, "decision": decision });
            if decision.is_none() {
                reply["error"] = json!("decision must be \"allow\" or \"deny\"");
            }
            write(line(reply));
        }
        "cursor_event" => {
            if !handlers.apply_cursor_event(obj, responder) {
                responder.reply(json!({ "continue": true, "permission": "allow" }));
            }
        }
        // "agent_event" and everything else
        _ => {
            if truthy("session_id") || truthy("hook_event_name") {
                if !handlers.apply_agent_event(obj, responder) {
                    responder.reply(json!({ "status": "received" }));
                }
            } else {
                write(line(
                    json!({ "status": "acknowledged", "received": payload }),
                ));
            }
        }
    }
}

/// Chunk-to-line buffer. Bytes are only read as text once a line is whole, so a character split
/// over two chunks stays intact.
#[derive(Default)]
pub struct LineBuffer(Vec<u8>);

/// A line longer than this is no message of ours; it is dropped rather than collected.
const MAX_LINE: usize = 16 * 1024 * 1024;

impl LineBuffer {
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        let mut lines = Vec::new();
        let mut parts = chunk.split(|b| *b == b'\n');
        // The first part ends the line kept from before; each later one starts a new line.
        self.0.extend_from_slice(parts.next().unwrap_or_default());
        for part in parts {
            lines.push(String::from_utf8_lossy(&self.0).trim().to_string());
            self.0.clear();
            self.0.extend_from_slice(part);
        }
        if self.0.len() > MAX_LINE {
            self.0 = Vec::new();
        }
        lines.retain(|l| !l.is_empty());
        lines
    }
}

/// Process one trimmed line: parse + dispatch, or the `Invalid JSON` error reply.
pub fn handle_line(
    text: &str,
    handlers: &dyn PipeHandlers,
    write: &mut dyn FnMut(String),
    responder: &Arc<dyn PipeAgentResponder>,
) {
    match serde_json::from_str::<Value>(text) {
        Ok(payload) => handle_pipe_message(&payload, handlers, write, responder),
        Err(e) => write(line(
            json!({ "error": "Invalid JSON", "message": e.to_string() }),
        )),
    }
}

#[cfg(windows)]
mod server {
    use super::*;
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
    use tokio::sync::{mpsc, Notify};

    struct ConnResponder {
        tx: mpsc::UnboundedSender<String>,
        closed: Arc<Notify>,
        closed_flag: Arc<std::sync::atomic::AtomicBool>,
        close_cbs: Arc<Mutex<Vec<Box<dyn FnOnce() + Send>>>>,
    }
    impl PipeAgentResponder for ConnResponder {
        fn reply(&self, body: Value) {
            let _ = self.tx.send(line(body));
        }
        fn on_close(&self, cb: Box<dyn FnOnce() + Send>) {
            if self.closed_flag.load(std::sync::atomic::Ordering::SeqCst) {
                cb();
            } else {
                self.close_cbs.lock().push(cb);
            }
            let _ = &self.closed;
        }
    }

    async fn serve_conn(mut pipe: NamedPipeServer, handlers: Option<Arc<dyn PipeHandlers>>) {
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        let closed = Arc::new(Notify::new());
        let closed_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let close_cbs: Arc<Mutex<Vec<Box<dyn FnOnce() + Send>>>> = Arc::default();
        let responder: Arc<dyn PipeAgentResponder> = Arc::new(ConnResponder {
            tx: tx.clone(),
            closed: closed.clone(),
            closed_flag: closed_flag.clone(),
            close_cbs: close_cbs.clone(),
        });

        let mut buf = LineBuffer::default();
        let mut chunk = [0u8; 4096];
        'conn: loop {
            tokio::select! {
                read = pipe.read(&mut chunk) => match read {
                    Ok(0) | Err(_) => break 'conn,
                    Ok(n) => {
                        for l in buf.push(&chunk[..n]) {
                            let h = handlers.clone().unwrap_or_else(active);
                            let mut out = Vec::new();
                            handle_line(&l, h.as_ref(), &mut |s| out.push(s), &responder);
                            for s in out {
                                let _ = tx.send(s);
                            }
                        }
                    }
                },
                Some(msg) = rx.recv() => {
                    if pipe.write_all(msg.as_bytes()).await.is_err() { break 'conn; }
                }
            }
            // Flush anything queued synchronously by handlers.
            while let Ok(msg) = rx.try_recv() {
                if pipe.write_all(msg.as_bytes()).await.is_err() {
                    break 'conn;
                }
            }
        }
        closed_flag.store(true, std::sync::atomic::Ordering::SeqCst);
        closed.notify_waiters();
        let cbs: Vec<_> = close_cbs.lock().drain(..).collect();
        for cb in cbs {
            cb();
        }
    }

    /// Pause before trying again when the pipe cannot be made, e.g. while another copy has it.
    const RETRY: Duration = Duration::from_secs(2);

    /// Accept loop on `name`. Runs until the task is aborted: one client that hangs up at the wrong
    /// moment, or one failure to make the next instance, must not end it.
    pub async fn run(name: String, handlers: Option<Arc<dyn PipeHandlers>>) {
        let mut first = true;
        let mut waiting: Option<NamedPipeServer> = None;
        loop {
            let server = match waiting.take() {
                Some(s) => s,
                None => match ServerOptions::new()
                    .first_pipe_instance(first)
                    .create(&name)
                {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("[NamedPipe] cannot create {name}, trying again: {e}");
                        tokio::time::sleep(RETRY).await;
                        continue;
                    }
                },
            };
            first = false;
            if let Err(e) = server.connect().await {
                eprintln!("[NamedPipe] a client was lost while connecting: {e}");
                continue;
            }
            // The next instance exists before this one is served, so there is always one to find.
            waiting = ServerOptions::new().create(&name).ok();
            tokio::spawn(serve_conn(server, handlers.clone()));
        }
    }
}

static TASK: Mutex<Option<tokio::task::JoinHandle<()>>> = Mutex::new(None);

/// Port of `startNamedPipeServer`. Must be called inside a tokio runtime.
/// Idempotent: a second call only (re)configures handlers.
#[cfg(windows)]
pub fn start_named_pipe_server(handlers: Option<Arc<dyn PipeHandlers>>) {
    if let Some(h) = handlers {
        configure_pipe_handlers(h);
    }
    let mut task = TASK.lock();
    if task.is_some() {
        return;
    }
    *task = Some(tokio::spawn(server::run(PIPE_PATH.to_string(), None)));
}

#[cfg(not(windows))]
pub fn start_named_pipe_server(handlers: Option<Arc<dyn PipeHandlers>>) {
    if let Some(h) = handlers {
        configure_pipe_handlers(h);
    }
}

/// Port of `stopNamedPipeServer`.
pub fn stop_named_pipe_server() {
    if let Some(t) = TASK.lock().take() {
        t.abort();
    }
}

/// The pipe has no IPC channels of its own; the server is started by the shell
/// (or the agents workstream) via [`start_named_pipe_server`].
pub fn register(_r: &mut Router, _host: SharedHost, _store: Arc<Store>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Rec {
        replies: Mutex<Vec<Value>>,
    }
    impl PipeAgentResponder for Rec {
        fn reply(&self, body: Value) {
            self.replies.lock().push(body);
        }
        fn on_close(&self, _cb: Box<dyn FnOnce() + Send>) {}
    }

    struct H;
    impl PipeHandlers for H {
        fn resolve_pending_agent(
            &self,
            id: &str,
            d: &str,
            _i: Option<&Map<String, Value>>,
        ) -> Option<bool> {
            Some(id == "agent-42" && d == "allow")
        }
        fn apply_agent_event(
            &self,
            e: &Map<String, Value>,
            r: &Arc<dyn PipeAgentResponder>,
        ) -> bool {
            assert_eq!(e["tool_name"], "Edit");
            r.reply(json!({"status": "ok"}));
            true
        }
        fn agent_sessions_snapshot(&self) -> Option<Vec<Value>> {
            Some(vec![json!({"id": "s"})])
        }
    }

    fn run(h: &dyn PipeHandlers, payload: Value) -> (Vec<Value>, Vec<Value>) {
        let rec = Arc::new(Rec::default());
        let resp: Arc<dyn PipeAgentResponder> = rec.clone();
        let mut out = Vec::new();
        handle_pipe_message(&payload, h, &mut |s| out.push(s), &resp);
        let direct = out
            .iter()
            .map(|s| serde_json::from_str(s.trim()).unwrap())
            .collect();
        let replies = rec.replies.lock().clone();
        (direct, replies)
    }

    #[test]
    fn ping() {
        let (d, _) = run(&NoHandlers, json!({"action": "ping"}));
        assert_eq!(d[0]["status"], "ok");
        assert_eq!(d[0]["service"], "blobi-pipe");
        assert_eq!(d[0]["version"], "1.0.6");
        assert_eq!(d[0]["pipe"], r"\\.\pipe\blobi");
        // `type` works too.
        assert_eq!(
            run(&NoHandlers, json!({"type": "ping"})).0[0]["status"],
            "ok"
        );
    }

    #[test]
    fn approve_routes_to_resolver() {
        let (d, _) = run(
            &H,
            json!({"action": "approve", "session_id": "agent-42", "decision": "allow"}),
        );
        assert_eq!(
            d[0],
            json!({"success": true, "sessionId": "agent-42", "decision": "allow"})
        );
        let (d, _) = run(&H, json!({"action": "approve", "session_id": "agent-42"}));
        assert_eq!(
            d[0],
            json!({"success": true, "sessionId": "agent-42", "decision": "allow"})
        );
        // The request's own id counts, not the session it came from.
        let (d, _) = run(
            &H,
            json!({"action": "approve", "session_id": "agent-42", "request_id": "agent-42:1-1"}),
        );
        assert_eq!(d[0]["success"], false);
        let (d, _) = run(
            &H,
            json!({"action": "approve", "session_id": "x", "request_id": "agent-42"}),
        );
        assert_eq!(d[0]["success"], true);
        let (d, _) = run(
            &NoHandlers,
            json!({"action": "approve", "decision": "deny"}),
        );
        assert_eq!(
            d[0],
            json!({"success": false, "sessionId": "", "decision": "deny"})
        );
    }

    #[test]
    fn only_a_clear_decision_approves() {
        for bad in [
            json!("weird"),
            json!("Deny"),
            json!(""),
            json!(true),
            json!({}),
            json!(0),
        ] {
            for action in ["approve", "decision"] {
                let (d, _) = run(
                    &H,
                    json!({"action": action, "session_id": "agent-42", "decision": bad}),
                );
                assert!(
                    d[0]["success"] == false
                        && d[0]["decision"].is_null()
                        && d[0]["error"].is_string(),
                    "{action} {bad}"
                );
            }
        }
        let (d, _) = run(&H, json!({"action": "decision", "session_id": "agent-42"}));
        assert_eq!(d[0]["success"], false);
    }

    #[test]
    fn a_character_split_over_two_chunks_survives() {
        let mut b = LineBuffer::default();
        let text = "{\"a\":\"é😀\"}\n".as_bytes();
        let got: Vec<String> = text.chunks(1).flat_map(|c| b.push(c)).collect();
        assert_eq!(got, ["{\"a\":\"é😀\"}"]);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn the_server_outlives_a_pipe_it_cannot_create() {
        use tokio::net::windows::named_pipe::{ClientOptions, ServerOptions};
        let name = format!(r"\\.\pipe\blobi-test-busy-{}", std::process::id());
        let other = ServerOptions::new()
            .first_pipe_instance(true)
            .create(&name)
            .unwrap();
        let task = tokio::spawn(server::run(name.clone(), None));
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        assert!(!task.is_finished());
        drop(other);
        let start = std::time::Instant::now();
        while ClientOptions::new().open(&name).is_err() {
            assert!(start.elapsed().as_secs() < 10, "never came back");
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        // That client left without a word; the next one is still served.
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        assert!(ClientOptions::new().open(&name).is_ok());
        task.abort();
    }

    #[test]
    fn agent_event_routes_and_defaults() {
        let (_, r) = run(
            &H,
            json!({"hook_event_name": "PreToolUse", "session_id": "s-99", "tool_name": "Edit"}),
        );
        assert_eq!(r[0]["status"], "ok");
        let (_, r) = run(&NoHandlers, json!({"session_id": "s"}));
        assert_eq!(r[0], json!({"status": "received"}));
        let (d, _) = run(&NoHandlers, json!({"foo": 1}));
        assert_eq!(
            d[0],
            json!({"status": "acknowledged", "received": {"foo": 1}})
        );
    }

    #[test]
    fn cursor_default_and_list() {
        let (_, r) = run(&NoHandlers, json!({"action": "cursor_event"}));
        assert_eq!(r[0], json!({"continue": true, "permission": "allow"}));
        let (d, _) = run(&H, json!({"action": "list"}));
        assert_eq!(d[0], json!({"success": true, "sessions": [{"id": "s"}]}));
        let (d, _) = run(&NoHandlers, json!({"action": "get_sessions"}));
        assert_eq!(d[0], json!({"success": true, "sessions": []}));
    }

    #[test]
    fn line_buffer_and_invalid_json() {
        let mut b = LineBuffer::default();
        assert!(b.push(b"{\"a\":").is_empty());
        assert_eq!(
            b.push(b"1}\n\n  {\"b\":2} \r\npart"),
            vec!["{\"a\":1}", "{\"b\":2}"]
        );
        assert_eq!(b.push(b"\n"), vec!["part"]);
        let rec = Arc::new(Rec::default());
        let resp: Arc<dyn PipeAgentResponder> = rec;
        let mut out = Vec::new();
        handle_line("nope", &NoHandlers, &mut |s| out.push(s), &resp);
        let v: Value = serde_json::from_str(out[0].trim()).unwrap();
        assert_eq!(v["error"], "Invalid JSON");
        assert!(v["message"].is_string());
    }

    /// The way `blobi-hook` does it: the pipe opened as a plain file.
    #[cfg(windows)]
    #[tokio::test]
    async fn a_plain_file_handle_gets_its_reply() {
        use std::io::{BufRead, Write};
        let name = format!(r"\\.\pipe\blobi-test-file-{}", std::process::id());
        let task = tokio::spawn(server::run(name.clone(), None));
        let reply = tokio::task::spawn_blocking(move || {
            let mut f = loop {
                match std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(&name)
                {
                    Ok(f) => break f,
                    Err(_) => std::thread::sleep(std::time::Duration::from_millis(20)),
                }
            };
            f.write_all(b"{\"action\":\"ping\"}\n").unwrap();
            let mut l = String::new();
            std::io::BufReader::new(f).read_line(&mut l).unwrap();
            l
        });
        let reply = tokio::time::timeout(std::time::Duration::from_secs(10), reply)
            .await
            .unwrap()
            .unwrap();
        assert!(reply.contains("blobi-pipe"));
        task.abort();
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn end_to_end_over_a_real_pipe() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        use tokio::net::windows::named_pipe::ClientOptions;
        let name = format!(r"\\.\pipe\blobi-test-{}", std::process::id());
        let task = tokio::spawn(server::run(name.clone(), Some(Arc::new(H))));
        let mut client = loop {
            match ClientOptions::new().open(&name) {
                Ok(c) => break c,
                Err(_) => tokio::time::sleep(std::time::Duration::from_millis(20)).await,
            }
        };
        client
            .write_all(
                b"{\"action\":\"ping\"}\nnot json\n{\"session_id\":\"s\",\"tool_name\":\"Edit\"}\n",
            )
            .await
            .unwrap();
        let mut r = BufReader::new(client);
        let mut got = Vec::new();
        for _ in 0..3 {
            let mut l = String::new();
            r.read_line(&mut l).await.unwrap();
            got.push(serde_json::from_str::<Value>(l.trim()).unwrap());
        }
        assert_eq!(got[0]["service"], "blobi-pipe");
        assert_eq!(got[1]["error"], "Invalid JSON");
        assert_eq!(got[2]["status"], "ok");
        task.abort();
    }
}
