//! Phone remote: LAN HTTP + SSE server with the embedded PWA, AirDrop-style file
//! transfers and the `phone:*` IPC channels. Port of
//! `main/services/phoneRemoteServer.ts` + `main/ipc/phone.ts` + `shared/phone.ts`.
use blobi_core::{arg, Router, SharedHost, Store, Value};
use serde_json::json;
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use tokio::sync::{mpsc, oneshot};

mod assets;
mod server;
mod transfers;
pub mod util;

pub use transfers::{OutboundResult, MAX_TRANSFER_BYTES};
pub use util::{
    format_bytes, get_local_ip, get_mime_type, get_pairing_url, get_safe_file_path,
    AirDropTransfer, PhoneDecisionPayload, PhoneRemoteInfo,
};

use crate::tunnel;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// What the phone server needs from the agents workstream (`PhoneRemoteHandlers`
/// in the TS). Every method has a no-op default, like the optional TS handlers.
pub trait PhoneAgentBackend: Send + Sync + 'static {
    /// `resolvePendingAgent(sessionId, decision, input)`
    fn resolve_pending_agent(
        &self,
        _session_id: &str,
        _decision: &str,
        _input: Option<Value>,
    ) -> bool {
        false
    }
    /// `getAgentSessionsSnapshot()` (JSON array of sessions, as broadcast over SSE)
    fn agent_sessions_snapshot(&self) -> Vec<Value> {
        Vec::new()
    }
    /// `sendAgentMessage(sessionId, text)`
    fn send_agent_message<'a>(
        &'a self,
        _session_id: &'a str,
        _text: &'a str,
    ) -> BoxFuture<'a, bool> {
        Box::pin(async { false })
    }
    /// `getTranscript(sessionId)`
    fn transcript(&self, _session_id: &str) -> Vec<Value> {
        Vec::new()
    }
}

/// Default backend: nothing is running, nothing resolves.
pub struct NoopAgentBackend;
impl PhoneAgentBackend for NoopAgentBackend {}

/// Native dialogs / shell actions the IPC layer needs (Electron `dialog` + `shell`).
/// The shell workstream may install a richer implementation with [`set_ui`].
pub trait PhoneUi: Send + Sync + 'static {
    /// `dialog.showOpenDialog` (openFile + multiSelections). Empty = cancelled.
    fn pick_files(&self, _title: &str) -> Vec<String> {
        Vec::new()
    }
    /// `dialog.showMessageBox({ type: 'warning', ... })`
    fn warn(&self, _title: &str, _message: &str) {}
    /// `shell.openPath`: "" on success, otherwise an error string.
    fn open_path(&self, path: &str) -> String {
        default_open_path(path)
    }
    /// `shell.showItemInFolder`
    fn show_in_folder(&self, path: &str) {
        default_show_in_folder(path)
    }
}

pub struct DefaultUi;
impl PhoneUi for DefaultUi {}

fn default_open_path(path: &str) -> String {
    if !Path::new(path).exists() {
        return "Failed to open path".to_string();
    }
    #[cfg(windows)]
    let r = {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer.exe")
            .arg(path)
            .creation_flags(0x0800_0000)
            .spawn()
    };
    #[cfg(not(windows))]
    let r = std::process::Command::new("xdg-open").arg(path).spawn();
    match r {
        Ok(_) => String::new(),
        Err(e) => e.to_string(),
    }
}

fn default_show_in_folder(path: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", path))
            .creation_flags(0x0800_0000)
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let dir = Path::new(path)
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_default();
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }
}

pub(crate) struct FolderSession {
    pub dir: PathBuf,
    pub name: String,
    pub bytes: u64,
    pub files: u64,
}

pub(crate) struct State {
    pub port: u16,
    pub token: String,
    pub running: bool,
    /// Turned off with `phone:toggle`, so looking at the pairing code does not start it again.
    pub turned_off: bool,
    pub transfers: Vec<AirDropTransfer>,
    pub clients: Vec<(u64, mpsc::UnboundedSender<String>)>,
    pub next_client: u64,
    pub folder_sessions: HashMap<String, FolderSession>,
    pub shutdown: Option<oneshot::Sender<()>>,
}

/// The phone remote service. One per app (see [`service`]); tests build their own.
pub struct PhoneService {
    pub(crate) state: Mutex<State>,
    /// Held while starting, so two callers do not open two ports.
    starting: tokio::sync::Mutex<()>,
    pub(crate) backend: RwLock<Arc<dyn PhoneAgentBackend>>,
    pub(crate) ui: RwLock<Arc<dyn PhoneUi>>,
    pub(crate) host: Option<SharedHost>,
    /// `~/Downloads/NotchDrops` unless overridden (tests).
    pub(crate) drop_dir: Option<PathBuf>,
}

