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
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("powercon {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    match powercon_shell::run_app(powercon_engine::Session::default()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("powercon: {e}");
            ExitCode::FAILURE
        }
    }
}
