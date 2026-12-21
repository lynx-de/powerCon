//! The Tauri shell: the window's only way into the app is `run`, which calls `Session::run` (every
//! action is a command of the registry). No other logic lives here.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]

use std::sync::{Arc, Mutex, PoisonError};

use powercon_engine::Session;
use serde_json::Value;

type Shared = Arc<Mutex<Session>>;

/// The commands the window may call (see `build.rs` and `capabilities/`).
mod ipc {
    // tauri::command's expansion for async commands holds an `unreachable!`.
    #![allow(clippy::unreachable)]

    use super::*;

    /// Runs command `id` of the registry. Params come from the webview: hostile input, checked by the
    /// command itself.
    #[tauri::command]
    pub async fn run(session: tauri::State<'_, Shared>, id: String, params: Value) -> Result<Value, String> {
        let session = Shared::clone(&session);
        // A blocking thread: commands do I/O, and the storage runtime (D6) must not start inside an async one.
        tauri::async_runtime::spawn_blocking(move || {
            session.lock().unwrap_or_else(PoisonError::into_inner).run(&id, &params).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| format!("internal error: {e}"))?
    }
}

/// Opens the window; returns when it is closed.
pub fn run_app(session: Session) -> Result<(), String> {
    tauri::Builder::default()
        .manage(Shared::new(Mutex::new(session)))
        .invoke_handler(tauri::generate_handler![ipc::run])
        .run(tauri::generate_context!())
        .map_err(|e| e.to_string())
}
