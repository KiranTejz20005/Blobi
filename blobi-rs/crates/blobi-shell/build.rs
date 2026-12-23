//! Common Controls 6 for this crate's own test programs. rfd's custom button labels use
//! TaskDialogIndirect, which only that version exports; a program without this manifest does not
//! start ("entry point not found"). Link arguments do not travel to dependents, so the crate that
//! builds the app needs the same two lines (or the same dependency in its own manifest).
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
    }
}
