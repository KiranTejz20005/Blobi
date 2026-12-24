//! Port of `main/ipc/limits.ts`. Plan limits for AI coding tools: the same percentages Claude
//! Code's /usage, Codex's /status and Cursor's usage panel show. Each is read with the login that
//! tool already keeps on disk (read-only); tokens never leave this process except to their own
//! provider. No token refresh here: refreshing rotates the token the tool itself relies on.
use super::diff::now_ms;
use super::{home_dir, HOST};
use blobi_core::{json, Router, SharedHost, Store, Value};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::Map;
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Checks closer than this reuse the last good reading outright. Short enough that opening the
/// notch after a while shows a fresh number, long enough that opening and closing it fast does
/// not call the providers each time.
const MIN_GAP: i64 = 20_000;
/// A tool that could not be read is left alone for longer after each failure in a row (1, 2, 5,
/// 10, then 30 minutes), and asked again normally once it answers (after CatNotch, MIT).
const BACKOFF: [i64; 5] = [60_000, 2 * 60_000, 5 * 60_000, 10 * 60_000, 30 * 60_000];

/// Names a window by its length, so every provider reads the same way.
pub(crate) fn window_label(seconds: f64) -> &'static str {
    if seconds <= 86400.0 {
        "SESSION"
    } else if seconds <= 7.0 * 86400.0 {
        "WEEK"
    } else {
        "MONTH"
    }
}

fn clamp(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 100.0)
}

fn limit(label: &str, used: f64, resets_at: Value) -> Value {
    json!({"label": label, "used": used, "resetsAt": resets_at})
}

fn ok(name: &str, limits: Vec<Value>) -> Value {
    json!({"name": name, "limits": limits})
}
fn err(name: &str, kind: &str) -> Value {
    json!({"name": name, "error": kind})
}

fn iso_from_ms(ms: i64) -> Option<String> {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|d| d.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
}

// ---- providers' response shapes --------------------------------------------------------

pub(crate) fn parse_claude(body: &Value) -> Vec<Value> {
    let mut v = vec![];
    for (key, label) in [("five_hour", "SESSION"), ("seven_day", "WEEK")] {
        if let Some(w) = body.get(key).filter(|w| !w.is_null()) {
            v.push(limit(
                label,
                clamp(w.get("utilization")),
                w.get("resets_at").cloned().unwrap_or(Value::Null),
            ));
        }
    }
    v
}

/// Plans differ: Go has one 30-day window, Plus and Pro a 5-hour and a weekly one.
pub(crate) fn parse_codex(body: &Value) -> Vec<Value> {
    ["primary_window", "secondary_window"]
        .iter()
        .filter_map(|k| {
            body.pointer(&format!("/rate_limit/{k}"))
                .filter(|w| !w.is_null())
        })
        .map(|w| {
            let resets = w
                .get("reset_at")
                .and_then(Value::as_f64)
                .filter(|r| *r != 0.0)
                .and_then(|r| iso_from_ms((r * 1000.0) as i64));
            limit(
                window_label(
                    w.get("limit_window_seconds")
                        .and_then(Value::as_f64)
                        .unwrap_or(f64::NAN),
                ),
                clamp(w.get("used_percent")),
                resets.map(Value::from).unwrap_or(Value::Null),
            )
        })
        .collect()
}

fn epoch_ms(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64().filter(|f| f.is_finite()),
        Value::String(s) if !s.trim().is_empty() => {
            if let Ok(n) = s.trim().parse::<f64>() {
                if n.is_finite() {
                    return Some(n);
                }
            }
            chrono::DateTime::parse_from_rfc3339(s.trim())
                .ok()
                .map(|d| d.timestamp_millis() as f64)
        }
        _ => None,
    }
}

