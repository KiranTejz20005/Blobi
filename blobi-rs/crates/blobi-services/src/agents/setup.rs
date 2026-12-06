//! Setting Claude Code and Cursor up: merges our hook commands into `~/.claude/settings.json`
//! and `~/.cursor/hooks.json` exactly as `main/ipc/agents.ts` does.
use super::AGENTS_PORT;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub fn hook_url() -> String {
    format!("http://127.0.0.1:{AGENTS_PORT}/hook")
}
fn cursor_url() -> String {
    format!("http://127.0.0.1:{AGENTS_PORT}/cursor")
}

const HOOKED: [&str; 7] = ["SessionStart", "UserPromptSubmit", "PreToolUse", "Notification", "Stop", "SessionEnd", "PermissionRequest"];
const CURSOR_HOOKED: [&str; 5] = ["beforeSubmitPrompt", "afterFileEdit", "afterShellExecution", "afterAgentResponse", "stop"];

fn command() -> String {
    format!("curl -s -m 600 -X POST {} -H \"Content-Type: application/json\" --data-binary @-", hook_url())
}
fn cursor_command() -> String {
    format!("curl -s -m 10 -X POST {} -H \"Content-Type: application/json\" --data-binary @-", cursor_url())
}

fn settings_path(home: &Path) -> PathBuf {
    home.join(".claude").join("settings.json")
}
fn cursor_file(home: &Path) -> PathBuf {
    home.join(".cursor").join("hooks.json")
}

fn has_cmd(h: &Value, url: &str) -> bool {
    h.get("command").and_then(Value::as_str).map(|c| c.contains(url)).unwrap_or(false)
}
fn ours(h: &Value) -> bool {
    has_cmd(h, &hook_url())
}

fn read_json(file: &Path) -> Map<String, Value> {
    match fs::read_to_string(file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
        Some(Value::Object(m)) => m,
        _ => Map::new(),
    }
}

/// The user's own file: keep a copy of what was there before the first change.
fn write_json(file: &Path, v: &Map<String, Value>) {
    if let Some(dir) = file.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let bak = PathBuf::from(format!("{}.blobi.bak", file.display()));
    if file.exists() && !bak.exists() {
        let _ = fs::copy(file, &bak);
    }
    if let Ok(text) = serde_json::to_string_pretty(v) {
        let _ = fs::write(file, format!("{text}\n"));
    }
}

fn group_hooks(group: &Value) -> Vec<Value> {
    group.get("hooks").and_then(Value::as_array).cloned().unwrap_or_default()
}

pub fn connected_at(home: &Path) -> bool {
    let settings = read_json(&settings_path(home));
    let hooks = settings.get("hooks").and_then(Value::as_object);
    HOOKED.iter().all(|event| {
        hooks
            .and_then(|h| h.get(*event))
            .and_then(Value::as_array)
            .map(|groups| groups.iter().any(|g| group_hooks(g).iter().any(ours)))
            .unwrap_or(false)
    })
}

/// Returns the object at `key`, creating `{}` (JS `??=`).
fn obj_entry<'a>(m: &'a mut Map<String, Value>, key: &str) -> &'a mut Map<String, Value> {
    if !m.get(key).map(Value::is_object).unwrap_or(false) {
        m.insert(key.into(), json!({}));
    }
    m.get_mut(key).unwrap().as_object_mut().unwrap()
}
fn arr_entry<'a>(m: &'a mut Map<String, Value>, key: &str) -> &'a mut Vec<Value> {
    if !m.get(key).map(Value::is_array).unwrap_or(false) {
        m.insert(key.into(), json!([]));
    }
    m.get_mut(key).unwrap().as_array_mut().unwrap()
}

fn connect_cursor(home: &Path) {
    // Only where Cursor is installed.
    if !home.join(".cursor").exists() {
        return;
    }
    let file = cursor_file(home);
    let mut config = read_json(&file);
    if config.get("version").map(Value::is_null).unwrap_or(true) {
        config.insert("version".into(), json!(1));
    }
    let url = cursor_url();
    let hooks = obj_entry(&mut config, "hooks");
    for event in CURSOR_HOOKED {
        let list = arr_entry(hooks, event);
        if !list.iter().any(|h| has_cmd(h, &url)) {
            list.push(json!({"command": cursor_command()}));
        }
    }
    write_json(&file, &config);
}

fn disconnect_cursor(home: &Path) {
    let file = cursor_file(home);
    if !file.exists() {
        return;
    }
    let mut config = read_json(&file);
    let url = cursor_url();
    if let Some(hooks) = config.get_mut("hooks").and_then(Value::as_object_mut) {
        let keys: Vec<String> = hooks.keys().cloned().collect();
        for event in keys {
            let kept: Vec<Value> = hooks[&event].as_array().cloned().unwrap_or_default().into_iter().filter(|h| !has_cmd(h, &url)).collect();
            if kept.is_empty() {
                hooks.shift_remove(&event);
            } else {
                hooks.insert(event, Value::Array(kept));
            }
        }
    }
    write_json(&file, &config);
}

