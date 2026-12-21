use serde::Deserialize;
use serde_json::{Value, json};

use super::{params, present};
use crate::settings::{Accent, Language, Settings};
use crate::{CommandSpec, Error, Session};

pub const SHOW: CommandSpec =
    CommandSpec { id: "settings.show", label: "Show the settings", params: "", run: |s, _| Ok(json!(load(s)?)) };
pub const CHANGE: CommandSpec = CommandSpec {
    id: "settings.change",
    label: "Change settings of the window; null follows the system",
    params: "language?: \"de\", \"en\" or null; accent?: \"blue\", \"orange\" or null; dark?: true, false or null \
             — accent and dark count only where the system names none",
    run: change,
};

fn load(s: &Session) -> Result<Settings, Error> {
    Settings::load(&s.config_dir)
}

fn change(s: &Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        #[serde(default, deserialize_with = "present")]
        language: Option<Option<Language>>,
        #[serde(default, deserialize_with = "present")]
        accent: Option<Option<Accent>>,
        #[serde(default, deserialize_with = "present")]
        dark: Option<Option<bool>>,
    }
    let p: Params = params(p)?;
    let _config = s.lock_config();
    let old = load(s)?;
    let new = Settings {
        language: p.language.unwrap_or(old.language),
        accent: p.accent.unwrap_or(old.accent),
        dark: p.dark.unwrap_or(old.dark),
        server: old.server,
    };
    new.save(&s.config_dir)?;
    Ok(json!(new))
}
