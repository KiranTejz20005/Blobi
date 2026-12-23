//! Port of `main/ipc/agentFiles.ts`. Sessions of coding tools with no usable hook (Codex,
//! Antigravity), found by the files they write while they work. Read-only.
use super::diff::{build_file_diff, now_ms, FileDiff};
use super::{basename, clip, home_dir, ChatMessage};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use regex::Regex;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Notify;

#[derive(Clone, Debug)]
pub struct FileAgent {
    pub id: String,
    /// "codex" or "antigravity".
    pub source: &'static str,
    pub name: String,
    pub cwd: String,
    pub title: String,
    /// When its file last changed (ms).
    pub mtime: i64,
}

/// A session quiet for longer than this is over, not running.
const RECENT_MS: i64 = 90 * 1000;

fn mtime_of(file: &Path) -> i64 {
    fs::metadata(file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Directory entries, sorted descending.
fn list(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = match fs::read_dir(dir) {
        Ok(rd) => rd
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect(),
        Err(_) => return vec![],
    };
    v.sort();
    v.reverse();
    v
}

fn head(file: &Path, bytes: usize) -> String {
    let Ok(f) = fs::File::open(file) else {
        return String::new();
    };
    let mut buf = Vec::new();
    let _ = f.take(bytes as u64).read_to_end(&mut buf);
    String::from_utf8_lossy(&buf).into_owned()
}

/// What was read from the head of a session file. Only recent sessions are looked up, so a full
/// cache is simply started again.
type Metas = Mutex<HashMap<String, (String, String)>>;

fn remember(cache: &Metas, key: String, meta: (String, String)) {
    let mut c = cache.lock();
    if c.len() >= 200 {
        c.clear();
    }
    c.insert(key, meta);
}

static CODEX_META: Lazy<Mutex<HashMap<String, (String, String)>>> = Lazy::new(Default::default);

/// cwd and first prompt from the head of a Codex rollout file (JSON lines).
pub(crate) fn parse_codex_meta(text: &str, known_cwd: String) -> (String, String) {
    let mut cwd = known_cwd;
    let mut title = String::new();
    for line in text.split('\n') {
        if !line.starts_with('{') {
            continue;
        }
        let Ok(row) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let p = row.get("payload").cloned().unwrap_or(Value::Null);
        let ty = p.get("type").and_then(Value::as_str);
        if cwd.is_empty() {
            if let Some(c) = p.get("cwd").and_then(Value::as_str) {
                cwd = c.to_string();
            }
        }
        if title.is_empty() && ty == Some("user_message") {
            if let Some(m) = p.get("message").and_then(Value::as_str) {
                title = clip(m, 60);
            }
        }
        if title.is_empty()
            && ty == Some("message")
            && p.get("role").and_then(Value::as_str) == Some("user")
        {
            if let Some(arr) = p.get("content").and_then(Value::as_array) {
                let t = arr
                    .iter()
                    .map(|c| c.get("text").and_then(Value::as_str).unwrap_or(""))
                    .find(|t| !t.is_empty() && !t.starts_with('<'));
                if let Some(t) = t {
                    title = clip(t, 60);
                }
            }
        }
    }
    (cwd, title)
}

fn read_codex_meta(file: &Path) -> (String, String) {
    let key = file.to_string_lossy().into_owned();
    let known = CODEX_META.lock().get(&key).cloned();
    if let Some(k) = &known {
        if !k.1.is_empty() {
            return k.clone();
        }
    }
    let meta = parse_codex_meta(&head(file, 16384), known.map(|k| k.0).unwrap_or_default());
    remember(&CODEX_META, key, meta.clone());
    meta
}

fn codex_sessions(root: &Path) -> Vec<FileAgent> {
    let mut found = vec![];
    let mut days = 0;
    // sessions/YYYY/MM/DD/rollout-*.jsonl: only the newest couple of days can hold a live one.
    for y in list(root) {
        for m in list(&root.join(&y)) {
            for d in list(&root.join(&y).join(&m)) {
                if days >= 2 {
                    return found;
                }
                days += 1;
                let dir = root.join(&y).join(&m).join(&d);
                for f in list(&dir) {
                    if !f.ends_with(".jsonl") {
                        continue;
                    }
                    let file = dir.join(&f);
                    let mtime = mtime_of(&file);
                    if now_ms() - mtime > RECENT_MS {
                        continue;
                    }
                    let (cwd, title) = read_codex_meta(&file);
                    let name = basename(&cwd);
                    found.push(FileAgent {
                        id: format!("codex:{f}"),
                        source: "codex",
                        name: if name.is_empty() {
                            "Codex".into()
                        } else {
                            name
                        },
                        cwd,
                        title,
                        mtime,
                    });
                }
            }
        }
    }
    found
}

static AG_TITLES: Lazy<Mutex<HashMap<String, (String, String)>>> = Lazy::new(Default::default);
static USER_REQUEST: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?s)<USER_REQUEST>\s*(.*?)\s*</USER_REQUEST>").unwrap());
static ACTIVE_DOC: Lazy<Regex> = Lazy::new(|| Regex::new(r"Active Document: (.+?) \(").unwrap());
static TRUNCATED: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)<truncated\s+\d+\s+bytes>").unwrap());

