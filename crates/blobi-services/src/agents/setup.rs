//! Setting Claude Code and Cursor up: merges our hook commands into `~/.claude/settings.json`
//! and `~/.cursor/hooks.json` as `main/ipc/agents.ts` does.
//!
//! These are the user's own files. One that cannot be read, or whose `hooks` are not in the shape
//! we know, is left exactly as it is and the failure reported; and a file is only written when
//! its contents change, in one step, so a crash cannot leave half of it.
use super::{home_dir, AGENTS_PORT};
use parking_lot::Mutex;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub fn hook_url() -> String {
    format!("http://127.0.0.1:{AGENTS_PORT}/hook")
}
fn cursor_url() -> String {
    format!("http://127.0.0.1:{AGENTS_PORT}/cursor")
}

const HOOKED: [&str; 8] = [
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "Notification",
    "Stop",
    "SubagentStop",
    "SessionEnd",
    "PermissionRequest",
];
const CURSOR_HOOKED: [&str; 5] = [
    "beforeSubmitPrompt",
    "afterFileEdit",
    "afterShellExecution",
    "afterAgentResponse",
    "stop",
];

/// Every hook sends the server's secret, so no other program on this PC can post events or
/// answer Claude's permission requests.
fn command() -> String {
    format!(
        "curl -s -m 600 -X POST {} -H \"Content-Type: application/json\" -H \"{}: {}\" --data-binary @-",
        hook_url(),
        super::server::TOKEN_HEADER,
        super::server::token()
    )
}
fn cursor_command() -> String {
    format!(
        "curl -s -m 10 -X POST {} -H \"Content-Type: application/json\" -H \"{}: {}\" --data-binary @-",
        cursor_url(),
        super::server::TOKEN_HEADER,
        super::server::token()
    )
}

fn settings_path(home: &Path) -> PathBuf {
    home.join(".claude").join("settings.json")
}
fn cursor_file(home: &Path) -> PathBuf {
    home.join(".cursor").join("hooks.json")
}

fn has_cmd(h: &Value, url: &str) -> bool {
    h.get("command")
        .and_then(Value::as_str)
        .map(|c| c.contains(url))
        .unwrap_or(false)
}
fn ours(h: &Value) -> bool {
    has_cmd(h, &hook_url())
}

type Outcome<T> = Result<T, String>;

/// The file's object; an empty one when there is no file yet or nothing in it. An error for
/// anything else, which must stop the caller from writing.
fn read_json(file: &Path) -> Outcome<Map<String, Value>> {
    let text = match fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(e) => {
            return Err(format!(
                "{} could not be read ({e}), so it was left alone",
                file.display()
            ))
        }
    };
    let text = text.trim_start_matches('\u{feff}').trim();
    if text.is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(m)) => Ok(m),
        Ok(_) => Err(format!(
            "{} is not a JSON object, so it was left alone",
            file.display()
        )),
        Err(e) => Err(format!(
            "{} is not valid JSON ({e}), so it was left alone",
            file.display()
        )),
    }
}

/// The user's own file: keep a copy of what was there before the first change.
fn write_json(file: &Path, v: &Map<String, Value>) -> Outcome<()> {
    let fail = |e: std::io::Error| format!("{} could not be written: {e}", file.display());
    // Kept in a dotfiles folder and linked here: replace the real file, not the link.
    let file = &fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).map_err(fail)?;
    }
    let with = |ext: &str| PathBuf::from(format!("{}{ext}", file.display()));
    let bak = with(".blobi.bak");
    if file.exists() && !bak.exists() {
        fs::copy(file, &bak).map_err(fail)?;
    }
    let text = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    let tmp = with(".blobi.tmp");
    let done = fs::write(&tmp, format!("{text}\n")).and_then(|_| fs::rename(&tmp, file));
    if done.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    done.map_err(fail)
}