pub const DEFAULT_PORT: u16 = 51820;
/// Every network the PC is on; tests stay on this machine.
const BIND: &str = if cfg!(test) { "127.0.0.1" } else { "0.0.0.0" };

impl PhoneService {
    pub fn new(host: Option<SharedHost>) -> Arc<Self> {
        Self::with_options(host, None, DEFAULT_PORT)
    }

    /// Custom drop directory / first port to try (used by tests).
    pub fn with_options(
        host: Option<SharedHost>,
        drop_dir: Option<PathBuf>,
        port: u16,
    ) -> Arc<Self> {
        Arc::new(PhoneService {
            state: Mutex::new(State {
                port,
                token: util::new_token(),
                running: false,
                turned_off: false,
                transfers: Vec::new(),
                clients: Vec::new(),
                next_client: 0,
                folder_sessions: HashMap::new(),
                shutdown: None,
            }),
            starting: tokio::sync::Mutex::new(()),
            backend: RwLock::new(Arc::new(NoopAgentBackend)),
            ui: RwLock::new(Arc::new(DefaultUi)),
            host,
            drop_dir,
        })
    }

    /// `configurePhoneHandlers`
    pub fn set_backend(&self, b: Arc<dyn PhoneAgentBackend>) {
        *self.backend.write().unwrap() = b;
    }

    pub fn set_ui(&self, ui: Arc<dyn PhoneUi>) {
        *self.ui.write().unwrap() = ui;
    }

    pub(crate) fn backend(&self) -> Arc<dyn PhoneAgentBackend> {
        self.backend.read().unwrap().clone()
    }

    pub(crate) fn ui(&self) -> Arc<dyn PhoneUi> {
        self.ui.read().unwrap().clone()
    }

    pub fn token(&self) -> String {
        self.state.lock().unwrap().token.clone()
    }

    pub fn port(&self) -> u16 {
        self.state.lock().unwrap().port
    }

    pub fn is_running(&self) -> bool {
        self.state.lock().unwrap().running
    }

    /// `getDropDirectory`: `~/Downloads/NotchDrops`, created on demand.
    pub fn drop_directory(&self) -> PathBuf {
        let dir = self.drop_dir.clone().unwrap_or_else(|| {
            dirs::home_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("Downloads")
                .join("NotchDrops")
        });
        if !dir.exists() {
            let _ = std::fs::create_dir_all(&dir);
        }
        dir
    }

    /// `getTransfers`
    pub fn get_transfers(&self) -> Vec<AirDropTransfer> {
        self.state.lock().unwrap().transfers.clone()
    }

    /// `addTransfer`: newest first, capped at 1000.
    pub fn add_transfer(&self, item: AirDropTransfer) {
        let mut s = self.state.lock().unwrap();
        s.transfers.insert(0, item);
        s.transfers.truncate(1000);
    }

    /// Writes one SSE message to every connected client, pruning dead ones.
    pub(crate) fn sse_broadcast(&self, payload: &str) {
        let mut s = self.state.lock().unwrap();
        s.clients
            .retain(|(_, tx)| tx.send(payload.to_string()).is_ok());
    }

    /// `broadcastTransfer`: SSE `airdrop_incoming` + `phone:file-received` to every window.
    pub fn broadcast_transfer(&self, item: &AirDropTransfer) {
        let payload = format!(
            "data: {}\n\n",
            json!({ "type": "airdrop_incoming", "file": item, "transfer": item })
        );
        self.sse_broadcast(&payload);
        if let Some(host) = &self.host {
            host.emit_all(
                "phone:file-received",
                vec![serde_json::to_value(item).unwrap_or(Value::Null)],
            );
        }
    }

    /// `broadcastAgentsToPhones`
    pub fn broadcast_agents_to_phones(&self) {
        if self.state.lock().unwrap().clients.is_empty() {
            return;
        }
        let agents = self.backend().agent_sessions_snapshot();
        let payload = format!("data: {}\n\n", Value::Array(agents));
        self.sse_broadcast(&payload);
    }

