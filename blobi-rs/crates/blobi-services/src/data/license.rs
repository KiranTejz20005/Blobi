//! Port of `main/license.ts`: Windows desktop license and entitlement service.
//!
//! * Never an unencrypted flag on disk: the cache is DPAPI-protected.
//! * Machine-bound fingerprint (SHA-256 of HKLM MachineGuid).
//! * Conservative 7-day offline grace, not extendable without the network.
//! * Immediate revocation on online revalidation (401/403).

use super::dpapi;
use super::provider::{is_windows_store, PurchaseProvider};
use chrono::{TimeZone, Utc};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// `shared/config/openSource.ts`: when true everything is unlocked.
pub const OPEN_SOURCE: bool = true;
/// `PRICING_CONFIG.OFFLINE_GRACE_PERIOD_MS` (7 days).
pub const OFFLINE_GRACE_PERIOD_MS: i64 = 7 * 24 * 60 * 60 * 1000;
const EARLY_BIRD_MAX_SLOTS: i64 = 25;
const EARLY_BIRD_PRICE_IN_CENTS: i64 = 9900;
const CURRENCY: &str = "INR";
const EARLY_BIRD_DISPLAY_PRICE: &str = "₹99";
const STANDARD_DISPLAY_PRICE: &str = "₹399";
const PRODUCT_SLUG: &str = "pro_lifetime";
const REVALIDATE_EVERY: Duration = Duration::from_secs(4 * 60 * 60);

pub fn http() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent(concat!("Blobi/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("http client")
    })
}

fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

/// `new Date(ms).toISOString()`.
fn iso(ms: i64) -> String {
    Utc.timestamp_millis_opt(ms)
        .single()
        .unwrap_or_default()
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}

fn parse_iso(s: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|d| d.timestamp_millis())
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DesktopLicenseState {
    pub plan: String,
    pub is_pro: bool,
    pub user_email: Option<String>,
    pub user_id: Option<String>,
    pub source: Option<String>,
    pub is_offline_grace: bool,
    pub grace_expires_at: Option<String>,
    pub device_id: String,
    pub last_checked_at: Option<String>,
}

impl DesktopLicenseState {
    fn free(device_id: String, last_checked_at: Option<String>) -> Self {
        Self {
            plan: "free".into(),
            is_pro: false,
            user_email: None,
            user_id: None,
            source: None,
            is_offline_grace: false,
            grace_expires_at: None,
            device_id,
            last_checked_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CachePayload {
    user_id: String,
    user_email: String,
    plan: String,
    source: String,
    device_id: String,
    last_online_validation: i64,
    grace_until: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    signed_token: Option<Value>,
}

pub struct LicenseService {
    state: Mutex<DesktopLicenseState>,
    token: Mutex<Option<String>>,
    api_url: String,
    user_data: PathBuf,
    open_source: bool,
    dodo: PurchaseProvider,
    store: PurchaseProvider,
    windows_store: bool,
}

/// `HKLM\SOFTWARE\Microsoft\Cryptography\MachineGuid`, or the COMPUTERNAME/USERNAME seed.
pub fn hardware_device_id() -> String {
    let raw = machine_guid().unwrap_or_default();
    let raw = raw.trim();
    let seed = if raw.is_empty() {
        format!(
            "{}-{}",
            std::env::var("COMPUTERNAME")
                .ok()
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "pc".into()),
            std::env::var("USERNAME")
                .ok()
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "user".into())
        )
    } else {
        raw.to_string()
    };
    hash_seed(&seed)
}

pub fn hash_seed(seed: &str) -> String {
    Sha256::digest(seed.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(windows)]
fn machine_guid() -> Option<String> {
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY};
    use winreg::RegKey;
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(
            r"SOFTWARE\Microsoft\Cryptography",
            KEY_READ | KEY_WOW64_64KEY,
        )
        .ok()?
        .get_value::<String, _>("MachineGuid")
        .ok()
}
#[cfg(not(windows))]
fn machine_guid() -> Option<String> {
    None
}

impl LicenseService {
    pub fn new(api_url: Option<String>, user_data: PathBuf) -> Self {
        let env = |n: &str| std::env::var(n).ok().filter(|v| !v.is_empty());
        let api_url = api_url
            .filter(|v| !v.is_empty())
            .or_else(|| env("NEXT_PUBLIC_WEBSITE_URL"))
            .or_else(|| env("WEBSITE_URL"))
            .unwrap_or_else(|| "https://notchforyou.com".into());
        let windows_store = is_windows_store();
        Self {
            state: Mutex::new(DesktopLicenseState::free(String::new(), None)),
            token: Mutex::new(None),
            dodo: PurchaseProvider::dodo(Some(api_url.clone()), windows_store),
            store: PurchaseProvider::microsoft_store(Some(api_url.clone()), windows_store),
            api_url,
            user_data,
            open_source: OPEN_SOURCE,
            windows_store,
        }
    }

