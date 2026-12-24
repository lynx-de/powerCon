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
mod inherit;
mod single;

pub use inherit::keep_to_self;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use powercon_engine::Session;
use serde_json::Value;
use tauri::Manager;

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

/// Brings the window to the front. On Wayland only the token of the click that started the second powerCon allows
/// that; without one the desktop only marks the window.
fn raise(app: &tauri::AppHandle, token: &str) {
    let Some(window) = app.get_webview_window("main") else { return };
    // Each may be refused by the desktop; there is nothing to do then.
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
    // tao's `set_focus` skips a window that is still minimized; GTK's `present` does not.
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    if let Ok(gtk) = window.gtk_window() {
        use gtk::prelude::GtkWindowExt;
        if !token.is_empty() {
            gtk.set_startup_id(token);
        }
        gtk.present();
    }
    // With a token the window comes forward; a mark on it would only stay.
    if token.is_empty() {
        let _ = window.request_user_attention(Some(tauri::UserAttentionType::Informational));
    }
}

/// Answers the requests of later starts while the window is open.
fn watch(app: tauri::AppHandle, dir: PathBuf) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(250));
            if let Some(token) = single::take(&dir) {
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || raise(&handle, &token));
            }
        }
    });
}

/// Opens the window; returns when it is closed, or at once when a window on the same data is open already.
pub fn run_app(mut session: Session) -> Result<(), String> {
    let context = tauri::generate_context!();
    // `build.rs` creates an empty `frontend/dist`, so a build can embed nothing and would show a blank window.
    if context.assets().get(&"index.html".into()).is_none() {
        return Err("the frontend is not built into this program; run `cargo xtask frontend` and build again".into());
    }
    // The Wayland app id and the X11 class, which find powercon.desktop and its icon. In an AppImage they would
    // else be "AppRun".
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    gio::glib::set_prgname(Some("powercon"));
    let dir = session.data_dir().to_path_buf();
    let token = ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"].iter().find_map(|v| std::env::var(v).ok());
    let _lock = match single::acquire(&dir, &token.unwrap_or_default()) {
        Ok(Some(lock)) => Some(lock),
        Ok(None) => return Ok(()),
        // A folder that cannot be locked must not keep the window shut; the commands report what is wrong with it.
        Err(e) => {
            eprintln!("powercon: cannot lock {}: {e}", dir.display());
            None
        }
    };
    // Without a display Tauri panics while it starts GTK, so GTK is started here first. After the token is read and
    // the hand-over to an open window, which both need no display.
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    gtk::init().map_err(|e| format!("cannot open a window without a display: {e}"))?;
    session.allow_update();
    // Only the window that holds the lock: another one may be installing.
    if _lock.is_some() {
        session.cleanup_update();
    }
    tauri::Builder::default()
        .setup(move |app| {
            watch(app.handle().clone(), dir);
            Ok(())
        })
        .manage(Shared::new(session))
        .invoke_handler(tauri::generate_handler![ipc::run, ipc::appearance])
        .run(context)
        .map_err(|e| e.to_string())
}
