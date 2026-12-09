#![cfg_attr(
    all(not(debug_assertions), not(feature = "sandbox"), target_os = "windows"),
    windows_subsystem = "windows"
)]

#[cfg(not(all(feature = "sandbox", target_os = "windows")))]
fn main() -> Result<(), String> {
    let args = cef::args::Args::new();
    oxyn_app::run_oxyn(args.as_main_args(), std::ptr::null_mut())
}

#[cfg(all(feature = "sandbox", target_os = "windows"))]
fn main() -> Result<(), String> {
    Err(
        "Sandboxed Windows builds must be launched via bootstrap.exe (run scripts\\bundle-release.ps1, or for unbundled dev run: cargo run -p oxyn-app --no-default-features -- --no-sandbox)."
            .to_string(),
    )
}