    /// Startup, synchronous half: device fingerprint and DPAPI cache.
    pub fn initialize_local(&self) {
        self.state.lock().device_id = hardware_device_id();
        self.load_decrypted_cache();
    }

    /// Startup, background half: 4-hourly revalidation and an initial one when a token is present.
    /// The sleep-resume hook is installed by [`start_background`].
    pub async fn run_revalidation_loop(self: Arc<Self>) {
        if self.token.lock().is_some() {
            let _ = self.revalidate().await;
        }
        let mut tick = tokio::time::interval(REVALIDATE_EVERY);
        tick.tick().await; // the first tick is immediate; the TS first fires after 4 h
        loop {
            tick.tick().await;
            let _ = self.revalidate().await;
        }
    }

    pub fn purchase_provider(&self) -> &PurchaseProvider {
        if self.windows_store {
            &self.store
        } else {
            &self.dodo
        }
    }

    pub fn device_id(&self) -> String {
        self.state.lock().device_id.clone()
    }

    pub fn api_url(&self) -> &str {
        &self.api_url
    }

    pub fn get_state(&self) -> DesktopLicenseState {
        if self.open_source {
            return DesktopLicenseState {
                plan: "pro_lifetime".into(),
                is_pro: true,
                device_id: self.state.lock().device_id.clone(),
                ..DesktopLicenseState::free(String::new(), None)
            };
        }
        self.state.lock().clone()
    }

    pub fn is_pro_unlocked(&self) -> bool {
        if self.open_source {
            return true;
        }
        let mut s = self.state.lock();
        if !s.is_pro {
            return false;
        }
        if s.is_offline_grace {
            if let Some(g) = s.grace_expires_at.as_deref().and_then(parse_iso) {
                if now_ms() > g {
                    s.is_pro = false;
                    s.plan = "free".into();
                    s.is_offline_grace = false;
                    return false;
                }
            }
        }
        true
    }

    fn cache_path(&self) -> PathBuf {
        self.user_data.join("license-dpapi-cache.dat")
    }

    fn remove_cache(&self) {
        let _ = std::fs::remove_file(self.cache_path());
    }

    fn load_decrypted_cache(&self) {
        let path = self.cache_path();
        if !path.exists() {
            return;
        }
        let result: Result<(), String> = (|| {
            let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
            let text = dpapi::decrypt_string(&self.user_data, &bytes)?;
            let cache: CachePayload = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            let now = now_ms();
            let mut s = self.state.lock();

            // Device binding: the cache cannot be copied to another PC.
            if !cache.device_id.is_empty() && cache.device_id != s.device_id {
                drop(s);
                let _ = std::fs::remove_file(&path);
                return Ok(());
            }

            let within_grace = now <= cache.grace_until;
            if cache.plan == "pro_lifetime" && within_grace {
                *s = DesktopLicenseState {
                    plan: "pro_lifetime".into(),
                    is_pro: true,
                    user_email: Some(cache.user_email),
                    user_id: Some(cache.user_id),
                    source: Some(cache.source),
                    is_offline_grace: now > cache.last_online_validation + 60 * 1000,
                    grace_expires_at: Some(iso(cache.grace_until)),
                    device_id: s.device_id.clone(),
                    last_checked_at: Some(iso(cache.last_online_validation)),
                };
            } else if !within_grace {
                s.plan = "free".into();
                s.is_pro = false;
                s.is_offline_grace = false;
            }
            Ok(())
        })();
        if result.is_err() {
            // Corrupt or tampered cache: delete and revert to Free.
            let _ = std::fs::remove_file(&path);
            let mut s = self.state.lock();
            s.plan = "free".into();
            s.is_pro = false;
        }
    }