pub fn connect_at(home: &Path) {
    connect_cursor(home);
    let file = settings_path(home);
    let mut settings = read_json(&file);
    let cmd = command();
    let hooks = obj_entry(&mut settings, "hooks");
    for event in HOOKED {
        let groups = arr_entry(hooks, event);
        if event == "PreToolUse" {
            // Ensure the AskUserQuestion matcher is present with a 600s timeout so questions are held.
            let q_idx = groups.iter().position(|g| g.get("matcher").and_then(Value::as_str) == Some("AskUserQuestion") && group_hooks(g).iter().any(ours));
            match q_idx {
                None => groups.insert(0, json!({"matcher": "AskUserQuestion", "hooks": [{"type": "command", "command": cmd, "timeout": 600}]})),
                Some(i) => set_timeouts(&mut groups[i]),
            }
            let g_idx = groups.iter().position(|g| matcher_empty(g) && group_hooks(g).iter().any(ours));
            match g_idx {
                None => groups.push(json!({"hooks": [{"type": "command", "command": cmd, "timeout": 600}]})),
                Some(i) => set_timeouts(&mut groups[i]),
            }
        } else {
            if groups.iter().any(|g| group_hooks(g).iter().any(ours)) {
                continue;
            }
            let timeout = if event == "PermissionRequest" { 600 } else { 10 };
            groups.push(json!({"hooks": [{"type": "command", "command": cmd, "timeout": timeout}]}));
        }
    }
    write_json(&file, &settings);
}

/// JS `!group.matcher`: missing, null, empty string.
fn matcher_empty(g: &Value) -> bool {
    match g.get("matcher") {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s.is_empty(),
        Some(Value::Bool(false)) => true,
        _ => false,
    }
}

fn set_timeouts(group: &mut Value) {
    if let Some(hs) = group.get_mut("hooks").and_then(Value::as_array_mut) {
        for h in hs {
            if ours(h) {
                if let Some(o) = h.as_object_mut() {
                    o.insert("timeout".into(), json!(600));
                }
            }
        }
    }
}

pub fn disconnect_at(home: &Path) {
    disconnect_cursor(home);
    let file = settings_path(home);
    let mut settings = read_json(&file);
    let mut remove_hooks = false;
    if let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) {
        let keys: Vec<String> = hooks.keys().cloned().collect();
        for event in keys {
            let groups = hooks[&event].as_array().cloned().unwrap_or_default();
            let kept: Vec<Value> = groups
                .into_iter()
                .map(|mut g| {
                    let remaining: Vec<Value> = group_hooks(&g).into_iter().filter(|h| !ours(h)).collect();
                    if let Some(o) = g.as_object_mut() {
                        o.insert("hooks".into(), Value::Array(remaining));
                    }
                    g
                })
                .filter(|g| g.get("hooks").and_then(Value::as_array).map(|a| !a.is_empty()).unwrap_or(false))
                .collect();
            if kept.is_empty() {
                hooks.shift_remove(&event);
            } else {
                hooks.insert(event, Value::Array(kept));
            }
        }
        remove_hooks = hooks.is_empty();
    }
    if remove_hooks {
        settings.shift_remove("hooks");
    }
    write_json(&file, &settings);
}

fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_default()
}
pub fn connected() -> bool {
    connected_at(&home())
}
pub fn connect() {
    connect_at(&home())
}
pub fn disconnect() {
    disconnect_at(&home())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(p: PathBuf) -> Value {
        serde_json::from_str(&fs::read_to_string(p).unwrap()).unwrap()
    }

    #[test]
    fn connect_merges_without_touching_user_hooks_and_is_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        fs::create_dir_all(home.join(".claude")).unwrap();
        fs::write(
            settings_path(home),
            r#"{"model":"opus","hooks":{"Stop":[{"hooks":[{"type":"command","command":"echo mine"}]}]}}"#,
        )
        .unwrap();
        assert!(!connected_at(home));
        connect_at(home);
        assert!(connected_at(home));
        let first = read(settings_path(home));
        assert_eq!(first["model"], "opus");
        let stop = first["hooks"]["Stop"].as_array().unwrap();
        assert_eq!(stop.len(), 2);
        assert_eq!(stop[0]["hooks"][0]["command"], "echo mine");
        let pre = first["hooks"]["PreToolUse"].as_array().unwrap();
        assert_eq!(pre.len(), 2);
        assert_eq!(pre[0]["matcher"], "AskUserQuestion");
        assert_eq!(pre[0]["hooks"][0]["timeout"], 600);
        assert_eq!(first["hooks"]["PermissionRequest"][0]["hooks"][0]["timeout"], 600);
        assert_eq!(first["hooks"]["SessionStart"][0]["hooks"][0]["timeout"], 10);
        assert!(home.join(".claude").join("settings.json.blobi.bak").exists());
        connect_at(home);
        assert_eq!(read(settings_path(home)), first);
    }

    #[test]
    fn disconnect_removes_only_ours_and_drops_empty_hooks() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        connect_at(home);
        assert!(connected_at(home));
        disconnect_at(home);
        assert!(!connected_at(home));
        assert!(read(settings_path(home)).get("hooks").is_none());

        fs::write(settings_path(home), r#"{"hooks":{"Stop":[{"hooks":[{"command":"echo mine"}]}]}}"#).unwrap();
        connect_at(home);
        disconnect_at(home);
        let v = read(settings_path(home));
        assert_eq!(v["hooks"]["Stop"][0]["hooks"][0]["command"], "echo mine");
        assert!(v["hooks"].get("PreToolUse").is_none());
    }

    #[test]
    fn cursor_hooks_only_where_cursor_is_installed() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        connect_at(home);
        assert!(!cursor_file(home).exists());
        fs::create_dir_all(home.join(".cursor")).unwrap();
        connect_at(home);
        connect_at(home);
        let c = read(cursor_file(home));
        assert_eq!(c["version"], 1);
        assert_eq!(c["hooks"]["stop"].as_array().unwrap().len(), 1);
        assert_eq!(c["hooks"]["stop"][0]["command"], cursor_command());
        disconnect_at(home);
        assert_eq!(read(cursor_file(home))["hooks"], json!({}));
    }
}
