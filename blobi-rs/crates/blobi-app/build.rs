//! Icon, version information and manifest.
fn main() {
    for f in ["blobi.rc", "blobi.manifest", "../../../resources/icon.ico"] {
        println!("cargo:rerun-if-changed={f}");
    }
    let mut n = env!("CARGO_PKG_VERSION").split('.').map(|v| v.parse::<u16>().unwrap_or(0));
    let mut next = || n.next().unwrap_or(0);
    let macros = [format!("VERSION={},{},{},0", next(), next(), next()), format!("VERSION_TEXT=\"{}\"", env!("CARGO_PKG_VERSION"))];
    embed_resource::compile("blobi.rc", macros).manifest_required().expect("the exe's resources");
    // Only the glow needs Media Foundation, which the N editions of Windows come without: loaded when
    // it plays (see `films.rs`), so that Blobi starts everywhere.
    for dll in ["mfplat.dll", "mfreadwrite.dll"] {
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}");
    }
    println!("cargo:rustc-link-arg-bins=delayimp.lib");
}
