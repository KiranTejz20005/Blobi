//! Deciding what the notch says when an agent, or one of its subagents, finishes.
//!
//! The rules follow CatNotch's completion coordinator (MIT, Copyright (c) 2026 Chary,
//! https://github.com/thecharydev/catnotch), written again here for Blobi's sessions:
//!
//! - A session finishing its turn gets a banner of its own, in its tool's colour.
//! - Subagents finishing close together under one session are counted on one banner,
//!   "3 subagents finished", rather than one banner each.
//! - A subagent finishing late never replaces the banner of its session having finished.
//! - The same event arriving twice (a hook and a file scan, a retry) is told once.
use serde::Serialize;
use std::collections::HashMap;

/// Subagents finishing within this long of each other share a banner.
const COALESCE_MS: i64 = 3_000;
/// The same finish arriving again within this long is the same finish.
const DEDUP_MS: i64 = 2_000;
/// A session's own finish is told once per turn: a hook and its files (which notice later) can
/// both report it. A new turn makes it news again ([`Completions::turn_started`]).
const PARENT_DEDUP_MS: i64 = 60_000;
/// How long each banner stays, unless the pointer holds it.
pub const AGENT_MS: i64 = 3_200;
pub const SUBAGENT_MS: i64 = 2_400;

/// Which finishes get a banner (Settings > Home, "When agents finish").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Every session finishing; its subagents counted together on one banner.
    #[default]
    Smart,
    /// Every session, and each subagent on a banner of its own.
    All,
    /// Sessions only; subagents say nothing.
    MainOnly,
}
impl Mode {
    pub fn read(s: &str) -> Mode {
        match s {
            "all" => Mode::All,
            "main" => Mode::MainOnly,
            _ => Mode::Smart,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Mode::Smart => "smart",
            Mode::All => "all",
            Mode::MainOnly => "main",
        }
    }
}

/// Something that finished.
#[derive(Clone, Debug, Default)]
pub struct Finish {
    /// "claude" | "cursor" | "codex" | "antigravity".
    pub source: String,
    /// The session; for a subagent, the session that started it.
    pub session_id: String,
    /// The subagent, when the tool names it.
    pub agent_id: Option<String>,
    /// What the session or subagent was doing.
    pub task: Option<String>,
    /// The folder's name.
    pub project: Option<String>,
    pub subagent: bool,
}

/// What the notch shows (sent to the views as `agents:completed`).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Banner {
    /// The same id while a group of subagents grows, so the banner counts up in place.
    pub id: String,
    /// "agent" | "subagents".
    pub kind: &'static str,
    /// How many subagents; 1 for a session.
    pub count: u32,
    pub title: String,
    pub subtitle: Option<String>,
    pub source: String,
    pub session_id: String,
    pub dismiss_ms: i64,
}

struct Group {
    count: u32,
    last: i64,
}

#[derive(Default)]
pub struct Completions {
    groups: HashMap<String, Group>,
    /// When each session's own banner went up, so a late subagent does not cover it.
    parents: HashMap<String, i64>,
    seen: HashMap<String, i64>,
    seq: u64,
}

fn source_name(source: &str) -> &str {
    match source {
        "claude" => "Claude",
        "cursor" => "Cursor",
        "codex" => "Codex",
        "antigravity" => "Antigravity",
        _ => "Agent",
    }
}

fn clean(s: &Option<String>) -> &str {
    s.as_deref().map(str::trim).unwrap_or_default()
}

/// "task · project", or whichever there is.
fn subtitle(task: &Option<String>, project: &Option<String>) -> Option<String> {
    let (t, p) = (clean(task), clean(project));
    match (t.is_empty(), p.is_empty()) {
        (false, false) if !t.eq_ignore_ascii_case(p) => Some(format!("{t} · {p}")),
        (false, _) => Some(t.into()),
        (true, false) => Some(p.into()),
        _ => None,
    }
}

impl Completions {
    /// The banner to show for `f` at `now` (ms), or None when it is not news.
    pub fn handle(&mut self, f: &Finish, now: i64) -> Option<Banner> {
        self.handle_in(f, now, Mode::Smart)
    }

