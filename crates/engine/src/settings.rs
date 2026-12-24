//! The app's config file, `config.json`. Secrets never go here.

use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use powercon_store::Server;
use serde::{Deserialize, Serialize};

use crate::Error;

const FILE: &str = "config.json";
/// Locked while `config.json` is read and replaced; the file itself cannot be, its replacement is another file.
const LOCK: &str = "config.lock";
/// Far more than the file ever holds; a larger one is not ours.
const MAX_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    De,
    En,
}

/// The design's own accents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    Blue,
    Orange,
}

/// None follows the system.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub language: Option<Language>,
    pub accent: Option<Accent>,
    pub dark: Option<bool>,
    /// Where the data is; None: in the local file. The password is in the keychain.
    pub server: Option<Server>,
}

impl Settings {
    /// The defaults without a file. A file that cannot be read is an error, so it is never overwritten.
    pub fn load(dir: &Path) -> Result<Settings, Error> {
        let file = match File::open(dir.join(FILE)) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Settings::default()),
            file => file.map_err(Error::Config)?,
        };
        let mut text = Vec::new();
        file.take(MAX_BYTES + 1).read_to_end(&mut text).map_err(Error::Config)?;
        if text.len() as u64 > MAX_BYTES {
            return Err(Error::Config(std::io::Error::new(ErrorKind::InvalidData, "larger than 64 KiB")));
        }
        serde_json::from_slice(&text).map_err(|e| Error::Config(e.into()))
    }

    /// Reads the file, applies `change` and replaces it; no other thread or powerCon gets in between.
    pub fn update(dir: &Path, change: impl FnOnce(&mut Settings)) -> Result<Settings, Error> {
        let _lock = lock(dir).map_err(Error::Config)?;
        let mut settings = Settings::load(dir)?;
        change(&mut settings);
        settings.write(dir).map_err(Error::Config)?;
        Ok(settings)
    }

    /// Replaces a file that is not a config file with the defaults and says whether it did. A copy is kept: it says
    /// where the data is. A file that only cannot be read right now is an error and stays.
    pub fn reset(dir: &Path) -> Result<(Settings, bool), Error> {
        let _lock = lock(dir).map_err(Error::Config)?;
        match Settings::load(dir) {
            Ok(settings) => return Ok((settings, false)),
            // Not the format (`UnexpectedEof`: cut off) or too large.
            Err(Error::Config(e)) if matches!(e.kind(), ErrorKind::InvalidData | ErrorKind::UnexpectedEof) => {}
            Err(e) => return Err(e),
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        // Copied, not renamed: the old file stays in place until `write` has taken its mode.
        std::fs::copy(dir.join(FILE), dir.join(format!("{FILE}.broken-{now}"))).map_err(Error::Config)?;
        let settings = Settings::default();
        settings.write(dir).map_err(Error::Config)?;
        Ok((settings, true))
    }

    /// Replaces the file in one step, so a crash leaves the old or the new one.
    fn write(&self, dir: &Path) -> std::io::Result<()> {
        let new = dir.join("config.json.new");
        // Left by a crash, or a link somebody put there: neither is written to.
        match std::fs::remove_file(&new) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let mut file = File::create_new(&new)?;
        // A mode the user made stricter stays.
        #[cfg(unix)]
        match std::fs::metadata(dir.join(FILE)) {
            Ok(old) => file.set_permissions(old.permissions())?,
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
            Err(_) => {}
        }
        file.write_all(&serde_json::to_vec_pretty(self)?)?;
        file.sync_all()?;
        std::fs::rename(new, dir.join(FILE))
    }
}

/// Unlocked when the file is dropped.
fn lock(dir: &Path) -> std::io::Result<File> {
    std::fs::create_dir_all(dir)?;
    let file = File::options().write(true).create(true).truncate(false).open(dir.join(LOCK))?;
    file.lock()?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn of_two_writers_at_once_neither_loses_its_change() {
        let dir = tempfile::tempdir().unwrap();
        let other = dir.path().to_path_buf();
        let mut second = None;
        Settings::update(dir.path(), |s| {
            second = Some(std::thread::spawn(move || Settings::update(&other, |s| s.dark = Some(true)).map(drop)));
            std::thread::sleep(Duration::from_millis(100));
            s.accent = Some(Accent::Blue);
        })
        .unwrap();
        second.unwrap().join().unwrap().unwrap();
        let got = Settings::load(dir.path()).unwrap();
        assert_eq!((got.accent, got.dark), (Some(Accent::Blue), Some(true)));
    }

    #[test]
    fn only_a_file_that_is_no_config_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        for text in ["", "{\"dark\":", "[1]", &" ".repeat(MAX_BYTES as usize + 1)] {
            std::fs::write(&file, text).unwrap();
            assert!(Settings::reset(dir.path()).unwrap().1);
            assert_eq!(Settings::load(dir.path()).unwrap(), Settings::default());
        }
        // Reading a folder is an I/O error, as a missing right would be.
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        assert!(matches!(Settings::reset(dir.path()), Err(Error::Config(_))));
        assert!(file.is_dir(), "it stays");
    }

    #[cfg(unix)]
    #[test]
    fn a_stricter_mode_of_the_file_stays() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        std::fs::write(&file, "{}").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
        Settings::update(dir.path(), |s| s.dark = Some(true)).unwrap();
        assert_eq!(std::fs::metadata(file).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[cfg(unix)]
    #[test]
    fn a_stricter_mode_stays_after_a_reset() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        std::fs::write(&file, "{ broken").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(Settings::reset(dir.path()).unwrap().1);
        assert_eq!(std::fs::metadata(file).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_at_the_new_file_is_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let victim = dir.path().join("victim");
        std::fs::write(&victim, "keep").unwrap();
        std::os::unix::fs::symlink(&victim, dir.path().join("config.json.new")).unwrap();
        Settings::update(dir.path(), |s| s.dark = Some(true)).unwrap();
        assert_eq!(std::fs::read_to_string(victim).unwrap(), "keep");
        assert_eq!(Settings::load(dir.path()).unwrap().dark, Some(true));
    }
}