    fn write_encrypted_cache(&self, payload: &CachePayload) {
        let path = self.cache_path();
        let res: Result<(), String> = (|| {
            let json = serde_json::to_string(payload).map_err(|e| e.to_string())?;
            let bytes = dpapi::encrypt_string(&self.user_data, &json)?;
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            std::fs::write(&path, bytes).map_err(|e| e.to_string())
        })();
        if let Err(e) = res {
            eprintln!("[license] Failed to write encrypted cache: {e}");
        }
    }

    pub async fn sign_in(&self, access_token: &str, user_email: &str, user_id: &str) -> bool {
        *self.token.lock() = Some(access_token.to_string());
        {
            let mut s = self.state.lock();
            s.user_email = Some(user_email.to_string());
            s.user_id = Some(user_id.to_string());
        }
        self.activate_on_server().await
    }

    pub async fn sign_out(&self) {
        let token = self.token.lock().clone();
        let (user_id, device_id) = {
            let s = self.state.lock();
            (s.user_id.clone(), s.device_id.clone())
        };
        if let (Some(token), Some(uid)) = (token, user_id) {
            if !uid.is_empty() {
                let _ = http()
                    .post(format!("{}/api/devices/deactivate", self.api_url))
                    .bearer_auth(token)
                    .json(&json!({ "deviceId": device_id }))
                    .send()
                    .await;
            }
        }
        *self.token.lock() = None;
        {
            let mut s = self.state.lock();
            let device_id = s.device_id.clone();
            *s = DesktopLicenseState::free(device_id, Some(iso(now_ms())));
        }
        self.remove_cache();
    }

    pub async fn revalidate(&self) -> bool {
        if self.token.lock().is_none() {
            return false;
        }
        self.activate_on_server().await
    }

    async fn activate_on_server(&self) -> bool {
        let Some(token) = self.token.lock().clone() else {
            return false;
        };
        let device_id = self.device_id();
        let body = json!({
            "deviceId": device_id,
            "deviceName": std::env::var("COMPUTERNAME").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "Windows PC".into()),
            "osVersion": "win32",
            "clientVersion": env!("CARGO_PKG_VERSION"),
        });
        let response = http()
            .post(format!("{}/api/devices/activate", self.api_url))
            .bearer_auth(&token)
            .json(&body)
            .send()
            .await;

        let outcome: Result<Option<bool>, ()> = match response {
            Err(_) => Err(()),
            Ok(resp) => {
                let status = resp.status();
                if !status.is_success() {
                    if status.as_u16() == 401 || status.as_u16() == 403 {
                        // Token or user revoked: revert to Free.
                        {
                            let mut s = self.state.lock();
                            s.is_pro = false;
                            s.plan = "free".into();
                        }
                        self.remove_cache();
                    }
                    Ok(Some(false))
                } else {
                    match resp.json::<Value>().await {
                        Err(_) => Err(()),
                        Ok(result) => self.apply_activation(&result).map_err(|_| ()),
                    }
                }
            }
        };

        match outcome {
            Ok(Some(v)) => return v,
            Ok(None) => {}
            // Network offline (or an unreadable reply): keep the offline grace if still valid.
            Err(()) => self.state.lock().is_offline_grace = true,
        }
        self.is_pro_unlocked()
    }

