use std::path::Path;

/// `tauri.conf.json` bundles `resources/bin/cloudflared.exe`, but `*.exe` is gitignored and the
/// binary is downloaded, so a fresh checkout failed to even compile. Debug builds get an empty
/// placeholder (the phone tunnel then reports "cloudflared not found"); release builds must have
/// the real file (`node scripts/fetch-cloudflared.cjs`).
fn ensure_cloudflared() {
    let exe = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/bin/cloudflared.exe");
    println!("cargo:rerun-if-changed={}", exe.display());
    if exe.exists() {
        return;
    }
    let release = std::env::var("PROFILE").map(|p| p == "release").unwrap_or(false);
    if release {
        panic!("resources/bin/cloudflared.exe is missing: run `node scripts/fetch-cloudflared.cjs` before a release build");
    }
    if let Some(dir) = exe.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&exe, []);
}

fn main() {
    ensure_cloudflared();
    tauri_build::build()
}
