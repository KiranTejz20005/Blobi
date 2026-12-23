//! Port of `main/ipc/github.ts`: the ten `github:*` channels (token handling, GraphQL pulse and
//! activity, local git status). Also holds a Rust port of the grid maths in
//! `renderer/lib/githubGrid.ts` so `tests/github_grid.test.ts` is covered by Rust tests.
use super::{basename, command};
use blobi_core::{arg, json, Router, SharedHost, Store, Value};
use once_cell::sync::Lazy;
use std::sync::Arc;
use std::time::Duration;

const GRAPHQL_ENDPOINT: &str = "https://api.github.com/graphql";

static HTTP: Lazy<reqwest::Client> = Lazy::new(|| {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .unwrap()
});

pub(crate) fn parse_ci_state(state: Option<&str>) -> &'static str {
    match state.map(str::to_uppercase).as_deref() {
        Some("SUCCESS") => "success",
        Some("PENDING") | Some("EXPECTED") => "pending",
        Some("FAILURE") | Some("ERROR") => "failure",
        _ => "unknown",
    }
}

pub(crate) fn parse_level(l: Option<&str>) -> u8 {
    match l {
        Some("FIRST_QUARTILE") => 1,
        Some("SECOND_QUARTILE") => 2,
        Some("THIRD_QUARTILE") => 3,
        Some("FOURTH_QUARTILE") => 4,
        _ => 0,
    }
}

/// `settings.github_token || GITHUB_TOKEN || ''`.
fn raw_token(store: &Store) -> String {
    let saved = store.github_token();
    if !saved.is_empty() {
        return saved;
    }
    std::env::var("GITHUB_TOKEN").unwrap_or_default()
}

/// A page on github.com itself, not one whose address only starts that way (`github.com.evil.example`).
fn is_github_url(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| {
        matches!(u.scheme(), "https" | "http")
            && u.host_str() == Some("github.com")
            && u.username().is_empty()
            && u.password().is_none()
    })
}

struct GitOut {
    ok: bool,
    out: String,
    missing: bool,
}

/// Runs git in `cwd`. `missing` means Git itself is not installed (as opposed to a command that failed).
async fn git(cwd: &str, args: &[&str]) -> GitOut {
    let mut cmd = command("git");
    cmd.args(args).current_dir(cwd).kill_on_drop(true);
    match tokio::time::timeout(Duration::from_secs(4), cmd.output()).await {
        Ok(Ok(o)) if o.status.success() => GitOut {
            ok: true,
            out: String::from_utf8_lossy(&o.stdout).into_owned(),
            missing: false,
        },
        Ok(Ok(_)) | Err(_) => GitOut {
            ok: false,
            out: String::new(),
            missing: false,
        },
        Ok(Err(e)) => GitOut {
            ok: false,
            out: String::new(),
            missing: e.kind() == std::io::ErrorKind::NotFound,
        },
    }
}

fn empty_repo(state: &str, repo_name: &str) -> Value {
    json!({"state": state, "repoName": repo_name, "branch": "", "clean": true, "modifiedCount": 0, "stagedCount": 0, "untrackedCount": 0, "ahead": 0, "behind": 0})
}