    /// `Ok(Some(true))` activated, `Ok(None)` the server said no (fall through), `Err` a malformed token.
    fn apply_activation(&self, result: &Value) -> Result<Option<bool>, ()> {
        let success = result
            .get("success")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let token = result.get("signedToken").filter(|t| !t.is_null());
        let (true, Some(token)) = (success, token) else {
            return Ok(None);
        };
        let source = token
            .get("payload")
            .and_then(|p| p.get("source"))
            .and_then(Value::as_str)
            .ok_or(())?
            .to_string();

        let now = now_ms();
        let grace_until = now + OFFLINE_GRACE_PERIOD_MS;
        let (user_id, user_email, device_id) = {
            let mut s = self.state.lock();
            *s = DesktopLicenseState {
                plan: "pro_lifetime".into(),
                is_pro: true,
                user_email: s.user_email.clone(),
                user_id: s.user_id.clone(),
                source: Some(source.clone()),
                is_offline_grace: false,
                grace_expires_at: Some(iso(grace_until)),
                device_id: s.device_id.clone(),
                last_checked_at: Some(iso(now)),
            };
            (
                s.user_id.clone().unwrap_or_default(),
                s.user_email.clone().unwrap_or_default(),
                s.device_id.clone(),
            )
        };

        self.write_encrypted_cache(&CachePayload {
            user_id,
            user_email,
            plan: "pro_lifetime".into(),
            source,
            device_id,
            last_online_validation: now,
            grace_until,
            signed_token: Some(token.clone()),
        });
        Ok(Some(true))
    }

    pub async fn list_devices(&self) -> Value {
        let Some(token) = self.token.lock().clone() else {
            return json!([]);
        };
        if let Ok(res) = http()
            .get(format!("{}/api/devices", self.api_url))
            .bearer_auth(token)
            .send()
            .await
        {
            if res.status().is_success() {
                if let Ok(v) = res.json::<Value>().await {
                    return match v.get("devices") {
                        Some(d) if d.as_bool() != Some(false) && !d.is_null() => d.clone(),
                        _ => json!([]),
                    };
                }
            }
        }
        json!([])
    }

    pub async fn deactivate_device(&self, device_id: &str) -> bool {
        let Some(token) = self.token.lock().clone() else {
            return false;
        };
        match http()
            .post(format!("{}/api/devices/deactivate", self.api_url))
            .bearer_auth(token)
            .json(&json!({ "deviceId": device_id }))
            .send()
            .await
        {
            Ok(r) => r.status().is_success(),
            Err(_) => false,
        }
    }

    pub async fn get_pricing_status(&self) -> Value {
        if let Ok(res) = http()
            .get(format!("{}/api/pricing", self.api_url))
            .send()
            .await
        {
            if res.status().is_success() {
                if let Ok(v) = res.json::<Value>().await {
                    return v;
                }
            }
        }
        json!({
            "earlyBirdActive": true,
            "earlyBirdTotal": EARLY_BIRD_MAX_SLOTS,
            "earlyBirdUsed": 0,
            "earlyBirdRemaining": EARLY_BIRD_MAX_SLOTS,
            "priceInCents": EARLY_BIRD_PRICE_IN_CENTS,
            "currency": CURRENCY,
            "displayPrice": EARLY_BIRD_DISPLAY_PRICE,
            "standardPrice": STANDARD_DISPLAY_PRICE,
            "planType": PRODUCT_SLUG,
        })
    }
}

static SERVICE: OnceLock<Arc<LicenseService>> = OnceLock::new();

/// The process-wide service (`desktopLicenseService`), once registered.
pub fn service() -> Option<Arc<LicenseService>> {
    SERVICE.get().cloned()
}

pub(super) fn install(svc: Arc<LicenseService>) -> Arc<LicenseService> {
    SERVICE.get_or_init(|| svc).clone()
}