/// Cursor's included usage: a weekly pool on current plans, or Cursor-models / other-models pools
/// on legacy ones, surfaced as the same SESSION / WEEK / MONTH chips Claude and Codex use.
pub(crate) fn parse_cursor_limits(body: &Value, plan_info: Option<&Value>) -> Vec<Value> {
    if body.get("enabled") == Some(&Value::Bool(false)) {
        return vec![];
    }
    let plan = body
        .get("planUsage")
        .filter(|v| !v.is_null())
        .or_else(|| body.pointer("/individualUsage/plan"));
    let Some(plan) = plan.filter(|p| !p.is_null() && p.get("enabled") != Some(&Value::Bool(false)))
    else {
        return vec![];
    };

    let start = epoch_ms(body.get("billingCycleStart"));
    let end = epoch_ms(body.get("billingCycleEnd"))
        .or_else(|| epoch_ms(plan_info.and_then(|p| p.pointer("/planInfo/includedUsageResetsAt"))));
    let resets_at = end
        .and_then(|e| iso_from_ms(e as i64))
        .map(Value::from)
        .unwrap_or(Value::Null);
    let seconds = match (start, end) {
        (Some(s), Some(e)) => Some((e - s) / 1000.0),
        _ => None,
    };

    let period = plan_info.and_then(|p| p.pointer("/planInfo/includedUsagePeriod"));
    let weekly = period == Some(&json!("INCLUDED_USAGE_PERIOD_WEEKLY"))
        || period == Some(&json!(2))
        || seconds
            .map(|s| s > 86_400.0 && s <= 7.5 * 86_400.0)
            .unwrap_or(false);

    let num = |k: &str| plan.get(k).and_then(Value::as_f64);
    let (auto, api, total) = (
        num("autoPercentUsed"),
        num("apiPercentUsed"),
        num("totalPercentUsed"),
    );

    if weekly {
        return match total.or(auto) {
            None => vec![],
            Some(used) => vec![limit("WEEK", used.clamp(0.0, 100.0), resets_at)],
        };
    }
    // Legacy dual pool: Cursor models as the short chip, other models as the week chip.
    let label = seconds.map(window_label).unwrap_or("MONTH");
    let mut limits = vec![];
    if let Some(primary) = auto.or(total) {
        limits.push(limit(
            if api.is_some() { "SESSION" } else { label },
            primary.clamp(0.0, 100.0),
            resets_at.clone(),
        ));
    }
    if let Some(api) = api {
        limits.push(limit("WEEK", api.clamp(0.0, 100.0), resets_at));
    }
    limits
}

/// Account id for the dashboard cookie: the tail of the JWT `sub` after `|`.
pub(crate) fn cursor_user_id(jwt: &str) -> Option<String> {
    use base64::Engine;
    let payload = jwt.split('.').nth(1)?;
    let norm: String = payload
        .trim_end_matches('=')
        .chars()
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            c => c,
        })
        .collect();
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(norm)
        .ok()?;
    let v: Value = serde_json::from_slice(&bytes).ok()?;
    let sub = match v.get("sub") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(o) => o.to_string(),
    };
    Some(match sub.rfind('|') {
        Some(i) => sub[i + 1..].to_string(),
        None => sub,
    })
}

// ---- cache ----------------------------------------------------------------------------

/// Last good readings per tool, kept on disk too so a restart shows numbers at once instead of
/// "unavailable" while the endpoint is rate-limiting.
pub(crate) struct Limits {
    dir: PathBuf,
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    last_good: HashMap<String, (i64, Value)>,
    blocked_until: HashMap<String, i64>,
    /// Failed checks in a row, for the back-off.
    failures: HashMap<String, usize>,
    loaded: bool,
}

impl Limits {
    pub(crate) fn new(dir: PathBuf) -> Self {
        Limits {
            dir,
            inner: Mutex::new(Inner::default()),
        }
    }

    fn cache_file(&self) -> PathBuf {
        self.dir.join("limits-cache.json")
    }

    async fn load_cache(&self) {
        {
            let mut i = self.inner.lock();
            if i.loaded {
                return;
            }
            i.loaded = true;
        }
        let Ok(text) = tokio::fs::read_to_string(self.cache_file()).await else {
            return;
        };
        let Ok(Value::Object(saved)) = serde_json::from_str::<Value>(&text) else {
            return;
        };
        let mut i = self.inner.lock();
        for (name, entry) in saved {
            let at = entry.get("at").and_then(Value::as_i64).unwrap_or(0);
            if let Some(value) = entry.get("value").cloned() {
                i.last_good.entry(name).or_insert((at, value));
            }
        }
    }

