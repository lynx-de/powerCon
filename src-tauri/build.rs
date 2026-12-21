fn main() {
    // A plain `cargo check` on a fresh clone needs the embedded folder to exist; `cargo xtask frontend` fills it.
    let _ = std::fs::create_dir_all("../frontend/dist");
    // The page is embedded from there: built again when it is filled. `tauri_build` names its own files.
    println!("cargo:rerun-if-changed=../frontend/dist");
    // Only these commands are callable from the window, and only where a capability grants them.
    let manifest = tauri_build::AppManifest::new().commands(&["run", "appearance"]);
    if let Err(e) = tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest)) {
        println!("cargo::error={e}");
    }
}
