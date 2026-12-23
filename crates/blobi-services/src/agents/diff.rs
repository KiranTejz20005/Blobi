//! Port of `shared/diffEngine.ts`: file diffs from Claude Code / Cursor / Antigravity tool payloads.
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const DIFF_MAX_BYTES: usize = 200 * 1024;
pub const DIFF_MAX_LINES: usize = 4000;
const DIFF_MAX_CELLS: usize = 1_000_000;
const CONTEXT: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiffKind {
    Context,
    Added,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    pub kind: DiffKind,
    pub text: String,
    /// 1-based original line number, or -1 for additions.
    pub orig_line: i64,
    /// 1-based new line number, or -1 for deletions.
    pub new_line: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffHunk {
    pub orig_start: i64,
    pub new_start: i64,
    pub lines: Vec<DiffLine>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileDiff {
    pub id: String,
    pub session_id: String,
    pub path: String,
    pub file_name: String,
    pub added: usize,
    pub removed: usize,
    pub hunks: Vec<DiffHunk>,
    pub too_large: bool,
    pub is_new_file: bool,
    pub timestamp: i64,
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn diff_id() -> String {
    let r = uuid::Uuid::new_v4().simple().to_string();
    format!("diff-{}-{}", now_ms(), &r[..4])
}

pub fn file_name(path: &str) -> String {
    let cleaned = path.trim_end_matches(['\\', '/']);
    match cleaned.rfind(['\\', '/']) {
        Some(i) => cleaned[i + 1..].to_string(),
        None => cleaned.to_string(),
    }
}

fn split_lines(text: &str) -> Vec<String> {
    let t = text.replace("\r\n", "\n");
    let mut parts: Vec<String> = t.split('\n').map(String::from).collect();
    if parts.last().map(|s| s.is_empty()).unwrap_or(false) {
        parts.pop();
    }
    parts
}

fn base(path: &str, session_id: &str) -> FileDiff {
    FileDiff {
        id: diff_id(),
        session_id: session_id.to_string(),
        path: path.to_string(),
        file_name: file_name(path),
        added: 0,
        removed: 0,
        hunks: vec![],
        too_large: false,
        is_new_file: false,
        timestamp: now_ms(),
    }
}

fn count_fallback(old: &str, new: &str, path: &str, session_id: &str) -> FileDiff {
    let old_lines: Vec<&str> = old.split('\n').collect();
    let new_lines: Vec<&str> = new.split('\n').collect();
    let old_set: std::collections::HashSet<&str> = old_lines.iter().copied().collect();
    let new_set: std::collections::HashSet<&str> = new_lines.iter().copied().collect();
    let added = new_lines
        .iter()
        .filter(|l| !l.is_empty() && !old_set.contains(*l))
        .count();
    let removed = old_lines
        .iter()
        .filter(|l| !l.is_empty() && !new_set.contains(*l))
        .count();
    FileDiff {
        added,
        removed,
        too_large: true,
        ..base(path, session_id)
    }
}

fn build_diff_lines(old: &[String], new: &[String]) -> Vec<DiffLine> {
    let m = old.len();
    let n = new.len();
    let w = n + 1;
    let mut dp = vec![0u16; (m + 1) * w];
    for i in 1..=m {
        for j in 1..=n {
            dp[i * w + j] = if old[i - 1] == new[j - 1] {
                dp[(i - 1) * w + j - 1] + 1
            } else {
                dp[(i - 1) * w + j].max(dp[i * w + j - 1])
            };
        }
    }
    let mut matches: Vec<(usize, usize)> = vec![];
    let (mut i, mut j) = (m, n);
    while i > 0 && j > 0 {
        if old[i - 1] == new[j - 1] {
            matches.push((i - 1, j - 1));
            i -= 1;
            j -= 1;
        } else if dp[(i - 1) * w + j] >= dp[i * w + j - 1] {
            i -= 1;
        } else {
            j -= 1;
        }
    }
    matches.reverse();

    let removed = |k: usize| DiffLine {
        kind: DiffKind::Removed,
        text: old[k].clone(),
        orig_line: k as i64 + 1,
        new_line: -1,
    };
    let added = |k: usize| DiffLine {
        kind: DiffKind::Added,
        text: new[k].clone(),
        orig_line: -1,
        new_line: k as i64 + 1,
    };
    let mut result = vec![];
    let mut prev_old: i64 = -1;
    let mut prev_new: i64 = -1;
    for (oi, ni) in matches {
        for k in (prev_old + 1) as usize..oi {
            result.push(removed(k));
        }
        for k in (prev_new + 1) as usize..ni {
            result.push(added(k));
        }
        result.push(DiffLine {
            kind: DiffKind::Context,
            text: old[oi].clone(),
            orig_line: oi as i64 + 1,
            new_line: ni as i64 + 1,
        });
        prev_old = oi as i64;
        prev_new = ni as i64;
    }
    for k in (prev_old + 1) as usize..m {
        result.push(removed(k));
    }
    for k in (prev_new + 1) as usize..n {
        result.push(added(k));
    }
    result
}

fn build_hunks(lines: &[DiffLine], context: usize) -> Vec<DiffHunk> {
    let mut merged: Vec<(usize, usize)> = vec![];
    for (idx, line) in lines.iter().enumerate() {
        if line.kind == DiffKind::Context {
            continue;
        }
        let start = idx.saturating_sub(context);
        let end = (idx + context).min(lines.len() - 1);
        match merged.last_mut() {
            Some(last) if start <= last.1 + 1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
        .into_iter()
        .map(|(start, end)| {
            let hl = lines[start..=end].to_vec();
            DiffHunk {
                orig_start: hl
                    .iter()
                    .find(|l| l.orig_line > 0)
                    .map(|l| l.orig_line)
                    .unwrap_or(1),
                new_start: hl
                    .iter()
                    .find(|l| l.new_line > 0)
                    .map(|l| l.new_line)
                    .unwrap_or(1),
                lines: hl,
            }
        })
        .collect()
}

pub fn from_edit(old: &str, new: &str, path: &str, session_id: &str) -> FileDiff {
    if old.len() + new.len() > DIFF_MAX_BYTES {
        return count_fallback(old, new, path, session_id);
    }
    let old_lines = split_lines(old);
    let new_lines = split_lines(new);
    if old_lines.len() + new_lines.len() > DIFF_MAX_LINES
        || old_lines.len() * new_lines.len() > DIFF_MAX_CELLS
    {
        return count_fallback(old, new, path, session_id);
    }
    let flat = build_diff_lines(&old_lines, &new_lines);
    let added = flat.iter().filter(|l| l.kind == DiffKind::Added).count();
    let removed = flat.iter().filter(|l| l.kind == DiffKind::Removed).count();
    FileDiff {
        added,
        removed,
        hunks: build_hunks(&flat, CONTEXT),
        ..base(path, session_id)
    }
}

pub fn from_new(content: &str, path: &str, session_id: &str) -> FileDiff {
    if content.len() > DIFF_MAX_BYTES {
        let line_count = content.split('\n').count();
        return FileDiff {
            added: line_count,
            too_large: true,
            is_new_file: true,
            ..base(path, session_id)
        };
    }
    let lines = split_lines(content);
    if lines.len() > DIFF_MAX_LINES {
        return FileDiff {
            added: lines.len(),
            too_large: true,
            is_new_file: true,
            ..base(path, session_id)
        };
    }
    let diff_lines: Vec<DiffLine> = lines
        .into_iter()
        .enumerate()
        .map(|(i, text)| DiffLine {
            kind: DiffKind::Added,
            text,
            orig_line: -1,
            new_line: i as i64 + 1,
        })
        .collect();
    let n = diff_lines.len();
    FileDiff {
        added: n,
        hunks: if n > 0 {
            vec![DiffHunk {
                orig_start: 0,
                new_start: 1,
                lines: diff_lines,
            }]
        } else {
            vec![]
        },
        is_new_file: true,
        ..base(path, session_id)
    }
}

fn s<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

/// Universal parser that extracts a FileDiff from Claude Code, Cursor, or Antigravity tool payloads.
pub fn build_file_diff(tool: &str, input: Option<&Value>, session_id: &str) -> Option<FileDiff> {
    let input = input.filter(|v| v.is_object())?;
    let path = s(input, "file_path")
        .or_else(|| s(input, "path"))
        .or_else(|| s(input, "Path"))
        .or_else(|| s(input, "filepath"));
    let nonzero = |d: FileDiff| {
        if d.added > 0 || d.removed > 0 {
            Some(d)
        } else {
            None
        }
    };

    match tool {
        "Edit" => {
            let (old, new, path) = (s(input, "old_string")?, s(input, "new_string")?, path?);
            if old.is_empty() && new.is_empty() {
                return None;
            }
            nonzero(from_edit(old, new, path, session_id))
        }
        "MultiEdit" => {
            let edits = input.get("edits").and_then(Value::as_array)?;
            let path = path?;
            if edits.is_empty() {
                return None;
            }
            let (mut added, mut removed, mut too_large) = (0, 0, false);
            let mut hunks = vec![];
            for e in edits {
                if !e.is_object() {
                    continue;
                }
                let (Some(old), Some(new)) = (s(e, "old_string"), s(e, "new_string")) else {
                    continue;
                };
                let d = from_edit(old, new, path, session_id);
                added += d.added;
                removed += d.removed;
                hunks.extend(d.hunks);
                too_large |= d.too_large;
            }
            if added == 0 && removed == 0 {
                return None;
            }
            Some(FileDiff {
                added,
                removed,
                hunks,
                too_large,
                ..base(path, session_id)
            })
        }
        "Write" | "write_file" => {
            let content = s(input, "content").or_else(|| s(input, "Content"))?;
            let path = path?;
            if content.is_empty() {
                return None;
            }
            nonzero(from_new(content, path, session_id))
        }
        "edit_file" => {
            let (target, replacement, path) =
                (s(input, "Target")?, s(input, "Replacement")?, path?);
            nonzero(from_edit(target, replacement, path, session_id))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn edit_counts_and_hunks() {
        let d = build_file_diff(
            "Edit",
            Some(&json!({"file_path":"C:\\a\\b.ts","old_string":"a\nb\nc","new_string":"a\nX\nc"})),
            "s",
        )
        .unwrap();
        assert_eq!((d.added, d.removed), (1, 1));
        assert_eq!(d.file_name, "b.ts");
        assert_eq!(d.hunks.len(), 1);
        assert_eq!(d.hunks[0].lines.len(), 4);
    }

    #[test]
    fn write_is_new_file_and_noop_edits_are_none() {
        let d = build_file_diff(
            "Write",
            Some(&json!({"file_path":"/x/y.rs","content":"one\ntwo\n"})),
            "s",
        )
        .unwrap();
        assert!(d.is_new_file);
        assert_eq!(d.added, 2);
        assert!(build_file_diff(
            "Edit",
            Some(&json!({"file_path":"x","old_string":"","new_string":""})),
            "s"
        )
        .is_none());
        assert!(build_file_diff("Bash", Some(&json!({"command":"ls"})), "s").is_none());
    }

    #[test]
    fn serialises_camel_case() {
        let d =
            build_file_diff("Write", Some(&json!({"path":"p.txt","content":"x"})), "s").unwrap();
        let v = serde_json::to_value(&d).unwrap();
        assert!(
            v.get("isNewFile").is_some()
                && v.get("tooLarge").is_some()
                && v["hunks"][0]["lines"][0]["kind"] == "added"
        );
    }
}
