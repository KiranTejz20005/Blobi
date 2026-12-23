//! The axum HTTP/SSE server. A single fallback handler mirrors the hand-rolled
//! `http.createServer` routing of `phoneRemoteServer.ts` so status codes, headers
//! and JSON shapes stay identical.
use super::assets;
use super::transfers::{zip_directory_to_writer, MAX_TRANSFER_BYTES};
use super::util::{self, encode_uri_component, now_ms, parse_cookies, parse_int, AirDropTransfer};
use super::PhoneService;
use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, Method, Request, StatusCode};
use axum::response::Response;
use futures_util::{stream, StreamExt};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::convert::Infallible;
use std::io::SeekFrom;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::sync::mpsc;
use tokio_util::io::{ReaderStream, SyncIoBridge};

pub fn router(svc: Arc<PhoneService>) -> axum::Router {
    axum::Router::new().fallback(handle).with_state(svc)
}

fn mk(status: u16, content_type: Option<&str>, body: impl Into<Body>) -> Response {
    let mut r = Response::new(body.into());
    *r.status_mut() = StatusCode::from_u16(status).unwrap();
    if let Some(ct) = content_type {
        r.headers_mut()
            .insert(header::CONTENT_TYPE, HeaderValue::from_str(ct).unwrap());
    }
    r
}

fn json_resp(status: u16, v: Value) -> Response {
    mk(status, Some("application/json"), v.to_string())
}

fn with_cors(mut r: Response) -> Response {
    let h = r.headers_mut();
    h.insert("access-control-allow-origin", HeaderValue::from_static("*"));
    h.insert(
        "access-control-allow-methods",
        HeaderValue::from_static("GET, POST, OPTIONS, PUT, DELETE"),
    );
    h.insert(
        "access-control-allow-headers",
        HeaderValue::from_static("Content-Type, Authorization, x-notch-token, Range"),
    );
    h.insert(
        "access-control-expose-headers",
        HeaderValue::from_static("Content-Range, Content-Length, Accept-Ranges"),
    );
    r
}

fn hv(s: &str) -> HeaderValue {
    HeaderValue::from_str(s).unwrap_or_else(|_| HeaderValue::from_static(""))
}

async fn handle(State(svc): State<Arc<PhoneService>>, req: Request<Body>) -> Response {
    with_cors(route(svc, req).await)
}