    /// `getPhoneRemoteInfo`
    pub async fn get_info(&self) -> PhoneRemoteInfo {
        let (port, token, running, client_count) = {
            let s = self.state.lock().unwrap();
            (s.port, s.token.clone(), s.running, s.clients.len())
        };
        let url = get_pairing_url(port, &token);
        let qr_data_url = util::qr_data_url(&url, 220).unwrap_or_default();
        let tunnel = tunnel::get_public_tunnel_info();
        let mut public_url = None;
        let mut public_qr = None;
        if tunnel.active {
            if let Some(t) = &tunnel.url {
                let pu = format!("{}/?token={}", t, token);
                public_qr = util::qr_data_url(&pu, 220).ok();
                public_url = Some(pu);
            }
        }
        PhoneRemoteInfo {
            enabled: running,
            url,
            ip: get_local_ip(),
            port,
            token,
            qr_data_url,
            client_count,
            global_sharing: tunnel.active,
            public_url,
            public_qr_data_url: public_qr,
            tunnel_provider: tunnel.provider,
        }
    }

    /// What the pairing view shows. Opening that view is what turns the phone remote on, as its
    /// QR code must lead somewhere; the server is not started before. A failure to start shows as
    /// `enabled: false`.
    pub async fn pairing_info(self: &Arc<Self>) -> PhoneRemoteInfo {
        let turned_off = self.state.lock().unwrap().turned_off;
        if !turned_off {
            if let Err(e) = self.start().await {
                eprintln!("{e}");
            }
        }
        self.get_info().await
    }

    /// `startPhoneRemoteServer`: bind 0.0.0.0, walking the port up on EADDRINUSE.
    pub async fn start(self: &Arc<Self>) -> Result<PhoneRemoteInfo, String> {
        let _starting = self.starting.lock().await;
        self.state.lock().unwrap().turned_off = false;
        if self.is_running() {
            return Ok(self.get_info().await);
        }
        let mut port = self.port();
        let mut attempts = 0;
        let listener = loop {
            match tokio::net::TcpListener::bind((BIND, port)).await {
                Ok(l) => break l,
                Err(e)
                    if e.kind() == std::io::ErrorKind::AddrInUse
                        && attempts < 200
                        && port < u16::MAX =>
                {
                    port += 1;
                    attempts += 1;
                }
                Err(e) => return Err(format!("[PhoneRemote] Server error: {e}")),
            }
        };
        let (tx, rx) = oneshot::channel::<()>();
        {
            let mut s = self.state.lock().unwrap();
            s.port = port;
            s.running = true;
            s.shutdown = Some(tx);
        }
        eprintln!("[PhoneRemote] Listening on port {port}");
        let app = server::router(self.clone());
        tokio::spawn(async move {
            let _ = axum::serve(listener, app)
                .with_graceful_shutdown(async move {
                    let _ = rx.await;
                })
                .await;
        });
        Ok(self.get_info().await)
    }

    /// `stopPhoneRemoteServer`: the server and the public tunnel. Needs no runtime, and the tunnel's
    /// process has been told to end when this returns, so it can be the last thing before quitting.
    pub fn stop(&self) {
        tunnel::stop_public_tunnel();
        let mut s = self.state.lock().unwrap();
        if let Some(tx) = s.shutdown.take() {
            // Dropping the senders ends every SSE stream.
            s.clients.clear();
            let _ = tx.send(());
            s.running = false;
        }
    }

    /// `regeneratePhoneToken`
    pub async fn regenerate_token(&self) -> PhoneRemoteInfo {
        {
            let mut s = self.state.lock().unwrap();
            s.token = util::new_token();
            s.clients.clear();
        }
        self.get_info().await
    }

    /// `toggleGlobalSharing`
    pub async fn toggle_global_sharing(
        self: &Arc<Self>,
        enable: bool,
    ) -> Result<PhoneRemoteInfo, String> {
        if enable {
            if !self.is_running() {
                self.start().await?;
            }
            tunnel::start_public_tunnel(self.port()).await?;
        } else {
            tunnel::stop_public_tunnel();
        }
        Ok(self.get_info().await)
    }
}

static SERVICE: OnceLock<Arc<PhoneService>> = OnceLock::new();

/// The app-wide phone service (created by [`register`]).
pub fn service() -> Option<Arc<PhoneService>> {
    SERVICE.get().cloned()
}

/// Turns the phone remote on: for a switch in the app, or a shell that remembers it was on.
/// Nothing else starts it except opening the pairing view (`phone:get-info`) and turning on
/// public sharing.
pub async fn start_phone_remote() -> Result<PhoneRemoteInfo, String> {
    service()
        .ok_or("the phone remote is not registered")?
        .start()
        .await
}

/// Turns the phone remote off and ends the tunnel process. The shell must call this on quit; it
/// is synchronous and needs no runtime. (After a crash, Windows ends the tunnel: see `tunnel`.)
pub fn stop_phone_remote() {
    if let Some(s) = SERVICE.get() {
        s.stop();
    }
}

