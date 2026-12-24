//! Updates from GitHub Releases (updater.ts): `latest.json` in Tauri's format, an installer signed
//! with minisign.
//!
//! With a public key built in, a newer version downloads in the background, is checked against the
//! key while it does, and installs once nobody has touched the PC for a minute, or when Blobi quits.
//! Without one nothing can be verified, so nothing is downloaded or run: a newer version is only
//! reported, as `{ status: "available", version, next }`.
use crate::core::Core;
use crate::events::ShellEvent;
use crate::util;
use base64::Engine;
use blobi_core::{json, Router, Value};
use minisign_verify::{PublicKey, Signature};
use parking_lot::Mutex;
use semver::Version;
use std::fs::File;
use std::io::Write;
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

/// The minisign public key releases are signed with, base64 as `tauri signer generate` prints it.
/// There is none yet: this is the placeholder from tauri.conf.json, and it switches installing off.
const PUBLIC_KEY: &str = "REPLACE_WITH_TAURI_UPDATER_PUBLIC_KEY";
/// Written by the release workflow beside the installer. The repository was NotchForYou before.
const ENDPOINT: &str =
    "https://github.com/KiranTejz20005/Blobi/releases/latest/download/latest.json";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How often the schedule is looked at again: after the PC slept, or the setting changed, a due
/// check is not missed by more than this.
const LOOK_AGAIN: Duration = Duration::from_secs(10 * 60);
/// Where the setting and the time of the last answered check are kept.
const FREQUENCY: &str = "updateCheck";
const LAST_CHECKED: &str = "updateLastChecked";

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}
/// How long the PC must go untouched before a downloaded update installs.
const AWAY: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq)]
enum State {
    Plain(&'static str),
    Available { next: String },
    Downloading { next: String, percent: u64 },
    Ready { next: String },
}

/// A verified installer, held open so that nothing can change it before it runs.
struct Installer {
    path: PathBuf,
    _lock: File,
}

pub struct Updater {
    state: Mutex<State>,
    checking: AtomicBool,
    ready: Mutex<Option<Installer>>,
    /// The newer version's notes from `latest.json`, for "What's new".
    notes: Mutex<Option<String>>,
    /// When the latest check failed, and how many failed in a row.
    failed: Mutex<Option<(i64, usize)>>,
    /// Wakes the schedule when the setting changes.
    changed: tokio::sync::Notify,
}

impl State {
    fn json(&self) -> Value {
        let status = match self {
            State::Plain(status) => {
                return json!({ "status": status, "version": VERSION });
            }
            State::Downloading { next, percent } => {
                return json!({
                    "status": "downloading", "version": VERSION, "next": next, "percent": percent
                });
            }
            State::Available { next } => ("available", next),
            State::Ready { next } => ("ready", next),
        };
        json!({ "status": status.0, "version": VERSION, "next": status.1 })
    }
}

/// `latest.json`: the version, and the Windows installer's address and signature.
#[derive(Debug, PartialEq)]
struct Release {
    version: Version,
    url: String,
    signature: String,
    notes: Option<String>,
}

fn parse_release(body: &str) -> Result<Release, String> {
    let v: Value = serde_json::from_str(body).map_err(|e| format!("latest.json: {e}"))?;
    let version = v["version"].as_str().ok_or("latest.json has no version")?;
    let version = parse_version(version)?;
    let platforms = &v["platforms"];
    let build = ["windows-x86_64-nsis", "windows-x86_64"]
        .iter()
        .find_map(|p| platforms.get(p));
    let build = build.ok_or("latest.json has no Windows build")?;
    let text = |key: &str| build[key].as_str().unwrap_or_default().to_string();
    let (url, signature) = (text("url"), text("signature"));
    if !url.starts_with("https://") {
        return Err("the update's address is not https".into());
    }
    Ok(Release {
        version,
        url,
        signature,
        notes: v["notes"]
            .as_str()
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(|n| n.chars().take(4000).collect()),
    })
}

fn parse_version(v: &str) -> Result<Version, String> {
    let v = v.trim();
    Version::parse(v.strip_prefix('v').unwrap_or(v)).map_err(|e| format!("version {v:?}: {e}"))
}

fn is_newer(next: &Version, current: &Version) -> bool {
    // Not `>`, which also orders build metadata that says nothing about age.
    next.cmp_precedence(current).is_gt()
}

fn decode(base64: &str) -> Option<String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(base64.trim())
        .ok()?;
    String::from_utf8(bytes).ok()
}

