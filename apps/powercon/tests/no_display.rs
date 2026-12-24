//! Starting the window without a display ends with a message, not with a panic.
#![cfg(not(any(target_os = "windows", target_os = "macos")))]

use std::process::Command;

#[test]
fn no_display_is_an_error_not_a_panic() -> std::io::Result<()> {
    let dir = env!("CARGO_TARGET_TMPDIR");
    // GDK_BACKEND: without WAYLAND_DISPLAY libwayland still tries "wayland-0".
    let out = Command::new(env!("CARGO_BIN_EXE_powercon"))
        .env("GDK_BACKEND", "x11")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("HOME", dir)
        .env("POWERCON_DATA_DIR", dir)
        .env("POWERCON_CONFIG_DIR", dir)
        .output()?;
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    // Without a built frontend the program says that first, before it looks for a display.
    let built = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../frontend/dist/index.html").exists();
    let expected = if built { "without a display" } else { "the frontend is not built" };
    assert!(err.contains(expected), "{err}");
    Ok(())
}