/// Reads the file, applies `change`, and writes it back if that made a difference.
fn edit(file: &Path, change: impl FnOnce(&mut Map<String, Value>) -> Outcome<()>) -> Outcome<()> {
    let before = read_json(file)?;
    let mut after = before.clone();
    change(&mut after).map_err(|what| {
        format!(
            "{what} in {} is not in the expected form, so it was left alone",
            file.display()
        )
    })?;
    if after == before {
        return Ok(());
    }
    write_json(file, &after)
}

fn group_hooks(group: &Value) -> Vec<Value> {
    group
        .get("hooks")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

pub fn connected_at(home: &Path) -> bool {
    let settings = read_json(&settings_path(home)).unwrap_or_default();
    let hooks = settings.get("hooks").and_then(Value::as_object);
    HOOKED.iter().all(|event| {
        hooks
            .and_then(|h| h.get(*event))
            .and_then(Value::as_array)
            .map(|groups| groups.iter().any(|g| group_hooks(g).iter().any(ours)))
            .unwrap_or(false)
    })
}

/// The object at `key`, created when missing (JS `??=`). Anything else there is the user's: an error.
fn obj_entry<'a>(m: &'a mut Map<String, Value>, key: &str) -> Outcome<&'a mut Map<String, Value>> {
    let v = m.entry(key).or_insert(Value::Null);
    if v.is_null() {
        *v = json!({});
    }
    v.as_object_mut().ok_or_else(|| format!("\"{key}\""))
}
fn arr_entry<'a>(m: &'a mut Map<String, Value>, key: &str) -> Outcome<&'a mut Vec<Value>> {
    let v = m.entry(key).or_insert(Value::Null);
    if v.is_null() {
        *v = json!([]);
    }
    v.as_array_mut().ok_or_else(|| format!("\"{key}\""))
}

fn connect_cursor(home: &Path) -> Outcome<()> {
    // Only where Cursor is installed.
    if !home.join(".cursor").exists() {
        return Ok(());
    }
    edit(&cursor_file(home), |config| {
        if config.get("version").is_none_or(Value::is_null) {
            config.insert("version".into(), json!(1));
        }
        let url = cursor_url();
        let hooks = obj_entry(config, "hooks")?;
        for event in CURSOR_HOOKED {
            let list = arr_entry(hooks, event)?;
            match list.iter_mut().find(|h| has_cmd(h, &url)) {
                // One written before the secret, or with an older one: bring it up to date.
                Some(h) => {
                    if let Some(o) = h.as_object_mut() {
                        o.insert("command".into(), json!(cursor_command()));
                    }
                }
                None => list.push(json!({"command": cursor_command()})),
            }
        }
        Ok(())
    })
}

fn disconnect_cursor(home: &Path) -> Outcome<()> {
    edit(&cursor_file(home), |config| {
        let url = cursor_url();
        if let Some(hooks) = config.get_mut("hooks").and_then(Value::as_object_mut) {
            // Only lists holding ours change; the rest stay as they are, whatever they are.
            hooks.retain(|_, list| match list.as_array_mut() {
                Some(l) if l.iter().any(|h| has_cmd(h, &url)) => {
                    l.retain(|h| !has_cmd(h, &url));
                    !l.is_empty()
                }
                _ => true,
            });
        }
        Ok(())
    })
}

/// Adds our hooks where they are missing. Each file is handled on its own: a problem with one
/// does not keep the other from being set up.
pub fn connect_at(home: &Path) -> Outcome<()> {
    let cursor = connect_cursor(home);
    both(connect_claude(home), cursor)
}

/// Which apps' files Blobi writes its hooks into. Off means our entries are taken out again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Apps {
    pub claude: bool,
    pub cursor: bool,
}
impl Default for Apps {
    /// Both on, as before there was a switch.
    fn default() -> Self {
        Apps {
            claude: true,
            cursor: true,
        }
    }
}
impl Apps {
    /// From what was saved: `{"claude": bool, "cursor": bool}`, a missing one on.
    pub fn read(v: &Value) -> Apps {
        let on = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(true);
        Apps {
            claude: on("claude"),
            cursor: on("cursor"),
        }
    }
    pub fn to_json(self) -> Value {
        json!({"claude": self.claude, "cursor": self.cursor})
    }
}

