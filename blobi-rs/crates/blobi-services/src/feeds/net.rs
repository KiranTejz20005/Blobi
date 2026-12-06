//! Shared HTTP plumbing for weather and feeds (`fetch` with a 10 s timeout and the Blobi User-Agent).

use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde_json::Value;
use std::sync::OnceLock;
use std::time::Duration;

pub const TIMEOUT: Duration = Duration::from_secs(10);
/// A calendar or feed bigger than this is not read.
pub const MAX_BYTES: usize = 4 * 1024 * 1024;

pub fn client() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(concat!("Blobi/", env!("CARGO_PKG_VERSION"), " github.com/KiranTejz20005/NotchForYou"))
            .redirect(reqwest::redirect::Policy::limited(20))
            .build()
            .expect("http client")
    })
}

/// The body of `url` as text, refusing anything over `max` bytes.
pub async fn get_text(url: &str, max: usize) -> Result<String, String> {
    let resp = client()
        .get(url)
        .header("Accept", "*/*")
        .timeout(TIMEOUT)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status().as_u16()));
    }
    if resp.content_length().unwrap_or(0) as usize > max {
        return Err("too large".into());
    }
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    if bytes.len() > max {
        return Err("too large".into());
    }
    let text = String::from_utf8_lossy(&bytes);
    // TextDecoder strips a leading BOM.
    Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_string())
}

pub async fn get_json(url: &str, max: usize) -> Result<Value, String> {
    serde_json::from_str(&get_text(url, max).await?).map_err(|e| e.to_string())
}

const URI_COMPONENT: &AsciiSet =
    &NON_ALPHANUMERIC.remove(b'-').remove(b'_').remove(b'.').remove(b'!').remove(b'~').remove(b'*').remove(b'\'').remove(b'(').remove(b')');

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