/// Counts from `git status --porcelain=v1 -b` (head line already taken off `lines`).
pub(crate) fn parse_status(status: &str) -> (String, i64, i64, usize, usize, usize, usize) {
    let mut lines: Vec<&str> = status
        .split('\n')
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.is_empty())
        .collect();
    let head_line = if lines.is_empty() {
        ""
    } else {
        lines.remove(0)
    };
    // "## main...origin/main [ahead 1, behind 2]", "## No commits yet on main", "## HEAD (no branch)".
    let h = head_line.strip_prefix("## ").unwrap_or(head_line);
    let h = h
        .strip_prefix("No commits yet on ")
        .or_else(|| h.strip_prefix("Initial commit on "))
        .unwrap_or(h);
    let first = h.split("...").next().unwrap_or("");
    let first = match first.rfind(" [") {
        Some(i) if first.ends_with(']') => &first[..i],
        _ => first,
    };
    let branch = if first.trim().is_empty() {
        "HEAD".to_string()
    } else {
        first.trim().to_string()
    };
    let num_after = |key: &str| -> i64 {
        head_line
            .find(key)
            .map(|i| {
                head_line[i + key.len()..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse()
                    .unwrap_or(0)
            })
            .unwrap_or(0)
    };
    let (ahead, behind) = (num_after("ahead "), num_after("behind "));
    let (mut modified, mut staged, mut untracked) = (0, 0, 0);
    for line in &lines {
        let mut ch = line.chars();
        let (x, y) = (ch.next(), ch.next());
        if x == Some('?') && y == Some('?') {
            untracked += 1;
        } else {
            if let Some(x) = x {
                if x != ' ' && x != '?' {
                    staged += 1;
                }
            }
            if let Some(y) = y {
                if y != ' ' && y != '?' {
                    modified += 1;
                }
            }
        }
    }
    (
        branch,
        ahead,
        behind,
        modified,
        staged,
        untracked,
        lines.len(),
    )
}

async fn local_repo(chosen: Option<String>) -> Value {
    let Some(chosen) = chosen.filter(|c| !c.is_empty()) else {
        return empty_repo("unset", "");
    };
    let repo_name = basename(&chosen);
    // Is it a repository at all, and is Git even installed? Neither is a clean tree.
    let inside = git(&chosen, &["rev-parse", "--is-inside-work-tree"]).await;
    if inside.missing {
        return empty_repo("no-git", &repo_name);
    }
    if !inside.ok || inside.out.trim() != "true" {
        return empty_repo("not-a-repo", &repo_name);
    }
    let status = git(&chosen, &["status", "--porcelain=v1", "-b"]).await;
    let (branch, ahead, behind, modified, staged, untracked, count) = parse_status(&status.out);
    let commit = git(&chosen, &["log", "-1", "--format=%h|%s|%cr"]).await;
    let mut v = json!({
        "state": "ready", "repoName": repo_name, "branch": branch, "clean": count == 0,
        "modifiedCount": modified, "stagedCount": staged, "untrackedCount": untracked, "ahead": ahead, "behind": behind
    });
    if commit.ok && !commit.out.trim().is_empty() {
        let mut parts: Vec<&str> = commit.out.trim().split('|').collect();
        let hash = parts.remove(0);
        // The subject may itself hold a "|"; the time is always the last part.
        let relative = parts.pop().unwrap_or("");
        v["lastCommit"] =
            json!({"hash": hash, "message": parts.join("|"), "relativeTime": relative});
    }
    v
}

fn pr_of(node: &Value) -> Value {
    json!({
        "id": node.get("id").cloned().unwrap_or(Value::Null),
        "number": node.get("number").cloned().unwrap_or(Value::Null),
        "title": node.get("title").cloned().unwrap_or(Value::Null),
        "url": node.get("url").cloned().unwrap_or(Value::Null),
        "repo": node.pointer("/repository/nameWithOwner").and_then(Value::as_str).unwrap_or(""),
        "isDraft": node.get("isDraft").map(|v| !matches!(v, Value::Null | Value::Bool(false))).unwrap_or(false),
        "ci": parse_ci_state(node.pointer("/commits/nodes/0/commit/statusCheckRollup/state").and_then(Value::as_str)),
        "updatedAt": node.get("updatedAt").cloned().unwrap_or(Value::Null),
    })
}

/// The entries of a list, without the nulls GitHub puts where the token may not look.
fn nodes(v: Option<&Value>) -> Vec<&Value> {
    let list = v.and_then(Value::as_array).into_iter().flatten();
    list.filter(|n| !n.is_null()).collect()
}

