//! Port of `main/ipc/runner.ts`. Claude Code tasks started from the notch. Each one is a real
//! `claude -p` process in the folder you picked, run with `--output-format stream-json` so its
//! progress can be read as it happens. A follow-up is another `claude -p --resume <session>` in
//! the same folder, and Stop ends the process tree (a Windows Job Object with
//! KILL_ON_JOB_CLOSE replaces `taskkill /T /F`). If `claude` is not installed, nothing starts.
use super::diff::now_ms;
use super::{basename, claude_print, clip, feed, find_claude, js_str, spawn, HOST};
#[cfg(windows)]
use blobi_core::job::Job;
use blobi_core::{arg, json, Router, SharedHost, Store, Value};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::io::AsyncReadExt;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: String,
    pub cwd: String,
    pub name: String,
    /// "running" | "done" | "failed" | "stopped".
    pub state: String,
    /// Claude's own session id, once it has said it, so a follow-up can resume the conversation.
    pub session_id: Option<String>,
    pub prompt: String,
    /// What it is doing now.
    pub activity: String,
    /// Its answer, once it has one.
    pub answer: String,
    pub started: i64,
    pub cost_usd: Option<f64>,
}

struct Proc {
    /// The launch it belongs to (see `Runs::launches`).
    launch: u64,
    #[cfg(windows)]
    job: Option<Job>,
    kill_tx: Option<tokio::sync::oneshot::Sender<()>>,
}

impl Proc {
    fn kill(&mut self) {
        #[cfg(windows)]
        if let Some(j) = &self.job {
            j.terminate();
        }
        if let Some(tx) = self.kill_tx.take() {
            let _ = tx.send(());
        }
    }
}

#[derive(Default)]
struct Runs {
    runs: HashMap<String, Run>,
    procs: HashMap<String, Proc>,
    counter: u64,
    /// The latest launch of each run. A run can be stopped and continued before the old process is
    /// gone; what the old one still says or does must not touch the new one.
    launches: HashMap<String, u64>,
}

impl Runs {
    /// Marks a run as running with `prompt` and returns the number of this launch.
    fn begin(&mut self, id: &str, prompt: &str) -> u64 {
        self.counter += 1;
        let launch = self.counter;
        if let Some(r) = self.runs.get_mut(id) {
            r.state = "running".into();
            r.prompt = prompt.into();
            r.activity = "Starting…".into();
            r.answer = String::new();
            self.launches.insert(id.into(), launch);
        }
        launch
    }

    /// The run, while `launch` is still its latest and it was not dismissed.
    fn current(&mut self, id: &str, launch: u64) -> Option<&mut Run> {
        if self.launches.get(id) != Some(&launch) {
            return None;
        }
        self.runs.get_mut(id)
    }
}

static RUNS: Lazy<Mutex<Runs>> = Lazy::new(Default::default);

fn snapshot() -> Vec<Run> {
    let mut v: Vec<Run> = RUNS.lock().runs.values().cloned().collect();
    v.sort_by(|a, b| {
        b.started
            .cmp(&a.started)
            .then_with(|| num_of(&b.id).cmp(&num_of(&a.id)))
    });
    v
}

fn num_of(id: &str) -> u64 {
    id.trim_start_matches("run-").parse().unwrap_or(0)
}

fn broadcast() {
    let list = serde_json::to_value(snapshot()).unwrap_or(json!([]));
    if let Some(h) = HOST.get() {
        h.emit_all("runner:update", vec![list]);
    }
}

/// One line of `stream-json` output.
pub(crate) fn read_line(run: &mut Run, line: &str) {
    let Ok(event) = serde_json::from_str::<Value>(line) else {
        return;
    };
    if let Some(s) = event
        .get("session_id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        run.session_id = Some(s.into());
    }
    match event.get("type").and_then(Value::as_str) {
        Some("assistant") => {
            for part in event
                .pointer("/message/content")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let ty = part.get("type").and_then(Value::as_str);
                if ty == Some("tool_use") {
                    let input = part.get("input");
                    let pick = ["command", "file_path", "path", "pattern"]
                        .iter()
                        .find_map(|k| input.and_then(|i| i.get(*k)).filter(|v| !v.is_null()));
                    run.activity =
                        format!("{} · {}", js_str(part.get("name")), clip(&js_str(pick), 80));
                } else if ty == Some("text") {
                    if let Some(t) = part
                        .get("text")
                        .and_then(Value::as_str)
                        .filter(|t| !t.is_empty())
                    {
                        run.activity = clip(t, 120);
                    }
                }
            }
        }
        Some("result") => {
            run.answer = js_str(event.get("result"));
            run.cost_usd = event.get("total_cost_usd").and_then(Value::as_f64);
            let is_error = event
                .get("is_error")
                .map(|v| {
                    !matches!(v, Value::Null | Value::Bool(false))
                        && *v != json!(0)
                        && *v != json!("")
                })
                .unwrap_or(false);
            run.state = if is_error { "failed" } else { "done" }.into();
        }
        _ => {}
    }
}

