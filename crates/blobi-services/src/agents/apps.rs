//! Antigravity's and Codex's approvals on the notch, through their documented hooks (after
//! CatNotch, MIT). Each has its own switch in Settings, off by default.
//!
//! - Antigravity: a `PreToolUse` hook in `~/.gemini/config/hooks.json` holds a command or a file
//!   change until the notch answers: Approve once is `auto_approve` (a deny rule set in Antigravity
//!   still wins), Decline is `deny`. Unanswered, it hands back `ask`, so Antigravity asks itself.
//!   Failing hooks are ignored by Antigravity, so Blobi being closed changes nothing.
//! - Codex: a `PermissionRequest` hook in `$CODEX_HOME/hooks.json` answers with Claude Code's
//!   shape, without `updatedInput` (Codex refuses a reply that has it). No reply leaves Codex's own
//!   prompt. Codex runs a hook only after it is trusted once (`/hooks`).
use super::*;

/// Antigravity's tools that are held for a click: commands and file changes, by their documented
/// names and the older ones. Everything else is answered at once.
const AG_HELD: [&str; 9] = [
    "run_command",
    "send_command_input",
    "write_file",
    "edit_file",
    "write_to_file",
    "replace_file_content",
    "multi_replace_file_content",
    "code_action",
    "file_change",
];
/// How long an Antigravity request waits for the notch; its hook gives up after 35 s.
pub(super) const AG_HOLD_MS: u64 = 30_000;
/// The pseudo event names a held request keeps, so its answer takes that app's shape.
pub(super) const AG_EVENT: &str = "AntigravityPreToolUse";
pub(super) const CODEX_EVENT: &str = "CodexPermissionRequest";

/// The reply for an answer from the notch, in the app's own shape. None: not one of these apps.
pub(super) fn app_reply(event_name: &str, allow: bool) -> Option<Value> {
    match event_name {
        AG_EVENT => Some(if allow {
            json!({"decision": "auto_approve", "reason": "Approved from Blobi"})
        } else {
            json!({"decision": "deny", "reason": "Declined from Blobi"})
        }),
        CODEX_EVENT => Some(if allow {
            json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow"}}})
        } else {
            json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "deny", "message": "Denied from Blobi"}}})
        }),
        _ => None,
    }
}

/// The reply when nobody answered: the app asks the user itself.
pub(super) fn unanswered(event_name: &str) -> Value {
    match event_name {
        AG_EVENT => json!({"decision": "ask"}),
        _ => json!({}),
    }
}

fn first_str<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|k| v.get(*k).and_then(Value::as_str))
        .filter(|s| !s.is_empty())
}

/// One line on what an Antigravity tool wants to do.
fn ag_summary(tool: &str, args: &Value) -> String {
    let what = first_str(args, &["CommandLine", "commandLine", "command"])
        .or_else(|| {
            first_str(
                args,
                &["Path", "path", "TargetFile", "targetFile", "file_path"],
            )
        })
        .or_else(|| first_str(args, &["Input", "input"]));
    match what {
        Some(w) => clip(w, 140),
        None => clip(tool, 140),
    }
}