/// `configurePhoneHandlers`: the agents workstream calls this at startup.
pub fn configure_backend(b: Arc<dyn PhoneAgentBackend>) {
    if let Some(s) = SERVICE.get() {
        s.set_backend(b);
    }
}

/// `setPhoneUi`: the shell installs native dialogs here (optional).
pub fn set_ui(ui: Arc<dyn PhoneUi>) {
    if let Some(s) = SERVICE.get() {
        s.set_ui(ui);
    }
}

/// `broadcastAgentsToPhones` (call whenever agent sessions change).
pub fn broadcast_agents_to_phones() {
    if let Some(s) = SERVICE.get() {
        s.broadcast_agents_to_phones();
    }
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map(|f| f != 0.0).unwrap_or(true),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

fn to_json<T: serde::Serialize>(v: &T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

/// Registers the `phone:*` channels (as `main/ipc/phone.ts`). Unlike `main.ts` it does not start
/// the server: nothing listens on the network until the user asks for the phone remote.
pub fn register(r: &mut Router, host: SharedHost, _store: Arc<Store>) {
    std::thread::spawn(transfers::forget_old_zips);
    let svc = SERVICE
        .get_or_init(|| PhoneService::new(Some(host)))
        .clone();

    let s = svc.clone();
    r.handle("phone:get-info", move |_c, _a| {
        let s = s.clone();
        async move { to_json(&s.pairing_info().await) }
    });

    let s = svc.clone();
    r.handle("phone:toggle-global-sharing", move |_c, a| {
        let s = s.clone();
        async move { to_json(&s.toggle_global_sharing(truthy(a.first())).await?) }
    });

    let s = svc.clone();
    r.handle("phone:regenerate-token", move |_c, _a| {
        let s = s.clone();
        async move { to_json(&s.regenerate_token().await) }
    });

    let s = svc.clone();
    r.handle("phone:toggle", move |_c, a| {
        let s = s.clone();
        async move {
            if truthy(a.first()) {
                to_json(&s.start().await?)
            } else {
                s.stop();
                s.state.lock().unwrap().turned_off = true;
                to_json(&s.get_info().await)
            }
        }
    });

    let s = svc.clone();
    r.handle_sync("phone:get-transfers", move |_c, _a| {
        to_json(&s.get_transfers())
    });

    let s = svc.clone();
    r.handle("phone:send-file", move |_c, a| {
        let s = s.clone();
        async move {
            let mut paths: Vec<String> = arg::<Vec<String>>(&a, 0).unwrap_or_default();
            if paths.is_empty() {
                let ui = s.ui();
                paths = tokio::task::spawn_blocking(move || {
                    ui.pick_files("AirDrop: Send File to Mobile Phone")
                })
                .await
                .map_err(|e| e.to_string())?;
                if paths.is_empty() {
                    return Ok(json!([]));
                }
            }
            let mut sent: Vec<AirDropTransfer> = Vec::new();
            let mut errors: Vec<String> = Vec::new();
            for p in &paths {
                let r = s.register_outbound_path(p).await;
                sent.extend(r.items);
                errors.extend(r.errors);
            }
            if !errors.is_empty() {
                let ui = s.ui();
                let msg = errors.join("\n");
                std::thread::spawn(move || ui.warn("Transfer problem", &msg));
            }
            to_json(&sent)
        }
    });

    let s = svc.clone();
    r.handle("phone:open-file", move |_c, a| {
        let s = s.clone();
        async move {
            let p: String = arg(&a, 0).unwrap_or_default();
            if p.is_empty() {
                return Ok(json!(false));
            }
            let ui = s.ui();
            let out = tokio::task::spawn_blocking(move || ui.open_path(&p))
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(out))
        }
    });

    let s = svc.clone();
    r.handle("phone:show-in-folder", move |_c, a| {
        let s = s.clone();
        async move {
            let p: String = arg(&a, 0).unwrap_or_default();
            if p.is_empty() {
                return Ok(json!(false));
            }
            let ui = s.ui();
            tokio::task::spawn_blocking(move || ui.show_in_folder(&p))
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(true))
        }
    });

    let s = svc;
    r.handle("phone:open-drops-folder", move |_c, _a| {
        let s = s.clone();
        async move {
            let dir = s.drop_directory();
            let ui = s.ui();
            let out = tokio::task::spawn_blocking(move || ui.open_path(&dir.to_string_lossy()))
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(out))
        }
    });
}

#[cfg(test)]
mod tests;
