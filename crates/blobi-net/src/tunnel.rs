//! Port of `main/services/tunnelService.ts`: public tunnel via cloudflared quick
//! tunnel, falling back to an ssh reverse tunnel through localhost.run.
//!
//! The tunnel's process must never outlive the app, or the PC would stay reachable from the
//! internet with nobody knowing. It lives in a job object, which Windows ends with the app
//! however that goes, and [`stop_public_tunnel`] ends it at once.
#[cfg(windows)]
use blobi_core::job::Job;
use blobi_core::{Router, SharedHost, Store};
use regex::Regex;
use serde::Serialize;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;
use tokio::sync::{mpsc, oneshot};

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct TunnelInfo {
    pub active: bool,
    pub url: Option<String>,
    /// `"cloudflare"` | `"ssh"`
    pub provider: Option<String>,
}

impl TunnelInfo {
    fn inactive() -> Self {
        TunnelInfo {
            active: false,
            url: None,
            provider: None,
        }
    }
}

struct Active {
    gen: u64,
    /// Tells the watcher task to stop, where there is no job to end the process with.
    kill: Option<oneshot::Sender<()>>,
    #[cfg(windows)]
    job: Option<Job>,
}

impl Active {
    fn end(mut self) {
        #[cfg(windows)]
        if let Some(job) = &self.job {
            job.terminate();
        }
        if let Some(k) = self.kill.take() {
            let _ = k.send(());
        }
    }
}

struct State {
    gen: u64,
    /// Counts the calls to `stop_public_tunnel`: a start under way when one comes must give up.
    stops: u64,
    active: Option<Active>,
    info: TunnelInfo,
}

fn state() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(|| {
        Mutex::new(State {
            gen: 0,
            stops: 0,
            active: None,
            info: TunnelInfo::inactive(),
        })
    })
}

/// The tunnel has no IPC channels of its own (they live under `phone:*`).
pub fn register(_r: &mut Router, _host: SharedHost, _store: Arc<Store>) {}

/// `/https:\/\/[a-zA-Z0-9-]+\.trycloudflare\.com/`
pub fn cloudflare_url_regex() -> Regex {
    Regex::new(r"https://[a-zA-Z0-9-]+\.trycloudflare\.com").unwrap()
}

/// `/https:\/\/[a-zA-Z0-9-.]+\.lhr\.life/`
pub fn localhost_run_url_regex() -> Regex {
    Regex::new(r"https://[a-zA-Z0-9\-.]+\.lhr\.life").unwrap()
}

/// Locate the portable cloudflared binary (bundled resources, dev folder, system paths, PATH).
pub fn find_cloudflared_binary() -> String {
    let mut candidates: Vec<PathBuf> = Vec::new();
    // 1. Packaged resources next to the executable.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("resources").join("bin").join("cloudflared.exe"));
            candidates.push(dir.join("bin").join("cloudflared.exe"));
            candidates.push(dir.join("resources").join("cloudflared.exe"));
            candidates.push(dir.join("cloudflared.exe"));
        }
    }
    // 2. Local workspace dev folder. Not in a release, which may be started from any folder.
    if let Some(cwd) = std::env::current_dir()
        .ok()
        .filter(|_| cfg!(debug_assertions))
    {
        candidates.push(cwd.join("resources").join("bin").join("cloudflared.exe"));
    }
    // 3. System paths
    candidates.push(PathBuf::from(
        r"C:\Program Files\cloudflared\cloudflared.exe",
    ));
    candidates.push(PathBuf::from(
        r"C:\Program Files (x86)\cloudflared\cloudflared.exe",
    ));
    for p in candidates {
        if p.exists() {
            return p.to_string_lossy().into_owned();
        }
    }
    "cloudflared".to_string() // Try PATH
}

pub async fn start_public_tunnel(local_port: u16) -> Result<TunnelInfo, String> {
    {
        let s = state().lock().unwrap();
        if s.active.is_some() && s.info.active && s.info.url.is_some() {
            return Ok(s.info.clone());
        }
    }
    // Stop any dangling process first
    stop_public_tunnel();
    let stops = state().lock().unwrap().stops;

    let cf_bin = find_cloudflared_binary();
    let mut cmd = Command::new(&cf_bin);
    cmd.args([
        "tunnel",
        "--no-autoupdate",
        "--url",
        &format!("http://127.0.0.1:{local_port}"),
    ]);
    let cf = run_provider(
        stops,
        cmd,
        cloudflare_url_regex(),
        Duration::from_secs(25),
        "Cloudflare tunnel startup timed out",
        |c| format!("cloudflared exited early with code {c}"),
    )
    .await;
    match cf {
        Ok(url) => set_info(stops, url, "cloudflare"),
        Err(_) if stopped(stops) => Err(STOPPED.into()),
        Err(cf_err) => {
            eprintln!(
                "[Tunnel] Cloudflare quick tunnel failed, falling back to SSH tunnel: {cf_err}"
            );
            let mut cmd = Command::new("ssh");
            cmd.args([
                "-o",
                "StrictHostKeyChecking=no",
                "-o",
                "ServerAliveInterval=30",
                "-R",
                &format!("80:127.0.0.1:{local_port}"),
                "nokey@localhost.run",
            ]);
            let ssh = run_provider(
                stops,
                cmd,
                localhost_run_url_regex(),
                Duration::from_secs(20),
                "SSH tunnel startup timed out",
                |c| format!("SSH tunnel exited with code {c}"),
            )
            .await;
            match ssh {
                Ok(url) => set_info(stops, url, "ssh"),
                Err(_) if stopped(stops) => Err(STOPPED.into()),
                Err(ssh_err) => {
                    eprintln!("[Tunnel] All tunnel providers failed: {ssh_err}");
                    let msg = if cf_err.is_empty() { ssh_err } else { cf_err };
                    Err(format!("Failed to establish public tunnel: {msg}"))
                }
            }
        }
    }
}

