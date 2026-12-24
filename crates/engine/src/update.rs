//! The one state of the update in the app (docs/updater.md): menu and dialog read it, so they never disagree.
//! Its lock is never held during network or disk work.

use std::sync::{Mutex, MutexGuard, PoisonError};

use powercon_update::{Environment, Release, Source, Updater, cleanup, install, target};
use serde::Serialize;
use serde_json::{Value, json};

use crate::{Error, changelog};

const REPO: &str = "lynx-de/powerCon";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Phase {
    #[default]
    Idle,
    Searching,
    /// A search found nothing newer.
    Current,
    Found,
    Installing,
    Installed,
    Failed,
}

#[derive(Default)]
struct State {
    phase: Phase,
    release: Option<Release>,
    /// Of the download; none while the size is unknown.
    percent: Option<u64>,
    /// Why this program cannot install `release`, as `Error::to_json`.
    blocked: Option<Value>,
    /// Why the last install failed.
    error: Option<Value>,
}

pub(crate) struct Update {
    pub(crate) updater: Updater,
    /// None: the one of this process.
    pub(crate) environment: Option<Environment>,
    /// The releases hold only the window; any other program would be replaced by it.
    pub(crate) window: bool,
    state: Mutex<State>,
}

/// Leaves a phase that a command set, also when it ends with a panic.
struct Running<'a>(&'a Update, Phase, Phase);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        let mut state = self.0.state();
        if state.phase == self.1 {
            state.phase = self.2;
        }
    }
}

impl Default for Update {
    fn default() -> Update {
        // Tests never ask GitHub: nothing listens on port 9 of this computer.
        let source = if cfg!(test) {
            Source { repo: REPO.into(), api: "http://127.0.0.1:9".into(), web: "http://127.0.0.1:9".into() }
        } else {
            Source::github(REPO)
        };
        Update {
            updater: Updater {
                source,
                app: "powercon".into(),
                version: env!("CARGO_PKG_VERSION").into(),
                public_key: include_str!("../../../packaging/minisign.pub").into(),
            },
            environment: None,
            window: false,
            state: Mutex::default(),
        }
    }
}

impl Update {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn target(&self) -> Result<std::path::PathBuf, powercon_update::Error> {
        match &self.environment {
            Some(environment) => target(environment),
            None if self.window => target(&Environment::current()?),
            None => Err(powercon_update::Error::NotTheWindow),
        }
    }

    pub(crate) fn status(&self) -> Value {
        let state = self.state();
        let release = state.release.as_ref().map(|r| {
            // The text of the release is the CHANGELOG section without its heading.
            let notes = changelog::parse(&format!("## {}\n{}", r.version, r.notes));
            let sections = notes.into_iter().next().map(|v| v.sections).unwrap_or_default();
            json!({ "version": r.version, "page": r.page, "sections": sections })
        });
        json!({
            "state": state.phase, "release": release, "percent": state.percent,
            "blocked": state.blocked, "error": state.error,
        })
    }

    /// Looks for a newer release; while one is installing or installed it changes nothing.
    pub(crate) fn check(&self) -> Result<Value, Error> {
        let before = {
            let mut state = self.state();
            if matches!(state.phase, Phase::Searching | Phase::Installing | Phase::Installed) {
                drop(state);
                return Ok(self.status());
            }
            std::mem::replace(&mut state.phase, Phase::Searching)
        };
        let _running = Running(self, Phase::Searching, before);
        let release = self.updater.check()?;
        let blocked = self.target().err().map(|e| Error::Update(e).to_json());
        {
            let mut state = self.state();
            state.phase = if release.is_some() { Phase::Found } else { Phase::Current };
            (state.release, state.blocked, state.error) = (release, blocked, None);
        }
        Ok(self.status())
    }

    /// Searches again and installs what it finds; one at a time.
    pub(crate) fn install(&self) -> Result<Value, Error> {
        {
            let mut state = self.state();
            if matches!(state.phase, Phase::Searching | Phase::Installing | Phase::Installed) {
                drop(state);
                return Ok(self.status());
            }
            (state.phase, state.percent, state.error) = (Phase::Installing, None, None);
        }
        let _running = Running(self, Phase::Installing, Phase::Failed);
        if let Err(e) = self.download_and_swap() {
            let e = Error::Update(e);
            let mut state = self.state();
            (state.phase, state.error) = (Phase::Failed, Some(e.to_json()));
            return Err(e);
        }
        Ok(self.status())
    }

    fn download_and_swap(&self) -> Result<(), powercon_update::Error> {
        // First: a program that cannot be replaced asks for nothing.
        let target = self.target()?;
        let Some(release) = self.updater.check()? else {
            let mut state = self.state();
            (state.phase, state.release) = (Phase::Current, None);
            return Ok(());
        };
        self.state().release = Some(release.clone());
        let data = self.updater.download(&release, &mut |loaded, size| {
            self.state().percent = loaded.saturating_mul(100).checked_div(size).map(|p| p.min(100));
        })?;
        // The window shows "Installing…" for the swap.
        self.state().percent = None;
        install(&target, &data)?;
        self.state().phase = Phase::Installed;
        Ok(())
    }

    /// Removes what an earlier update left; call at start.
    pub(crate) fn cleanup(&self) {
        if let Ok(target) = self.target() {
            cleanup(&target);
        }
    }
}