    async fn save_cache(&self) {
        let map: Map<String, Value> = self
            .inner
            .lock()
            .last_good
            .iter()
            .map(|(k, (at, v))| (k.clone(), json!({"at": at, "value": v})))
            .collect();
        let _ = tokio::fs::create_dir_all(&self.dir).await;
        let _ = tokio::fs::write(self.cache_file(), Value::Object(map).to_string()).await;
    }

    /// A failed or rate-limited check shows the last good reading instead of an error, and checks
    /// closer than MIN_GAP reuse it. `force`: someone pressed retry, so the back-off is skipped.
    pub(crate) async fn cached<F, Fut>(&self, name: &str, read: F, force: bool) -> Option<Value>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Option<Value>>,
    {
        self.load_cache().await;
        let previous = self.inner.lock().last_good.get(name).cloned();
        if let Some((at, v)) = &previous {
            if now_ms() - at < MIN_GAP {
                return Some(v.clone());
            }
        }
        let blocked = self
            .inner
            .lock()
            .blocked_until
            .get(name)
            .copied()
            .unwrap_or(0)
            > now_ms();
        if !force && blocked {
            return Some(
                previous
                    .map(|p| p.1)
                    .unwrap_or_else(|| err(name, "unavailable")),
            );
        }
        let value = read().await;
        if let Some(v) = &value {
            if v.get("limits").is_some() {
                {
                    let mut i = self.inner.lock();
                    i.failures.remove(name);
                    i.blocked_until.remove(name);
                    i.last_good.insert(name.to_string(), (now_ms(), v.clone()));
                }
                self.save_cache().await;
                return value;
            }
            if v.get("error") == Some(&json!("unavailable")) {
                let mut i = self.inner.lock();
                let n = i.failures.entry(name.to_string()).or_insert(0);
                let wait = BACKOFF[(*n).min(BACKOFF.len() - 1)];
                *n += 1;
                i.blocked_until.insert(name.to_string(), now_ms() + wait);
            }
        }
        // A signed-out tool (None) drops out; any other failure keeps the last reading.
        match (&value, previous) {
            (Some(_), Some(p)) => Some(p.1),
            _ => value,
        }
    }
}

/// The reading as shown: when it was taken (`at`), whether it is an older one shown because the
/// check failed or was held back (`stale`), and any window whose reset time has passed shown as
/// empty, since the old percent no longer holds.
pub(crate) fn with_age(limits: &Limits, name: &str, value: Value, asked_at: i64) -> Value {
    let Value::Object(mut m) = value else {
        return value;
    };
    if let Some((at, good)) = limits.inner.lock().last_good.get(name) {
        if good.get("limits") == m.get("limits") {
            m.insert("at".into(), json!(at));
            m.insert("stale".into(), json!(*at < asked_at - MIN_GAP));
        }
    }
    let now = now_ms();
    if let Some(Value::Array(list)) = m.get_mut("limits") {
        for l in list {
            let passed = l
                .get("resetsAt")
                .and_then(Value::as_str)
                .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
                .is_some_and(|t| t.timestamp_millis() <= now);
            if passed {
                l["used"] = json!(0.0);
                l["resetsAt"] = Value::Null;
            }
        }
    }
    Value::Object(m)
}

// ---- fetching -------------------------------------------------------------------------

fn read_json(rel: &str) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(home_dir().join(rel)).ok()?).ok()
}

static HTTP: Lazy<reqwest::Client> = Lazy::new(|| {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .unwrap()
});