const STOPPED: &str = "Public sharing was turned off";

/// Whether the tunnel was turned off since `stops` was read.
fn stopped(stops: u64) -> bool {
    state().lock().unwrap().stops != stops
}

fn set_info(stops: u64, url: String, provider: &str) -> Result<TunnelInfo, String> {
    let mut s = state().lock().unwrap();
    if s.stops != stops {
        return Err(STOPPED.into());
    }
    s.info = TunnelInfo {
        active: true,
        url: Some(url),
        provider: Some(provider.to_string()),
    };
    Ok(s.info.clone())
}

enum Ev {
    Url(String),
    Exit(String),
}

/// Spawns `cmd` and scans stdout+stderr for the first URL matching `re`.
/// Resolves with the URL; fails on spawn error, early exit or timeout. On success
/// the child stays alive (owned by a watcher task) until `stop_public_tunnel`.
async fn run_provider(
    stops: u64,
    mut cmd: Command,
    re: Regex,
    timeout: Duration,
    timeout_msg: &str,
    exit_msg: impl Fn(String) -> String,
) -> Result<String, String> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        // CREATE_NO_WINDOW (windowsHide)
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    #[cfg(windows)]
    let job = {
        let job = Job::new();
        if let (Some(j), Some(h)) = (&job, child.raw_handle()) {
            // SAFETY: `child` owns the handle and outlives this block.
            j.assign(unsafe { std::os::windows::io::BorrowedHandle::borrow_raw(h) });
        }
        job
    };

    let (kill_tx, mut kill_rx) = oneshot::channel::<()>();
    let gen = {
        let mut s = state().lock().unwrap();
        if s.stops != stops {
            // Turned off meanwhile: dropping `child` and its job ends the process.
            return Err(STOPPED.into());
        }
        s.gen += 1;
        let gen = s.gen;
        s.active = Some(Active {
            gen,
            kill: Some(kill_tx),
            #[cfg(windows)]
            job,
        });
        gen
    };

    let (tx, mut rx) = mpsc::unbounded_channel::<Ev>();

    let mut streams: Vec<Box<dyn AsyncRead + Send + Unpin>> = Vec::new();
    if let Some(s) = child.stdout.take() {
        streams.push(Box::new(s));
    }
    if let Some(s) = child.stderr.take() {
        streams.push(Box::new(s));
    }
    for mut stream in streams {
        let tx = tx.clone();
        let re = re.clone();
        tokio::spawn(async move {
            let mut buf = vec![0u8; 8192];
            // The address can arrive in two pieces, so what came before is kept, up to a point.
            let mut seen = String::new();
            loop {
                match stream.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        seen.push_str(&String::from_utf8_lossy(&buf[..n]));
                        if let Some(m) = re.find(&seen) {
                            let _ = tx.send(Ev::Url(m.as_str().to_string()));
                        }
                        if let Some(end) = seen.rfind('\n') {
                            seen.drain(..=end);
                        }
                        if seen.len() > 16_384 {
                            seen.clear();
                        }
                    }
                }
            }
        });
    }

    // Watcher: owns the child; reports exit; clears state if still the active process.
    {
        let tx = tx.clone();
        tokio::spawn(async move {
            let code = tokio::select! {
                r = child.wait() => match r {
                    Ok(st) => st.code().map(|c| c.to_string()).unwrap_or_else(|| "null".into()),
                    Err(_) => "null".into(),
                },
                _ = &mut kill_rx => {
                    let _ = child.kill().await;
                    return;
                }
            };
            let _ = tx.send(Ev::Exit(code));
            let mut s = state().lock().unwrap();
            if s.active.as_ref().map(|a| a.gen) == Some(gen) {
                s.active = None;
                s.info = TunnelInfo::inactive();
            }
        });
    }
    drop(tx);

    let result = tokio::time::timeout(timeout, async {
        match rx.recv().await {
            Some(Ev::Url(u)) => Ok(u),
            Some(Ev::Exit(code)) => Err(exit_msg(code)),
            None => Err("process ended".to_string()),
        }
    })
    .await;

    match result {
        Ok(Ok(url)) => Ok(url),
        Ok(Err(e)) => {
            kill_active(gen);
            Err(e)
        }
        Err(_) => {
            kill_active(gen);
            Err(timeout_msg.to_string())
        }
    }
}