async fn route(svc: Arc<PhoneService>, req: Request<Body>) -> Response {
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let query: HashMap<String, String> =
        url::form_urlencoded::parse(req.uri().query().unwrap_or("").as_bytes())
            .into_owned()
            .collect();
    let headers = req.headers().clone();

    if method == Method::OPTIONS {
        return mk(204, None, Body::empty());
    }

    let token = svc.token();

    match path.as_str() {
        "/sw.js" => {
            return mk(
                200,
                Some("application/javascript; charset=utf-8"),
                assets::SERVICE_WORKER_JS,
            )
        }
        "/icon.svg" => return mk(200, Some("image/svg+xml"), assets::ICON_SVG),
        "/icon-192.png" => {
            return mk(
                200,
                Some("image/png"),
                Bytes::from_static(assets::ICON_192_PNG),
            )
        }
        "/icon-512.png" => {
            return mk(
                200,
                Some("image/png"),
                Bytes::from_static(assets::ICON_512_PNG),
            )
        }
        _ => {}
    }

    // Authentication: query token, then cookie, then x-notch-token header (JS `||` chain).
    let cookies = parse_cookies(headers.get(header::COOKIE).and_then(|v| v.to_str().ok()));
    let effective = query
        .get("token")
        .filter(|s| !s.is_empty())
        .cloned()
        .or_else(|| {
            cookies
                .get("notch_remote_token")
                .filter(|s| !s.is_empty())
                .cloned()
        })
        .or_else(|| {
            headers
                .get("x-notch-token")
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        });
    let paired = effective.as_deref() == Some(token.as_str());

    // Anyone may read the manifest, as browsers fetch it without credentials; only a paired phone
    // gets the token in it. The page links to it with its token, so installing works as before.
    if path == "/manifest.json" {
        return mk(
            200,
            Some("application/manifest+json; charset=utf-8"),
            assets::render_manifest(paired.then_some(token.as_str())),
        );
    }

    if !paired {
        return mk(
            401,
            Some("text/html; charset=utf-8"),
            assets::PAIRING_REQUIRED_HTML,
        );
    }

    if path == "/" {
        let https = headers
            .get("x-forwarded-proto")
            .and_then(|v| v.to_str().ok())
            == Some("https");
        let cookie = if https {
            format!("notch_remote_token={token}; Path=/; Max-Age=31536000; SameSite=None; Secure")
        } else {
            format!("notch_remote_token={token}; Path=/; Max-Age=31536000; SameSite=Lax")
        };
        let mut r = mk(
            200,
            Some("text/html; charset=utf-8"),
            assets::render_mobile_app(&token),
        );
        r.headers_mut().insert(header::SET_COOKIE, hv(&cookie));
        return r;
    }

    if path == "/events" {
        return sse(svc);
    }

    if path == "/api/transcript" {
        let Some(sid) = query.get("sessionId").filter(|s| !s.is_empty()) else {
            return json_resp(400, json!({ "error": "Missing sessionId" }));
        };
        let transcript = svc.backend().transcript(sid);
        return json_resp(200, json!({ "transcript": transcript }));
    }

    if path == "/api/decision" && method == Method::POST {
        let Some(data) = read_json_body(req).await else {
            return mk(400, None, Body::empty());
        };
        let decision = data
            .get("decision")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let answers = data.get("answers").filter(|v| !v.is_null()).cloned();
        let resolved = svc
            .backend()
            .resolve_pending_agent(&decided_on(&data), &decision, answers);
        svc.broadcast_agents_to_phones();
        return json_resp(200, json!({ "success": resolved }));
    }

    if path == "/api/message" && method == Method::POST {
        let Some(data) = read_json_body(req).await else {
            return mk(400, None, Body::empty());
        };
        let session_id = data
            .get("sessionId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let text = data.get("text").and_then(Value::as_str).unwrap_or("");
        let mut handled = false;
        if !text.is_empty() {
            handled = svc.backend().send_agent_message(&session_id, text).await;
        } else if truthy(data.get("decision")) {
            let decision = data
                .get("decision")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let input = data.get("input").filter(|v| !v.is_null()).cloned();
            handled = svc
                .backend()
                .resolve_pending_agent(&decided_on(&data), &decision, input);
        }
        svc.broadcast_agents_to_phones();
        return json_resp(200, json!({ "success": handled }));
    }

    if path == "/api/upload" && method == Method::POST {
        return upload(svc, query, req).await;
    }

    if path == "/api/upload-folder-done" && method == Method::POST {
        let sid = query.get("session").cloned().unwrap_or_default();
        let session = svc.state.lock().unwrap().folder_sessions.remove(&sid);
        let Some(session) = session else {
            return json_resp(404, json!({ "error": "Unknown folder session" }));
        };
        let id = uuid::Uuid::new_v4().to_string();
        let item = AirDropTransfer {
            id: id.clone(),
            name: format!("{}.zip", session.name),
            size: session.bytes,
            mime_type: "application/zip".into(),
            sender: "mobile".into(),
            timestamp: now_ms(),
            file_path: Some(session.dir.to_string_lossy().into_owned()),
            download_url: format!("/api/files/{id}?token={token}"),
        };
        svc.add_transfer(item.clone());
        svc.broadcast_transfer(&item);
        return json_resp(
            200,
            json!({ "success": true, "file": item, "files": session.files }),
        );
    }

    if let Some(rest) = path.strip_prefix("/api/files/") {
        let id = rest.split('/').next().unwrap_or("").to_string();
        return serve_file(svc, &id, &query, &headers).await;
    }

    if path == "/api/transfers" && method == Method::GET {
        return json_resp(200, json!({ "transfers": svc.get_transfers() }));
    }

    mk(404, None, Body::empty())
}

/// The request a decision is for: its own id when the page sent it, so a decision made on one
/// request cannot reach another that took its place on screen. An older page only names the session.
fn decided_on(data: &Value) -> String {
    let field = |k: &str| {
        data.get(k)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
    };
    field("requestId")
        .or_else(|| field("sessionId"))
        .unwrap_or("")
        .to_string()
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

/// `JSON.parse(body)` where `null` (property access would throw) counts as a failure.
async fn read_json_body(req: Request<Body>) -> Option<Value> {
    let bytes = axum::body::to_bytes(req.into_body(), 16 * 1024 * 1024)
        .await
        .ok()?;
    match serde_json::from_slice::<Value>(&bytes).ok()? {
        Value::Null => None,
        v => Some(v),
    }
}

struct ClientGuard {
    svc: Arc<PhoneService>,
    id: u64,
}
impl Drop for ClientGuard {
    fn drop(&mut self) {
        self.svc
            .state
            .lock()
            .unwrap()
            .clients
            .retain(|(i, _)| *i != self.id);
    }
}

struct SseState {
    rx: mpsc::UnboundedReceiver<String>,
    interval: tokio::time::Interval,
    pending: VecDeque<String>,
    _guard: ClientGuard,
}

fn sse(svc: Arc<PhoneService>) -> Response {
    let snapshot = Value::Array(svc.backend().agent_sessions_snapshot());
    let (tx, rx) = mpsc::unbounded_channel::<String>();
    let id = {
        let mut s = svc.state.lock().unwrap();
        s.next_client += 1;
        let id = s.next_client;
        s.clients.push((id, tx));
        id
    };
    let mut pending = VecDeque::new();
    pending.push_back(": connected\n\n".to_string());
    pending.push_back(format!("data: {}\n\n", snapshot));
    let st = SseState {
        rx,
        interval: tokio::time::interval_at(
            tokio::time::Instant::now() + Duration::from_secs(15),
            Duration::from_secs(15),
        ),
        pending,
        _guard: ClientGuard { svc, id },
    };
    let body = stream::unfold(st, |mut s| async move {
        if let Some(x) = s.pending.pop_front() {
            return Some((Ok::<Bytes, Infallible>(Bytes::from(x)), s));
        }
        tokio::select! {
            m = s.rx.recv() => m.map(|x| (Ok(Bytes::from(x)), s)),
            _ = s.interval.tick() => Some((Ok(Bytes::from_static(b": ping\n\n")), s)),
        }
    });
    let mut r = Response::new(Body::from_stream(body));
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/event-stream; charset=utf-8"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, no-transform"),
    );
    h.insert(header::CONNECTION, HeaderValue::from_static("keep-alive"));
    h.insert("x-accel-buffering", HeaderValue::from_static("no"));
    r
}

