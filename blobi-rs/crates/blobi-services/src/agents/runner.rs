//! Port of `main/ipc/runner.ts`. Claude Code tasks started from the notch. Each one is a real
//! `claude -p` process in the folder you picked, run with `--output-format stream-json` so its
//! progress can be read as it happens. A follow-up is another `claude -p --resume <session>` in
//! the same folder, and Stop ends the process tree (a Windows Job Object with
//! KILL_ON_JOB_CLOSE replaces `taskkill /T /F`). If `claude` is not installed, nothing starts.
use super::diff::now_ms;
use super::{basename, clip, command, js_str, spawn, HOST};
use blobi_core::{arg, json, Router, SharedHost, Store, Value};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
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

// ---- Job Object (Windows) -------------------------------------------------------------

#[cfg(windows)]
mod job {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::*;

    /// A job whose processes all die when the last handle to it closes.
    pub struct Job(isize);
    unsafe impl Send for Job {}
    unsafe impl Sync for Job {}

    impl Job {
        pub fn new() -> Option<Job> {
            unsafe {
                let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if h.is_null() {
                    return None;
                }
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let ok = SetInformationJobObject(
                    h,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const _,
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );
                if ok == 0 {
                    CloseHandle(h);
                    return None;
                }
                Some(Job(h as isize))
            }
        }
        pub fn assign(&self, process: *mut std::ffi::c_void) -> bool {
            unsafe { AssignProcessToJobObject(self.0 as HANDLE, process as HANDLE) != 0 }
        }
        /// End every process in the job (the whole tree Claude started).
        pub fn terminate(&self) {
            unsafe {
                TerminateJobObject(self.0 as HANDLE, 1);
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0 as HANDLE);
            }
        }
    }
}

struct Proc {
    #[cfg(windows)]
    job: Option<job::Job>,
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
}

static RUNS: Lazy<Mutex<Runs>> = Lazy::new(Default::default);

fn snapshot() -> Vec<Run> {
    let mut v: Vec<Run> = RUNS.lock().runs.values().cloned().collect();
    v.sort_by(|a, b| b.started.cmp(&a.started).then_with(|| num_of(&b.id).cmp(&num_of(&a.id))));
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

/// Where `claude` is: on PATH, through `where`, which is what a Windows install gives.
async fn find_claude() -> Option<String> {
    let mut cmd = command("where");
    cmd.arg("claude").kill_on_drop(true);
    let out = tokio::time::timeout(Duration::from_secs(4), cmd.output()).await.ok()?.ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .find(|l| {
            let l = l.to_lowercase();
            l.ends_with(".exe") || l.ends_with(".cmd")
        })
        .map(String::from)
}

/// One line of `stream-json` output.
pub(crate) fn read_line(run: &mut Run, line: &str) {
    let Ok(event) = serde_json::from_str::<Value>(line) else { return };
    if let Some(s) = event.get("session_id").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        run.session_id = Some(s.into());
    }
    match event.get("type").and_then(Value::as_str) {
        Some("assistant") => {
            for part in event.pointer("/message/content").and_then(Value::as_array).into_iter().flatten() {
                let ty = part.get("type").and_then(Value::as_str);
                if ty == Some("tool_use") {
                    let input = part.get("input");
                    let pick = ["command", "file_path", "path", "pattern"].iter().find_map(|k| input.and_then(|i| i.get(*k)).filter(|v| !v.is_null()));
                    run.activity = format!("{} · {}", js_str(part.get("name")), clip(&js_str(pick), 80));
                } else if ty == Some("text") {
                    if let Some(t) = part.get("text").and_then(Value::as_str).filter(|t| !t.is_empty()) {
                        run.activity = clip(t, 120);
                    }
                }
            }
        }
        Some("result") => {
            run.answer = js_str(event.get("result"));
            run.cost_usd = event.get("total_cost_usd").and_then(Value::as_f64);
            let is_error = event.get("is_error").map(|v| !matches!(v, Value::Null | Value::Bool(false)) && *v != json!(0) && *v != json!("")).unwrap_or(false);
            run.state = if is_error { "failed" } else { "done" }.into();
        }
        _ => {}
    }
}

fn with_run<R>(id: &str, f: impl FnOnce(&mut Run) -> R) -> Option<R> {
    RUNS.lock().runs.get_mut(id).map(f)
}