/// Connects the apps that are on and disconnects the ones that are off, each file on its own.
pub fn apply_at(home: &Path, apps: Apps) -> Outcome<()> {
    let claude = if apps.claude {
        connect_claude(home)
    } else {
        disconnect_claude(home)
    };
    let cursor = if apps.cursor {
        connect_cursor(home)
    } else {
        disconnect_cursor(home)
    };
    both(claude, cursor)
}

fn connect_claude(home: &Path) -> Outcome<()> {
    edit(&settings_path(home), |settings| {
        let cmd = command();
        let hooks = obj_entry(settings, "hooks")?;
        for event in HOOKED {
            let groups = arr_entry(hooks, event)?;
            if event == "PreToolUse" {
                // Ensure the AskUserQuestion matcher is present with a 600s timeout so questions are held.
                let q_idx = groups.iter().position(|g| {
                    g.get("matcher").and_then(Value::as_str) == Some("AskUserQuestion")
                        && group_hooks(g).iter().any(ours)
                });
                match q_idx {
                    None => groups.insert(0, json!({"matcher": "AskUserQuestion", "hooks": [{"type": "command", "command": cmd, "timeout": 600}]})),
                    Some(i) => set_timeouts(&mut groups[i]),
                }
                let g_idx = groups
                    .iter()
                    .position(|g| matcher_empty(g) && group_hooks(g).iter().any(ours));
                match g_idx {
                    None => groups.push(
                        json!({"hooks": [{"type": "command", "command": cmd, "timeout": 600}]}),
                    ),
                    Some(i) => set_timeouts(&mut groups[i]),
                }
            } else if let Some(g) = groups.iter_mut().find(|g| group_hooks(g).iter().any(ours)) {
                refresh_commands(g);
            } else {
                let timeout = if event == "PermissionRequest" {
                    600
                } else {
                    10
                };
                groups.push(
                    json!({"hooks": [{"type": "command", "command": cmd, "timeout": timeout}]}),
                );
            }
        }
        Ok(())
    })
}

fn both(a: Outcome<()>, b: Outcome<()>) -> Outcome<()> {
    match (a, b) {
        (Err(a), Err(b)) => Err(format!("{a}. {b}")),
        (a, b) => a.and(b),
    }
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
    refresh_commands(group);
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

/// Our entries in a group get today's command: one written before the secret, or with an older
/// one, is brought up to date. The user's entries are not touched.
fn refresh_commands(group: &mut Value) {
    if let Some(hs) = group.get_mut("hooks").and_then(Value::as_array_mut) {
        for h in hs.iter_mut().filter(|h| ours(h)) {
            if let Some(o) = h.as_object_mut() {
                o.insert("command".into(), json!(command()));
            }
        }
    }
}

/// Takes our hooks out again, and nothing else.
pub fn disconnect_at(home: &Path) -> Outcome<()> {
    let cursor = disconnect_cursor(home);
    both(disconnect_claude(home), cursor)
}

fn disconnect_claude(home: &Path) -> Outcome<()> {
    edit(&settings_path(home), |settings| {
        let mut empty = false;
        if let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) {
            hooks.retain(|_, groups| {
                let Some(groups) = groups.as_array_mut() else {
                    return true;
                };
                if !groups.iter().any(|g| group_hooks(g).iter().any(ours)) {
                    return true;
                }
                groups.retain_mut(|g| {
                    let Some(list) = g.get_mut("hooks").and_then(Value::as_array_mut) else {
                        return true;
                    };
                    let had = list.len();
                    list.retain(|h| !ours(h));
                    list.len() == had || !list.is_empty()
                });
                !groups.is_empty()
            });
            empty = hooks.is_empty();
        }
        if empty {
            settings.shift_remove("hooks");
        }
        Ok(())
    })
}

/// Why the last connect or disconnect failed, for the page to show. `None` when it worked.
static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);

pub fn last_error() -> Option<String> {
    LAST_ERROR.lock().clone()
}

fn report(outcome: Outcome<()>) {
    if let Err(e) = &outcome {
        eprintln!("[agents] hooks: {e}");
    }
    *LAST_ERROR.lock() = outcome.err();
}