    /// The same, for the mode chosen in Settings.
    pub fn handle_in(&mut self, f: &Finish, now: i64, mode: Mode) -> Option<Banner> {
        if f.subagent && mode == Mode::MainOnly {
            return None;
        }
        if f.session_id.is_empty() {
            return None;
        }
        self.groups.retain(|_, g| now - g.last <= COALESCE_MS);
        self.seen.retain(|k, at| {
            now - *at
                < if k.ends_with(":main") {
                    PARENT_DEDUP_MS
                } else {
                    DEDUP_MS
                }
        });
        self.parents.retain(|_, at| now - *at < AGENT_MS);

        let root = format!("{}:{}", f.source, f.session_id);
        let role = if f.subagent {
            format!("sub:{}", f.agent_id.as_deref().unwrap_or(""))
        } else {
            "main".into()
        };
        let key = format!("{root}:{role}");
        if self.seen.contains_key(&key) && !(f.subagent && f.agent_id.is_none()) {
            return None;
        }
        self.seen.insert(key, now);

        if !f.subagent {
            // The session finishing ends any count of its subagents.
            self.groups.remove(&root);
            self.parents.insert(root.clone(), now);
            return Some(Banner {
                id: format!("agent:{root}"),
                kind: "agent",
                count: 1,
                title: format!("{} finished", source_name(&f.source)),
                subtitle: subtitle(&f.task, &f.project),
                source: f.source.clone(),
                session_id: f.session_id.clone(),
                dismiss_ms: AGENT_MS,
            });
        }
        if self.parents.contains_key(&root) {
            return None;
        }
        if mode == Mode::All {
            // Each its own banner, with its own id, so one does not replace the last.
            self.seq += 1;
            return Some(Banner {
                id: format!("subagent:{root}:{}", self.seq),
                kind: "subagents",
                count: 1,
                title: "Subagent finished".into(),
                subtitle: subtitle(&f.task, &f.project),
                source: f.source.clone(),
                session_id: f.session_id.clone(),
                dismiss_ms: SUBAGENT_MS,
            });
        }
        let g = self.groups.entry(root.clone()).or_insert(Group {
            count: 0,
            last: now,
        });
        g.count += 1;
        g.last = now;
        let count = g.count;
        Some(Banner {
            id: format!("subagents:{root}"),
            kind: "subagents",
            count,
            title: if count == 1 {
                "Subagent finished".into()
            } else {
                format!("{count} subagents finished")
            },
            // One names what it did; a group names the project, the one thing they share.
            subtitle: if count == 1 {
                subtitle(&f.task, &f.project)
            } else {
                subtitle(&None, &f.project).or_else(|| subtitle(&f.task, &None))
            },
            source: f.source.clone(),
            session_id: f.session_id.clone(),
            dismiss_ms: SUBAGENT_MS,
        })
    }