/// Fetches with the tool's token; None when that tool is not signed in (or unreachable).
async fn fetch_limits<Fut>(
    name: &str,
    request: Fut,
    parse: fn(&Value) -> Vec<Value>,
) -> Option<Value>
where
    Fut: Future<Output = Option<reqwest::Response>>,
{
    let response = request.await?;
    let status = response.status().as_u16();
    if status == 401 || status == 403 {
        return Some(err(name, "expired"));
    }
    if !response.status().is_success() {
        return Some(err(name, "unavailable"));
    }
    match response.json::<Value>().await {
        Ok(body) => Some(ok(name, parse(&body))),
        Err(_) => Some(err(name, "unavailable")),
    }
}

async fn claude_request() -> Option<reqwest::Response> {
    let creds = read_json(".claude/.credentials.json")?;
    let token = creds
        .pointer("/claudeAiOauth/accessToken")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())?
        .to_string();
    HTTP.get("https://api.anthropic.com/api/oauth/usage")
        .header("Authorization", format!("Bearer {token}"))
        .header("anthropic-beta", "oauth-2025-04-20")
        .send()
        .await
        .ok()
}

async fn codex_request() -> Option<reqwest::Response> {
    let auth = read_json(".codex/auth.json")?;
    let tokens = auth.get("tokens")?;
    let token = tokens
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())?
        .to_string();
    let mut req = HTTP
        .get("https://chatgpt.com/backend-api/wham/usage")
        .header("Authorization", format!("Bearer {token}"))
        .header("User-Agent", "codex_cli_rs");
    if let Some(account) = tokens.get("account_id").and_then(Value::as_str) {
        req = req.header("chatgpt-account-id", account);
    }
    req.send().await.ok()
}

fn appdata() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join("AppData").join("Roaming"))
}

/// Cursor keeps its OAuth token in the editor's global-state SQLite, same path VS Code uses.
fn cursor_state_db() -> PathBuf {
    let base = if cfg!(target_os = "macos") {
        home_dir().join("Library").join("Application Support")
    } else if cfg!(windows) {
        appdata()
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join(".config"))
    };
    base.join("Cursor")
        .join("User")
        .join("globalStorage")
        .join("state.vscdb")
}

fn cursor_auth_json() -> PathBuf {
    if cfg!(windows) {
        appdata().join("Cursor").join("auth.json")
    } else if cfg!(target_os = "macos") {
        home_dir().join(".cursor").join("auth.json")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join(".config"))
            .join("cursor")
            .join("auth.json")
    }
}

/// Read in place; only where that cannot be done, from a copy: the file can be large.
fn read_state_token(file: &Path, tmp_dir: &Path) -> Option<String> {
    if !file.exists() {
        return None;
    }
    if let Some(token) = state_token_in(file) {
        return usable(token);
    }
    // One at a time: they would share the copy.
    static COPYING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _copying = COPYING.lock().unwrap_or_else(|e| e.into_inner());
    let copy = tmp_dir.join(format!("desknotch-cursor-{}.vscdb", std::process::id()));
    let side = |p: &Path, s: &str| PathBuf::from(format!("{}{s}", p.display()));
    let result = (|| {
        std::fs::copy(file, &copy).ok()?;
        for suffix in ["-wal", "-shm"] {
            let src = side(file, suffix);
            if src.exists() {
                let _ = std::fs::copy(&src, side(&copy, suffix));
            }
        }
        state_token_in(&copy)
    })();
    for p in [copy.clone(), side(&copy, "-wal"), side(&copy, "-shm")] {
        let _ = std::fs::remove_file(p);
    }
    result.and_then(usable)
}

/// The token as it is stored; None also when the database cannot be read.
fn state_token_in(file: &Path) -> Option<String> {
    let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY;
    let db = rusqlite::Connection::open_with_flags(file, flags).ok()?;
    let v: rusqlite::types::Value = db
        .query_row(
            "SELECT value FROM ItemTable WHERE key = 'cursorAuth/accessToken'",
            [],
            |r| r.get(0),
        )
        .ok()?;
    match v {
        rusqlite::types::Value::Text(s) => Some(s),
        rusqlite::types::Value::Blob(b) => Some(String::from_utf8_lossy(&b).into_owned()),
        _ => None,
    }
}