/// None for the placeholder, or anything else that is not a key.
fn public_key(base64: &str) -> Option<PublicKey> {
    PublicKey::decode(&decode(base64)?).ok()
}

/// The signature's trusted comment names the version it was made for. `latest.json` itself is not
/// signed, so without this an old, properly signed installer could be passed off as a new version.
fn check_signed_version(signature: &Signature, version: &Version) -> Result<(), String> {
    let signed = signature
        .trusted_comment()
        .split('\t')
        .find_map(|f| f.strip_prefix("version:"));
    let signed = signed.ok_or("the signature does not say which version it is for")?;
    if parse_version(signed)? == *version {
        Ok(())
    } else {
        Err(format!("signed as {signed}, announced as {version}"))
    }
}

/// How long the PC still has to be left alone, given the ticks now and at the last input. Both wrap
/// after 49 days.
fn wait_left(now: u32, last_input: u32) -> Duration {
    AWAY.saturating_sub(Duration::from_millis(now.wrapping_sub(last_input) as u64))
}

fn away_for() -> Duration {
    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: `info` is valid for writing and states its size.
    unsafe {
        if GetLastInputInfo(&mut info).as_bool() {
            wait_left(GetTickCount(), info.dwTime)
        } else {
            AWAY
        }
    }
}

impl Updater {
    pub fn new(core: &Core) -> Arc<Self> {
        let status = match (core.store_build, disabled(core)) {
            (true, _) => "store",
            (_, true) => "dev",
            _ => "idle",
        };
        Arc::new(Self {
            state: Mutex::new(State::Plain(status)),
            checking: AtomicBool::new(false),
            ready: Mutex::new(None),
            notes: Mutex::new(None),
            failed: Mutex::new(None),
            changed: tokio::sync::Notify::new(),
        })
    }

    /// The state, with how often Blobi looks, when it last got an answer, and the notes of a
    /// newer version.
    fn json(&self, core: &Core) -> Value {
        let mut v = self.state.lock().json();
        v["every"] = json!(frequency(core));
        v["lastChecked"] = core.store.get(LAST_CHECKED);
        if matches!(
            &*self.state.lock(),
            State::Available { .. } | State::Downloading { .. } | State::Ready { .. }
        ) {
            v["notes"] = json!(*self.notes.lock());
        }
        v
    }

    fn publish(&self, core: &Core, next: State) {
        *self.state.lock() = next;
        core.out.emit(None, "update:state", vec![self.json(core)]);
    }

    /// Runs the installer. `restart` starts the new version afterwards.
    fn install(&self, restart: bool) -> bool {
        let Some(installer) = self.ready.lock().take() else {
            return false;
        };
        // The arguments tauri-plugin-updater gives its NSIS installers: passive with a progress bar
        // and a restart, or silent.
        let arguments = if restart {
            "/P /UPDATE /R"
        } else {
            "/S /UPDATE"
        };
        let started = util::open(&installer.path.to_string_lossy(), arguments);
        if let Err(e) = &started {
            eprintln!("[updater] {e}");
        }
        started.is_ok()
    }

    /// Blobi is ending anyway: a waiting update installs now, without starting Blobi again.
    pub fn install_on_quit(&self) {
        self.install(false);
    }
}

/// No updates for a development build, the Store build or a sandbox.
fn disabled(core: &Core) -> bool {
    core.sandbox || core.dev || core.store_build
}

