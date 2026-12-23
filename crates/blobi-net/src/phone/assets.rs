//! Embedded PWA assets, extracted verbatim from the TS template strings
//! (`%%NOTCH_TOKEN%%` stands for the `${serverToken}` interpolation).
pub const TOKEN_PLACEHOLDER: &str = "%%NOTCH_TOKEN%%";

pub const MOBILE_APP_HTML: &str = include_str!("../../assets/mobile_app.html");
pub const SERVICE_WORKER_JS: &str = include_str!("../../assets/sw.js");
pub const MANIFEST_JSON: &str = include_str!("../../assets/manifest.json");
pub const ICON_SVG: &str = include_str!("../../assets/icon.svg");
pub const PAIRING_REQUIRED_HTML: &str = include_str!("../../assets/pairing_required.html");
pub const ICON_192_PNG: &[u8] = include_bytes!("../../assets/phone-icon-192.png");
pub const ICON_512_PNG: &[u8] = include_bytes!("../../assets/phone-icon-512.png");

pub fn render_mobile_app(token: &str) -> String {
    MOBILE_APP_HTML.replace(TOKEN_PLACEHOLDER, token)
}

/// The app manifest. With a token the installed app opens paired; without, it opens at `/`, where
/// the cookie set on pairing does the same.
pub fn render_manifest(token: Option<&str>) -> String {
    match token {
        Some(t) => MANIFEST_JSON.replace(TOKEN_PLACEHOLDER, t),
        None => MANIFEST_JSON.replace(&format!("?token={TOKEN_PLACEHOLDER}"), ""),
    }
}