fn usable(token: String) -> Option<String> {
    // Some builds store the JWT as UTF-16; reading as UTF-8 puts a null after every char.
    let token = token.replace('\0', "");
    (!token.is_empty() && !token.starts_with("cursor-safe-storage:")).then_some(token)
}

fn read_cursor_access_token() -> Option<String> {
    if let Ok(text) = std::fs::read_to_string(cursor_auth_json()) {
        if let Ok(auth) = serde_json::from_str::<Value>(&text) {
            if let Some(t) = auth
                .get("accessToken")
                .and_then(Value::as_str)
                .filter(|t| !t.is_empty() && !t.starts_with("cursor-safe-storage:"))
            {
                return Some(t.to_string());
            }
        }
    }
    read_state_token(&cursor_state_db(), &std::env::temp_dir())
}

async fn cursor_read() -> Option<Value> {
    let token = tokio::task::spawn_blocking(read_cursor_access_token)
        .await
        .ok()
        .flatten()?;
    let post = |url: &'static str| {
        HTTP.post(url)
            .header("Authorization", format!("Bearer {token}"))
            .header("Content-Type", "application/json")
            .header("Connect-Protocol-Version", "1")
            .body("{}")
            .send()
    };
    let unavailable = || Some(err("Cursor", "unavailable"));
    let (period_res, plan_res) = tokio::join!(
        post("https://api2.cursor.sh/aiserver.v1.DashboardService/GetCurrentPeriodUsage"),
        post("https://api2.cursor.sh/aiserver.v1.DashboardService/GetPlanInfo")
    );
    let (Ok(period_res), Ok(plan_res)) = (period_res, plan_res) else {
        return unavailable();
    };

    let ps = period_res.status().as_u16();
    if ps == 401 || ps == 403 {
        return Some(err("Cursor", "expired"));
    }
    if period_res.status().is_success() {
        if let Ok(period) = period_res.json::<Value>().await {
            let plan_info = if plan_res.status().is_success() {
                plan_res.json::<Value>().await.ok()
            } else {
                None
            };
            let limits = parse_cursor_limits(&period, plan_info.as_ref());
            if !limits.is_empty() {
                return Some(ok("Cursor", limits));
            }
        }
    }
    // Dashboard summary is a fallback when the application service drifts or rejects the account.
    let Some(user_id) = cursor_user_id(&token).filter(|u| !u.is_empty()) else {
        return unavailable();
    };
    let Ok(summary) = HTTP
        .get("https://cursor.com/api/usage-summary")
        .header(
            "Cookie",
            format!("WorkosCursorSessionToken={user_id}%3A%3A{token}"),
        )
        .send()
        .await
    else {
        return unavailable();
    };
    let ss = summary.status().as_u16();
    if ss == 401 || ss == 403 {
        return Some(err("Cursor", "expired"));
    }
    if !summary.status().is_success() {
        return unavailable();
    }
    let Ok(body) = summary.json::<Value>().await else {
        return unavailable();
    };
    let limits = parse_cursor_limits(&body, None);
    if limits.is_empty() {
        unavailable()
    } else {
        Some(ok("Cursor", limits))
    }
}

// ---- consent --------------------------------------------------------------------------

static ASKING: Lazy<tokio::sync::Mutex<()>> = Lazy::new(|| tokio::sync::Mutex::new(()));

async fn ask_consent(store: &Store) -> bool {
    use rfd::{AsyncMessageDialog, MessageButtons, MessageDialogResult, MessageLevel};
    let res = AsyncMessageDialog::new()
        .set_level(MessageLevel::Info)
        .set_title("Blobi")
        .set_description(
            "Show your Claude, Codex and Cursor usage?\n\n\
             Blobi uses the sign-in Claude Code, Codex and Cursor already keep on this PC, only to ask Anthropic, OpenAI or Cursor for your usage. \
             Nothing is stored or sent anywhere else. You can turn this off in Settings.",
        )
        .set_buttons(MessageButtons::OkCancelCustom("Allow".into(), "Not now".into()))
        .show()
        .await;
    let allowed = matches!(res, MessageDialogResult::Ok)
        || matches!(&res, MessageDialogResult::Custom(s) if s == "Allow");
    store.set("aiConsent", json!(allowed));
    if !allowed {
        // Declined: the AI readings go away, so switching them back on is how to be asked again.
        store.update_settings(|o| {
            o.insert("showAiUsage".into(), json!(false));
            if o.get("collapsedRight") == Some(&json!("ai")) {
                o.insert("collapsedRight".into(), json!("time"));
            }
        });
        if let Some(h) = HOST.get() {
            h.emit_all(
                "store:changed",
                vec![json!("settings"), store.get("settings")],
            );
        }
    }
    allowed
}

