//! The app's config file, `config.json`. Secrets never go here.

use std::io::{ErrorKind, Read, Write};
use std::path::Path;

use powercon_store::Server;
use serde::{Deserialize, Serialize};

use crate::Error;

const FILE: &str = "config.json";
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
        let file = match std::fs::File::open(dir.join(FILE)) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Settings::default()),
            file => file.map_err(Error::Config)?,
        };
        let mut text = Vec::new();
        file.take(MAX_BYTES).read_to_end(&mut text).map_err(Error::Config)?;
        serde_json::from_slice(&text).map_err(|e| Error::Config(e.into()))
    }

    /// Replaces the file in one step, so a crash leaves the old or the new one.
    pub fn save(&self, dir: &Path) -> Result<(), Error> {
        let write = || {
            std::fs::create_dir_all(dir)?;
            let new = dir.join("config.json.new");
            let mut file = std::fs::File::create(&new)?;
            file.write_all(&serde_json::to_vec_pretty(self)?)?;
            file.sync_all()?;
            std::fs::rename(new, dir.join(FILE))
        };
        write().map_err(Error::Config)
    }
}