fn with_run<R>(id: &str, launch: u64, f: impl FnOnce(&mut Run) -> R) -> Option<R> {
    RUNS.lock().current(id, launch).map(f)
}

fn fail(id: &str, launch: u64, why: String) {
    with_run(id, launch, |r| {
        if r.state == "running" {
            r.state = "failed".into();
            r.answer = why;
        }
    });
    broadcast();
}

/// Runs Claude Code for a run that [`Runs::begin`] has marked as running.
async fn launch(id: String, launch: u64, prompt: String, resume: Option<String>) {
    let Some(exe) = find_claude() else {
        return fail(
            &id,
            launch,
            "Claude Code is not installed, or is not on your PATH.".into(),
        );
    };
    // Stopped or dismissed before it began: nothing to start.
    let Some(cwd) = with_run(&id, launch, |r| {
        (r.state == "running").then(|| r.cwd.clone())
    })
    .flatten() else {
        return;
    };
    broadcast();

    let (mut cmd, input) = claude_print(&exe, &prompt);
    cmd.args(["--output-format", "stream-json", "--verbose"]);
    if let Some(r) = resume {
        cmd.args(["--resume", &r]);
    }
    cmd.current_dir(&cwd)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return fail(&id, launch, e.to_string()),
    };
    feed(&mut child, input);

    let (kill_tx, mut kill_rx) = tokio::sync::oneshot::channel::<()>();
    #[cfg(windows)]
    let job = {
        use std::os::windows::io::BorrowedHandle;
        let job = Job::new();
        if let (Some(j), Some(h)) = (&job, child.raw_handle()) {
            // SAFETY: `child` owns the handle and outlives this block.
            j.assign(unsafe { BorrowedHandle::borrow_raw(h) });
        }
        job
    };
    {
        let mut proc = Proc {
            launch,
            #[cfg(windows)]
            job,
            kill_tx: Some(kill_tx),
        };
        let mut runs = RUNS.lock();
        // Stopped or dismissed while it was starting: that found no process to end, so end it here.
        if runs
            .current(&id, launch)
            .is_none_or(|r| r.state != "running")
        {
            proc.kill();
        }
        runs.procs.insert(id.clone(), proc);
    }

    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    let errors = Arc::new(Mutex::new(String::new()));
    let err_task = {
        let errors = errors.clone();
        spawn(async move {
            let Some(mut s) = stderr.take() else { return };
            let mut buf = [0u8; 4096];
            while let Ok(n) = s.read(&mut buf).await {
                if n == 0 {
                    break;
                }
                let mut e = errors.lock();
                e.push_str(&String::from_utf8_lossy(&buf[..n]));
                let count = e.chars().count();
                if count > 600 {
                    *e = e.chars().skip(count - 600).collect();
                }
            }
        })
    };

    let out_id = id.clone();
    let out_task = spawn(async move {
        let Some(mut s) = stdout.take() else { return };
        let mut buffer = String::new();
        let mut buf = [0u8; 8192];
        let mut pending_bytes: Vec<u8> = vec![];
        loop {
            let n = match s.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            pending_bytes.extend_from_slice(&buf[..n]);
            // Keep an incomplete multi-byte sequence for the next chunk.
            let valid = match std::str::from_utf8(&pending_bytes) {
                Ok(_) => pending_bytes.len(),
                Err(e) => e.valid_up_to(),
            };
            buffer.push_str(&String::from_utf8_lossy(&pending_bytes[..valid]));
            pending_bytes.drain(..valid);
            let mut lines: Vec<String> = buffer
                .split('\n')
                .map(|l| l.trim_end_matches('\r').to_string())
                .collect();
            buffer = lines.pop().unwrap_or_default();
            with_run(&out_id, launch, |r| {
                for l in &lines {
                    read_line(r, l);
                }
            });
            broadcast();
        }
        if !buffer.trim().is_empty() {
            with_run(&out_id, launch, |r| read_line(r, &buffer));
        }
    });

    let status = tokio::select! {
        s = child.wait() => s.ok(),
        _ = &mut kill_rx => {
            let _ = child.start_kill();
            child.wait().await.ok()
        }
    };
    let _ = out_task.await;
    let _ = err_task.await;
    // Dropping the Proc closes the job: anything Claude left behind goes with it.
    {
        let mut runs = RUNS.lock();
        if runs.procs.get(&id).is_some_and(|p| p.launch == launch) {
            runs.procs.remove(&id);
        }
    }
    let code = status.and_then(|s| s.code());
    let errs = errors.lock().clone();
    with_run(&id, launch, |r| {
        if r.state == "running" {
            r.state = if code == Some(0) { "done" } else { "failed" }.into();
            if code != Some(0) && r.answer.is_empty() {
                let c = clip(&errs, 200);
                r.answer = if c.is_empty() {
                    format!(
                        "Exited with code {}",
                        code.map(|c| c.to_string()).unwrap_or_else(|| "null".into())
                    )
                } else {
                    c
                };
            }
        }
    });
    broadcast();
}