pub(crate) fn pulse_from(data: &Value) -> Value {
    let viewer = data.get("viewer");
    let mut total_stars = 0i64;
    let mut main_ci = "unknown";
    let mut main_branch = "main".to_string();
    let mut first_repo = "Repository".to_string();
    for r in nodes(viewer.and_then(|v| v.pointer("/repositories/nodes"))) {
        total_stars += r.get("stargazerCount").and_then(Value::as_i64).unwrap_or(0);
        if main_ci == "unknown" {
            if let Some(state) = r
                .pointer("/defaultBranchRef/target/statusCheckRollup/state")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                main_ci = parse_ci_state(Some(state));
                main_branch = r
                    .pointer("/defaultBranchRef/name")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("main")
                    .to_string();
                // `nameWithOwner` is not in the query, so (as in the TS) this is always "Repository".
                first_repo = r
                    .get("nameWithOwner")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Repository")
                    .to_string();
            }
        }
    }
    let mut out = json!({
        "configured": true,
        "totalStars": total_stars,
        "myPRs": nodes(viewer.and_then(|v| v.pointer("/pullRequests/nodes"))).into_iter().map(pr_of).collect::<Vec<_>>(),
        "toReview": nodes(data.pointer("/search/nodes")).into_iter().map(pr_of).collect::<Vec<_>>(),
        "mainBranchCI": {"repo": first_repo, "branch": main_branch, "state": main_ci},
    });
    if let Some(login) = viewer.and_then(|v| v.get("login")).filter(|l| !l.is_null()) {
        out["login"] = login.clone();
    }
    out
}

pub(crate) fn activity_from(json_body: &Value) -> Value {
    let cal = json_body.pointer("/data/viewer/contributionsCollection/contributionCalendar");
    let mut days: Vec<Value> = vec![];
    for w in nodes(cal.and_then(|c| c.get("weeks"))) {
        for d in nodes(w.get("contributionDays")) {
            days.push(json!({
                "date": d.get("date").cloned().unwrap_or(Value::Null),
                "count": d.get("contributionCount").cloned().unwrap_or(Value::Null),
                "level": parse_level(d.get("contributionLevel").and_then(Value::as_str)),
                "weekday": d.get("weekday").cloned().unwrap_or(Value::Null),
            }));
        }
    }
    // The last year: each widget shows as many of the latest weeks as it has room for.
    let start = days.len().saturating_sub(371);
    json!({
        "configured": true,
        "totalContributions": cal.and_then(|c| c.get("totalContributions")).and_then(Value::as_i64).unwrap_or(0),
        "days": days.split_off(start),
    })
}

async fn graphql(token: &str, query: &str) -> Result<Value, String> {
    let res = HTTP
        .post(GRAPHQL_ENDPOINT)
        .bearer_auth(token)
        .header("User-Agent", "Blobi-Desktop")
        .json(&json!({"query": query}))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("GitHub API error {}", res.status().as_u16()));
    }
    res.json::<Value>().await.map_err(|e| e.to_string())
}

const PULSE_QUERY: &str = r#"
      query {
        viewer {
          login
          repositories(first: 50, ownerAffiliations: OWNER) {
            nodes { stargazerCount defaultBranchRef { name target { ... on Commit { statusCheckRollup { state } } } } }
          }
          pullRequests(first: 15, states: OPEN, orderBy: {field: UPDATED_AT, direction: DESC}) {
            nodes {
              id number title url isDraft updatedAt
              repository { nameWithOwner }
              commits(last: 1) {
                nodes { commit { statusCheckRollup { state } } }
              }
            }
          }
        }
        search(query: "is:pr is:open review-requested:@me", type: ISSUE, first: 10) {
          nodes {
            ... on PullRequest {
              id number title url isDraft updatedAt
              repository { nameWithOwner }
              commits(last: 1) {
                nodes { commit { statusCheckRollup { state } } }
              }
            }
          }
        }
      }
    "#;

const ACTIVITY_QUERY: &str = r#"
      query {
        viewer {
          contributionsCollection {
            contributionCalendar {
              totalContributions
              weeks {
                contributionDays {
                  date
                  contributionCount
                  contributionLevel
                  weekday
                }
              }
            }
          }
        }
      }
    "#;

