//! Port of `main/ipc/claudeIpc.ts`: Claude Code session discovery (`~/.claude/sessions`),
//! delivery into a running session's messaging socket, and the session transcript.
use super::files::parse_time;
use super::{home_dir, ChatMessage};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::time::Duration;
use tokio::io::AsyncWriteExt;

#[derive(Clone, Debug)]
pub struct ActiveClaudeSession {
    pub pid: i64,
    pub session_id: String,
    pub cwd: String,
    pub messaging_socket_path: String,
    pub peer_token: String,
    pub updated_at: i64,
}

fn num(v: Option<&Value>) -> i64 {
    match v {
        Some(Value::Number(n)) => n.as_f64().map(|f| f as i64).unwrap_or(0),
        Some(Value::String(s)) => s.trim().parse::<f64>().map(|f| f as i64).unwrap_or(0),
        _ => 0,
    }
}

fn truthy_str(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

/// Active Claude Code sessions on this machine, newest first.
pub fn get_active_claude_sessions() -> Vec<ActiveClaudeSession> {
    active_sessions_in(&home_dir().join(".claude").join("sessions"))
}

pub(crate) fn active_sessions_in(dir: &Path) -> Vec<ActiveClaudeSession> {
    let Ok(rd) = fs::read_dir(dir) else {
        return vec![];
    };
    let files: Vec<String> = rd
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let mut active = vec![];
    for jf in files.iter().filter(|f| f.ends_with(".json")) {
        let Ok(text) = fs::read_to_string(dir.join(jf)) else {
            continue;
        };
        let Ok(content) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let (Some(socket), Some(session_id)) = (
            truthy_str(content.get("messagingSocketPath")),
            truthy_str(content.get("sessionId")),
        ) else {
            continue;
        };

        // Companion key file: <pid>.<hash>.key
        let pid_prefix = match content.get("pid") {
            Some(Value::Number(n)) => format!("{n}."),
            Some(Value::String(s)) => format!("{s}."),
            _ => "undefined.".into(),
        };
        let mut peer_token = String::new();
        if let Some(key_file) = files
            .iter()
            .find(|f| f.starts_with(&pid_prefix) && f.ends_with(".key"))
        {
            if let Ok(k) = fs::read_to_string(dir.join(key_file)) {
                if let Ok(kv) = serde_json::from_str::<Value>(&k) {
                    peer_token = kv
                        .get("peerToken")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                }
            }
        }
        let updated = if num(content.get("updatedAt")) != 0 {
            num(content.get("updatedAt"))
        } else {
            num(content.get("startedAt"))
        };
        active.push(ActiveClaudeSession {
            pid: num(content.get("pid")),
            session_id,
            cwd: truthy_str(content.get("cwd")).unwrap_or_default(),
            messaging_socket_path: socket,
            peer_token,
            updated_at: updated,
        });
    }
    active.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    active
}

/// The running Claude Code session with this id. Without an id, the only one in the folder `cwd`.
pub fn find_active_claude_session(
    session_id: Option<&str>,
    cwd: Option<&str>,
) -> Option<ActiveClaudeSession> {
    pick_session(get_active_claude_sessions(), session_id, cwd)
}

/// No match is `None`, never "the newest": a message typed for one session must not land in
/// another, even one in the same folder.
pub(crate) fn pick_session(
    all: Vec<ActiveClaudeSession>,
    session_id: Option<&str>,
    cwd: Option<&str>,
) -> Option<ActiveClaudeSession> {
    if let Some(id) = session_id.filter(|s| !s.is_empty()) {
        let clean = id
            .strip_prefix("claude:")
            .unwrap_or(id)
            .trim()
            .to_lowercase();
        return all
            .into_iter()
            .find(|s| s.session_id.to_lowercase() == clean);
    }
    let norm = |p: &str| {
        p.to_lowercase()
            .replace('\\', "/")
            .trim_end_matches('/')
            .to_string()
    };
    let cwd = norm(cwd.filter(|s| !s.is_empty())?);
    let mut here = all.into_iter().filter(|s| norm(&s.cwd) == cwd);
    let only = here.next()?;
    here.next().is_none().then_some(only)
}

/// The wire payload: an auth frame (when a peer token exists) then the user message frame.
pub(crate) fn socket_payload(session: &ActiveClaudeSession, text: &str) -> String {
    let mut payload = String::new();
    if !session.peer_token.is_empty() {
        payload += &json!({"type": "auth", "token": session.peer_token}).to_string();
        payload.push('\n');
    }
    payload += &json!({"type": "user", "message": {"role": "user", "content": text}}).to_string();
    payload.push('\n');
    payload
}

async fn write_frames<S: tokio::io::AsyncWrite + Unpin>(mut s: S, payload: String) -> bool {
    if s.write_all(payload.as_bytes()).await.is_err() || s.flush().await.is_err() {
        return false;
    }
    tokio::time::sleep(Duration::from_millis(150)).await;
    let _ = s.shutdown().await;
    true
}

/// Sends a user message frame into a running Claude Code session via its native IPC pipe/socket.
pub async fn send_to_claude_socket(session: &ActiveClaudeSession, text: &str) -> bool {
    let payload = socket_payload(session, text);
    let path = session.messaging_socket_path.clone();
    let attempt = async move {
        #[cfg(windows)]
        {
            match tokio::net::windows::named_pipe::ClientOptions::new().open(&path) {
                Ok(c) => write_frames(c, payload).await,
                Err(_) => false,
            }
        }
        #[cfg(unix)]
        {
            match tokio::net::UnixStream::connect(&path).await {
                Ok(c) => write_frames(c, payload).await,
                Err(_) => false,
            }
        }
    };
    // Safety timeout, as the TS has.
    tokio::time::timeout(Duration::from_secs(3), attempt)
        .await
        .unwrap_or(false)
}

/// Real-time chat transcript from Claude Code's session jsonl file.
pub fn get_claude_transcript(session_id: &str) -> Vec<ChatMessage> {
    transcript_in(&home_dir().join(".claude").join("projects"), session_id)
}

pub(crate) fn transcript_in(projects: &Path, session_id: &str) -> Vec<ChatMessage> {
    let clean = session_id
        .strip_prefix("claude:")
        .unwrap_or(session_id)
        .trim()
        .to_string();
    let Ok(rd) = fs::read_dir(projects) else {
        return vec![];
    };
    let target = rd
        .filter_map(|e| e.ok())
        .map(|e| e.path().join(format!("{clean}.jsonl")))
        .find(|p| p.exists());
    let Some(target) = target else { return vec![] };
    let Ok(text) = fs::read_to_string(target) else {
        return vec![];
    };
    let lines: Vec<&str> = text.split('\n').filter(|l| !l.is_empty()).collect();
    parse_transcript(&clean, &lines)
}

fn id_or(v: Option<&Value>, i: usize) -> String {
    truthy_str(v).unwrap_or_else(|| i.to_string())
}

fn cut(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}
/// A path that is too long loses its start: the file is at its end.
fn cut_path(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        return s.into();
    }
    let end: String = s.chars().skip(n - (max - 1)).collect();
    format!("…{end}")
}