/// Starts the 4-hourly revalidation and the revalidate-on-resume hook. An open-source build has
/// no license to check, so it starts neither.
pub fn start_background(svc: Arc<LicenseService>) {
    if svc.open_source {
        return;
    }
    let handle = crate::rt::handle();
    super::power::on_resume(handle.clone(), svc.clone());
    handle.spawn(svc.run_revalidation_loop());
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn temp_dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("blobi-license-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn service_at(dir: &PathBuf, api: &str) -> LicenseService {
        let mut s = LicenseService::new(Some(api.to_string()), dir.clone());
        s.open_source = false;
        s.windows_store = false;
        s.state.lock().device_id = "hardware_pc_id".into();
        s
    }

    /// A one-shot-per-connection HTTP server answering every request with `(status, body)`.
    async fn mock(status: u16, body: String) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    return;
                };
                let body = body.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 8192];
                    let _ = sock.read(&mut buf).await;
                    let resp = format!(
                        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = sock.write_all(resp.as_bytes()).await;
                    let _ = sock.shutdown().await;
                });
            }
        });
        format!("http://{addr}")
    }

    fn token_reply() -> String {
        json!({
            "success": true,
            "activationId": "act_1",
            "signedToken": { "payload": { "userId": "u", "entitlementType": "pro_lifetime", "status": "active", "source": "dodo", "issuedAt": 1, "graceUntil": 2 }, "signature": "sig" }
        })
        .to_string()
    }

    fn write_cache(
        svc: &LicenseService,
        plan: &str,
        device: &str,
        last_online: i64,
        grace_until: i64,
    ) {
        let payload = CachePayload {
            user_id: "u".into(),
            user_email: "u@x.test".into(),
            plan: plan.into(),
            source: "dodo".into(),
            device_id: device.into(),
            last_online_validation: last_online,
            grace_until,
            signed_token: None,
        };
        svc.write_encrypted_cache(&payload);
    }

    #[test]
    fn device_id_is_a_stable_sha256_of_the_seed() {
        assert_eq!(
            hash_seed("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(hardware_device_id(), hardware_device_id());
        assert_eq!(hardware_device_id().len(), 64);
    }

    #[test]
    fn open_source_build_unlocks_everything() {
        let dir = temp_dir();
        let mut s = service_at(&dir, "http://127.0.0.1:9");
        s.open_source = true;
        assert!(s.is_pro_unlocked());
        let st = s.get_state();
        assert_eq!((st.plan.as_str(), st.is_pro), ("pro_lifetime", true));
        let v = serde_json::to_value(&st).unwrap();
        assert_eq!(v["userEmail"], Value::Null);
        assert_eq!(v["deviceId"], "hardware_pc_id");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn cache_within_grace_restores_pro_and_flags_offline() {
        let dir = temp_dir();
        let s = service_at(&dir, "http://127.0.0.1:9");
        let now = now_ms();
        write_cache(
            &s,
            "pro_lifetime",
            "hardware_pc_id",
            now - 3_600_000,
            now + OFFLINE_GRACE_PERIOD_MS,
        );
        s.load_decrypted_cache();
        let st = s.get_state();
        assert!(st.is_pro && st.is_offline_grace);
        assert_eq!(st.user_email.as_deref(), Some("u@x.test"));
        assert!(s.is_pro_unlocked());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn expired_grace_resets_to_free() {
        let dir = temp_dir();
        let s = service_at(&dir, "http://127.0.0.1:9");
        let now = now_ms();
        write_cache(
            &s,
            "pro_lifetime",
            "hardware_pc_id",
            now - 8 * 86_400_000,
            now - 5000,
        );
        s.load_decrypted_cache();
        assert!(!s.get_state().is_pro);
        assert!(!s.is_pro_unlocked());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn cache_copied_to_another_pc_is_deleted() {
        let dir = temp_dir();
        let s = service_at(&dir, "http://127.0.0.1:9");
        let now = now_ms();
        write_cache(
            &s,
            "pro_lifetime",
            "some_other_machine",
            now,
            now + OFFLINE_GRACE_PERIOD_MS,
        );
        assert!(s.cache_path().exists());
        s.load_decrypted_cache();
        assert!(!s.get_state().is_pro);
        assert!(!s.cache_path().exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn tampered_cache_is_deleted_and_free() {
        let dir = temp_dir();
        let s = service_at(&dir, "http://127.0.0.1:9");
        std::fs::write(s.cache_path(), b"not a valid encrypted blob").unwrap();
        s.load_decrypted_cache();
        assert!(!s.get_state().is_pro);
        assert!(!s.cache_path().exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn pro_grace_expiry_is_enforced_while_running() {
        let dir = temp_dir();
        let s = service_at(&dir, "http://127.0.0.1:9");
        {
            let mut st = s.state.lock();
            st.is_pro = true;
            st.plan = "pro_lifetime".into();
            st.is_offline_grace = true;
            st.grace_expires_at = Some(iso(now_ms() - 5000));
        }
        assert!(!s.is_pro_unlocked());
        assert_eq!(s.get_state().plan, "free");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn free_user_activation_is_refused() {
        let dir = temp_dir();
        let api = mock(200, json!({ "success": false, "error": "User does not possess an active Pro entitlement." }).to_string()).await;
        let s = service_at(&dir, &api);
        assert!(!s.sign_in("tok", "free@x.test", "free_user_1").await);
        assert!(!s.get_state().is_pro);
        assert!(!s.cache_path().exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn pro_activation_writes_cache_then_revoke_clears_it() {
        let dir = temp_dir();
        let api = mock(200, token_reply()).await;
        let s = service_at(&dir, &api);
        assert!(s.sign_in("tok", "pro@x.test", "pro_power_user").await);
        let st = s.get_state();
        assert!(st.is_pro && !st.is_offline_grace);
        assert_eq!(st.source.as_deref(), Some("dodo"));
        assert!(s.cache_path().exists());
        // Grace window is 7 days from now.
        let g = parse_iso(st.grace_expires_at.as_deref().unwrap()).unwrap();
        assert!((g - now_ms() - OFFLINE_GRACE_PERIOD_MS).abs() < 5000);

        // A second service (restart) loads it back from the encrypted cache.
        let again = service_at(&dir, &api);
        again.load_decrypted_cache();
        assert!(again.get_state().is_pro);

        // Revalidation against a server that now revokes (401): back to free, cache gone.
        let revoked = mock(401, "{}".into()).await;
        let s2 = service_at(&dir, &revoked);
        s2.load_decrypted_cache();
        assert!(s2.get_state().is_pro);
        *s2.token.lock() = Some("tok".into());
        assert!(!s2.revalidate().await);
        assert!(!s2.get_state().is_pro);
        assert!(!s2.cache_path().exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn device_limit_error_is_reported_and_device_list_reads_through() {
        let dir = temp_dir();
        let limit = mock(
            200,
            json!({ "success": false, "error": "Maximum active devices limit reached (3)" })
                .to_string(),
        )
        .await;
        let s = service_at(&dir, &limit);
        assert!(!s.sign_in("tok", "p@x.test", "pro").await);

        let devices = mock(
            200,
            json!({ "devices": [{ "deviceId": "dev_1" }] }).to_string(),
        )
        .await;
        let s2 = service_at(&dir, &devices);
        assert_eq!(s2.list_devices().await, json!([]), "no token yet");
        *s2.token.lock() = Some("tok".into());
        assert_eq!(s2.list_devices().await, json!([{ "deviceId": "dev_1" }]));
        assert!(s2.deactivate_device("dev_1").await);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn network_failure_keeps_offline_grace_and_pricing_falls_back() {
        let dir = temp_dir();
        // Nothing listens on port 9.
        let s = service_at(&dir, "http://127.0.0.1:9");
        let now = now_ms();
        write_cache(
            &s,
            "pro_lifetime",
            "hardware_pc_id",
            now,
            now + OFFLINE_GRACE_PERIOD_MS,
        );
        s.load_decrypted_cache();
        *s.token.lock() = Some("tok".into());
        assert!(s.revalidate().await, "still within the 7-day grace");
        assert!(s.get_state().is_offline_grace);

        let p = s.get_pricing_status().await;
        assert_eq!(p["priceInCents"], 9900);
        assert_eq!(p["earlyBirdRemaining"], 25);
        assert_eq!(p["planType"], "pro_lifetime");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn sign_out_resets_and_clears_cache() {
        let dir = temp_dir();
        let api = mock(200, token_reply()).await;
        let s = service_at(&dir, &api);
        assert!(s.sign_in("tok", "pro@x.test", "pro").await);
        s.sign_out().await;
        assert!(!s.get_state().is_pro);
        assert!(s.get_state().user_id.is_none());
        assert!(!s.cache_path().exists());
        assert!(!s.revalidate().await);
        let _ = std::fs::remove_dir_all(dir);
    }
}
