//! Port of `main/storeProvider.ts`: provider-independent purchase architecture.
//!
//! * Dodo: opens the hosted checkout on the Blobi website.
//! * Microsoft Store: opens the Store product page. Restore is verified
//!   server-side exactly like the TS (no StoreContext call), so there is no
//!   WinRT dependency; status shapes are identical.

use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde_json::{json, Value};

/// JS `encodeURIComponent` leaves `A-Za-z0-9 - _ . ! ~ * ' ( )` untouched.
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

/// `process.windowsStore === true`: the app runs from an AppX/MSIX package.
pub fn is_windows_store() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
        let mut len = 0u32;
        // APPMODEL_ERROR_NO_PACKAGE (15700) when unpackaged; ERROR_INSUFFICIENT_BUFFER (122) when packaged.
        let rc = unsafe { GetCurrentPackageFullName(&mut len, None) };
        rc.0 == 122
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[derive(Debug, Clone, Default)]
pub struct PurchaseResult {
    pub success: bool,
    pub checkout_url: Option<String>,
    pub order_id: Option<String>,
    pub error: Option<String>,
}

impl PurchaseResult {
    pub fn to_json(&self) -> Value {
        let mut v = json!({ "success": self.success });
        let o = v.as_object_mut().unwrap();
        if let Some(u) = &self.checkout_url {
            o.insert("checkoutUrl".into(), json!(u));
        }
        if let Some(u) = &self.order_id {
            o.insert("orderId".into(), json!(u));
        }
        if let Some(u) = &self.error {
            o.insert("error".into(), json!(u));
        }
        v
    }
}

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// `shell.openExternal`.
pub fn open_external(url: &str) -> Result<(), String> {
    open::that_detached(url).map_err(|e| e.to_string())
}

#[derive(Clone)]
pub enum PurchaseProvider {
    Dodo {
        website_url: String,
        windows_store: bool,
    },
    MicrosoftStore {
        api_url: String,
        windows_store: bool,
    },
}

impl PurchaseProvider {
    pub fn dodo(website_url: Option<String>, windows_store: bool) -> Self {
        Self::Dodo {
            website_url: website_url
                .filter(|v| !v.is_empty())
                .or_else(|| non_empty_env("WEBSITE_URL"))
                .unwrap_or_else(|| "https://notchforyou.com".into()),
            windows_store,
        }
    }

    pub fn microsoft_store(api_url: Option<String>, windows_store: bool) -> Self {
        Self::MicrosoftStore {
            api_url: api_url
                .filter(|v| !v.is_empty())
                .or_else(|| non_empty_env("WEBSITE_URL"))
                .unwrap_or_else(|| "https://notchforyou.com".into()),
            windows_store,
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::Dodo { .. } => "dodo",
            Self::MicrosoftStore { .. } => "microsoft_store",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Dodo { .. } => "Website Checkout (Dodo Payments)",
            Self::MicrosoftStore { .. } => "Microsoft Store",
        }
    }

    pub fn is_available(&self) -> bool {
        match self {
            Self::Dodo { windows_store, .. } => !*windows_store,
            Self::MicrosoftStore { windows_store, .. } => *windows_store,
        }
    }

    /// The checkout URL the Dodo provider opens.
    pub fn dodo_target(website_url: &str, token: Option<&str>) -> String {
        match token.filter(|t| !t.is_empty()) {
            Some(t) => format!(
                "{website_url}/pricing?token={}&source=desktop",
                encode_uri_component(t)
            ),
            None => format!("{website_url}/pricing?source=desktop"),
        }
    }

    pub async fn initiate_purchase(&self, token: Option<&str>) -> Result<PurchaseResult, String> {
        match self {
            Self::Dodo { website_url, .. } => {
                let target = Self::dodo_target(website_url, token);
                Ok(match open_external(&target) {
                    Ok(()) => PurchaseResult {
                        success: true,
                        checkout_url: Some(target),
                        ..Default::default()
                    },
                    Err(e) => PurchaseResult {
                        success: false,
                        error: Some(e),
                        ..Default::default()
                    },
                })
            }
            Self::MicrosoftStore { windows_store, .. } => {
                if *windows_store {
                    let id = non_empty_env("MS_STORE_PRODUCT_ID")
                        .unwrap_or_else(|| "9N0TCHF0RY0U".into());
                    return Ok(
                        match open_external(&format!("ms-windows-store://pdp/?ProductId={id}")) {
                            Ok(()) => PurchaseResult {
                                success: true,
                                ..Default::default()
                            },
                            Err(e) => PurchaseResult {
                                success: false,
                                error: Some(e),
                                ..Default::default()
                            },
                        },
                    );
                }
                // Dev / uncurated testing: redirect to the Store web page (a failure rejects, as in the TS).
                let fallback = "https://apps.microsoft.com/detail/notchforyou";
                open_external(fallback)?;
                Ok(PurchaseResult {
                    success: true,
                    checkout_url: Some(fallback.into()),
                    ..Default::default()
                })
            }
        }
    }

    /// `GET {url}/api/entitlements` -> `entitlement` or null.
    pub async fn restore_purchases(&self, token: Option<&str>) -> Value {
        let base = match self {
            Self::Dodo { website_url, .. } => website_url,
            Self::MicrosoftStore { api_url, .. } => api_url,
        };
        let Some(token) = token.filter(|t| !t.is_empty()) else {
            return Value::Null;
        };
        let res = super::license::http()
            .get(format!("{base}/api/entitlements"))
            .bearer_auth(token)
            .send()
            .await;
        let Ok(res) = res else { return Value::Null };
        if !res.status().is_success() {
            return Value::Null;
        }
        match res.json::<Value>().await {
            Ok(v) => match v.get("entitlement") {
                Some(e) if !e.is_null() => e.clone(),
                _ => Value::Null,
            },
            Err(_) => Value::Null,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dodo_checkout_urls() {
        assert_eq!(
            PurchaseProvider::dodo_target("https://x.test", None),
            "https://x.test/pricing?source=desktop"
        );
        assert_eq!(
            PurchaseProvider::dodo_target("https://x.test", Some("a b/c")),
            "https://x.test/pricing?token=a%20b%2Fc&source=desktop"
        );
    }

    #[test]
    fn availability_follows_packaging() {
        assert!(PurchaseProvider::dodo(None, false).is_available());
        assert!(!PurchaseProvider::dodo(None, true).is_available());
        assert!(PurchaseProvider::microsoft_store(None, true).is_available());
        assert_eq!(
            PurchaseProvider::microsoft_store(None, false).id(),
            "microsoft_store"
        );
    }

    #[test]
    fn purchase_result_omits_absent_fields() {
        let r = PurchaseResult {
            success: true,
            ..Default::default()
        };
        assert_eq!(r.to_json(), json!({ "success": true }));
    }
}