fn kill(id: &str) {
    if let Some(p) = RUNS.lock().procs.get_mut(id) {
        p.kill();
    }
}

/// End every running task (app quit).
pub fn stop_runner() {
    let mut r = RUNS.lock();
    for p in r.procs.values_mut() {
        p.kill();
    }
}

async fn pick_folder(title: &str) -> Option<String> {
    let picked = rfd::AsyncFileDialog::new()
        .set_title(title)
        .pick_folder()
        .await?;
    Some(picked.path().to_string_lossy().into_owned())
}

pub fn register(r: &mut Router, _host: SharedHost, _store: Arc<Store>) {
    r.handle("runner:get", |_, _| async {
        Ok(json!({"runs": snapshot(), "installed": find_claude().is_some()}))
    });
    r.handle("runner:pick", |_, _| async {
        Ok(match pick_folder("Choose a project folder").await {
            Some(p) => json!(p),
            None => Value::Null,
        })
    });
    r.handle_sync("runner:start", |_, a| {
        let (Some(cwd), Some(prompt)) = (arg::<String>(&a, 0), arg::<String>(&a, 1)) else {
            return Ok(Value::Null);
        };
        if prompt.trim().is_empty() {
            return Ok(Value::Null);
        }
        let (id, n) = {
            let mut st = RUNS.lock();
            st.counter += 1;
            let id = format!("run-{}", st.counter);
            let name = match basename(&cwd) {
                n if n.is_empty() => cwd.clone(),
                n => n,
            };
            st.runs.insert(
                id.clone(),
                Run {
                    id: id.clone(),
                    cwd,
                    name,
                    state: "running".into(),
                    session_id: None,
                    prompt: prompt.clone(),
                    activity: String::new(),
                    answer: String::new(),
                    started: now_ms(),
                    cost_usd: None,
                },
            );
            let n = st.begin(&id, &prompt);
            (id, n)
        };
        spawn(launch(id.clone(), n, prompt, None));
        Ok(json!(id))
    });
    r.handle_sync("runner:send", |_, a| {
        let (Some(id), Some(prompt)) = (arg::<String>(&a, 0), arg::<String>(&a, 1)) else {
            return Ok(json!(false));
        };
        let (session, n) = {
            let mut st = RUNS.lock();
            let session = match st.runs.get(&id) {
                Some(run) if !prompt.trim().is_empty() && run.state != "running" => {
                    run.session_id.clone()
                }
                _ => None,
            };
            let Some(session) = session else {
                return Ok(json!(false));
            };
            // Marked as running before this returns, so a second message cannot start a second one.
            (session, st.begin(&id, &prompt))
        };
        spawn(launch(id, n, prompt, Some(session)));
        Ok(json!(true))
    });
    r.handle_sync("runner:stop", |_, a| {
        let Some(id) = arg::<String>(&a, 0) else {
            return Ok(Value::Null);
        };
        let stopped = RUNS.lock().runs.get_mut(&id).is_some_and(|run| {
            if run.state != "running" {
                return false;
            }
            run.state = "stopped".into();
            run.activity = "Stopped".into();
            true
        });
        if stopped {
            kill(&id);
            broadcast();
        }
        Ok(Value::Null)
    });
    r.handle_sync("runner:dismiss", |_, a| {
        let Some(id) = arg::<String>(&a, 0) else {
            return Ok(Value::Null);
        };
        kill(&id);
        {
            let mut st = RUNS.lock();
            st.runs.remove(&id);
            st.launches.remove(&id);
        }
        broadcast();
        Ok(Value::Null)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run() -> Run {
        Run {
            id: "run-1".into(),
            cwd: "C:\\p".into(),
            name: "p".into(),
            state: "running".into(),
            session_id: None,
            prompt: String::new(),
            activity: String::new(),
            answer: String::new(),
            started: 0,
            cost_usd: None,
        }
    }

    #[test]
    fn stream_json_progress_and_result() {
        let mut r = run();
        read_line(&mut r, "not json");
        read_line(&mut r, r#"{"type":"system","session_id":"abc"}"#);
        assert_eq!(r.session_id.as_deref(), Some("abc"));
        read_line(
            &mut r,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash","input":{"command":"npm   test"}}]}}"#,
        );
        assert_eq!(r.activity, "Bash · npm test");
        read_line(
            &mut r,
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Working on it"}]}}"#,
        );
        assert_eq!(r.activity, "Working on it");
        read_line(
            &mut r,
            r#"{"type":"result","result":"Finished","total_cost_usd":0.25,"is_error":false}"#,
        );
        assert_eq!(
            (r.state.as_str(), r.answer.as_str(), r.cost_usd),
            ("done", "Finished", Some(0.25))
        );
        read_line(
            &mut r,
            r#"{"type":"result","result":"boom","is_error":true}"#,
        );
        assert_eq!((r.state.as_str(), r.cost_usd), ("failed", None));
    }

    #[test]
    fn serialises_the_shape_the_ui_reads() {
        let v = serde_json::to_value(run()).unwrap();
        assert!(v["sessionId"].is_null() && v["costUsd"].is_null());
        for k in [
            "id", "cwd", "name", "state", "prompt", "activity", "answer", "started",
        ] {
            assert!(v.get(k).is_some(), "{k}");
        }
    }

    #[tokio::test]
    async fn a_task_stopped_before_it_starts_stays_stopped() {
        let id = "stopped-early".to_string();
        let n = {
            let mut st = RUNS.lock();
            st.runs.insert(
                id.clone(),
                Run {
                    id: id.clone(),
                    ..run()
                },
            );
            st.begin(&id, "do it")
        };
        RUNS.lock().runs.get_mut(&id).unwrap().state = "stopped".into();
        // Claude is never found in tests; a run still wanted would now say it failed.
        launch(id.clone(), n, "do it".into(), None).await;
        assert_eq!(RUNS.lock().runs[&id].state, "stopped");

        // Continued: the old launch may no longer change it.
        let m = RUNS.lock().begin(&id, "again");
        assert_ne!(n, m);
        assert!(with_run(&id, n, |r| r.state = "done".into()).is_none());
        assert_eq!(RUNS.lock().runs[&id].state, "running");
        launch(id.clone(), n, "do it".into(), None).await;
        assert_eq!(RUNS.lock().runs[&id].state, "running");
        RUNS.lock().runs.remove(&id);
        assert!(with_run(&id, m, |_| ()).is_none());
    }

    #[test]
    fn a_shim_gets_the_prompt_by_stdin() {
        let args = |c: &tokio::process::Command| {
            c.as_std()
                .get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };
        let (cmd, input) = claude_print("C:/n/claude.cmd".as_ref(), "one\ntwo");
        assert_eq!(
            (args(&cmd), input.as_deref()),
            (vec!["-p".to_string()], Some("one\ntwo"))
        );
        let (cmd, input) = claude_print("C:/n/claude.exe".as_ref(), "one\ntwo");
        assert_eq!(
            (args(&cmd), input),
            (vec!["-p".to_string(), "one\ntwo".to_string()], None)
        );
    }
}