/// False when it did not look: an update is already waiting, or a check is under way.
async fn check(core: Arc<Core>, updater: Arc<Updater>) -> bool {
    if disabled(&core)
        || updater.ready.lock().is_some()
        || updater.checking.swap(true, Ordering::SeqCst)
    {
        return false;
    }
    match look(&core, &updater).await {
        Ok(()) => {
            *updater.failed.lock() = None;
            core.store.set(LAST_CHECKED, json!(now_ms()));
            // Said again, now with the time of this check.
            let state = updater.state.lock().clone();
            updater.publish(&core, state);
        }
        Err(e) => {
            eprintln!("[updater] {e}");
            let mut f = updater.failed.lock();
            *f = Some((now_ms(), f.map_or(0, |f| f.1) + 1));
            drop(f);
            updater.publish(&core, State::Plain("error"));
        }
    }
    updater.checking.store(false, Ordering::SeqCst);
    true
}

async fn look(core: &Arc<Core>, updater: &Arc<Updater>) -> Result<(), String> {
    updater.publish(core, State::Plain("checking"));
    let text = |e: reqwest::Error| e.to_string();
    let client = reqwest::Client::builder()
        .user_agent("Blobi")
        .https_only(true)
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .build()
        .map_err(text)?;
    let reply = client
        .get(ENDPOINT)
        .send()
        .await
        .and_then(|r| r.error_for_status());
    let release = parse_release(&reply.map_err(text)?.text().await.map_err(text)?)?;
    if !is_newer(&release.version, &parse_version(VERSION)?) {
        updater.publish(core, State::Plain("none"));
        return Ok(());
    }
    let next = release.version.to_string();
    *updater.notes.lock() = release.notes.clone();
    let Some(key) = public_key(PUBLIC_KEY) else {
        updater.publish(core, State::Available { next });
        return Ok(());
    };
    let installer = download(core, updater, &client, &key, &release).await?;
    *updater.ready.lock() = Some(installer);
    updater.publish(core, State::Ready { next });
    tokio::spawn(install_when_away(core.clone(), updater.clone()));
    Ok(())
}

/// Downloads to a file nothing else can write to, checking the signature on the way.
async fn download(
    core: &Core,
    updater: &Updater,
    client: &reqwest::Client,
    key: &PublicKey,
    release: &Release,
) -> Result<Installer, String> {
    let signature = decode(&release.signature).ok_or("the update is not signed")?;
    let signature = Signature::decode(&signature).map_err(|e| format!("signature: {e}"))?;
    let mut verifier = key
        .verify_stream(&signature)
        .map_err(|e| format!("signature: {e}"))?;

    let next = release.version.to_string();
    let publish = |percent| {
        updater.publish(
            core,
            State::Downloading {
                next: next.clone(),
                percent,
            },
        );
    };
    publish(0);
    let reply = client
        .get(&release.url)
        .send()
        .await
        .and_then(|r| r.error_for_status());
    let mut reply = reply.map_err(|e| e.to_string())?;
    let total = reply.content_length().filter(|t| *t > 0);

    let dir = std::env::temp_dir().join(format!("Blobi-update-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("Blobi-{next}-setup.exe"));
    let result = async {
        const FILE_SHARE_READ: u32 = 1;
        let mut file = File::options()
            .write(true)
            .create_new(true)
            .share_mode(FILE_SHARE_READ)
            .open(&path)
            .map_err(|e| e.to_string())?;
        let (mut got, mut percent) = (0u64, 0);
        while let Some(chunk) = reply.chunk().await.map_err(|e| e.to_string())? {
            verifier.update(&chunk);
            file.write_all(&chunk).map_err(|e| e.to_string())?;
            got += chunk.len() as u64;
            let now = total.map_or(0, |t| (got * 100 / t).min(100));
            if now != percent {
                percent = now;
                publish(percent);
            }
        }
        verifier
            .finalize()
            .map_err(|e| format!("the update's signature is wrong: {e}"))?;
        check_signed_version(&signature, &release.version)?;
        file.sync_all().map_err(|e| e.to_string())?;
        // Windows does not run a file that is open for writing. Swapped for a read handle, which
        // still keeps others from writing, and compared with what was verified by length and hash.
        drop(file);
        let mut lock = File::options()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&path)
            .map_err(|e| e.to_string())?;
        let mut again = key.verify_stream(&signature).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            match std::io::Read::read(&mut lock, &mut buf).map_err(|e| e.to_string())? {
                0 => break,
                n => again.update(&buf[..n]),
            }
        }
        again
            .finalize()
            .map_err(|e| format!("the update changed on disk: {e}"))?;
        Ok(Installer {
            path: path.clone(),
            _lock: lock,
        })
    }
    .await;
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    result
}