pub fn connected() -> bool {
    connected_at(&home_dir())
}
pub fn connect() {
    report(connect_at(&home_dir()));
}
pub fn apply(apps: Apps) {
    report(apply_at(&home_dir(), apps));
}
pub fn disconnect() {
    report(disconnect_at(&home_dir()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hooks_send_the_secret_and_old_ones_are_brought_up_to_date() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        fs::create_dir_all(home.join(".claude")).unwrap();
        fs::create_dir_all(home.join(".cursor")).unwrap();
        // As Blobi 2.0.0 wrote them: no secret.
        let old = format!(
            "curl -s -m 600 -X POST {} -H \"Content-Type: application/json\" --data-binary @-",
            hook_url()
        );
        let old_cursor = format!("curl -s -m 10 -X POST {} --data-binary @-", cursor_url());
        fs::write(settings_path(home), json!({"hooks": {"Stop": [{"hooks": [{"type": "command", "command": old, "timeout": 10}]}]}}).to_string()).unwrap();
        fs::write(
            cursor_file(home),
            json!({"version": 1, "hooks": {"stop": [{"command": old_cursor}]}}).to_string(),
        )
        .unwrap();
        connect_at(home).unwrap();
        let claude = read(settings_path(home));
        let stop = claude["hooks"]["Stop"].as_array().unwrap();
        assert_eq!(stop.len(), 1, "updated, not added again");
        let cmd = stop[0]["hooks"][0]["command"].as_str().unwrap();
        assert!(
            cmd.contains(super::super::server::token())
                && cmd.contains(super::super::server::TOKEN_HEADER)
        );
        let cursor = read(cursor_file(home));
        assert_eq!(cursor["hooks"]["stop"].as_array().unwrap().len(), 1);
        assert!(cursor["hooks"]["stop"][0]["command"]
            .as_str()
            .unwrap()
            .contains(super::super::server::token()));
    }

    #[test]
    fn each_app_has_its_own_switch() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        fs::create_dir_all(home.join(".claude")).unwrap();
        fs::create_dir_all(home.join(".cursor")).unwrap();
        fs::write(settings_path(home), r#"{"model":"opus"}"#).unwrap();
        apply_at(
            home,
            Apps {
                claude: false,
                cursor: true,
            },
        )
        .unwrap();
        assert!(!connected_at(home));
        assert!(read(cursor_file(home))["hooks"]["stop"].is_array());
        apply_at(
            home,
            Apps {
                claude: true,
                cursor: false,
            },
        )
        .unwrap();
        assert!(connected_at(home));
        assert!(read(cursor_file(home))["hooks"]
            .as_object()
            .is_none_or(|h| h.get("stop").is_none()));
        apply_at(
            home,
            Apps {
                claude: false,
                cursor: false,
            },
        )
        .unwrap();
        assert!(!connected_at(home));
        assert_eq!(read(settings_path(home)), json!({"model": "opus"}));
        // Saved switches: a missing one is on, as before there were switches.
        assert_eq!(Apps::read(&Value::Null), Apps::default());
        assert_eq!(
            Apps::read(&json!({"cursor": false})),
            Apps {
                claude: true,
                cursor: false
            }
        );
    }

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
        connect_at(home).unwrap();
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
        assert_eq!(
            first["hooks"]["PermissionRequest"][0]["hooks"][0]["timeout"],
            600
        );
        assert_eq!(first["hooks"]["SessionStart"][0]["hooks"][0]["timeout"], 10);
        assert!(home
            .join(".claude")
            .join("settings.json.blobi.bak")
            .exists());
        connect_at(home).unwrap();
        assert_eq!(read(settings_path(home)), first);
    }

    #[test]
    fn disconnect_removes_only_ours_and_drops_empty_hooks() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        connect_at(home).unwrap();
        assert!(connected_at(home));
        disconnect_at(home).unwrap();
        assert!(!connected_at(home));
        assert!(read(settings_path(home)).get("hooks").is_none());

        fs::write(
            settings_path(home),
            r#"{"hooks":{"Stop":[{"hooks":[{"command":"echo mine"}]}]}}"#,
        )
        .unwrap();
        connect_at(home).unwrap();
        disconnect_at(home).unwrap();
        let v = read(settings_path(home));
        assert_eq!(v["hooks"]["Stop"][0]["hooks"][0]["command"], "echo mine");
        assert!(v["hooks"].get("PreToolUse").is_none());
    }

    #[test]
    fn cursor_hooks_only_where_cursor_is_installed() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        connect_at(home).unwrap();
        assert!(!cursor_file(home).exists());
        fs::create_dir_all(home.join(".cursor")).unwrap();
        connect_at(home).unwrap();
        connect_at(home).unwrap();
        let c = read(cursor_file(home));
        assert_eq!(c["version"], 1);
        assert_eq!(c["hooks"]["stop"].as_array().unwrap().len(), 1);
        assert_eq!(c["hooks"]["stop"][0]["command"], cursor_command());
        disconnect_at(home).unwrap();
        assert_eq!(read(cursor_file(home))["hooks"], json!({}));
    }

    #[test]
    fn a_file_we_cannot_read_is_left_exactly_as_it_is() {
        let comment = "{\n  // my own note\n  \"model\": \"opus\"\n}";
        for bad in [
            comment,
            "{\"model\": \"op",
            "[1, 2]",
            r#"{"hooks": ["mine"]}"#,
            r#"{"hooks": {"Stop": {"a": 1}}}"#,
        ] {
            let dir = tempfile::tempdir().unwrap();
            let home = dir.path();
            fs::create_dir_all(home.join(".claude")).unwrap();
            fs::create_dir_all(home.join(".cursor")).unwrap();
            fs::write(settings_path(home), bad).unwrap();
            fs::write(cursor_file(home), "{ nope").unwrap();
            assert!(connect_at(home).is_err(), "{bad}");
            let _ = disconnect_at(home);
            assert_eq!(fs::read_to_string(settings_path(home)).unwrap(), bad);
            assert_eq!(fs::read_to_string(cursor_file(home)).unwrap(), "{ nope");
            // Nothing else was put beside them either.
            assert_eq!(fs::read_dir(home.join(".claude")).unwrap().count(), 1);
            assert!(!connected_at(home));
        }
    }

    #[test]
    fn one_broken_file_does_not_keep_the_other_from_being_set_up() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        fs::create_dir_all(home.join(".cursor")).unwrap();
        fs::write(cursor_file(home), "{ nope").unwrap();
        let e = connect_at(home).unwrap_err();
        assert!(e.contains("hooks.json"), "{e}");
        assert!(connected_at(home));
    }

    #[test]
    fn a_file_that_needs_no_change_is_not_written() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        connect_at(home).unwrap();
        // The user's own layout and line endings.
        let theirs = fs::read_to_string(settings_path(home))
            .unwrap()
            .replace('\n', "\r\n");
        fs::write(settings_path(home), &theirs).unwrap();
        connect_at(home).unwrap();
        assert_eq!(fs::read_to_string(settings_path(home)).unwrap(), theirs);

        // Disconnecting where nothing of ours is present changes nothing either.
        let mine = r#"{"hooks":{"Stop":[{"hooks":[]}],"Other":"kept"}}"#;
        fs::write(settings_path(home), mine).unwrap();
        disconnect_at(home).unwrap();
        assert_eq!(fs::read_to_string(settings_path(home)).unwrap(), mine);
        let left: Vec<String> = fs::read_dir(home.join(".claude"))
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(!left.iter().any(|n| n.ends_with(".tmp")), "{left:?}");
    }

    #[test]
    fn an_empty_file_and_a_byte_order_mark_are_fine() {
        for start in ["", "\u{feff}{\"model\":\"opus\"}"] {
            let dir = tempfile::tempdir().unwrap();
            fs::create_dir_all(dir.path().join(".claude")).unwrap();
            fs::write(settings_path(dir.path()), start).unwrap();
            connect_at(dir.path()).unwrap();
            assert!(connected_at(dir.path()));
        }
    }
}
