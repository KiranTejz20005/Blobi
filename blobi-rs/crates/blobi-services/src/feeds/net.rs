//! Shared HTTP plumbing for weather and feeds (`fetch` with a 10 s timeout and the Blobi User-Agent).

use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde_json::Value;
use std::sync::OnceLock;
use std::time::Duration;

pub const TIMEOUT: Duration = Duration::from_secs(10);
/// A calendar or feed bigger than this is not read.
pub const MAX_BYTES: usize = 4 * 1024 * 1024;

/// A redirect is held to the same rule as the link itself (`safe_url`), or a public address could
/// send the request on to this PC or its network.
fn redirects() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(|a| {
        if a.previous().len() >= 20 {
            a.error("too many redirects")
        } else if super::is_public(a.url()) {
            a.follow()
        } else {
            a.error("redirected to an address that is not allowed")
        }
    })
}

pub fn client() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(concat!(
                "Blobi/",
                env!("CARGO_PKG_VERSION"),
                " github.com/KiranTejz20005/NotchForYou"
            ))
            .redirect(redirects())
            .build()
            .expect("http client")
    })
}

/// The body of `url` as text, refusing anything over `max` bytes.
pub async fn get_text(url: &str, max: usize) -> Result<String, String> {
    let mut resp = client()
        .get(url)
        .header("Accept", "*/*")
        .timeout(TIMEOUT)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status().as_u16()));
    }
    if resp.content_length().unwrap_or(0) > max as u64 {
        return Err("too large".into());
    }
    // Counted as it arrives: the length may be missing, and a small compressed body can unpack to a huge one.
    let mut bytes: Vec<u8> = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        if bytes.len() + chunk.len() > max {
            return Err("too large".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    let text = String::from_utf8_lossy(&bytes);
    // TextDecoder strips a leading BOM.
    Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_string())
}

pub async fn get_json(url: &str, max: usize) -> Result<Value, String> {
    serde_json::from_str(&get_text(url, max).await?).map_err(|e| e.to_string())
}

const URI_COMPONENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')');

pub fn encode_uri_component(s: &str) -> String {
    utf8_percent_encode(s, URI_COMPONENT).to_string()
}

/// `Math.round(n * 100) / 100` (JS rounds halves toward +infinity).
pub fn round2(n: f64) -> f64 {
    let r = (n * 100.0 + 0.5).floor() / 100.0;
    if r == 0.0 {
        0.0
    } else {
        r
    }
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Answers every request on a loopback port with `reply`.
    async fn serve(reply: String) -> std::net::SocketAddr {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                let _ = s.read(&mut [0u8; 2048]).await;
                let _ = s.write_all(reply.as_bytes()).await;
            }
        });
        addr
    }

    #[tokio::test]
    async fn a_redirect_into_the_local_network_is_refused() {
        let inside = serve("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nsecret".into()).await;
        let public = serve(format!("HTTP/1.1 302 Found\r\nLocation: http://{inside}/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")).await;
        assert!(get_text(&format!("http://{public}/"), 1000).await.is_err());
        assert_eq!(
            get_text(&format!("http://{inside}/"), 1000).await.unwrap(),
            "secret"
        );
    }

    #[tokio::test]
    async fn a_body_without_a_length_is_still_limited() {
        let addr = serve(format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{}",
            "x".repeat(5000)
        ))
        .await;
        assert_eq!(
            get_text(&format!("http://{addr}/"), 1000).await,
            Err("too large".into())
        );
    }
}