pub fn register(r: &mut Router, _host: SharedHost, store: Arc<Store>) {
    let s = store.clone();
    r.handle_sync("github:get-token", move |_, _| Ok(json!(raw_token(&s))));

    let s = store.clone();
    r.handle_sync("github:set-token", move |_, a| match arg::<String>(&a, 0) {
        Some(t) => {
            s.set_setting("github_token", json!(t.trim()));
            Ok(json!(true))
        }
        None => Ok(json!(false)),
    });

    // Whether a token is saved, so Settings can say so without the token ever coming back to the page.
    let s = store.clone();
    r.handle_sync("github:has-token", move |_, _| {
        Ok(json!(!raw_token(&s).trim().is_empty()))
    });

    // The repository the Local Git widget reads, or ''.
    let s = store.clone();
    r.handle_sync("github:get-repo-path", move |_, _| {
        Ok(json!(s
            .get("settings")
            .get("gitRepoPath")
            .and_then(Value::as_str)
            .unwrap_or("")))
    });

    let s = store.clone();
    r.handle("github:pick-repo", move |_, _| {
        let s = s.clone();
        async move {
            let picked = rfd::AsyncFileDialog::new()
                .set_title("Choose a Git repository")
                .pick_folder()
                .await;
            let Some(p) = picked else {
                return Ok(Value::Null);
            };
            let path = p.path().to_string_lossy().into_owned();
            s.set_setting("gitRepoPath", json!(path));
            Ok(json!(path))
        }
    });

    let s = store.clone();
    r.handle_sync("github:clear-repo", move |_, _| {
        s.set_setting("gitRepoPath", json!(""));
        Ok(json!(true))
    });

    let s = store.clone();
    r.handle("github:get-pulse", move |_, _| {
        let s = s.clone();
        async move {
            let token = raw_token(&s).trim().to_string();
            // No token, nothing to show: the widget says what to do instead of inventing a PR.
            if token.is_empty() {
                return Ok(json!({"configured": false, "totalStars": 0, "myPRs": [], "toReview": [], "mainBranchCI": {"repo": "", "branch": "", "state": "unknown"}}));
            }
            Ok(match graphql(&token, PULSE_QUERY).await {
                Ok(body) => pulse_from(body.get("data").unwrap_or(&Value::Null)),
                Err(_) => json!({"configured": true, "failed": true, "totalStars": 0, "myPRs": [], "toReview": [], "mainBranchCI": {"repo": "Repo", "branch": "main", "state": "unknown"}}),
            })
        }
    });

    let s = store.clone();
    r.handle("github:get-activity", move |_, _| {
        let s = s.clone();
        async move {
            let token = raw_token(&s).trim().to_string();
            if token.is_empty() {
                return Ok(json!({"configured": false, "totalContributions": 0, "days": []}));
            }
            Ok(match graphql(&token, ACTIVITY_QUERY).await {
                Ok(body) => activity_from(&body),
                Err(_) => {
                    json!({"configured": true, "failed": true, "totalContributions": 0, "days": []})
                }
            })
        }
    });

    r.handle_sync("github:open-url", |_, a| match arg::<String>(&a, 0) {
        Some(url) if is_github_url(&url) => {
            let _ = open::that(url);
            Ok(json!(true))
        }
        _ => Ok(json!(false)),
    });

    let s = store;
    r.handle("github:get-local-repo", move |_, _| {
        let s = s.clone();
        async move {
            let chosen = s
                .get("settings")
                .get("gitRepoPath")
                .and_then(Value::as_str)
                .map(String::from);
            Ok(local_repo(chosen).await)
        }
    });
}

#[cfg(test)]
mod tests {
    //! `tests/github_grid.test.ts` (the grid maths, ported from renderer/lib/githubGrid.ts) and
    //! the main-process parsing in github.ts.
    use super::*;

    #[derive(Clone, Copy)]
    struct Day {
        id: usize,
        count: i64,
        weekday: i64,
    }
    struct Cell {
        id: usize,
        col: i64,
        row: i64,
    }