/// Deletes the partially written file unless disarmed (client abort / error).
struct PartialFile {
    path: PathBuf,
    armed: bool,
}
impl Drop for PartialFile {
    fn drop(&mut self) {
        if self.armed {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

async fn upload(
    svc: Arc<PhoneService>,
    query: HashMap<String, String>,
    req: Request<Body>,
) -> Response {
    let raw_name = query
        .get("name")
        .filter(|s| !s.is_empty())
        .cloned()
        .unwrap_or_else(|| format!("file_{}", now_ms()));
    let size = query
        .get("size")
        .and_then(|s| parse_int(s))
        .unwrap_or(0)
        .max(0) as u64;
    let mime = query
        .get("type")
        .filter(|s| !s.is_empty())
        .cloned()
        .unwrap_or_else(|| util::get_mime_type(&raw_name));
    let sender = query
        .get("sender")
        .filter(|s| !s.is_empty())
        .cloned()
        .unwrap_or_else(|| "mobile".into());
    let too_large = || {
        json_resp(
            413,
            json!({ "error": "File exceeds the 10 GB transfer limit" }),
        )
    };

    if size > MAX_TRANSFER_BYTES {
        return too_large();
    }

    let session_id = query.get("session").filter(|s| !s.is_empty()).cloned();
    let folder_name = query
        .get("folder")
        .filter(|s| !s.is_empty())
        .cloned()
        .unwrap_or_else(|| "Folder".into());
    let rel_path = query
        .get("rel")
        .filter(|s| !s.is_empty())
        .cloned()
        .unwrap_or_else(|| raw_name.clone());

    let target: PathBuf;
    if let Some(sid) = &session_id {
        let (dir, bytes) = svc.folder_session_dir(sid, &folder_name);
        if bytes.saturating_add(size) > MAX_TRANSFER_BYTES {
            return too_large();
        }
        let Some(resolved) = util::resolve_inside_folder(&dir, &rel_path) else {
            return json_resp(400, json!({ "error": "Invalid file path" }));
        };
        if let Some(parent) = resolved.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        target = resolved;
    } else {
        target = util::get_safe_file_path(&svc.drop_directory(), &raw_name);
    }

    let file = match tokio::fs::File::create(&target).await {
        Ok(f) => f,
        Err(e) => return json_resp(500, json!({ "error": e.to_string() })),
    };
    let mut guard = PartialFile {
        path: target.clone(),
        armed: true,
    };
    let mut out = tokio::io::BufWriter::new(file);
    let mut body = req.into_body().into_data_stream();
    let mut received: u64 = 0;
    while let Some(chunk) = body.next().await {
        let chunk = match chunk {
            Ok(c) => c,
            Err(e) => return json_resp(500, json!({ "error": e.to_string() })),
        };
        received += chunk.len() as u64;
        if received > MAX_TRANSFER_BYTES {
            drop(out);
            return too_large();
        }
        if let Err(e) = out.write_all(&chunk).await {
            return json_resp(500, json!({ "error": e.to_string() }));
        }
    }
    if let Err(e) = out.flush().await {
        return json_resp(500, json!({ "error": e.to_string() }));
    }
    drop(out);
    guard.armed = false;

    let actual = std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
    if let Some(sid) = &session_id {
        // Part of a folder: counted now, announced once by /api/upload-folder-done.
        if let Some(f) = svc.state.lock().unwrap().folder_sessions.get_mut(sid) {
            f.bytes += actual;
            f.files += 1;
        }
        return json_resp(200, json!({ "success": true }));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let token = svc.token();
    let item = AirDropTransfer {
        id: id.clone(),
        name: util::basename(&target.to_string_lossy()).to_string(),
        size: if actual > 0 { actual } else { size },
        mime_type: mime,
        sender,
        timestamp: now_ms(),
        file_path: Some(target.to_string_lossy().into_owned()),
        download_url: format!("/api/files/{id}?token={token}"),
    };
    svc.add_transfer(item.clone());
    svc.broadcast_transfer(&item);
    json_resp(200, json!({ "success": true, "file": item }))
}

async fn serve_file(
    svc: Arc<PhoneService>,
    id: &str,
    query: &HashMap<String, String>,
    headers: &HeaderMap,
) -> Response {
    let transfer = svc.get_transfers().into_iter().find(|t| t.id == id);
    let not_found = || mk(404, Some("text/plain"), "File Not Found");
    let Some(transfer) = transfer else {
        return not_found();
    };
    let Some(fp) = transfer.file_path.clone() else {
        return not_found();
    };
    let path = PathBuf::from(&fp);
    let Ok(meta) = tokio::fs::metadata(&path).await else {
        return not_found();
    };
    let ctype = if transfer.mime_type.is_empty() {
        "application/octet-stream".to_string()
    } else {
        transfer.mime_type.clone()
    };
    let enc_name = encode_uri_component(&transfer.name);

    // A received folder is served as a zip built on the fly.
    if meta.is_dir() {
        let (w, r) = tokio::io::duplex(64 * 1024);
        let folder = path.clone();
        tokio::task::spawn_blocking(move || {
            let _ = zip_directory_to_writer(&folder, SyncIoBridge::new(w));
        });
        let mut resp = Response::new(Body::from_stream(ReaderStream::new(r)));
        resp.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/zip"),
        );
        resp.headers_mut().insert(
            header::CONTENT_DISPOSITION,
            hv(&format!("attachment; filename=\"{enc_name}\"")),
        );
        return resp;
    }

    let total = meta.len();
    let Ok(mut file) = tokio::fs::File::open(&path).await else {
        return not_found();
    };

    if let Some(range) = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .filter(|s| !s.is_empty())
    {
        let spec = range.replacen("bytes=", "", 1);
        let mut parts = spec.split('-');
        let start = parts.next().and_then(parse_int);
        let end_part = parts.next().unwrap_or("");
        let end = if end_part.is_empty() {
            Some(total as i64 - 1)
        } else {
            parse_int(end_part)
        };
        let (Some(start), Some(end)) = (start, end) else {
            return range_not_satisfiable(total);
        };
        let end = end.min(total as i64 - 1);
        if start < 0 || start > end {
            return range_not_satisfiable(total);
        }
        let chunk = (end - start + 1) as u64;
        if file.seek(SeekFrom::Start(start as u64)).await.is_err() {
            return not_found();
        }
        let mut resp = Response::new(Body::from_stream(ReaderStream::new(file.take(chunk))));
        *resp.status_mut() = StatusCode::PARTIAL_CONTENT;
        let h = resp.headers_mut();
        h.insert(
            header::CONTENT_RANGE,
            hv(&format!("bytes {start}-{end}/{total}")),
        );
        h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
        h.insert(header::CONTENT_LENGTH, hv(&chunk.to_string()));
        h.insert(header::CONTENT_TYPE, hv(&ctype));
        return resp;
    }

    let download = query.get("dl").map(String::as_str) == Some("1");
    let mut resp = Response::new(Body::from_stream(ReaderStream::new(file)));
    let h = resp.headers_mut();
    h.insert(header::CONTENT_LENGTH, hv(&total.to_string()));
    h.insert(header::CONTENT_TYPE, hv(&ctype));
    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    let disp = if download { "attachment" } else { "inline" };
    h.insert(
        header::CONTENT_DISPOSITION,
        hv(&format!("{disp}; filename=\"{enc_name}\"")),
    );
    resp
}

fn range_not_satisfiable(total: u64) -> Response {
    let mut r = mk(416, None, Body::empty());
    r.headers_mut()
        .insert(header::CONTENT_RANGE, hv(&format!("bytes */{total}")));
    r
}

/// Parses a `Range` header the way the TS does.
#[cfg(test)]
pub fn parse_range(range_header: &str, total: u64) -> (i64, i64, i64) {
    let spec = range_header.replacen("bytes=", "", 1);
    let mut parts = spec.split('-');
    let start = parts.next().and_then(parse_int).unwrap_or(0);
    let end_part = parts.next().unwrap_or("");
    let end = if end_part.is_empty() {
        total as i64 - 1
    } else {
        parse_int(end_part).unwrap_or(0)
    };
    (start, end, end - start + 1)
}
