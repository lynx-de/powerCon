//! The Tauri shell: the window's only way into the app is `run`, which calls `Session::run` (every
//! action is a command of the registry). Besides it `appearance`, the look of the system. No other logic lives here.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]

mod appearance;

use std::sync::Arc;

use powercon_engine::Session;
use serde_json::Value;

type Shared = Arc<Session>;

/// The commands the window may call (see `build.rs` and `capabilities/`).
mod ipc {
    // tauri::command's expansion for async commands holds an `unreachable!`.
    #![allow(clippy::unreachable)]

    use super::*;

    /// Runs command `id` of the registry. Params come from the webview: hostile input, checked by the
    /// command itself.
    #[tauri::command]
    pub async fn run(session: tauri::State<'_, Shared>, id: String, params: Value) -> Result<Value, Value> {
        let session = Shared::clone(&session);
        // A blocking thread: commands do I/O, and the storage runtime (D6) must not start inside an async one.
        tauri::async_runtime::spawn_blocking(move || session.run(&id, &params).map_err(|e| e.to_json()))
            .await
            .map_err(|e| Value::from(format!("internal error: {e}")))?
    }

    /// Font, accent colour and light/dark of the system.
    #[tauri::command]
    pub async fn appearance(window: tauri::Window) -> Value {
        let dark = window.theme().ok().map(|t| t == tauri::Theme::Dark);
        // A blocking thread: asking the desktop may take seconds.
        tauri::async_runtime::spawn_blocking(move || crate::appearance::read(dark)).await.unwrap_or(Value::Null)
    }
}

/// Opens the window; returns when it is closed.
pub fn run_app(session: Session) -> Result<(), String> {
    let context = tauri::generate_context!();
    // `build.rs` creates an empty `frontend/dist`, so a build can embed nothing and would show a blank window.
    if context.assets().get(&"index.html".into()).is_none() {
        return Err("the frontend is not built into this program; run `cargo xtask frontend` and build again".into());
    }
    tauri::Builder::default()
        .manage(Shared::new(session))
        .invoke_handler(tauri::generate_handler![ipc::run, ipc::appearance])
        .run(context)
        .map_err(|e| e.to_string())
}