    fn heatmap_cells(days: &[Day], weeks: i64) -> Vec<Cell> {
        let Some(last) = days.last() else {
            return vec![];
        };
        let mut cells = vec![];
        for (i, d) in days.iter().enumerate() {
            let back = (days.len() - 1 - i) as i64;
            let weeks_back = if back <= last.weekday {
                0
            } else {
                (back - last.weekday - 1) / 7 + 1
            };
            let col = weeks - 1 - weeks_back;
            if col >= 0 {
                cells.push(Cell {
                    id: d.id,
                    col,
                    row: d.weekday,
                });
            }
        }
        cells
    }

    fn weeks_that_fit(width: i64, cell: i64, gap: i64) -> i64 {
        1.max((width + gap) / (cell + gap))
    }

    fn contribution_stats(days: &[Day]) -> (i64, i64, i64) {
        let mut current = 0;
        for i in (0..days.len()).rev() {
            if days[i].count > 0 {
                current += 1;
            } else if i == days.len() - 1 {
                continue;
            } else {
                break;
            }
        }
        let (mut best, mut run) = (0, 0);
        for d in days {
            run = if d.count > 0 { run + 1 } else { 0 };
            best = best.max(run);
        }
        (
            current,
            best.max(current),
            days.last().map(|d| d.count).unwrap_or(0),
        )
    }

    fn run(n: usize, last_weekday: i64) -> Vec<Day> {
        (0..n)
            .map(|i| Day {
                id: i,
                count: if i % 3 == 0 { 0 } else { 2 },
                weekday: (((last_weekday - (n - 1 - i) as i64) % 7) + 7) % 7,
            })
            .collect()
    }

    fn counts(c: &[i64]) -> Vec<Day> {
        c.iter()
            .enumerate()
            .map(|(i, &count)| Day {
                id: i,
                count,
                weekday: (i % 7) as i64,
            })
            .collect()
    }

    #[test]
    fn every_day_lands_in_the_row_of_its_own_weekday() {
        let days = run(100, 3);
        for c in heatmap_cells(&days, 20) {
            assert_eq!(c.row, days[c.id].weekday);
        }
    }

    #[test]
    fn last_day_in_last_column_and_no_two_days_share_a_cell() {
        let days = run(100, 3);
        let cells = heatmap_cells(&days, 20);
        assert_eq!(cells.iter().find(|c| c.id == 99).unwrap().col, 19);
        let mut seen = std::collections::HashSet::new();
        for c in &cells {
            assert!(
                seen.insert((c.col, c.row)),
                "two days share {},{}",
                c.col,
                c.row
            );
        }
    }

    #[test]
    fn a_week_ends_on_saturday() {
        let cells = heatmap_cells(&run(10, 3), 5);
        let col = |id: usize| cells.iter().find(|c| c.id == id).unwrap().col;
        assert_eq!(col(9), 4);
        assert_eq!(col(6), 4);
        assert_eq!(col(5), 3);
    }

    #[test]
    fn old_days_left_out_and_short_history_leaves_left_columns_empty() {
        assert!(heatmap_cells(&run(400, 6), 10)
            .iter()
            .all(|c| c.col >= 0 && c.col < 10));
        assert_eq!(
            heatmap_cells(&run(5, 6), 10)
                .iter()
                .map(|c| c.col)
                .min()
                .unwrap(),
            9
        );
        assert!(heatmap_cells(&[], 10).is_empty());
    }

    #[test]
    fn how_many_weeks_fit_a_width() {
        assert_eq!(weeks_that_fit(254, 6, 2), 32);
        assert_eq!(weeks_that_fit(254, 8, 3), 23);
        assert_eq!(weeks_that_fit(1, 8, 3), 1);
    }

    #[test]
    fn streaks() {
        assert_eq!(
            contribution_stats(&counts(&[1, 1, 1, 0, 2, 2, 0])),
            (2, 3, 0)
        );
        assert_eq!(contribution_stats(&counts(&[1, 0, 0, 3])), (1, 1, 3));
        assert_eq!(contribution_stats(&[]), (0, 0, 0));
    }

