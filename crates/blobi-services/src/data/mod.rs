//! Data & commerce: license service, purchase providers and the `license:*` channels
//! (`main/license.ts`, `main/storeProvider.ts`, `main/ipc/license.ts`).

use blobi_core::{Router, SharedHost, Store};
use serde_json::{json, Value};
use std::sync::Arc;

pub mod dpapi;
pub mod license;
pub mod power;
pub mod provider;

pub use license::{service, DesktopLicenseState, LicenseService};

fn str_field(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn register(r: &mut Router, host: SharedHost, _store: Arc<Store>) {
    let svc = Arc::new(LicenseService::new(None, host.user_data_dir()));
    svc.initialize_local();
    let svc = license::install(svc);
    license::start_background(svc.clone());

    let s = svc.clone();
    r.handle_sync("license:get-status", move |_, _| {
        serde_json::to_value(s.get_state()).map_err(|e| e.to_string())
    });

    let s = svc.clone();
    r.handle_sync("license:is-pro", move |_, _| Ok(json!(s.is_pro_unlocked())));

    let s = svc.clone();
    r.handle("license:get-pricing", move |_, _| {
        let s = s.clone();
        async move { Ok(s.get_pricing_status().await) }
    });

    let s = svc.clone();
    r.handle("license:initiate-purchase", move |_, _| {
        let s = s.clone();
        async move {
            Ok(s.purchase_provider()
                .initiate_purchase(None)
                .await?
                .to_json())
        }
    });

    let s = svc.clone();
    r.handle("license:restore-purchases", move |_, _| {
        let s = s.clone();
        async move { Ok(s.purchase_provider().restore_purchases(None).await) }
    });

    let s = svc.clone();
    r.handle("license:sign-in", move |_, args| {
        let s = s.clone();
        async move {
            let p = args.first().cloned().unwrap_or(Value::Null);
            match (
                str_field(&p, "accessToken"),
                str_field(&p, "userEmail"),
                str_field(&p, "userId"),
            ) {
                (Some(t), Some(e), Some(u)) => Ok(json!(s.sign_in(&t, &e, &u).await)),
                _ => Ok(json!(false)),
            }
        }
    });

    let s = svc.clone();
    r.handle("license:sign-out", move |_, _| {
        let s = s.clone();
        async move {
            s.sign_out().await;
            Ok(json!(true))
        }
    });

    let s = svc.clone();
    r.handle("license:refresh", move |_, _| {
        let s = s.clone();
        async move { Ok(json!(s.revalidate().await)) }
    });

    let s = svc.clone();
    r.handle("license:list-devices", move |_, _| {
        let s = s.clone();
        async move { Ok(s.list_devices().await) }
    });

    let s = svc;
    r.handle("license:deactivate-device", move |_, args| {
        let s = s.clone();
        async move {
            match args.first().and_then(Value::as_str) {
                Some(id) => Ok(json!(s.deactivate_device(id).await)),
                None => Ok(json!(false)),
            }
        }
    });
}
