//! Esc in Claude Code sends no hook: the session would look busy until it went quiet for ten
//! minutes. Claude writes "[Request interrupted by user…]" into the session's transcript instead,
//! so a working session that has been silent for a few seconds has the end of its transcript
//! read (an idea from CatNotch's session monitor).
use serde_json::Value;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// How much of the transcript's end is read.
const TAIL: u64 = 64 * 1024;

/// The whole lines in the last `TAIL` bytes of the file. A first line cut in half is dropped.
pub fn tail(path: &Path) -> Vec<String> {
    let Ok(mut f) = std::fs::File::open(path) else {
        return vec![];
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(TAIL);
    if f.seek(SeekFrom::Start(start)).is_err() {
        return vec![];
    }
    let mut bytes = Vec::new();
    if f.read_to_end(&mut bytes).is_err() {
        return vec![];
    }
    let text = String::from_utf8_lossy(&bytes);
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    if start > 0 && !lines.is_empty() {
        lines.remove(0);
    }
    lines.retain(|l| !l.trim().is_empty());
    lines
}

/// The text blocks of an entry's message, a plain string counting as one.
fn texts(row: &Value) -> Vec<&str> {
    match row.get("message").and_then(|m| m.get("content")) {
        Some(Value::String(s)) => vec![s.as_str()],
        Some(Value::Array(a)) => a
            .iter()
            .filter(|c| c.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|c| c.get("text").and_then(Value::as_str))
            .collect(),
        _ => vec![],
    }
}

/// Whether the latest turn ended with the user pressing Esc: the last user or assistant entry of
/// the main conversation is the interrupt marker. Other entries (snapshots, costs, subagents'
/// own lines) come after it and do not count.
pub fn interrupted(lines: &[String]) -> bool {
    for line in lines.iter().rev() {
        let Ok(row) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if row.get("isSidechain").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        match row.get("type").and_then(Value::as_str) {
            // A newer prompt, or a tool's result (a user entry with no text), means the turn went on.
            Some("user") => {
                return texts(&row)
                    .iter()
                    .any(|t| t.trim_start().starts_with("[Request interrupted by user"))
            }
            Some("assistant") => return false,
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn lines(v: &[Value]) -> Vec<String> {
        v.iter().map(Value::to_string).collect()
    }

    #[test]
    fn esc_is_seen_in_the_transcript() {
        let user = |c: Value| json!({"type": "user", "message": {"role": "user", "content": c}});
        let said = json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Working on it"}]}});
        let esc = user(json!([{"type": "text", "text": "[Request interrupted by user]"}]));
        let esc_tool = user(json!("[Request interrupted by user for tool use]"));
        let cost = json!({"type": "system", "subtype": "cost"});
        assert!(interrupted(&lines(&[
            said.clone(),
            esc.clone(),
            cost.clone()
        ])));
        assert!(interrupted(&lines(&[said.clone(), esc_tool])));
        // A newer prompt or reply after it: that turn is going on.
        assert!(!interrupted(&lines(&[
            esc.clone(),
            user(json!("next please"))
        ])));
        assert!(!interrupted(&lines(&[esc.clone(), said.clone()])));
        // A subagent's own lines are not the conversation.
        let side = json!({"type": "assistant", "isSidechain": true, "message": {"content": "sub"}});
        assert!(interrupted(&lines(&[esc.clone(), side])));
        let tool_result = user(json!([{"type": "tool_result", "content": "ok"}]));
        assert!(!interrupted(&lines(&[esc, tool_result])));
        assert!(!interrupted(&[]));
        assert!(!interrupted(&["not json".into()]));
    }

    #[test]
    fn only_whole_lines_of_the_end_are_read() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("t.jsonl");
        let mut text = String::new();
        for i in 0..5000 {
            text.push_str(&format!("{{\"type\":\"system\",\"n\":{i}}}\n"));
        }
        std::fs::write(&file, &text).unwrap();
        let got = tail(&file);
        assert!(got.len() < 5000 && got.last().unwrap().contains("4999"));
        assert!(got.iter().all(|l| serde_json::from_str::<Value>(l).is_ok()));
        assert!(tail(&dir.path().join("missing")).is_empty());
    }
}
