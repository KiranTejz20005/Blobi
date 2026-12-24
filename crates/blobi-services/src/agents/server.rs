//! The hook server on 127.0.0.1:47821. Loopback only: nothing off this machine can reach it.
//! `POST /hook` (Claude Code), `/cursor` (Cursor), `/antigravity` and `/codex`; everything else is 404.
use super::{apply_agent_event, apply_cursor_event, spawn, AgentResponder, AGENTS_PORT};
use axum::body::Bytes;
use axum::extract::DefaultBodyLimit;
use axum::http::{header, HeaderMap, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use parking_lot::Mutex;
use serde_json::Value;
use std::sync::Arc;

type CloseCb = Box<dyn FnOnce() + Send>;

/// The header every hook sends with the server's secret (an idea from CatNotch's hook server).
pub const TOKEN_HEADER: &str = "X-Blobi-Token";
static TOKEN: once_cell::sync::OnceCell<String> = once_cell::sync::OnceCell::new();

/// A new secret: 64 hex digits from the system's random source.
pub fn new_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}
/// Sets the secret saved from an earlier run, so the hooks in the user's files stay valid.
/// Only the first call counts.
pub fn set_token(t: String) {
    let _ = TOKEN.set(t);
}
/// The secret the hooks must send. A fresh one if none was set.
pub fn token() -> &'static str {
    TOKEN.get_or_init(new_token)
}
/// Whether the request carries the secret. Every byte is compared, however early one differs.
fn has_token(headers: &HeaderMap) -> bool {
    let Some(sent) = headers.get(TOKEN_HEADER).map(|v| v.as_bytes()) else {
        return false;
    };
    let want = token().as_bytes();
    sent.len() == want.len() && sent.iter().zip(want).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0
}

/// Runs the registered close callback when the connection's handler future is dropped
/// (client hung up) or finishes; the callback is a no-op once the request was answered.
struct CloseGuard(Arc<Mutex<Option<CloseCb>>>);

impl Drop for CloseGuard {
    fn drop(&mut self) {
        if let Some(cb) = self.0.lock().take() {
            cb();
        }
    }
}

/// Whether a browser sent this. The hooks use curl; a web page can post here too, and must not be
/// able to invent sessions or requests. Browsers add at least one of these to every POST, and a
/// page that points its own domain at 127.0.0.1 is known by its `Host`.
fn from_browser(headers: &HeaderMap) -> bool {
    let named_elsewhere = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .is_some_and(|h| {
            let name = h.rsplit_once(':').map_or(h, |(name, _)| name);
            !matches!(name, "127.0.0.1" | "localhost")
        });
    named_elsewhere
        || headers.contains_key(header::ORIGIN)
        || headers.contains_key("sec-fetch-site")
}

async fn handle(method: Method, uri: Uri, headers: HeaderMap, body: Bytes) -> Response {
    let path = uri.path();
    if method != Method::POST || !matches!(path, "/hook" | "/cursor" | "/antigravity" | "/codex") {
        return StatusCode::NOT_FOUND.into_response();
    }
    if from_browser(&headers) || !has_token(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(event) = serde_json::from_slice::<Value>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };

    let (tx, rx) = tokio::sync::oneshot::channel::<Value>();
    let tx = Arc::new(Mutex::new(Some(tx)));
    let slot: Arc<Mutex<Option<CloseCb>>> = Arc::new(Mutex::new(None));
    let _guard = CloseGuard(slot.clone());
    let responder = AgentResponder::new(move |v| {
        if let Some(t) = tx.lock().take() {
            let _ = t.send(v);
        }
    })
    .with_on_close(move |cb| *slot.lock() = Some(cb));

    match path {
        "/cursor" => apply_cursor_event(&event, responder),
        "/antigravity" => super::apps::apply_antigravity_event(&event, responder),
        "/codex" => super::apps::apply_codex_event(&event, responder),
        _ => apply_agent_event(&event, responder),
    }
    let reply = rx.await.unwrap_or_else(|_| serde_json::json!({}));
    (
        [(header::CONTENT_TYPE, "application/json")],
        reply.to_string(),
    )
        .into_response()
}

pub fn router() -> axum::Router {
    axum::Router::new()
        .fallback(handle)
        .layer(DefaultBodyLimit::max(2_000_000))
}

/// Start listening in the background; a port already in use is ignored, as in the TS.
pub fn start() {
    spawn(async {
        let Ok(listener) = tokio::net::TcpListener::bind(("127.0.0.1", AGENTS_PORT)).await else {
            return;
        };
        let _ = axum::serve(listener, router()).await;
    });
}