/// The first request and the active file's folder, from the head of an Antigravity transcript.
pub(crate) fn parse_ag_meta(text: &str) -> (String, String) {
    let (mut title, mut cwd) = (String::new(), String::new());
    for line in text.split('\n') {
        if !line.starts_with('{') {
            continue;
        }
        let Ok(row) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let Some(content) = row.get("content").and_then(Value::as_str) else {
            continue;
        };
        if row.get("type").and_then(Value::as_str) != Some("USER_INPUT") {
            continue;
        }
        if let Some(c) = USER_REQUEST.captures(content) {
            title = clip(&c[1], 60);
        }
        if let Some(c) = ACTIVE_DOC.captures(content) {
            // The nearest folder holding the file; its parent folder is usually the project.
            let doc = &c[1];
            cwd = match doc.rfind(['\\', '/']) {
                Some(i) => doc[..i].to_string(),
                None => doc.to_string(),
            };
        }
        break;
    }
    (title, cwd)
}

fn read_ag_meta(file: &Path) -> (String, String) {
    let key = file.to_string_lossy().into_owned();
    let known = AG_TITLES.lock().get(&key).cloned();
    if let Some(k) = known {
        if !k.0.is_empty() {
            return k;
        }
    }
    let meta = parse_ag_meta(&head(file, 32768));
    remember(&AG_TITLES, key, meta.clone());
    meta
}

/// brain/<conversation>/.system_generated/logs/transcript.jsonl is written as the agent works.
fn antigravity_sessions(gemini: &Path) -> Vec<FileAgent> {
    let mut found = vec![];
    for product in ["antigravity-ide", "antigravity"] {
        let brain = gemini.join(product).join("brain");
        for conversation in list(&brain) {
            let file = brain
                .join(&conversation)
                .join(".system_generated")
                .join("logs")
                .join("transcript.jsonl");
            let mtime = mtime_of(&file);
            if mtime == 0 || now_ms() - mtime > RECENT_MS {
                continue;
            }
            let (title, cwd) = read_ag_meta(&file);
            let name = basename(&cwd);
            found.push(FileAgent {
                id: format!("antigravity:{conversation}"),
                source: "antigravity",
                name: if name.is_empty() {
                    "Antigravity".into()
                } else {
                    name
                },
                cwd: String::new(),
                title,
                mtime,
            });
        }
    }
    found
}

pub fn scan_file_agents() -> Vec<FileAgent> {
    let h = home_dir();
    let mut all = codex_sessions(&h.join(".codex").join("sessions"));
    all.extend(antigravity_sessions(&h.join(".gemini")));
    // Codex without a sessions folder (the desktop app): its log database changing is the only sign.
    if !all.iter().any(|a| a.source == "codex") {
        let mtime = [
            "sqlite/codex.db-wal",
            "sqlite/codex.db",
            "logs_2.sqlite-wal",
        ]
        .iter()
        .map(|f| mtime_of(&h.join(".codex").join(f)))
        .max()
        .unwrap_or(0);
        // A closed Codex writes nothing; an open one writes while it works.
        if now_ms() - mtime < 25_000 {
            all.push(FileAgent {
                id: "codex:app".into(),
                source: "codex",
                name: "Codex".into(),
                cwd: String::new(),
                title: String::new(),
                mtime,
            });
        }
    }
    all
}

/// Watches the folders [`scan_file_agents`] reads, so it only has to run when something changed.
pub(crate) struct Watch {
    /// Each folder, whether its subfolders count, and its watcher once it exists.
    folders: Vec<(PathBuf, RecursiveMode, Option<RecommendedWatcher>)>,
    changed: Arc<Notify>,
}

