//! The powerCon window.
// Without this, Windows opens a console next to the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]

use std::process::ExitCode;

fn main() -> ExitCode {
    powercon_shell::keep_to_self();
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("powercon {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let session = powercon_engine::Session::open().map_err(|e| e.to_string());
    match session.and_then(powercon_shell::run_app) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("powercon: {e}");
            ExitCode::FAILURE
        }
    }
}