pub(crate) fn parse_transcript(clean: &str, lines: &[&str]) -> Vec<ChatMessage> {
    let mut msgs: Vec<ChatMessage> = vec![];
    let mut push = |id: String, role: &str, text: String, timestamp: i64| {
        msgs.push(ChatMessage {
            id,
            role: role.into(),
            text,
            timestamp,
        })
    };
    for (i, line) in lines.iter().enumerate() {
        let Ok(row) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let time = parse_time(row.get("timestamp"));
        let ty = row.get("type").and_then(Value::as_str);
        let Some(message) = row.get("message").filter(|m| !m.is_null()) else {
            continue;
        };
        let content = message.get("content");
        if ty == Some("user") {
            let text = match content {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Array(a)) => a
                    .iter()
                    .filter(|c| {
                        c.get("type").and_then(Value::as_str) == Some("text")
                            && c.get("text").map(Value::is_string).unwrap_or(false)
                    })
                    .map(|c| c["text"].as_str().unwrap())
                    .collect::<Vec<_>>()
                    .join("\n"),
                _ => String::new(),
            };
            if !text.is_empty() && !text.starts_with("<system-reminder>") {
                // If it came from another Claude session notice, format cleanly.
                let clean_text = text
                    .strip_prefix("Another Claude session sent a message:")
                    .map(|r| r.trim_start())
                    .unwrap_or(&text)
                    .trim()
                    .to_string();
                if !clean_text.is_empty() {
                    push(
                        format!("claude-{clean}-{}-u", id_or(row.get("uuid"), i)),
                        "user",
                        clean_text,
                        time,
                    );
                }
            }
        } else if ty == Some("assistant") {
            let mut text = String::new();
            // What it says before a tool stays before it. Only the first of them has the plain id.
            let mut said = 0;
            let row_id = id_or(row.get("uuid"), i);
            let mut say = |push: &mut dyn FnMut(String, &str, String, i64), text: &mut String| {
                if !text.is_empty() {
                    let nth = if said == 0 {
                        String::new()
                    } else {
                        said.to_string()
                    };
                    said += 1;
                    let whole = std::mem::take(text).trim().to_string();
                    push(
                        format!("claude-{clean}-{row_id}-a{nth}"),
                        "assistant",
                        whole,
                        time,
                    );
                }
            };
            match content {
                Some(Value::String(s)) => text = s.clone(),
                Some(Value::Array(a)) => {
                    for c in a {
                        let cty = c.get("type").and_then(Value::as_str);
                        let ctext = c.get("text").and_then(Value::as_str);
                        if cty == Some("text")
                            && ctext.map(|t| !t.trim().is_empty()).unwrap_or(false)
                        {
                            if !text.is_empty() {
                                text.push_str("\n\n");
                            }
                            text.push_str(ctext.unwrap().trim());
                        } else if cty == Some("tool_use") {
                            say(&mut push, &mut text);
                            let tool = c
                                .get("name")
                                .and_then(Value::as_str)
                                .filter(|s| !s.is_empty())
                                .unwrap_or("Tool");
                            let input = c.get("input");
                            if tool == "AskUserQuestion" {
                                let q = input
                                    .and_then(|i| i.get("questions"))
                                    .and_then(Value::as_array)
                                    .and_then(|a| a.first())
                                    .and_then(|q| q.get("question"))
                                    .and_then(Value::as_str)
                                    .filter(|s| !s.is_empty());
                                if let Some(q) = q {
                                    push(
                                        format!("claude-{clean}-{}-q", id_or(c.get("id"), i)),
                                        "tool",
                                        format!("Question: {q}"),
                                        time,
                                    );
                                }
                            } else {
                                let pick = [
                                    "command",
                                    "file_path",
                                    "pattern",
                                    "path",
                                    "url",
                                    "query",
                                    "description",
                                ]
                                .iter()
                                .find_map(|k| {
                                    input
                                        .and_then(|i| i.get(*k))
                                        .filter(|v| match v {
                                            Value::String(s) => !s.is_empty(),
                                            Value::Null | Value::Bool(false) => false,
                                            _ => true,
                                        })
                                        .map(|v| (*k, v))
                                });
                                let shown = match pick {
                                    Some(("file_path" | "path", Value::String(s))) => {
                                        cut_path(s, 80)
                                    }
                                    Some((_, Value::String(s))) => cut(s, 80),
                                    _ => tool.to_string(),
                                };
                                push(
                                    format!("claude-{clean}-{}-t", id_or(c.get("id"), i)),
                                    "tool",
                                    format!("{tool}: {shown}"),
                                    time,
                                );
                            }
                        }
                    }
                }
                _ => {}
            }
            say(&mut push, &mut text);
        }
    }
    let n = msgs.len();
    msgs.split_off(n.saturating_sub(100))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transcript_parses_user_assistant_and_tools() {
        let lines = [
            json!({"type":"user","uuid":"u1","timestamp":"2025-01-01T00:00:00Z","message":{"content":"Another Claude session sent a message: hi"}}).to_string(),
            json!({"type":"user","message":{"content":"<system-reminder>x"}}).to_string(),
            json!({"type":"assistant","uuid":"a1","message":{"content":[
                {"type":"text","text":" hello "},
                {"type":"tool_use","id":"t1","name":"Bash","input":{"command":"ls"}},
                {"type":"tool_use","id":"t2","name":"AskUserQuestion","input":{"questions":[{"question":"Which?"}]}}]}}).to_string(),
        ];
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let m = parse_transcript("s", &refs);
        assert_eq!(m.len(), 4);
        assert_eq!(
            (m[0].role.as_str(), m[0].text.as_str(), m[0].id.as_str()),
            ("user", "hi", "claude-s-u1-u")
        );
        assert_eq!(m[0].timestamp, 1735689600000);
        // In the order they were said and done.
        assert_eq!(
            (m[1].role.as_str(), m[1].text.as_str(), m[1].id.as_str()),
            ("assistant", "hello", "claude-s-a1-a")
        );
        assert_eq!(m[2].text, "Bash: ls");
        assert_eq!(m[3].text, "Question: Which?");
    }

    #[test]
    fn a_tool_line_says_what_the_tool_was_used_on() {
        let deep = format!("C:\\{}\\tile.rs", "folder\\".repeat(20));
        let line = json!({"type":"assistant","uuid":"a","message":{"content":[
            {"type":"tool_use","id":"1","name":"Grep","input":{"pattern":"on_enter","path":"src"}},
            {"type":"text","text":"Found it."},
            {"type":"tool_use","id":"2","name":"Edit","input":{"file_path":deep}},
            {"type":"text","text":"Fixed."},
            {"type":"tool_use","id":"3","name":"WebFetch","input":{"url":"https://example.com"}}]}})
        .to_string();
        let m = parse_transcript("s", &[&line]);
        assert_eq!(m[0].text, "Grep: on_enter");
        assert_eq!(
            (m[1].text.as_str(), m[1].id.as_str()),
            ("Found it.", "claude-s-a-a")
        );
        assert!(m[2].text.starts_with("Edit: …") && m[2].text.ends_with("tile.rs"));
        assert_eq!(
            (m[3].text.as_str(), m[3].id.as_str()),
            ("Fixed.", "claude-s-a-a1")
        );
        assert_eq!(m[4].text, "WebFetch: https://example.com");
    }

    #[test]
    fn session_discovery_pairs_key_file_and_never_picks_another_session() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("11.json"), json!({"pid":11,"sessionId":"AbC","cwd":"C:\\p\\a","messagingSocketPath":"\\\\.\\pipe\\x","updatedAt":5}).to_string()).unwrap();
        fs::write(
            dir.path().join("11.hash.key"),
            json!({"peerToken":"tok"}).to_string(),
        )
        .unwrap();
        fs::write(dir.path().join("12.json"), json!({"pid":12,"sessionId":"def","cwd":"C:\\p\\b","messagingSocketPath":"\\\\.\\pipe\\y","startedAt":9}).to_string()).unwrap();
        fs::write(
            dir.path().join("13.json"),
            json!({"pid":13,"sessionId":"nosock"}).to_string(),
        )
        .unwrap();
        let all = active_sessions_in(dir.path());
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].session_id, "def");
        assert_eq!(
            pick_session(all.clone(), Some("claude:abc"), None)
                .unwrap()
                .peer_token,
            "tok"
        );
        // An id that is not running matches nothing, not a session in the same folder or the newest.
        assert!(pick_session(all.clone(), Some("zzz"), Some("c:/p/b")).is_none());
        assert!(pick_session(all.clone(), None, None).is_none());
        assert_eq!(
            pick_session(all.clone(), None, Some("c:/p/b")).unwrap().pid,
            12
        );
        // Two in one folder: no telling which was meant.
        let twice = [all.clone(), all].concat();
        assert!(pick_session(twice, None, Some("c:/p/b")).is_none());
    }

    #[test]
    fn socket_payload_has_auth_then_user_frame() {
        let s = ActiveClaudeSession {
            pid: 1,
            session_id: "s".into(),
            cwd: String::new(),
            messaging_socket_path: String::new(),
            peer_token: "t".into(),
            updated_at: 0,
        };
        let p = socket_payload(&s, "yo");
        let frames: Vec<Value> = p
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(frames[0], json!({"type":"auth","token":"t"}));
        assert_eq!(
            frames[1],
            json!({"type":"user","message":{"role":"user","content":"yo"}})
        );
    }
}
