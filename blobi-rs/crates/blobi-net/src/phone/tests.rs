//! Port of tests/phone_remote.test.ts and tests/global_sharing_tunnel.test.ts, plus
//! live HTTP tests against the server on an ephemeral-ish port.
use super::server::parse_range;
use super::util::*;
use super::*;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn is_ipv4(s: &str) -> bool {
    let p: Vec<&str> = s.split('.').collect();
    p.len() == 4
        && p.iter()
            .all(|x| !x.is_empty() && x.len() <= 3 && x.chars().all(|c| c.is_ascii_digit()))
}

#[test]
fn t1_discovers_local_ipv4_or_falls_back() {
    let ip = get_local_ip();
    assert!(is_ipv4(&ip));
}

#[test]
fn t2_pairing_url_with_token() {
    let url = get_pairing_url(51820, "test_token_123");
    let rest = url.strip_prefix("http://").unwrap();
    let (host, tail) = rest.split_once(":51820/?token=").unwrap();
    assert!(is_ipv4(host));
    assert_eq!(tail, "test_token_123");
}

#[test]
fn t3_pairing_qr_data_url() {
    let qr = qr_data_url("http://192.168.1.50:51820/?token=abc123xyz", 120).unwrap();
    assert!(qr.starts_with("data:image/png;base64,"));
    assert!(qr.len() > 500);
}

#[test]
fn t4_decision_validation() {
    let ok = |d: &str| d == "allow" || d == "deny";
    assert!(ok("allow") && ok("deny") && !ok("invalid"));
}

#[test]
fn t5_message_payload_validation() {
    let valid = |p: &Value| {
        p.get("sessionId")
            .and_then(Value::as_str)
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false)
            && p.get("text")
                .and_then(Value::as_str)
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false)
    };
    assert!(valid(
        &json!({ "sessionId": "antigravity:123", "text": "Run tests" })
    ));
    assert!(valid(
        &json!({ "sessionId": "claude:abc", "text": "Yes, proceed" })
    ));
    assert!(!valid(&json!({ "sessionId": "", "text": "Hello" })));
    assert!(!valid(&json!({ "sessionId": "claude:1", "text": "   " })));
}

#[test]
fn t6_manifest_spec() {
    let m: Value = serde_json::from_str(&super::assets::render_manifest(Some("tok"))).unwrap();
    assert_eq!(m["name"], "Notch Remote Companion");
    assert_eq!(m["short_name"], "Notch");
    assert_eq!(m["display"], "standalone");
    assert_eq!(m["background_color"], "#000000");
    assert_eq!(m["theme_color"], "#000000");
    assert_eq!(m["start_url"], "/?token=tok");
    let open: Value = serde_json::from_str(&super::assets::render_manifest(None)).unwrap();
    assert_eq!(open["start_url"], "/");
    let icons = m["icons"].as_array().unwrap();
    assert_eq!(icons[0]["src"], "/icon-192.png");
    assert_eq!(icons[1]["src"], "/icon-512.png");
}

#[test]
fn t7_format_bytes() {
    assert_eq!(format_bytes(0.0), "0 B");
    assert_eq!(format_bytes(512.0), "512 B");
    assert_eq!(format_bytes(1024.0), "1 KB");
    assert_eq!(format_bytes(1536.0), "1.5 KB");
    assert_eq!(format_bytes(1048576.0 * 4.2), "4.2 MB");
    assert_eq!(format_bytes(1073741824.0 * 3.5), "3.5 GB");
}

#[test]
fn t8_airdrop_transfer_structure() {
    let item = AirDropTransfer {
        id: "drop_abc123".into(),
        name: "screen_recording_4k.mp4".into(),
        size: 1048576 * 450,
        mime_type: "video/mp4".into(),
        sender: "mobile".into(),
        timestamp: now_ms(),
        file_path: None,
        download_url: "/api/files/drop_abc123?token=xyz".into(),
    };
    assert!(!item.id.is_empty());
    assert_eq!(item.sender, "mobile");
    assert_eq!(item.mime_type, "video/mp4");
    assert_eq!(format_bytes(item.size as f64), "450 MB");
    let v = serde_json::to_value(&item).unwrap();
    assert!(v.get("filePath").is_none());
    assert_eq!(v["mimeType"], "video/mp4");
    assert_eq!(v["downloadUrl"], "/api/files/drop_abc123?token=xyz");
}