async fn launch(id: String, prompt: String, resume: Option<String>) {
    let Some(exe) = find_claude().await else {
        with_run(&id, |r| {
            r.state = "failed".into();
            r.answer = "Claude Code is not installed, or is not on your PATH.".into();
        });
        return broadcast();
    };
    let Some(cwd) = with_run(&id, |r| {
        r.state = "running".into();
        r.prompt = prompt.clone();
        r.activity = "Starting…".into();
        r.answer = String::new();
        r.cwd.clone()
    }) else {
        return;
    };
    broadcast();

    let mut args: Vec<String> = vec!["-p".into(), prompt, "--output-format".into(), "stream-json".into(), "--verbose".into()];
    if let Some(r) = resume {
        args.push("--resume".into());
        args.push(r);
    }
    // Rust escapes arguments for a .cmd shim itself, so no shell is involved.
    let mut cmd = command(&exe);
    cmd.args(&args).current_dir(&cwd).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            with_run(&id, |r| {
                r.state = "failed".into();
                r.answer = e.to_string();
            });
            return broadcast();
        }
    };

    let (kill_tx, mut kill_rx) = tokio::sync::oneshot::channel::<()>();
    #[cfg(windows)]
    let job = {
        let j = job::Job::new();
        if let (Some(j), Some(h)) = (&j, child.raw_handle()) {
            j.assign(h as *mut _);
        }
        j
    };
    RUNS.lock().procs.insert(
        id.clone(),
        Proc {
            #[cfg(windows)]
            job,
            kill_tx: Some(kill_tx),
        },
    );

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
            let mut lines: Vec<String> = buffer.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect();
            buffer = lines.pop().unwrap_or_default();
            with_run(&out_id, |r| {
                for l in &lines {
                    read_line(r, l);
                }
            });
            broadcast();
        }
        if !buffer.trim().is_empty() {
            with_run(&out_id, |r| read_line(r, &buffer));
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
    RUNS.lock().procs.remove(&id);
    let code = status.and_then(|s| s.code());
    let errs = errors.lock().clone();
    with_run(&id, |r| {
        if r.state == "running" {
            r.state = if code == Some(0) { "done" } else { "failed" }.into();
            if code != Some(0) && r.answer.is_empty() {
                let c = clip(&errs, 200);
                r.answer = if c.is_empty() { format!("Exited with code {}", code.map(|c| c.to_string()).unwrap_or_else(|| "null".into())) } else { c };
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
    let picked = rfd::AsyncFileDialog::new().set_title(title).pick_folder().await?;
    Some(picked.path().to_string_lossy().into_owned())
}

pub fn register(r: &mut Router, _host: SharedHost, _store: Arc<Store>) {
    r.handle("runner:get", |_, _| async {
        Ok(json!({"runs": snapshot(), "installed": find_claude().await.is_some()}))
    });
    r.handle("runner:pick", |_, _| async {
        Ok(match pick_folder("Choose a project folder").await {
            Some(p) => json!(p),
            None => Value::Null,
        })
    });
    r.handle_sync("runner:start", |_, a| {
        let (Some(cwd), Some(prompt)) = (arg::<String>(&a, 0), arg::<String>(&a, 1)) else { return Ok(Value::Null) };
        if prompt.trim().is_empty() {
            return Ok(Value::Null);
        }
        let id = {
            let mut st = RUNS.lock();
            st.counter += 1;
            let id = format!("run-{}", st.counter);
            let name = match basename(&cwd) {
                n if n.is_empty() => cwd.clone(),
                n => n,
            };
            st.runs.insert(
                id.clone(),
                Run { id: id.clone(), cwd, name, state: "running".into(), session_id: None, prompt: prompt.clone(), activity: String::new(), answer: String::new(), started: now_ms(), cost_usd: None },
            );
            id
        };
        spawn(launch(id.clone(), prompt, None));
        Ok(json!(id))
    });
    r.handle_sync("runner:send", |_, a| {
        let (Some(id), Some(prompt)) = (arg::<String>(&a, 0), arg::<String>(&a, 1)) else { return Ok(json!(false)) };
        let session = match RUNS.lock().runs.get(&id) {
            Some(run) if !prompt.trim().is_empty() && run.state != "running" => run.session_id.clone(),
            _ => None,
        };
        let Some(session) = session else { return Ok(json!(false)) };
        spawn(launch(id, prompt, Some(session)));
        Ok(json!(true))
    });
    r.handle_sync("runner:stop", |_, a| {
        let Some(id) = arg::<String>(&a, 0) else { return Ok(Value::Null) };
        let stopped = with_run(&id, |run| {
            if run.state != "running" {
                return false;
            }
            run.state = "stopped".into();
            run.activity = "Stopped".into();
            true
        })
        .unwrap_or(false);
        if stopped {
            kill(&id);
            broadcast();
        }
        Ok(Value::Null)
    });
    r.handle_sync("runner:dismiss", |_, a| {
        let Some(id) = arg::<String>(&a, 0) else { return Ok(Value::Null) };
        kill(&id);
        RUNS.lock().runs.remove(&id);
        broadcast();
        Ok(Value::Null)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run() -> Run {
        Run { id: "run-1".into(), cwd: "C:\\p".into(), name: "p".into(), state: "running".into(), session_id: None, prompt: String::new(), activity: String::new(), answer: String::new(), started: 0, cost_usd: None }
    }

    #[test]
    fn stream_json_progress_and_result() {
        let mut r = run();
        read_line(&mut r, "not json");
        read_line(&mut r, r#"{"type":"system","session_id":"abc"}"#);
        assert_eq!(r.session_id.as_deref(), Some("abc"));
        read_line(&mut r, r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash","input":{"command":"npm   test"}}]}}"#);
        assert_eq!(r.activity, "Bash · npm test");
        read_line(&mut r, r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Working on it"}]}}"#);
        assert_eq!(r.activity, "Working on it");
        read_line(&mut r, r#"{"type":"result","result":"Finished","total_cost_usd":0.25,"is_error":false}"#);
        assert_eq!((r.state.as_str(), r.answer.as_str(), r.cost_usd), ("done", "Finished", Some(0.25)));
        read_line(&mut r, r#"{"type":"result","result":"boom","is_error":true}"#);
        assert_eq!((r.state.as_str(), r.cost_usd), ("failed", None));
    }

    #[test]
    fn serialises_the_shape_the_ui_reads() {
        let v = serde_json::to_value(run()).unwrap();
        assert!(v["sessionId"].is_null() && v["costUsd"].is_null());
        for k in ["id", "cwd", "name", "state", "prompt", "activity", "answer", "started"] {
            assert!(v.get(k).is_some(), "{k}");
        }
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn job_object_terminates_the_whole_process() {
        let mut child = command("ping").args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let job = job::Job::new().expect("job");
        assert!(job.assign(child.raw_handle().unwrap() as *mut _));
        job.terminate();
        let status = tokio::time::timeout(Duration::from_secs(5), child.wait()).await.expect("exited").unwrap();
        assert!(!status.success());
    }
}