/// Installs once nobody has used the PC for a while, so the notch never restarts under someone's
/// hand. Sleeps until that could be the case, instead of looking every few seconds.
async fn install_when_away(core: Arc<Core>, updater: Arc<Updater>) {
    loop {
        let left = away_for();
        if left.is_zero() {
            break;
        }
        tokio::time::sleep(left + Duration::from_millis(500)).await;
    }
    if updater.install(true) {
        core.out.send(ShellEvent::Quit);
    } else {
        updater.publish(&core, State::Plain("error"));
    }
}

pub fn register(r: &mut Router, core: &Arc<Core>, updater: &Arc<Updater>) {
    let (c, u) = (core.clone(), updater.clone());
    r.handle_sync("update:get", move |_c, _a| Ok(u.json(&c)));
    // "Check automatically" in Settings: hourly, daily, weekly or never.
    let (c, u) = (core.clone(), updater.clone());
    r.handle_sync("update:set-frequency", move |_c, a| {
        let every = a
            .first()
            .and_then(Value::as_str)
            .filter(|v| matches!(*v, "hourly" | "daily" | "weekly" | "never"))
            .unwrap_or("daily");
        c.store.set(FREQUENCY, json!(every));
        u.changed.notify_one();
        // Said again, so every open Settings shows the new choice.
        let state = u.state.lock().clone();
        u.publish(&c, state);
        Ok(u.json(&c))
    });
    let (c, u) = (core.clone(), updater.clone());
    r.handle_sync("update:check", move |_c, _a| {
        // Not awaited: progress arrives as update:state.
        tokio::spawn(check(c.clone(), u.clone()));
        Ok(Value::Null)
    });
}

/// The setting, "daily" when there is none.
fn frequency(core: &Core) -> String {
    core.store
        .get(FREQUENCY)
        .as_str()
        .unwrap_or("daily")
        .to_string()
}