#[test]
fn t9_parse_range_headers() {
    assert_eq!(parse_range("bytes=0-1023", 1_000_000), (0, 1023, 1024));
    assert_eq!(
        parse_range("bytes=500000-", 1_000_000),
        (500000, 999999, 500000)
    );
}

#[test]
fn t10_sse_transfer_payload_has_file_and_transfer() {
    let item = AirDropTransfer {
        id: "transfer-123".into(),
        name: "screen_recording.mp4".into(),
        size: 15485760,
        mime_type: "video/mp4".into(),
        sender: "mobile".into(),
        timestamp: now_ms(),
        file_path: Some("C:\\Users\\User\\Downloads\\screen_recording.mp4".into()),
        download_url: String::new(),
    };
    let payload = json!({ "type": "airdrop_incoming", "file": item, "transfer": item }).to_string();
    let parsed: Value = serde_json::from_str(&payload).unwrap();
    assert_eq!(parsed["type"], "airdrop_incoming");
    assert_eq!(parsed["transfer"]["name"], "screen_recording.mp4");
    assert_eq!(parsed["file"]["name"], "screen_recording.mp4");
    assert_eq!(parsed["file"]["sender"], "mobile");
}

#[test]
fn t11_transfer_byte_formatting() {
    let f = |b: u64| -> String {
        if b == 0 {
            "0 B".into()
        } else if b < 1024 {
            format!("{b} B")
        } else if b < 1024 * 1024 {
            format!("{:.1} KB", b as f64 / 1024.0)
        } else if b < 1024 * 1024 * 1024 {
            format!("{:.1} MB", b as f64 / (1024.0 * 1024.0))
        } else {
            format!("{:.2} GB", b as f64 / (1024.0 * 1024.0 * 1024.0))
        }
    };
    assert_eq!(f(2048), "2.0 KB");
    assert_eq!(f(5242880), "5.0 MB");
    assert_eq!(f(1610612736), "1.50 GB");
}

#[test]
fn phone_remote_info_global_sharing_schema() {
    let info = PhoneRemoteInfo {
        enabled: true,
        url: "http://192.168.1.92:51820/?token=abc".into(),
        ip: "192.168.1.92".into(),
        port: 51820,
        token: "abc".into(),
        qr_data_url: "data:image/png;base64,...".into(),
        client_count: 1,
        global_sharing: true,
        public_url: Some("https://alpha-beta-gamma.trycloudflare.com/?token=abc".into()),
        public_qr_data_url: Some("data:image/png;base64,...".into()),
        tunnel_provider: Some("cloudflare".into()),
    };
    let v = serde_json::to_value(&info).unwrap();
    assert_eq!(v["globalSharing"], true);
    assert!(v["publicUrl"].as_str().unwrap().starts_with("https://"));
    assert_eq!(v["tunnelProvider"], "cloudflare");
    assert_eq!(v["qrDataUrl"], "data:image/png;base64,...");
    assert_eq!(v["clientCount"], 1);
}

#[test]
fn safe_path_and_folder_resolution() {
    let dir = std::env::temp_dir().join(format!("blobi-phone-t-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.txt"), b"x").unwrap();
    assert_eq!(get_safe_file_path(&dir, "a.txt"), dir.join("a (1).txt"));
    assert_eq!(
        get_safe_file_path(&dir, "..\\b:c?.txt"),
        dir.join("b_c_.txt")
    );
    assert!(resolve_inside_folder(&dir, "../x").is_none());
    assert!(resolve_inside_folder(&dir, "").is_none());
    assert_eq!(
        resolve_inside_folder(&dir, "sub\\dir/f.txt"),
        Some(dir.join("sub").join("dir").join("f.txt"))
    );
    assert_eq!(extname(".bashrc"), "");
    assert_eq!(extname("a.tar.gz"), ".gz");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn tokens_are_32_hex_chars_and_unique() {
    let a = new_token();
    let b = new_token();
    assert_eq!(a.len(), 32);
    assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(a, b);
}

// ---- live HTTP -------------------------------------------------------------

async fn http(port: u16, raw: Vec<u8>) -> (String, Vec<u8>) {
    let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    s.write_all(&raw).await.unwrap();
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).await.unwrap();
    let pos = buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .unwrap_or(buf.len());
    let head = String::from_utf8_lossy(&buf[..pos]).to_string();
    let body = buf.get(pos + 4..).unwrap_or(&[]).to_vec();
    (head, body)
}