#[cfg(test)]
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod tests {
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    use super::*;

    // The signed test release of `crates/update/src/tests.rs`.
    const PROGRAM: &str = "new program\n";
    const SUM: &str = "49966562dc315090af4359c4abeba5aba782f9d1e03168fd36c697870bba2105";
    const FILE: &str = "powercon-linux-x86_64.AppImage";
    const PUBLIC_KEY: &str = "untrusted comment: minisign public key 17031B4BBFE754A5\nRWSlVOe/SxsDFxwFY3MO+z7/h/dHbk2oYFo+9QwclgNZzVPJWZCtASIL\n";
    const SIGNATURE: &str = "untrusted comment: signature from minisign secret key\nRUSlVOe/SxsDFzK4EOz9S7G8rATfeScjR1wok+AJumF6flJHKj/sDCETHY9VqkxtFGWfxyUu9q/jCOquyRkXeJJG/oZztqU3gwk=\ntrusted comment: file:powercon-linux-x86_64.AppImage version:26.52.02\nGgnRp8UY9KD91KU/iLALCmaD8FrBy31App+qINi7fW48SO2KVw/84556537aQzWo4j37Wq72owwce3peznT5Dg==\n";

    /// A server on this computer with release 26.52.02; `signature` is what lies next to the file.
    fn serve(signature: &'static str) -> Source {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let download = format!("/{REPO}/releases/download/26.52.02/{FILE}");
        let assets: Vec<_> = [FILE.to_string(), format!("{FILE}.minisig")]
            .iter()
            .map(|n| {
                json!({ "name": n, "size": PROGRAM.len(), "digest": format!("sha256:{SUM}"),
                    "browser_download_url": format!("{base}/{REPO}/releases/download/26.52.02/{n}") })
            })
            .collect();
        let latest = json!({ "tag_name": "26.52.02", "body": "### New\n- one", "assets": assets }).to_string();
        let pages = HashMap::from([
            (format!("/repos/{REPO}/releases/latest"), latest),
            (format!("{download}.minisig"), signature.to_string()),
            (download, PROGRAM.to_string()),
        ]);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream);
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap() > 2 {
                    line.clear();
                }
                let body = pages.get(first.split(' ').nth(1).unwrap_or_default()).cloned().unwrap_or_default();
                let head = format!("HTTP/1.1 200 x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = reader.into_inner().write_all(format!("{head}{body}").as_bytes());
            }
        });
        Source { repo: REPO.into(), api: base.clone(), web: base }
    }

    /// Version 26.52.01 running from an AppImage in a folder of its own.
    fn app(signature: &'static str) -> (tempfile::TempDir, std::path::PathBuf, Update) {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        let image = root.join("app.AppImage");
        std::fs::write(&image, "old").unwrap();
        std::fs::create_dir(root.join("mount")).unwrap();
        let mut update = Update::default();
        update.updater.source = serve(signature);
        update.updater.version = "26.52.1".into();
        update.updater.public_key = PUBLIC_KEY.into();
        update.environment = Some(Environment {
            exe: root.join("mount/app"),
            appimage: Some(image.clone()),
            appdir: Some(root.join("mount")),
        });
        (dir, image, update)
    }

    #[test]
    fn a_found_release_is_installed_once() {
        let (_dir, image, update) = app(SIGNATURE);
        let found = update.check().unwrap();
        assert_eq!((&found["state"], &found["blocked"]), (&json!("found"), &Value::Null));
        assert_eq!(found["release"]["sections"], json!([{ "title": "New", "items": ["one"] }]));
        assert_eq!(update.install().unwrap()["state"], "installed");
        assert_eq!(std::fs::read_to_string(&image).unwrap(), PROGRAM);
        std::fs::write(&image, "kept").unwrap();
        assert_eq!(update.install().unwrap()["state"], "installed");
        assert_eq!(update.check().unwrap()["state"], "installed");
        assert_eq!(std::fs::read_to_string(&image).unwrap(), "kept");
    }

    #[test]
    fn a_failed_install_keeps_the_program_and_can_be_tried_again() {
        let (_dir, image, update) = app("nonsense");
        assert!(update.install().is_err());
        let status = update.status();
        assert_eq!((&status["state"], &status["error"]["code"]), (&json!("failed"), &json!("update_signature")));
        assert_eq!(std::fs::read_to_string(&image).unwrap(), "old");
        assert_eq!(update.check().unwrap()["state"], "found");
    }

    /// Refused before anything is asked: the server of `Update::default` does not answer.
    #[test]
    fn only_the_window_installs() {
        assert_eq!(Update::default().install().unwrap_err().to_json()["code"], "update_window");
        let window = Update { window: true, ..Update::default() };
        assert_ne!(window.install().unwrap_err().to_json()["code"], "update_window");
    }

    #[test]
    fn a_development_build_installs_nothing_and_a_failed_search_leaves_no_trace() {
        let (_dir, _image, mut update) = app(SIGNATURE);
        update.environment = Some(Environment { exe: "/x/target/debug/powercon".into(), ..Environment::default() });
        assert_eq!(update.check().unwrap()["blocked"]["code"], "update_development");
        assert_eq!(update.install().unwrap_err().to_json()["code"], "update_development");

        let mut offline = Update::default();
        offline.updater.version = "26.52.1".into();
        assert_eq!(offline.check().unwrap_err().to_json()["code"], "update_network");
        assert_eq!(offline.status()["state"], "idle");
    }
}
