//! `ipc/system.ts` minus `glass:*` (the shell workstream owns those):
//! `system:stats`, `system:disks`, `system:disk`, `system:search`, `system:control`.
use blobi_core::{json, Router, SharedHost, Store, Value};
use std::sync::Arc;

use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::SystemInformation::{
    GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};

/// The Control Center's fixed list. The page can ask for these ids and nothing else.
pub const CONTROL_IDS: [&str; 9] = [
    "lock",
    "snip",
    "wifi",
    "bluetooth",
    "focus",
    "nearby",
    "display",
    "calculator",
    "timer",
];

/// URI opened for an id, `None` for the ones that run something else (`lock`, `calculator`).
pub fn control_uri(id: &str) -> Option<&'static str> {
    Some(match id {
        "snip" => "ms-screenclip:",
        "wifi" => "ms-settings:network-wifi",
        "bluetooth" => "ms-settings:bluetooth",
        "focus" => "ms-settings:quiethours",
        "nearby" => "ms-settings:network-shared",
        "display" => "ms-settings:display",
        "timer" => "ms-clock:",
        _ => return None,
    })
}

/// `query.trim().slice(0, 200)` then the DuckDuckGo URL; `None` for an empty query.
pub fn search_url(query: &str) -> Option<String> {
    let text: String = query.trim().chars().take(200).collect();
    if text.is_empty() {
        None
    } else {
        Some(format!(
            "https://duckduckgo.com/?q={}",
            super::encode_uri_component(&text)
        ))
    }
}

fn control(id: &str) {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    match id {
        "lock" => {
            let _ = std::process::Command::new("rundll32.exe")
                .arg("user32.dll,LockWorkStation")
                .creation_flags(NO_WINDOW)
                .spawn();
        }
        "calculator" => {
            let _ = std::process::Command::new("calc.exe")
                .creation_flags(NO_WINDOW)
                .spawn();
        }
        other => {
            if let Some(uri) = control_uri(other) {
                super::win::open_external(uri);
            }
        }
    }
}

/// (total, free-for-user) bytes of a drive root, `None` when absent or empty.
fn space(root: &str) -> Option<(u64, u64)> {
    let w = super::win::wide(root);
    let (mut avail, mut total, mut _free) = (0u64, 0u64, 0u64);
    unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR(w.as_ptr()),
            Some(&mut avail),
            Some(&mut total),
            Some(&mut _free),
        )
        .ok()?;
    }
    (total > 0).then_some((total, avail))
}

pub fn disks() -> Vec<Value> {
    let mut found: Vec<(String, u64, u64)> = ('C'..='Z')
        .filter_map(|l| space(&format!("{l}:\\")).map(|(t, f)| (format!("{l}:"), t, f)))
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
        .into_iter()
        .map(|(name, total, free)| json!({ "name": name, "total": total, "free": free }))
        .collect()
}

fn system_drive_root() -> String {
    // path.parse(os.homedir()).root
    dirs::home_dir()
        .and_then(|h| h.to_string_lossy().get(0..2).map(|s| s.to_string()))
        .filter(|s| s.ends_with(':'))
        .unwrap_or_else(|| "C:".to_string())
}

fn memory_used() -> f64 {
    let mut m = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe {
        if GlobalMemoryStatusEx(&mut m).is_ok() && m.ullTotalPhys > 0 {
            return (m.ullTotalPhys - m.ullAvailPhys) as f64 / m.ullTotalPhys as f64;
        }
    }
    0.0
}

pub fn register(r: &mut Router, _host: SharedHost, _store: Arc<Store>) {
    r.handle_sync("system:stats", |_c, _a| {
        let uptime = unsafe { GetTickCount64() } as f64 / 1000.0;
        Ok(json!({ "memoryUsed": memory_used(), "uptimeSeconds": uptime }))
    });
    r.handle("system:disks", |_c, _a| async {
        let v = tokio::task::spawn_blocking(disks).await.unwrap_or_default();
        Ok(Value::Array(v))
    });
    r.handle("system:disk", |_c, _a| async {
        tokio::task::spawn_blocking(|| {
            let drive = system_drive_root();
            let (total, free) =
                space(&format!("{drive}\\")).ok_or_else(|| format!("statfs {drive}\\ failed"))?;
            Ok(json!({ "name": drive, "total": total, "free": free }))
        })
        .await
        .map_err(|e| e.to_string())?
    });
    r.handle_sync("system:search", |_c, a| {
        if let Some(Value::String(q)) = a.first() {
            if let Some(url) = search_url(q) {
                super::win::open_external(&url);
            }
        }
        Ok(Value::Null)
    });
    r.handle_sync("system:control", |_c, a| {
        if let Some(Value::String(id)) = a.first() {
            if CONTROL_IDS.contains(&id.as_str()) {
                control(id);
            }
        }
        Ok(Value::Null)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allow_list_is_fixed() {
        assert_eq!(control_uri("wifi"), Some("ms-settings:network-wifi"));
        assert_eq!(control_uri("lock"), None);
        assert_eq!(control_uri("https://evil"), None);
        assert!(!CONTROL_IDS.contains(&"cmd"));
        assert_eq!(CONTROL_IDS.len(), 9);
    }

    #[test]
    fn search_url_trims_caps_and_encodes() {
        assert_eq!(
            search_url("  rust & go "),
            Some("https://duckduckgo.com/?q=rust%20%26%20go".to_string())
        );
        assert_eq!(search_url("   "), None);
        let long = "a".repeat(300);
        assert_eq!(
            search_url(&long).unwrap().len(),
            "https://duckduckgo.com/?q=".len() + 200
        );
    }

    #[test]
    fn disks_include_system_drive() {
        assert!(disks().iter().any(|d| d["name"] == "C:"));
        assert!(space("C:\\").is_some());
    }
}