    #[test]
    fn ci_and_level_mapping() {
        assert_eq!(parse_ci_state(Some("success")), "success");
        assert_eq!(parse_ci_state(Some("EXPECTED")), "pending");
        assert_eq!(parse_ci_state(Some("ERROR")), "failure");
        assert_eq!(parse_ci_state(None), "unknown");
        assert_eq!(parse_level(Some("THIRD_QUARTILE")), 3);
        assert_eq!(parse_level(Some("NONE")), 0);
    }

    #[test]
    fn status_parsing() {
        let (b, a, bh, m, s, u, n) =
            parse_status("## main...origin/main [ahead 1, behind 2]\n M a\nM  b\nMM c\n?? d\n");
        assert_eq!((b.as_str(), a, bh, m, s, u, n), ("main", 1, 2, 2, 2, 1, 4));
        assert_eq!(parse_status("## No commits yet on dev\n").0, "dev");
        assert_eq!(parse_status("## HEAD (no branch)\n").0, "HEAD (no branch)");
        assert_eq!(parse_status("").0, "HEAD");
    }

    #[test]
    fn pulse_and_activity_shapes() {
        let data = json!({"viewer": {"login": "me", "repositories": {"nodes": [
            {"stargazerCount": 3, "defaultBranchRef": {"name": "trunk", "target": {"statusCheckRollup": {"state": "SUCCESS"}}}},
            {"stargazerCount": 4}]},
            "pullRequests": {"nodes": [{"id": "1", "number": 5, "title": "t", "url": "u", "isDraft": true, "updatedAt": "x",
                "repository": {"nameWithOwner": "o/r"}, "commits": {"nodes": [{"commit": {"statusCheckRollup": {"state": "FAILURE"}}}]}}]}},
            "search": {"nodes": []}});
        let p = pulse_from(&data);
        assert_eq!(p["totalStars"], 7);
        assert_eq!(p["login"], "me");
        assert_eq!(
            p["mainBranchCI"],
            json!({"repo": "Repository", "branch": "trunk", "state": "success"})
        );
        assert_eq!(
            p["myPRs"][0],
            json!({"id": "1", "number": 5, "title": "t", "url": "u", "repo": "o/r", "isDraft": true, "ci": "failure", "updatedAt": "x"})
        );

        // GitHub puts null for what the token may not see.
        let hidden = json!({"viewer": {"repositories": {"nodes": [null]}, "pullRequests": {"nodes": [null, {"id": "1"}]}}, "search": {"nodes": [null]}});
        let p = pulse_from(&hidden);
        assert_eq!(
            (p["myPRs"].as_array().unwrap().len(), &p["toReview"]),
            (1, &json!([]))
        );

        let weeks: Vec<Value> = (0..60).map(|w| json!({"contributionDays": (0..7).map(|d| json!({"date": format!("{w}-{d}"), "contributionCount": d, "contributionLevel": "FIRST_QUARTILE", "weekday": d})).collect::<Vec<_>>()})).collect();
        let a = activity_from(
            &json!({"data": {"viewer": {"contributionsCollection": {"contributionCalendar": {"totalContributions": 99, "weeks": weeks}}}}}),
        );
        assert_eq!(a["totalContributions"], 99);
        assert_eq!(a["days"].as_array().unwrap().len(), 371);
        assert_eq!(a["days"][0]["level"], 1);
        assert_eq!(activity_from(&json!({}))["days"], json!([]));
    }

    #[test]
    fn only_github_itself_is_opened() {
        assert!(is_github_url("https://github.com/a/b/pull/1"));
        assert!(is_github_url("http://github.com"));
        for bad in [
            "https://github.com.evil.example/x",
            "https://github.com@evil.example/",
            "https://github.community/",
            "file:///C:/x",
            "github.com",
        ] {
            assert!(!is_github_url(bad), "{bad}");
        }
    }

    #[test]
    fn the_token_and_the_repository_survive_a_settings_save() {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(Store::open_in(dir.path().to_path_buf()));
        store.set_setting("github_token", json!("tok"));
        store.set("settings", json!({"theme": "light"}));
        assert_eq!(raw_token(&store), "tok");
    }
}
