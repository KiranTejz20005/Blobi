//! Port of `shared/phone.ts` plus the small pure helpers of `phoneRemoteServer.ts`.
use base64::Engine;
use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// `AirDropTransfer` (shared/types/phone.ts). Serialised with camelCase keys.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AirDropTransfer {
    pub id: String,
    pub name: String,
    pub size: u64,
    pub mime_type: String,
    /// `'mobile' | 'laptop'` (kept as a string: the upload query param is passed through as is).
    pub sender: String,
    pub timestamp: u64,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub file_path: Option<String>,
    pub download_url: String,
}

/// `PhoneRemoteInfo` (shared/types/phone.ts).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PhoneRemoteInfo {
    pub enabled: bool,
    pub url: String,
    pub ip: String,
    pub port: u16,
    pub token: String,
    pub qr_data_url: String,
    pub client_count: usize,
    pub global_sharing: bool,
    pub public_url: Option<String>,
    pub public_qr_data_url: Option<String>,
    /// `'cloudflare' | 'ssh' | null`
    pub tunnel_provider: Option<String>,
}

/// `PhoneDecisionPayload` (shared/types/phone.ts).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PhoneDecisionPayload {
    pub session_id: String,
    /// `'allow' | 'deny'`
    pub decision: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub response_input: Option<serde_json::Value>,
}

/// Finds the primary local IPv4 address (first non-internal), else loopback.
pub fn get_local_ip() -> String {
    if let Ok(ifaces) = if_addrs::get_if_addrs() {
        for iface in ifaces {
            if iface.is_loopback() {
                continue;
            }
            if let std::net::IpAddr::V4(v4) = iface.ip() {
                return v4.to_string();
            }
        }
    }
    "127.0.0.1".to_string()
}

/// Pairing URL for the given port and token.
pub fn get_pairing_url(port: u16, token: &str) -> String {
    format!("http://{}:{}/?token={}", get_local_ip(), port, token)
}

/// Human-readable byte counts (`1.2 MB`), identical to `formatBytes`.
pub fn format_bytes(bytes: f64) -> String {
    if bytes.is_nan() || bytes == 0.0 {
        return "0 B".into();
    }
    let k = 1024f64;
    let sizes = ["B", "KB", "MB", "GB", "TB"];
    let i = ((bytes.ln() / k.ln()).floor().max(0.0) as usize).min(sizes.len() - 1);
    let v = bytes / k.powi(i as i32);
    // parseFloat(v.toFixed(1)): one decimal, trailing ".0" dropped.
    let s = format!("{:.1}", v);
    let s = s.strip_suffix(".0").unwrap_or(&s).to_string();
    format!("{} {}", s, sizes[i])
}

/// `encodeURIComponent`
pub fn encode_uri_component(s: &str) -> String {
    const KEEP: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'!')
        .remove(b'~')
        .remove(b'*')
        .remove(b'\'')
        .remove(b'(')
        .remove(b')');
    utf8_percent_encode(s, KEEP).to_string()
}

/// `parseCookies`: Cookie header -> map (values percent-decoded).
pub fn parse_cookies(header: Option<&str>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Some(h) = header else { return map };
    for part in h.split(';') {
        let part = part.trim();
        let mut it = part.splitn(2, '=');
        let key = it.next().unwrap_or("");
        let val = it.next().unwrap_or("");
        if !key.is_empty() {
            let decoded = percent_decode_str(val)
                .decode_utf8()
                .map(|c| c.into_owned())
                .unwrap_or_else(|_| val.to_string());
            map.insert(key.to_string(), decoded);
        }
    }
    map
}

pub fn get_mime_type(filename: &str) -> String {
    let ext = extname(filename).to_lowercase();
    let m = match ext.as_str() {
        ".png" => "image/png",
        ".jpg" | ".jpeg" => "image/jpeg",
        ".gif" => "image/gif",
        ".webp" => "image/webp",
        ".svg" => "image/svg+xml",
        ".mp4" => "video/mp4",
        ".mov" => "video/quicktime",
        ".webm" => "video/webm",
        ".mkv" => "video/x-matroska",
        ".mp3" => "audio/mpeg",
        ".m4a" => "audio/mp4",
        ".wav" => "audio/wav",
        ".ogg" => "audio/ogg",
        ".pdf" => "application/pdf",
        ".zip" => "application/zip",
        ".tar" => "application/x-tar",
        ".gz" => "application/gzip",
        ".7z" => "application/x-7z-compressed",
        ".json" => "application/json",
        ".txt" => "text/plain",
        ".md" => "text/markdown",
        ".csv" => "text/csv",
        ".html" => "text/html",
        ".js" => "text/javascript",
        ".ts" => "text/plain",
        ".apk" => "application/vnd.android.package-archive",
        ".exe" => "application/vnd.microsoft.portable-executable",
        ".dmg" => "application/x-apple-diskimage",
        _ => "application/octet-stream",
    };
    m.to_string()
}