fn get(path: &str, extra: &str) -> Vec<u8> {
    format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n{extra}\r\n").into_bytes()
}

fn post(path: &str, body: &[u8], extra: &str) -> Vec<u8> {
    let mut v = format!(
        "POST {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Length: {}\r\n{extra}\r\n",
        body.len()
    )
    .into_bytes();
    v.extend_from_slice(body);
    v
}

async fn start_test_service() -> (Arc<PhoneService>, u16, PathBuf) {
    let dir = std::env::temp_dir().join(format!("blobi-phone-drops-{}", uuid::Uuid::new_v4()));
    let svc = PhoneService::with_options(None, Some(dir.clone()), 51900);
    let info = svc.start().await.unwrap();
    assert!(info.enabled);
    (svc, info.port, dir)
}

#[tokio::test]
async fn http_auth_static_routes_and_cookie() {
    let (svc, port, dir) = start_test_service().await;
    let token = svc.token();

    let (head, body) = http(port, get("/", "")).await;
    assert!(head.starts_with("HTTP/1.1 401"), "{head}");
    assert!(String::from_utf8_lossy(&body).contains("Pairing Required"));

    let (head, body) = http(port, get("/manifest.json", "")).await;
    assert!(head.starts_with("HTTP/1.1 200"));
    // Nobody gets the token without already having it: not here, nor from any other open file.
    assert!(!String::from_utf8_lossy(&body).contains(&token));
    for path in [
        "/manifest.json?token=wrong",
        "/sw.js",
        "/icon.svg",
        "/",
        "/api/transfers",
    ] {
        let (h, b) = http(port, get(path, "")).await;
        assert!(
            !h.contains(&token) && !String::from_utf8_lossy(&b).contains(&token),
            "{path}"
        );
    }
    // The paired phone does, by its link or its cookie, so the installed app opens paired.
    for (path, extra) in [
        (format!("/manifest.json?token={token}"), String::new()),
        (
            "/manifest.json".into(),
            format!("Cookie: notch_remote_token={token}\r\n"),
        ),
    ] {
        let (_, b) = http(port, get(&path, &extra)).await;
        assert!(
            String::from_utf8_lossy(&b).contains(&format!("/?token={token}")),
            "{path}"
        );
    }
    assert!(head
        .to_lowercase()
        .contains("application/manifest+json; charset=utf-8"));
    assert!(head
        .to_lowercase()
        .contains("access-control-allow-origin: *"));

    let (head, body) = http(port, get(&format!("/?token={token}"), "")).await;
    assert!(head.starts_with("HTTP/1.1 200"));
    assert!(head.contains(&format!(
        "notch_remote_token={token}; Path=/; Max-Age=31536000; SameSite=Lax"
    )));
    let html = String::from_utf8_lossy(&body);
    assert!(html.contains(&format!("const serverToken = '{token}';")));
    assert!(!html.contains("%%NOTCH_TOKEN%%"));

    let (head, _) = http(
        port,
        get(
            "/",
            &format!("Cookie: notch_remote_token={token}\r\nX-Forwarded-Proto: https\r\n"),
        ),
    )
    .await;
    assert!(head.starts_with("HTTP/1.1 200"));
    assert!(head.contains("SameSite=None; Secure"));

    let (head, _) = http(
        port,
        get("/api/transfers", &format!("x-notch-token: {token}\r\n")),
    )
    .await;
    assert!(head.starts_with("HTTP/1.1 200"));

    let (head, _) = http(port, get(&format!("/nope?token={token}"), "")).await;
    assert!(head.starts_with("HTTP/1.1 404"));

    let (head, _) = http(
        port,
        b"OPTIONS /api/upload HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n".to_vec(),
    )
    .await;
    assert!(head.starts_with("HTTP/1.1 204"));

    let (head, body) = http(port, get(&format!("/api/transcript?token={token}"), "")).await;
    assert!(head.starts_with("HTTP/1.1 400"));
    assert_eq!(
        String::from_utf8_lossy(&body),
        "{\"error\":\"Missing sessionId\"}"
    );

    svc.stop();
    let _ = std::fs::remove_dir_all(dir);
}