/// Looks for updates as often as chosen in Settings, counted from the last answered check, so a
/// restart does not look again at once; a failed check is tried again sooner. Never at launch,
/// with everything else starting.
pub fn start(rt: &tokio::runtime::Handle, core: &Arc<Core>, updater: &Arc<Updater>) {
    if disabled(core) {
        return;
    }
    let (core, updater) = (core.clone(), updater.clone());
    let started = now_ms();
    rt.spawn(async move {
        loop {
            let last = core.store.get(LAST_CHECKED).as_i64();
            let failed = *updater.failed.lock();
            let due = crate::update_schedule::due(&frequency(&core), last, failed, started);
            let now = now_ms();
            let overdue = due.is_some_and(|d| d <= now);
            if overdue && check(core.clone(), updater.clone()).await {
                continue;
            }
            // Looked at again now and then: a sleeping PC does not count the time it slept. A
            // check that could not run (one under way, or an update waiting) waits like this too.
            let wait = match due {
                Some(d) if d > now => Duration::from_millis((d - now) as u64).min(LOOK_AGAIN),
                _ => LOOK_AGAIN,
            };
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = updater.changed.notified() => {}
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    // minisign-verify's published test key and signature, for the four bytes "test".
    const KEY: &str = "untrusted comment: minisign public key E7620F1842B4E81F\n\
        RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
    const SIGNATURE: &str = "untrusted comment: signature from minisign secret key\n\
        RUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\n\
        trusted comment: timestamp:1633700835\tfile:test\tprehashed\n\
        wLMDjy9FLAuxZ3q4NlEvkgtyhrr0gtTu6KC4KBJdITbbOeAi1zBIYo0v4iTgt8jJpIidRJnp94ABQkJAgAooBQ==";

    fn encode(text: &str) -> String {
        base64::engine::general_purpose::STANDARD.encode(text)
    }

    #[test]
    fn the_placeholder_is_no_key_so_nothing_installs() {
        assert!(public_key(PUBLIC_KEY).is_none());
        assert!(public_key(&encode("not a key")).is_none());
        assert!(public_key(&encode(KEY)).is_some());
    }

    #[test]
    fn a_changed_download_fails_verification() {
        let key = public_key(&encode(KEY)).unwrap();
        let signature = Signature::decode(&decode(&encode(SIGNATURE)).unwrap()).unwrap();
        let verify = |chunks: &[&[u8]]| {
            let mut v = key.verify_stream(&signature).unwrap();
            chunks.iter().for_each(|c| v.update(c));
            v.finalize().is_ok()
        };
        assert!(verify(&[b"te", b"st"]));
        assert!(!verify(&[b"tesT"]));
        // Properly signed, but not for a version: refused as well.
        assert!(check_signed_version(&signature, &Version::new(1, 3, 0)).is_err());
    }

    #[test]
    fn version_comparison() {
        let newer = |a, b| is_newer(&parse_version(a).unwrap(), &parse_version(b).unwrap());
        assert!(newer("1.2.1", "1.2.0") && newer("v1.10.0", "1.9.9") && newer("2.0.0", "1.99.0"));
        assert!(!newer("1.2.0", "1.2.0") && !newer("1.1.9", "1.2.0"));
        assert!(newer("1.3.0", "1.3.0-beta.2") && newer("1.3.0-beta.10", "1.3.0-beta.2"));
        assert!(!newer("1.2.0+build.5", "1.2.0"));
        assert!(parse_version("latest").is_err());
    }

    #[test]
    fn reads_tauris_latest_json() {
        let body = |url: &str| {
            json!({
                "version": "v1.3.0",
                "platforms": { "windows-x86_64": { "url": url, "signature": "c2ln" } }
            })
            .to_string()
        };
        let release = parse_release(&body("https://example.com/setup.exe")).unwrap();
        assert_eq!(release.version, Version::new(1, 3, 0));
        assert_eq!(release.signature, "c2ln");
        assert!(parse_release(&body("http://example.com/setup.exe")).is_err());
        assert!(parse_release(r#"{"version":"1.3.0","platforms":{}}"#).is_err());
        assert!(parse_release("<html>").is_err());
    }

    #[test]
    fn states_have_electrons_shapes() {
        assert_eq!(
            State::Plain("none").json(),
            json!({ "status": "none", "version": VERSION })
        );
        assert_eq!(
            State::Downloading {
                next: "9.0.0".into(),
                percent: 40
            }
            .json(),
            json!({ "status": "downloading", "version": VERSION, "next": "9.0.0", "percent": 40 })
        );
        assert_eq!(
            State::Ready {
                next: "9.0.0".into()
            }
            .json(),
            json!({ "status": "ready", "version": VERSION, "next": "9.0.0" })
        );
    }

    #[test]
    fn waits_out_the_rest_of_a_minute_across_the_tick_wrap() {
        assert_eq!(wait_left(90_000, 30_000), Duration::ZERO);
        assert_eq!(wait_left(50_000, 30_000), Duration::from_secs(40));
        assert_eq!(wait_left(5_000, u32::MAX - 14_999), Duration::from_secs(40));
    }
}