fn kill_active(gen: u64) {
    let mut s = state().lock().unwrap();
    if s.active.as_ref().map(|a| a.gen) == Some(gen) {
        if let Some(a) = s.active.take() {
            a.end();
        }
    }
}

/// Ends the tunnel, or a start under way. The process is ended before this returns, without a
/// runtime, so it also works as the last thing before the app quits.
pub fn stop_public_tunnel() {
    let mut s = state().lock().unwrap();
    s.stops += 1;
    if let Some(a) = s.active.take() {
        a.end();
    }
    s.info = TunnelInfo::inactive();
}

pub fn get_public_tunnel_info() -> TunnelInfo {
    state().lock().unwrap().info.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tests share the one tunnel state.
    static ONE: Mutex<()> = Mutex::new(());

    fn ping() -> Command {
        let mut c = Command::new("ping");
        c.args(["-n", "30", "127.0.0.1"]);
        c
    }

    fn running(pid: u32) -> bool {
        let out = std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout)
            .to_lowercase()
            .contains("ping.exe")
    }

    /// Starts a stand-in for cloudflared and returns its process id once its "address" was read.
    async fn start_ping() -> u32 {
        let before = pings();
        let stops = state().lock().unwrap().stops;
        run_provider(
            stops,
            ping(),
            Regex::new(r"127\.0\.0\.1").unwrap(),
            Duration::from_secs(10),
            "slow",
            |c| c,
        )
        .await
        .unwrap();
        *pings()
            .iter()
            .find(|p| !before.contains(p))
            .expect("started")
    }

    /// The ids of the pings this test process started.
    fn pings() -> Vec<u32> {
        let q = format!("(Get-CimInstance Win32_Process -Filter \"Name='PING.EXE' and ParentProcessId={}\").ProcessId", std::process::id());
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &q])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .filter_map(|p| p.parse().ok())
            .collect()
    }

    #[cfg(windows)]
    #[test]
    fn stopping_ends_the_process_without_a_running_runtime() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let pid = rt.block_on(start_ping());
        assert!(running(pid));
        // Nothing drives the runtime from here on, as when the app is quitting.
        stop_public_tunnel();
        for _ in 0..50 {
            if !running(pid) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("the tunnel process is still running");
    }

    #[cfg(windows)]
    #[tokio::test(flavor = "current_thread")]
    #[allow(clippy::await_holding_lock)]
    async fn a_start_gives_up_once_the_tunnel_was_turned_off() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let stops = state().lock().unwrap().stops;
        stop_public_tunnel();
        let r = run_provider(
            stops,
            ping(),
            Regex::new("never").unwrap(),
            Duration::from_secs(10),
            "slow",
            |c| c,
        )
        .await;
        assert_eq!(r, Err(STOPPED.to_string()));
        assert!(set_info(stops, "https://x".into(), "ssh").is_err());
        assert!(!get_public_tunnel_info().active);
    }

    #[test]
    fn tunnel_service_initializes_with_inactive_state() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        stop_public_tunnel();
        let info = get_public_tunnel_info();
        assert!(!info.active);
        assert_eq!(info.url, None);
        assert_eq!(info.provider, None);
    }

    #[test]
    fn cloudflare_trycloudflare_url_pattern_extraction() {
        let sample = "\n2026-11-04T16:00:00Z INF Requesting new quick Tunnel on trycloudflare.com...\n2026-11-04T16:00:02Z INF |  https://alpha-beta-gamma.trycloudflare.com                                   |\n2026-11-04T16:00:03Z INF Tunnel established\n";
        let m = cloudflare_url_regex().find(sample).expect("match");
        assert_eq!(m.as_str(), "https://alpha-beta-gamma.trycloudflare.com");
    }

    #[test]
    fn ssh_localhost_run_url_pattern_extraction() {
        let sample =
            "\nConnected to localhost.run!\nhttps://my-tunnel-123.lhr.life tunnel is ready\n";
        let m = localhost_run_url_regex().find(sample).expect("match");
        assert_eq!(m.as_str(), "https://my-tunnel-123.lhr.life");
    }

    #[test]
    fn tunnel_info_serializes_like_ts() {
        let v = serde_json::to_value(TunnelInfo::inactive()).unwrap();
        assert_eq!(
            v,
            serde_json::json!({ "active": false, "url": null, "provider": null })
        );
    }
}