/// Node `path.basename` (accepts both separators, like win32).
pub fn basename(p: &str) -> &str {
    let trimmed = p.trim_end_matches(['/', '\\']);
    match trimmed.rfind(['/', '\\']) {
        Some(i) => &trimmed[i + 1..],
        None => trimmed,
    }
}

/// Node `path.extname` (".bashrc" -> "", "a." -> ".").
pub fn extname(p: &str) -> String {
    let b = basename(p);
    match b.rfind('.') {
        Some(0) | None => String::new(),
        Some(i) if b == ".." => {
            let _ = i;
            String::new()
        }
        Some(i) => b[i..].to_string(),
    }
}

/// `getSafeFilePath`: sanitised, collision-free target inside `dir`.
pub fn get_safe_file_path(dir: &Path, base_name: &str) -> PathBuf {
    let clean: String = basename(base_name)
        .chars()
        .map(|c| {
            if matches!(
                c,
                '/' | '\\' | '?' | '%' | '*' | ':' | '|' | '"' | '<' | '>'
            ) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let ext = extname(&clean);
    let stem_full = clean.strip_suffix(ext.as_str()).unwrap_or(&clean);
    let stem = if stem_full.is_empty() {
        "file"
    } else {
        stem_full
    };
    let mut target = dir.join(&clean);
    let mut count = 1;
    while target.exists() {
        target = dir.join(format!("{} ({}){}", stem, count, ext));
        count += 1;
    }
    target
}

/// `cleanSegment`
pub fn clean_segment(segment: &str) -> String {
    let s: String = segment
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') || (c as u32) < 0x20 {
                '_'
            } else {
                c
            }
        })
        .collect();
    s.trim().to_string()
}

/// `resolveInsideFolder`: maps a client-supplied relative path into `root`, refusing escapes.
pub fn resolve_inside_folder(root: &Path, rel: &str) -> Option<PathBuf> {
    let segments: Vec<String> = rel
        .split(['\\', '/'])
        .map(clean_segment)
        .filter(|s| !s.is_empty() && s != ".")
        .collect();
    if segments.is_empty() || segments.iter().any(|s| s == "..") {
        return None;
    }
    let mut full = root.to_path_buf();
    for s in &segments {
        full.push(s);
    }
    if full.starts_with(root) && full != root {
        Some(full)
    } else {
        None
    }
}

/// `data:image/png;base64,...` QR for `text`, `margin: 1`, ~`width` px, black on white.
pub fn qr_data_url(text: &str, width: u32) -> Result<String, String> {
    use qrcode::{Color, EcLevel, QrCode};
    let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M)
        .map_err(|e| e.to_string())?;
    let n = code.width() as u32;
    let margin = 1u32;
    let scale = (width / (n + margin * 2)).max(1);
    let size = (n + margin * 2) * scale;
    let colors = code.to_colors();
    let mut img = image::GrayImage::from_pixel(size, size, image::Luma([255u8]));
    for y in 0..n {
        for x in 0..n {
            if colors[(y * n + x) as usize] == Color::Dark {
                for dy in 0..scale {
                    for dx in 0..scale {
                        img.put_pixel(
                            (x + margin) * scale + dx,
                            (y + margin) * scale + dy,
                            image::Luma([0u8]),
                        );
                    }
                }
            }
        }
    }
    let mut png = Vec::new();
    {
        use image::ImageEncoder;
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(img.as_raw(), size, size, image::ExtendedColorType::L8)
            .map_err(|e| e.to_string())?;
    }
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    ))
}

/// 16 random bytes, hex encoded (`crypto.randomBytes(16).toString('hex')`).
pub fn new_token() -> String {
    hex::encode(rand::random::<[u8; 16]>())
}

/// `parseInt(s, 10)`: leading integer, `None` for NaN.
pub fn parse_int(s: &str) -> Option<i64> {
    let s = s.trim_start();
    let (neg, rest) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    let v = digits.parse::<i64>().unwrap_or(i64::MAX);
    Some(if neg { -v } else { v })
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