/// An Antigravity hook event (`POST /antigravity`).
pub fn apply_antigravity_event(event: &Value, responder: AgentResponder) {
    let conv = js_str(event.get("conversationId"));
    let name = js_str(event.get("hookEventName"));
    if conv.is_empty() {
        return responder.send(json!({}));
    }
    let id = format!("antigravity:{conv}");
    let cwd = first_str(event, &["cwd"])
        .map(String::from)
        .or_else(|| {
            event
                .get("workspacePaths")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(Value::as_str)
                .map(String::from)
        })
        .unwrap_or_default();
    let call = event.get("toolCall").cloned().unwrap_or(Value::Null);
    let tool = js_str(call.get("name"));
    let args = call.get("args").cloned().unwrap_or(Value::Null);
    let mut finished = None;
    let mut held = None;
    let reply = {
        let mut st = STATE.lock();
        let mut session = st
            .sessions
            .remove(&id)
            .unwrap_or_else(|| Session::new(&id, "antigravity", "Antigravity".into(), cwd.clone()));
        if !cwd.is_empty() {
            session.cwd = cwd.clone();
            session.name = or_else(basename(&cwd), "Antigravity");
        }
        session.updated = now_ms();
        let reply = match name.as_str() {
            "Stop" => {
                if session.running() {
                    finished = Some(finish_of(&session, false, session.title.clone()));
                }
                session.state = "done".into();
                session.detail = "Finished".into();
                json!({"decision": "stop"})
            }
            "PostToolUse" => {
                session.state = "working".into();
                json!({})
            }
            "PreToolUse" => {
                if !session.running() {
                    COMPLETIONS.lock().turn_started("antigravity", &id);
                }
                if session.title.is_empty() {
                    session.title = clip_v(event.get("lastUserInput"), 60);
                }
                session.state = "working".into();
                session.detail = format!(
                    "{} · {}",
                    or_else(tool.clone(), "Working"),
                    ag_summary(&tool, &args)
                );
                if AG_HELD.contains(&tool.as_str()) {
                    let (seq, request_id) = new_request_id(&id);
                    let summary = ag_summary(&tool, &args);
                    held = Some(request_id.clone());
                    let pending = Pending {
                        id: request_id,
                        tool: tool.clone(),
                        summary,
                        questions: None,
                    };
                    hold_for(
                        &mut st,
                        seq,
                        &responder,
                        AG_EVENT,
                        Some(&args),
                        &mut session,
                        (pending, format!("Wants to use {tool}")),
                        AG_HOLD_MS,
                    );
                    Value::Null
                } else {
                    json!({"decision": "allow"})
                }
            }
            _ => json!({}),
        };
        st.sessions.insert(id.clone(), session);
        reply
    };
    broadcast();
    match held {
        Some(rid) => register_close(&responder, rid),
        None => responder.send(reply),
    }
    if let Some(f) = finished {
        tell_finished(f);
    }
}