struct TestBackend;
impl PhoneAgentBackend for TestBackend {
    fn resolve_pending_agent(&self, sid: &str, decision: &str, _i: Option<Value>) -> bool {
        sid == "claude:1" && decision == "allow"
    }
    fn transcript(&self, sid: &str) -> Vec<Value> {
        vec![json!({ "role": "user", "text": sid })]
    }
    fn send_agent_message<'a>(&'a self, sid: &'a str, text: &'a str) -> BoxFuture<'a, bool> {
        Box::pin(async move { sid == "claude:1" && text == "hi" })
    }
}

#[tokio::test]
async fn http_agent_api_uses_backend() {
    let (svc, port, dir) = start_test_service().await;
    svc.set_backend(Arc::new(TestBackend));
    let t = svc.token();

    let (_, body) = http(
        port,
        post(
            &format!("/api/decision?token={t}"),
            br#"{"sessionId":"claude:1","decision":"allow"}"#,
            "",
        ),
    )
    .await;
    assert_eq!(String::from_utf8_lossy(&body), "{\"success\":true}");
    let (_, body) = http(
        port,
        post(
            &format!("/api/decision?token={t}"),
            br#"{"sessionId":"x","decision":"allow"}"#,
            "",
        ),
    )
    .await;
    assert_eq!(String::from_utf8_lossy(&body), "{\"success\":false}");
    // The request the phone was showing goes before the session.
    let (_, body) = http(
        port,
        post(
            &format!("/api/decision?token={t}"),
            br#"{"sessionId":"claude:1","requestId":"claude:1:5-2","decision":"allow"}"#,
            "",
        ),
    )
    .await;
    assert_eq!(String::from_utf8_lossy(&body), "{\"success\":false}");
    let (head, _) = http(
        port,
        post(&format!("/api/decision?token={t}"), b"not json", ""),
    )
    .await;
    assert!(head.starts_with("HTTP/1.1 400"));
    let (_, body) = http(
        port,
        post(
            &format!("/api/message?token={t}"),
            br#"{"sessionId":"claude:1","text":"hi"}"#,
            "",
        ),
    )
    .await;
    assert_eq!(String::from_utf8_lossy(&body), "{\"success\":true}");
    let (_, body) = http(
        port,
        get(
            &format!("/api/transcript?token={t}&sessionId=claude%3A9"),
            "",
        ),
    )
    .await;
    assert_eq!(
        String::from_utf8_lossy(&body),
        "{\"transcript\":[{\"role\":\"user\",\"text\":\"claude:9\"}]}"
    );

    svc.stop();
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn http_upload_download_range_and_transfers() {
    let (svc, port, dir) = start_test_service().await;
    let t = svc.token();
    let data: Vec<u8> = (0..5000u32).map(|i| (i % 251) as u8).collect();

    let (head, body) = http(
        port,
        post(
            &format!(
                "/api/upload?token={t}&name=hello.bin&size=5000&type=application%2Foctet-stream"
            ),
            &data,
            "",
        ),
    )
    .await;
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    let resp: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(resp["success"], true);
    let id = resp["file"]["id"].as_str().unwrap().to_string();
    assert_eq!(resp["file"]["sender"], "mobile");
    assert_eq!(resp["file"]["size"], 5000);
    assert_eq!(std::fs::read(dir.join("hello.bin")).unwrap(), data);

    // same name again -> collision-free
    http(
        port,
        post(
            &format!("/api/upload?token={t}&name=hello.bin&size=5000"),
            &data,
            "",
        ),
    )
    .await;
    assert!(dir.join("hello (1).bin").exists());

    let (head, body) = http(port, get(&format!("/api/files/{id}?token={t}"), "")).await;
    assert!(head.starts_with("HTTP/1.1 200"));
    assert!(head
        .to_lowercase()
        .contains("content-disposition: inline; filename=\"hello.bin\""));
    assert_eq!(body, data);

    let (head, body) = http(
        port,
        get(
            &format!("/api/files/{id}?token={t}"),
            "Range: bytes=100-199\r\n",
        ),
    )
    .await;
    assert!(head.starts_with("HTTP/1.1 206"), "{head}");
    assert!(head
        .to_lowercase()
        .contains("content-range: bytes 100-199/5000"));
    assert_eq!(body, data[100..200]);

    let (head, body) = http(
        port,
        get(
            &format!("/api/files/{id}?token={t}"),
            "Range: bytes=4900-\r\n",
        ),
    )
    .await;
    assert!(head.starts_with("HTTP/1.1 206"));
    assert_eq!(body, data[4900..]);

    let (head, _) = http(port, get(&format!("/api/files/{id}?token={t}&dl=1"), "")).await;
    assert!(head
        .to_lowercase()
        .contains("attachment; filename=\"hello.bin\""));

    let (head, body) = http(port, get(&format!("/api/files/nope?token={t}"), "")).await;
    assert!(head.starts_with("HTTP/1.1 404"));
    assert_eq!(body, b"File Not Found");

    let (_, body) = http(port, get(&format!("/api/transfers?token={t}"), "")).await;
    let list: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(list["transfers"].as_array().unwrap().len(), 2);
    assert_eq!(svc.get_transfers().len(), 2);

    let (head, _) = http(
        port,
        post(
            &format!("/api/upload?token={t}&name=big&size=99999999999"),
            b"",
            "",
        ),
    )
    .await;
    assert!(head.starts_with("HTTP/1.1 413"));

    svc.stop();
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn http_folder_upload_session_and_zip_download() {
    let (svc, port, dir) = start_test_service().await;
    let t = svc.token();

    for (rel, content) in [
        ("Pics/a.txt", &b"AAA"[..]),
        ("Pics/sub/b.txt", &b"BBBB"[..]),
    ] {
        let (head, _) = http(
            port,
            post(
                &format!(
                    "/api/upload?token={t}&name=x&size={}&session=s1&folder=Pics&rel={}",
                    content.len(),
                    encode_uri_component(rel)
                ),
                content,
                "",
            ),
        )
        .await;
        assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    }
    // path escape is refused
    let (head, _) = http(
        port,
        post(
            &format!(
                "/api/upload?token={t}&name=x&size=1&session=s1&folder=Pics&rel=..%2F..%2Fevil"
            ),
            b"x",
            "",
        ),
    )
    .await;
    assert!(head.starts_with("HTTP/1.1 400"));
    assert!(svc.get_transfers().is_empty());

    let (head, body) = http(
        port,
        post(
            &format!("/api/upload-folder-done?token={t}&session=s1"),
            b"",
            "",
        ),
    )
    .await;
    assert!(head.starts_with("HTTP/1.1 200"));
    let v: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(v["files"], 2);
    assert_eq!(v["file"]["name"], "Pics.zip");
    assert_eq!(v["file"]["size"], 7);
    let id = v["file"]["id"].as_str().unwrap();

    let (head, _) = http(
        port,
        post(
            &format!("/api/upload-folder-done?token={t}&session=s1"),
            b"",
            "",
        ),
    )
    .await;
    assert!(head.starts_with("HTTP/1.1 404"));

    let (head, body) = http(port, get(&format!("/api/files/{id}?token={t}&dl=1"), "")).await;
    assert!(head.starts_with("HTTP/1.1 200"));
    assert!(head.to_lowercase().contains("application/zip"));
    // chunked body: strip nothing, just look for the zip magic and entry names
    let text = String::from_utf8_lossy(&body);
    assert!(text.contains("Pics/a.txt") && text.contains("Pics/sub/b.txt"));

    svc.stop();
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn http_sse_connected_snapshot_and_transfer_event() {
    let (svc, port, dir) = start_test_service().await;
    let t = svc.token();
    let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    s.write_all(&get(&format!("/events?token={t}"), ""))
        .await
        .unwrap();
    let mut acc = String::new();
    let mut buf = [0u8; 4096];
    while !acc.contains("data: []") {
        let n = tokio::time::timeout(Duration::from_secs(5), s.read(&mut buf))
            .await
            .unwrap()
            .unwrap();
        assert!(n > 0);
        acc.push_str(&String::from_utf8_lossy(&buf[..n]));
    }
    assert!(acc.contains("text/event-stream; charset=utf-8"));
    assert!(acc.contains("x-accel-buffering: no"));
    assert!(acc.contains(": connected"));
    assert_eq!(svc.get_info().await.client_count, 1);

    let f = dir.join("out.txt");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&f, b"hi").unwrap();
    svc.register_outbound_file(&f.to_string_lossy(), None)
        .unwrap();
    while !acc.contains("airdrop_incoming") {
        let n = tokio::time::timeout(Duration::from_secs(5), s.read(&mut buf))
            .await
            .unwrap()
            .unwrap();
        assert!(n > 0);
        acc.push_str(&String::from_utf8_lossy(&buf[..n]));
    }
    assert!(acc.contains("\"sender\":\"laptop\""));

    // regenerating the token disconnects clients
    let old = svc.token();
    let info = svc.regenerate_token().await;
    assert_ne!(info.token, old);
    assert_eq!(info.client_count, 0);

    svc.stop();
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn outbound_folder_is_zipped_and_limited() {
    let dir = std::env::temp_dir().join(format!("blobi-phone-out-{}", uuid::Uuid::new_v4()));
    let src = dir.join("proj");
    std::fs::create_dir_all(src.join("sub")).unwrap();
    std::fs::write(src.join("a.txt"), b"1").unwrap();
    std::fs::write(src.join("sub").join("b.txt"), b"22").unwrap();
    let svc = PhoneService::with_options(None, Some(dir.join("drops")), 51950);
    let r = svc.register_outbound_path(&src.to_string_lossy()).await;
    assert!(r.errors.is_empty());
    assert_eq!(r.items.len(), 1);
    assert_eq!(r.items[0].name, "proj.zip");
    assert_eq!(r.items[0].mime_type, "application/zip");
    assert_eq!(r.items[0].sender, "laptop");
    let zp = r.items[0].file_path.clone().unwrap();
    let mut z = zip::ZipArchive::new(std::fs::File::open(&zp).unwrap()).unwrap();
    let mut names: Vec<String> = (0..z.len())
        .map(|i| z.by_index(i).unwrap().name().unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(names, vec!["proj/a.txt", "proj/sub/b.txt"]);
    let _ = std::fs::remove_file(zp);
    // missing path -> nothing
    let r = svc.register_outbound_path("Z:\\definitely\\missing").await;
    assert!(r.items.is_empty() && r.errors.is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn ipc_channels_are_registered() {
    struct H;
    impl blobi_core::Host for H {
        fn emit_all(&self, _: &str, _: Vec<Value>) {}
        fn emit_to(&self, _: &str, _: &str, _: Vec<Value>) {}
        fn emit_except(&self, _: &str, _: &str, _: Vec<Value>) {}
        fn windows(&self) -> Vec<String> {
            vec![]
        }
    }
    let mut r = Router::new();
    let host: SharedHost = Arc::new(H);
    let store = Arc::new(Store::open_in(
        std::env::temp_dir().join(format!("blobi-phone-store-{}", uuid::Uuid::new_v4())),
    ));
    register(&mut r, host, store);
    for c in [
        "phone:get-info",
        "phone:toggle-global-sharing",
        "phone:regenerate-token",
        "phone:toggle",
        "phone:get-transfers",
        "phone:send-file",
        "phone:open-file",
        "phone:show-in-folder",
        "phone:open-drops-folder",
    ] {
        assert!(r.has(c), "missing {c}");
    }
}

#[tokio::test]
async fn the_server_waits_to_be_asked_and_stays_off_when_turned_off() {
    let svc = PhoneService::with_options(
        None,
        Some(std::env::temp_dir().join("blobi-phone-none")),
        51980,
    );
    assert!(!svc.is_running() && !svc.get_info().await.enabled);
    // Two views asking at once share one server.
    let (a, b) = tokio::join!(svc.pairing_info(), svc.pairing_info());
    assert!(a.enabled && b.enabled && a.port == b.port);
    assert!(tokio::net::TcpStream::connect(("127.0.0.1", a.port))
        .await
        .is_ok());
    svc.stop();
    svc.state.lock().unwrap().turned_off = true;
    assert!(!svc.pairing_info().await.enabled);
    // Turning it on again is what brings it back.
    assert!(svc.start().await.unwrap().enabled);
    svc.stop();
    assert!(!svc.is_running());
}
