//! The hook server on 127.0.0.1:47821. Loopback only: nothing off this machine can reach it.
//! `POST /hook` (Claude Code) and `POST /cursor` (Cursor); everything else is 404.
use super::{apply_agent_event, apply_cursor_event, spawn, AgentResponder, AGENTS_PORT};
use axum::body::Bytes;
use axum::extract::DefaultBodyLimit;
use axum::http::{header, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use parking_lot::Mutex;
use serde_json::Value;
use std::sync::Arc;

type CloseCb = Box<dyn FnOnce() + Send>;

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

async fn handle(method: Method, uri: Uri, body: Bytes) -> Response {
    let path = uri.path();
    if method != Method::POST || (path != "/hook" && path != "/cursor") {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Ok(event) = serde_json::from_slice::<Value>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let cursor = path == "/cursor";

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

    if cursor {
        apply_cursor_event(&event, responder);
    } else {
        apply_agent_event(&event, responder);
    }
    let reply = rx.await.unwrap_or_else(|_| serde_json::json!({}));
    ([(header::CONTENT_TYPE, "application/json")], reply.to_string()).into_response()
}

pub fn router() -> axum::Router {
    axum::Router::new().fallback(handle).layer(DefaultBodyLimit::max(2_000_000))
}

/// Start listening in the background; a port already in use is ignored, as in the TS.
pub fn start() {
    spawn(async {
        let Ok(listener) = tokio::net::TcpListener::bind(("127.0.0.1", AGENTS_PORT)).await else { return };
        let _ = axum::serve(listener, router()).await;
    });
}