/// Whether the logins may be read now, asking first when the user wants AI usage but has not said
/// yes: on first use, or after switching it back on.
async fn consented(store: &Store) -> bool {
    let check = || {
        let consent = store.get("aiConsent");
        if consent == json!(true) {
            return Some(true);
        }
        let settings = store.get("settings");
        let wants = consent.is_null()
            || settings.get("showAiUsage") == Some(&json!(true))
            || settings.get("collapsedRight") == Some(&json!("ai"));
        if wants {
            None
        } else {
            Some(false)
        }
    };
    if let Some(r) = check() {
        return r;
    }
    // Every notch shares the one question.
    let _g = ASKING.lock().await;
    if let Some(r) = check() {
        return r;
    }
    ask_consent(store).await
}

/// Whether any supported tool has a sign-in on this PC. Only existence is checked here, never
/// contents, so nobody is asked about a tool they do not use.
fn signed_in() -> bool {
    [".claude/.credentials.json", ".codex/auth.json"]
        .iter()
        .any(|f| home_dir().join(f).exists())
        || cursor_state_db().exists()
        || cursor_auth_json().exists()
}

pub fn register(r: &mut Router, host: SharedHost, store: Arc<Store>) {
    let limits = Arc::new(Limits::new(host.user_data_dir()));
    r.handle("ai:limits", move |_, a| {
        let (limits, store) = (limits.clone(), store.clone());
        async move {
            let force = a.first() == Some(&Value::Bool(true));
            if !signed_in() || !consented(&store).await {
                return Ok(json!([]));
            }
            let asked_at = now_ms();
            let (c, x, u) = tokio::join!(
                limits.cached(
                    "Claude",
                    || fetch_limits("Claude", claude_request(), parse_claude),
                    force
                ),
                limits.cached(
                    "Codex",
                    || fetch_limits("Codex", codex_request(), parse_codex),
                    force
                ),
                limits.cached("Cursor", cursor_read, force)
            );
            let named = [("Claude", c), ("Codex", x), ("Cursor", u)];
            Ok(Value::Array(
                named
                    .into_iter()
                    .filter_map(|(n, v)| Some(with_age(&limits, n, v?, asked_at)))
                    .collect(),
            ))
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn tmp() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn window_names() {
        assert_eq!(window_label(18000.0), "SESSION");
        assert_eq!(window_label(7.0 * 86400.0), "WEEK");
        assert_eq!(window_label(30.0 * 86400.0), "MONTH");
    }

    #[test]
    fn claude_and_codex_bodies() {
        let c = parse_claude(
            &json!({"five_hour": {"utilization": 130.5, "resets_at": "2025-01-01T00:00:00Z"}, "seven_day": {"utilization": 12}}),
        );
        assert_eq!(
            c,
            vec![
                json!({"label":"SESSION","used":100.0,"resetsAt":"2025-01-01T00:00:00Z"}),
                json!({"label":"WEEK","used":12.0,"resetsAt":null})
            ]
        );
        let x = parse_codex(
            &json!({"rate_limit": {"primary_window": {"limit_window_seconds": 18000, "used_percent": 40, "reset_at": 1735689600}, "secondary_window": null}}),
        );
        assert_eq!(
            x,
            vec![json!({"label":"SESSION","used":40.0,"resetsAt":"2025-01-01T00:00:00.000Z"})]
        );
    }

    #[test]
    fn cursor_weekly_and_legacy_pools() {
        let weekly = parse_cursor_limits(
            &json!({"billingCycleStart": "1735689600000", "billingCycleEnd": 1736294400000i64, "planUsage": {"totalPercentUsed": 33.5, "autoPercentUsed": 1}}),
            None,
        );
        assert_eq!(
            weekly,
            vec![json!({"label":"WEEK","used":33.5,"resetsAt":"2025-01-08T00:00:00.000Z"})]
        );
        let legacy = parse_cursor_limits(
            &json!({"planUsage": {"autoPercentUsed": 10, "apiPercentUsed": 20}}),
            None,
        );
        assert_eq!(
            legacy
                .iter()
                .map(|l| l["label"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["SESSION", "WEEK"]
        );
        let month = parse_cursor_limits(
            &json!({"billingCycleStart": 0, "billingCycleEnd": 2592000000i64, "individualUsage": {"plan": {"totalPercentUsed": 5}}}),
            None,
        );
        assert_eq!(month[0]["label"], "MONTH");
        assert!(parse_cursor_limits(&json!({"enabled": false, "planUsage": {}}), None).is_empty());
        assert!(parse_cursor_limits(&json!({"planUsage": {"enabled": false}}), None).is_empty());
        let by_period = parse_cursor_limits(
            &json!({"planUsage": {"autoPercentUsed": 7}}),
            Some(&json!({"planInfo": {"includedUsagePeriod": 2}})),
        );
        assert_eq!(by_period[0]["label"], "WEEK");
    }

    #[test]
    fn cursor_user_id_from_jwt_sub() {
        use base64::Engine;
        let payload =
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(r#"{"sub":"auth0|user_123"}"#);
        assert_eq!(
            cursor_user_id(&format!("h.{payload}.s")).as_deref(),
            Some("user_123")
        );
        assert_eq!(cursor_user_id("garbage"), None);
    }

    #[tokio::test]
    async fn back_off_grows_with_each_failure_and_ends_with_an_answer() {
        let dir = tmp();
        let l = Limits::new(dir.path().to_path_buf());
        let fail = || async { Some(err("Codex", "unavailable")) };
        for (n, wait) in BACKOFF.iter().chain([BACKOFF[4]].iter()).enumerate() {
            l.cached("Codex", fail, true).await;
            let until = l.inner.lock().blocked_until["Codex"];
            assert!((until - now_ms() - wait).abs() < 5_000, "failure {n}");
        }
        l.cached("Codex", || async { Some(ok("Codex", vec![])) }, true)
            .await;
        let i = l.inner.lock();
        assert!(!i.failures.contains_key("Codex") && !i.blocked_until.contains_key("Codex"));
    }

    #[tokio::test]
    async fn readings_carry_their_age_and_a_passed_reset_shows_empty() {
        let dir = tmp();
        let past = "2020-01-01T00:00:00Z";
        let good = ok(
            "Claude",
            vec![
                limit("SESSION", 70.0, json!(past)),
                limit("WEEK", 20.0, Value::Null),
            ],
        );
        std::fs::write(
            dir.path().join("limits-cache.json"),
            json!({"Claude": {"at": 1000, "value": good}}).to_string(),
        )
        .unwrap();
        let l = Limits::new(dir.path().to_path_buf());
        let asked = now_ms();
        let shown = l
            .cached(
                "Claude",
                || async { Some(err("Claude", "unavailable")) },
                false,
            )
            .await
            .unwrap();
        let v = with_age(&l, "Claude", shown, asked);
        assert_eq!(
            (v["at"].as_i64(), v["stale"].as_bool()),
            (Some(1000), Some(true))
        );
        assert_eq!(
            (
                v["limits"][0]["used"].as_f64(),
                v["limits"][0]["resetsAt"].is_null()
            ),
            (Some(0.0), true)
        );
        assert_eq!(v["limits"][1]["used"], 20.0);
        let fresh = l
            .cached(
                "Claude",
                || async { Some(ok("Claude", vec![limit("WEEK", 5.0, Value::Null)])) },
                true,
            )
            .await
            .unwrap();
        assert_eq!(with_age(&l, "Claude", fresh, asked)["stale"], false);
        // An error is shown as it is.
        assert!(with_age(&l, "Nobody", err("Nobody", "expired"), asked)
            .get("at")
            .is_none());
    }

    #[tokio::test]
    async fn cache_reuses_recent_reading_and_persists_it() {
        let dir = tmp();
        let calls = Arc::new(AtomicUsize::new(0));
        let l = Limits::new(dir.path().to_path_buf());
        let c = calls.clone();
        let read = move || {
            let c = c.clone();
            async move {
                c.fetch_add(1, Ordering::SeqCst);
                Some(ok("Claude", vec![limit("SESSION", 10.0, Value::Null)]))
            }
        };
        let a = l.cached("Claude", read.clone(), false).await.unwrap();
        let b = l.cached("Claude", read, false).await.unwrap();
        assert_eq!(a, b);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        // A new process shows the saved reading at once (it is recent, so no call is made).
        let l2 = Limits::new(dir.path().to_path_buf());
        let c2 = calls.clone();
        let again = l2
            .cached(
                "Claude",
                move || async move {
                    c2.fetch_add(1, Ordering::SeqCst);
                    None
                },
                false,
            )
            .await
            .unwrap();
        assert_eq!(again, a);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn failures_keep_last_reading_back_off_and_signed_out_drops_out() {
        let dir = tmp();
        let good = ok("Codex", vec![limit("WEEK", 50.0, Value::Null)]);
        std::fs::write(
            dir.path().join("limits-cache.json"),
            json!({"Codex": {"at": 0, "value": good}}).to_string(),
        )
        .unwrap();
        let l = Limits::new(dir.path().to_path_buf());
        // Expired login: the old reading stays.
        assert_eq!(
            l.cached("Codex", || async { Some(err("Codex", "expired")) }, false)
                .await
                .unwrap(),
            good
        );
        // Unavailable: old reading stays and the tool is left alone for a while.
        assert_eq!(
            l.cached(
                "Codex",
                || async { Some(err("Codex", "unavailable")) },
                false
            )
            .await
            .unwrap(),
            good
        );
        let calls = Arc::new(AtomicUsize::new(0));
        let c = calls.clone();
        let blocked = l
            .cached(
                "Codex",
                move || async move {
                    c.fetch_add(1, Ordering::SeqCst);
                    None
                },
                false,
            )
            .await
            .unwrap();
        assert_eq!(blocked, good);
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        // Retry skips the back-off; a signed-out tool (None) drops out entirely.
        assert_eq!(l.cached("Codex", || async { None }, true).await, None);
        // Never read before and unavailable while backing off.
        assert_eq!(
            l.cached(
                "Nobody",
                || async { Some(err("Nobody", "unavailable")) },
                false
            )
            .await
            .unwrap(),
            err("Nobody", "unavailable")
        );
        assert_eq!(
            l.cached("Nobody", || async { None }, false).await.unwrap(),
            err("Nobody", "unavailable")
        );
    }

    #[test]
    fn cursor_state_db_token_is_read_from_a_copy() {
        let dir = tmp();
        let db = dir.path().join("state.vscdb");
        {
            let c = rusqlite::Connection::open(&db).unwrap();
            c.execute_batch("CREATE TABLE ItemTable (key TEXT UNIQUE, value BLOB); INSERT INTO ItemTable VALUES ('cursorAuth/accessToken', 'tok-123');").unwrap();
        }
        assert_eq!(
            read_state_token(&db, dir.path()).as_deref(),
            Some("tok-123")
        );
        assert!(read_state_token(&dir.path().join("missing.vscdb"), dir.path()).is_none());
        {
            let c = rusqlite::Connection::open(&db).unwrap();
            c.execute("UPDATE ItemTable SET value = 'cursor-safe-storage:abc'", [])
                .unwrap();
        }
        assert!(read_state_token(&db, dir.path()).is_none());
    }
}