/// Whether a changed file is one that tells of a session.
fn is_session_file(p: &Path) -> bool {
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    name.ends_with(".jsonl") || name.starts_with("codex.db") || name == "logs_2.sqlite-wal"
}

impl Watch {
    pub(crate) fn new(home: PathBuf, changed: Arc<Notify>) -> Watch {
        use RecursiveMode::{NonRecursive, Recursive};
        let codex = home.join(".codex");
        let gemini = home.join(".gemini");
        let folders = [
            (codex.join("sessions"), Recursive),
            (codex.join("sqlite"), NonRecursive),
            (codex, NonRecursive),
            (gemini.join("antigravity-ide").join("brain"), Recursive),
            (gemini.join("antigravity").join("brain"), Recursive),
        ];
        Watch {
            folders: folders.into_iter().map(|(p, m)| (p, m, None)).collect(),
            changed,
        }
    }

    /// Starts watching folders that have appeared and lets go of those that went away. False when
    /// one that exists cannot be watched, and must be looked at the slow way.
    pub(crate) fn refresh(&mut self) -> bool {
        let mut all = true;
        for (folder, mode, watcher) in &mut self.folders {
            if !folder.is_dir() {
                *watcher = None;
            } else if watcher.is_none() {
                let changed = self.changed.clone();
                let made = notify::recommended_watcher(move |ev: notify::Result<notify::Event>| {
                    // An error means events were lost, so something changed.
                    if ev.map_or(true, |e| e.paths.iter().any(|p| is_session_file(p))) {
                        changed.notify_one();
                    }
                });
                *watcher = made
                    .ok()
                    .and_then(|mut w| w.watch(folder, *mode).is_ok().then_some(w));
                all &= watcher.is_some();
            }
        }
        all
    }
}

/// JS `new Date(x).getTime()` for the ISO strings these tools write; now when unparseable.
pub(crate) fn parse_time(v: Option<&Value>) -> i64 {
    v.and_then(Value::as_str)
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.timestamp_millis())
        .unwrap_or_else(now_ms)
}

fn rand_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..8].to_string()
}

fn step_id(row: &Value) -> String {
    match row.get("step_index") {
        Some(Value::Number(n)) => n.to_string(),
        _ => rand_id(),
    }
}

fn ag_log_file(gemini: &Path, product: &str, conversation_id: &str) -> Option<PathBuf> {
    let logs = gemini
        .join(product)
        .join("brain")
        .join(conversation_id)
        .join(".system_generated")
        .join("logs");
    let full = logs.join("transcript_full.jsonl");
    let file = if full.exists() {
        full
    } else {
        logs.join("transcript.jsonl")
    };
    file.exists().then_some(file)
}

fn read_lines(file: &Path) -> Option<Vec<String>> {
    let text = fs::read_to_string(file).ok()?;
    Some(
        text.split('\n')
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect(),
    )
}

pub(crate) fn ag_messages(lines: &[String]) -> Vec<ChatMessage> {
    let mut msgs = vec![];
    let start = lines.len().saturating_sub(80);
    for line in &lines[start..] {
        let Ok(row) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let time = parse_time(row.get("created_at"));
        let ty = row.get("type").and_then(Value::as_str);
        let content = row.get("content").and_then(Value::as_str);
        if ty == Some("USER_INPUT") && content.is_some() {
            let content = content.unwrap();
            let mut text = match USER_REQUEST.captures(content) {
                Some(c) => c[1].trim().to_string(),
                None => content.trim().to_string(),
            };
            text = TRUNCATED.replace_all(&text, "").trim().to_string();
            if !text.is_empty() {
                msgs.push(ChatMessage {
                    id: format!("ag-{}-u", step_id(&row)),
                    role: "user".into(),
                    text,
                    timestamp: time,
                });
            }
        } else if ty == Some("PLANNER_RESPONSE") {
            if let Some(c) = content.filter(|c| !c.is_empty()) {
                let text = TRUNCATED.replace_all(c, "").trim().to_string();
                if !text.is_empty() {
                    msgs.push(ChatMessage {
                        id: format!("ag-{}-a", step_id(&row)),
                        role: "assistant".into(),
                        text,
                        timestamp: time,
                    });
                }
            } else if let Some(calls) = row
                .get("tool_calls")
                .and_then(Value::as_array)
                .filter(|a| !a.is_empty())
            {
                let summary: Vec<String> = calls
                    .iter()
                    .filter_map(|tc| {
                        let a = tc.get("args");
                        let pick = |k: &str| {
                            a.and_then(|a| a.get(k))
                                .and_then(Value::as_str)
                                .filter(|s| !s.is_empty())
                        };
                        pick("toolSummary")
                            .or_else(|| pick("CommandLine"))
                            .or_else(|| {
                                tc.get("name")
                                    .and_then(Value::as_str)
                                    .filter(|s| !s.is_empty())
                            })
                            .map(String::from)
                    })
                    .collect();
                if !summary.is_empty() {
                    msgs.push(ChatMessage {
                        id: format!("ag-{}-t", step_id(&row)),
                        role: "tool".into(),
                        text: summary.join(" · "),
                        timestamp: time,
                    });
                }
            }
        }
    }
    msgs
}