/// A Codex hook event (`POST /codex`). Its fields are Claude Code's.
pub fn apply_codex_event(event: &Value, responder: AgentResponder) {
    let raw = js_str(event.get("session_id"));
    let name = js_str(event.get("hook_event_name"));
    if raw.is_empty() {
        return responder.send(json!({}));
    }
    let cwd = js_str(event.get("cwd"));
    let input = event.get("tool_input").cloned().unwrap_or(Value::Null);
    let tool = js_str(event.get("tool_name"));
    let mut finished = None;
    let mut held = None;
    {
        let mut st = STATE.lock();
        // The session Codex's files already show, when there is one: its file is named after it.
        let id = st
            .sessions
            .keys()
            .find(|k| k.starts_with("codex:") && k.contains(&raw))
            .cloned()
            .unwrap_or_else(|| format!("codex:{raw}"));
        let was_running = st.sessions.get(&id).is_some_and(Session::running);
        let mut session = st
            .sessions
            .remove(&id)
            .unwrap_or_else(|| Session::new(&id, "codex", "Codex".into(), cwd.clone()));
        if !cwd.is_empty() {
            session.cwd = cwd.clone();
            session.name = or_else(basename(&cwd), "Codex");
        }
        session.updated = now_ms();
        match name.as_str() {
            "UserPromptSubmit" => {
                COMPLETIONS.lock().turn_started("codex", &id);
                session.state = "working".into();
                session.detail = clip_v(event.get("prompt"), 140);
                if session.title.is_empty() {
                    session.title = clip_v(event.get("prompt"), 60);
                }
            }
            "PreToolUse" | "PostToolUse" => {
                session.state = "working".into();
                session.detail = format!(
                    "{} · {}",
                    or_else(tool.clone(), "Working"),
                    summarise(&tool, Some(&input))
                );
            }
            "Stop" => {
                if was_running {
                    finished = Some(finish_of(&session, false, session.title.clone()));
                }
                session.state = "done".into();
                session.detail = or_else(clip_v(event.get("last_assistant_message"), 140), "Done");
            }
            "PermissionRequest" => {
                let (seq, request_id) = new_request_id(&id);
                let summary = match input
                    .get("description")
                    .and_then(Value::as_str)
                    .filter(|d| !d.is_empty())
                {
                    Some(d) => clip(d, 140),
                    None => summarise(&tool, Some(&input)),
                };
                held = Some(request_id.clone());
                let pending = Pending {
                    id: request_id,
                    tool: or_else(tool.clone(), "Tool"),
                    summary,
                    questions: None,
                };
                let detail = format!("Wants to use {}", or_else(tool.clone(), "a tool"));
                hold_for(
                    &mut st,
                    seq,
                    &responder,
                    CODEX_EVENT,
                    Some(&input),
                    &mut session,
                    (pending, detail),
                    HOLD_MS,
                );
            }
            _ => {}
        }
        st.sessions.insert(id, session);
    }
    broadcast();
    match held {
        Some(rid) => register_close(&responder, rid),
        None => responder.send(json!({})),
    }
    if let Some(f) = finished {
        tell_finished(f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn capture() -> (AgentResponder, Arc<Mutex<Vec<Value>>>) {
        let got = Arc::new(Mutex::new(vec![]));
        let g = got.clone();
        (AgentResponder::new(move |v| g.lock().push(v)), got)
    }
    fn uid(tag: &str) -> String {
        format!("{tag}-{}", uuid::Uuid::new_v4().simple())
    }

    #[test]
    fn replies_take_each_apps_shape() {
        assert_eq!(
            app_reply(AG_EVENT, true).unwrap()["decision"],
            "auto_approve"
        );
        assert_eq!(app_reply(AG_EVENT, false).unwrap()["decision"], "deny");
        let yes = app_reply(CODEX_EVENT, true).unwrap();
        assert_eq!(
            yes["hookSpecificOutput"]["decision"],
            json!({"behavior": "allow"}),
            "no updatedInput: Codex refuses it"
        );
        assert_eq!(
            app_reply(CODEX_EVENT, false).unwrap()["hookSpecificOutput"]["decision"]["behavior"],
            "deny"
        );
        assert!(app_reply("PermissionRequest", true).is_none());
        assert_eq!(
            (unanswered(AG_EVENT), unanswered(CODEX_EVENT)),
            (json!({"decision": "ask"}), json!({}))
        );
    }

    #[tokio::test]
    async fn antigravity_holds_commands_and_lets_the_rest_through() {
        let conv = uid("ag");
        let id = format!("antigravity:{conv}");
        let (r, got) = capture();
        apply_antigravity_event(
            &json!({"conversationId": conv, "hookEventName": "PreToolUse", "cwd": "C:\\work\\site", "toolCall": {"name": "view_file", "args": {"Path": "a.rs"}}}),
            r,
        );
        assert_eq!(*got.lock(), vec![json!({"decision": "allow"})]);
        let (r, got) = capture();
        apply_antigravity_event(
            &json!({"conversationId": conv, "hookEventName": "PreToolUse", "toolCall": {"name": "run_command", "args": {"CommandLine": "npm test"}}}),
            r,
        );
        assert!(got.lock().is_empty(), "held for the notch");
        let pending = STATE.lock().sessions[&id].pending.clone().unwrap();
        assert_eq!(
            (pending.tool.as_str(), pending.summary.as_str()),
            ("run_command", "npm test")
        );
        assert!(answer(&pending.id, true, &Map::new(), None));
        assert_eq!(got.lock()[0]["decision"], "auto_approve");
        let (r, got) = capture();
        apply_antigravity_event(&json!({"conversationId": conv, "hookEventName": "Stop"}), r);
        assert_eq!(got.lock()[0]["decision"], "stop");
        assert_eq!(STATE.lock().sessions[&id].state, "done");
    }

    #[tokio::test]
    async fn codex_asks_on_the_notch_and_gets_its_own_shape() {
        let raw = uid("cx");
        let id = format!("codex:{raw}");
        let (r, _) = capture();
        apply_codex_event(
            &json!({"session_id": raw, "hook_event_name": "UserPromptSubmit", "cwd": "C:\\work\\api", "prompt": "fix it"}),
            r,
        );
        let (r, got) = capture();
        apply_codex_event(
            &json!({"session_id": raw, "hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "cargo test", "description": "Run the tests"}}),
            r,
        );
        let pending = STATE.lock().sessions[&id].pending.clone().unwrap();
        assert_eq!(pending.summary, "Run the tests");
        assert!(answer(&pending.id, false, &Map::new(), None));
        assert_eq!(
            got.lock()[0]["hookSpecificOutput"]["decision"]["behavior"],
            "deny"
        );
        // A session Codex's files already show is the one its hook events go to.
        let file = format!("codex:rollout-2026-12-24-{raw}x.jsonl");
        let raw2 = format!("{raw}x");
        let mut from_files = Session::new(&file, "codex", "api".into(), String::new());
        // Recent, so that a file scan in another test does not take it away meanwhile.
        from_files.updated = now_ms();
        STATE.lock().sessions.insert(file.clone(), from_files);
        let (r, _) = capture();
        apply_codex_event(
            &json!({"session_id": raw2, "hook_event_name": "UserPromptSubmit", "prompt": "more"}),
            r,
        );
        assert_eq!(STATE.lock().sessions[&file].state, "working");
    }
}