    /// A new turn: its finish is news again, however soon it comes.
    pub fn turn_started(&mut self, source: &str, session_id: &str) {
        let root = format!("{source}:{session_id}");
        self.seen.retain(|k, _| !k.starts_with(&format!("{root}:")));
        self.parents.remove(&root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn main(id: &str) -> Finish {
        Finish {
            source: "claude".into(),
            session_id: id.into(),
            project: Some("blobi".into()),
            task: Some("Fix the tray".into()),
            ..Default::default()
        }
    }
    fn sub(id: &str, agent: &str, task: &str) -> Finish {
        Finish {
            subagent: true,
            agent_id: Some(agent.into()),
            task: Some(task.into()),
            ..main(id)
        }
    }

    #[test]
    fn a_session_finishing_gets_its_own_banner() {
        let mut c = Completions::default();
        let b = c.handle(&main("s"), 0).unwrap();
        assert_eq!(
            (b.kind, b.count, b.title.as_str(), b.subtitle.as_deref()),
            ("agent", 1, "Claude finished", Some("Fix the tray · blobi"))
        );
        assert_eq!(b.dismiss_ms, AGENT_MS);
    }

    #[test]
    fn subagents_close_together_are_counted_on_one_banner() {
        let mut c = Completions::default();
        let one = c.handle(&sub("s", "a", "Search the code"), 0).unwrap();
        assert_eq!(
            (one.title.as_str(), one.subtitle.as_deref()),
            ("Subagent finished", Some("Search the code · blobi"))
        );
        let two = c.handle(&sub("s", "b", "Read the docs"), 1_000).unwrap();
        let three = c.handle(&sub("s", "c", "Run tests"), 2_500).unwrap();
        assert_eq!(
            (two.count, three.count, three.title.as_str()),
            (2, 3, "3 subagents finished")
        );
        assert_eq!(
            (one.id.clone(), three.subtitle.as_deref()),
            (three.id.clone(), Some("blobi"))
        );
        // After a pause, a new group starts.
        assert_eq!(c.handle(&sub("s", "d", "Lint"), 6_000).unwrap().count, 1);
    }

    #[test]
    fn a_late_subagent_does_not_cover_its_session_finishing() {
        let mut c = Completions::default();
        c.handle(&sub("s", "a", "x"), 0).unwrap();
        assert_eq!(c.handle(&main("s"), 500).unwrap().kind, "agent");
        assert!(c.handle(&sub("s", "b", "y"), 900).is_none());
        // Another session's subagent is its own news.
        assert!(c.handle(&sub("t", "b", "y"), 900).is_some());
        // Once the banner is gone, it may speak again.
        assert!(c.handle(&sub("s", "c", "z"), 500 + AGENT_MS + 1).is_some());
    }

    #[test]
    fn the_same_finish_twice_is_told_once() {
        let mut c = Completions::default();
        assert!(c.handle(&main("s"), 0).is_some());
        assert!(c.handle(&main("s"), 800).is_none());
        // Its files noticing the same finish later is still the same finish, until a new turn.
        assert!(c.handle(&main("s"), 25_000).is_none());
        assert!(c.handle(&sub("s2", "a", "x"), 0).is_some());
        assert!(c.handle(&sub("s2", "a", "x"), 100).is_none());
        // A subagent with no id of its own cannot be told from the next one, so each counts.
        let anon = Finish {
            agent_id: None,
            ..sub("s3", "", "x")
        };
        c.handle(&anon, 0).unwrap();
        assert_eq!(c.handle(&anon, 100).unwrap().count, 2);
    }

    #[test]
    fn a_new_turn_makes_its_finish_news_again() {
        let mut c = Completions::default();
        c.handle(&main("s"), 0).unwrap();
        c.turn_started("claude", "s");
        assert!(c.handle(&main("s"), 1_000).is_some());
        c.turn_started("claude", "s");
        assert!(c.handle(&sub("s", "a", "x"), 1_200).is_some());
    }

    #[test]
    fn the_mode_decides_what_subagents_say() {
        let mut c = Completions::default();
        assert!(c
            .handle_in(&sub("s", "a", "x"), 0, Mode::MainOnly)
            .is_none());
        assert_eq!(
            c.handle_in(&main("s"), 0, Mode::MainOnly).unwrap().kind,
            "agent"
        );
        let mut c = Completions::default();
        let a = c.handle_in(&sub("s", "a", "x"), 0, Mode::All).unwrap();
        let b = c.handle_in(&sub("s", "b", "y"), 100, Mode::All).unwrap();
        assert_ne!(a.id, b.id);
        assert_eq!((b.count, b.subtitle.as_deref()), (1, Some("y · blobi")));
        assert_eq!(
            [Mode::read("all"), Mode::read("main"), Mode::read("?")],
            [Mode::All, Mode::MainOnly, Mode::Smart]
        );
    }

    #[test]
    fn subtitles_say_what_there_is() {
        let s =
            |t: Option<&str>, p: Option<&str>| subtitle(&t.map(String::from), &p.map(String::from));
        assert_eq!(s(Some("A"), Some("b")), Some("A · b".into()));
        assert_eq!(s(Some("blobi"), Some("Blobi")), Some("blobi".into()));
        assert_eq!(s(None, Some(" p ")), Some("p".into()));
        assert_eq!(s(Some("  "), None), None);
    }
}