pub(crate) fn codex_messages(lines: &[String]) -> Vec<ChatMessage> {
    let mut msgs = vec![];
    for (i, line) in lines.iter().enumerate() {
        let Ok(row) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let p = row.get("payload").cloned().unwrap_or(Value::Null);
        let time = parse_time(row.get("timestamp"));
        let ty = p.get("type").and_then(Value::as_str);
        let role = p.get("role").and_then(Value::as_str);
        let joined = |arr: &Vec<Value>| {
            arr.iter()
                .map(|c| c.get("text").and_then(Value::as_str).unwrap_or(""))
                .collect::<Vec<_>>()
                .join("\n")
        };
        if ty == Some("user_message")
            && p.get("message")
                .and_then(Value::as_str)
                .map(|m| !m.trim().is_empty())
                .unwrap_or(false)
        {
            let t = p["message"].as_str().unwrap().trim().to_string();
            msgs.push(ChatMessage {
                id: format!("cdx-{i}-u"),
                role: "user".into(),
                text: t,
                timestamp: time,
            });
        } else if ty == Some("message")
            && role == Some("user")
            && p.get("content").map(Value::is_array).unwrap_or(false)
        {
            let text = joined(p["content"].as_array().unwrap()).trim().to_string();
            if !text.is_empty() && !text.starts_with('<') {
                msgs.push(ChatMessage {
                    id: format!("cdx-{i}-u"),
                    role: "user".into(),
                    text,
                    timestamp: time,
                });
            }
        } else if ty == Some("assistant_message")
            || (ty == Some("message") && role == Some("assistant"))
        {
            let text = match (
                p.get("message").and_then(Value::as_str),
                p.get("content").and_then(Value::as_array),
            ) {
                (Some(m), _) => m.to_string(),
                (None, Some(arr)) => joined(arr),
                _ => String::new(),
            };
            if !text.trim().is_empty() {
                msgs.push(ChatMessage {
                    id: format!("cdx-{i}-a"),
                    role: "assistant".into(),
                    text: text.trim().to_string(),
                    timestamp: time,
                });
            }
        }
    }
    msgs
}

pub fn get_agent_transcript(session_id: &str) -> Vec<ChatMessage> {
    get_agent_transcript_in(&home_dir(), session_id)
}

pub(crate) fn get_agent_transcript_in(home: &Path, session_id: &str) -> Vec<ChatMessage> {
    if let Some(conversation_id) = session_id.strip_prefix("antigravity:") {
        for product in ["antigravity-ide", "antigravity"] {
            let Some(file) = ag_log_file(&home.join(".gemini"), product, conversation_id) else {
                continue;
            };
            if let Some(lines) = read_lines(&file) {
                let msgs = ag_messages(&lines);
                if !msgs.is_empty() {
                    return msgs;
                }
            }
        }
        return vec![];
    }
    if let Some(filename) = session_id.strip_prefix("codex:") {
        let root = home.join(".codex").join("sessions");
        for y in list(&root) {
            for m in list(&root.join(&y)) {
                for d in list(&root.join(&y).join(&m)) {
                    let file = root.join(&y).join(&m).join(&d).join(filename);
                    if !file.exists() {
                        continue;
                    }
                    if let Some(lines) = read_lines(&file) {
                        let msgs = codex_messages(&lines);
                        if !msgs.is_empty() {
                            return msgs;
                        }
                    }
                }
            }
        }
    }
    vec![]
}

pub fn get_agent_diffs(session_id: &str) -> Vec<FileDiff> {
    get_agent_diffs_in(&home_dir(), session_id)
}

pub(crate) fn get_agent_diffs_in(home: &Path, session_id: &str) -> Vec<FileDiff> {
    let Some(conversation_id) = session_id.strip_prefix("antigravity:") else {
        return vec![];
    };
    let mut diffs: Vec<FileDiff> = vec![];
    for product in ["antigravity-ide", "antigravity"] {
        let Some(file) = ag_log_file(&home.join(".gemini"), product, conversation_id) else {
            continue;
        };
        let Some(lines) = read_lines(&file) else {
            continue;
        };
        let start = lines.len().saturating_sub(120);
        for line in &lines[start..] {
            let Ok(row) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            if row.get("type").and_then(Value::as_str) != Some("PLANNER_RESPONSE") {
                continue;
            }
            let Some(calls) = row.get("tool_calls").and_then(Value::as_array) else {
                continue;
            };
            for tc in calls {
                let name = tc.get("name").and_then(Value::as_str).unwrap_or("");
                if matches!(name, "edit_file" | "write_file" | "Edit" | "Write") {
                    if let Some(d) = build_file_diff(name, tc.get("args"), session_id) {
                        diffs.insert(0, d);
                    }
                }
            }
        }
        if !diffs.is_empty() {
            diffs.truncate(40);
            return diffs;
        }
    }
    diffs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_meta_takes_cwd_and_first_prompt() {
        let text = "{\"payload\":{\"cwd\":\"C:\\\\proj\\\\app\"}}\nnoise\n{\"payload\":{\"type\":\"message\",\"role\":\"user\",\"content\":[{\"text\":\"<env>\"},{\"text\":\"fix   the\\nbug\"}]}}";
        let (cwd, title) = parse_codex_meta(text, String::new());
        assert_eq!(cwd, "C:\\proj\\app");
        assert_eq!(title, "fix the bug");
    }

    #[test]
    fn antigravity_meta_reads_request_and_folder() {
        let row = serde_json::json!({"type":"USER_INPUT","content":"x Active Document: C:\\p\\src\\a.ts (lang) <USER_REQUEST>\n  do it \n</USER_REQUEST>"});
        let (title, cwd) = parse_ag_meta(&row.to_string());
        assert_eq!(title, "do it");
        assert_eq!(cwd, "C:\\p\\src");
    }

    #[test]
    fn antigravity_transcript_and_diffs() {
        let lines: Vec<String> = [
            serde_json::json!({"type":"USER_INPUT","step_index":1,"content":"<USER_REQUEST>hello</USER_REQUEST>"}),
            serde_json::json!({"type":"PLANNER_RESPONSE","step_index":2,"tool_calls":[{"name":"edit_file","args":{"toolSummary":"edit a","Target":"a","Replacement":"b","path":"f.txt"}}]}),
            serde_json::json!({"type":"PLANNER_RESPONSE","step_index":3,"content":"done <truncated 12 bytes>"}),
        ]
        .iter()
        .map(|v| v.to_string())
        .collect();
        let m = ag_messages(&lines);
        assert_eq!(
            m.iter().map(|x| x.role.as_str()).collect::<Vec<_>>(),
            ["user", "tool", "assistant"]
        );
        assert_eq!(m[1].text, "edit a");
        assert_eq!(m[2].text, "done");
        assert_eq!(m[0].id, "ag-1-u");
    }

    #[test]
    fn codex_transcript_skips_system_prompts() {
        let lines: Vec<String> = [
            serde_json::json!({"payload":{"type":"user_message","message":" hi "}}),
            serde_json::json!({"payload":{"type":"message","role":"user","content":[{"text":"<sys>"}]}}),
            serde_json::json!({"payload":{"type":"message","role":"assistant","content":[{"text":"a"},{"text":"b"}]}}),
        ]
        .iter()
        .map(|v| v.to_string())
        .collect();
        let m = codex_messages(&lines);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].text, "hi");
        assert_eq!(m[1].text, "a\nb");
    }

    #[tokio::test]
    async fn a_new_session_file_wakes_the_watch() {
        let home = tempfile::tempdir().unwrap();
        let changed = Arc::new(Notify::new());
        let mut watch = Watch::new(home.path().to_path_buf(), changed.clone());
        // Nothing installed: nothing to watch, and nothing to poll for.
        assert!(watch.refresh());
        let day = home
            .path()
            .join(".codex")
            .join("sessions")
            .join("2026")
            .join("01")
            .join("02");
        fs::create_dir_all(&day).unwrap();
        assert!(watch.refresh());
        fs::write(day.join("rollout-1.jsonl"), "{}").unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(10), changed.notified())
            .await
            .expect("woken");
        assert!(!is_session_file(Path::new("config.toml")));
    }
}
