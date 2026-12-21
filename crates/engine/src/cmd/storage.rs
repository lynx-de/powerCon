use powercon_store::{Server, Store};
use serde::Deserialize;
use serde_json::{Value, json};

/// serde names the value that does not fit, and that may be the password.
fn params<T: serde::de::DeserializeOwned>(p: &Value) -> Result<T, Error> {
    super::params(p).map_err(|_| Error::Params(serde::de::Error::custom("they do not fit; see powercon-cli commands")))
}
use crate::settings::Settings;
use crate::{CommandSpec, Error, Session};

pub const CHECK: CommandSpec = CommandSpec {
    id: "storage.check",
    label: "Check the connection to a database server; changes nothing",
    params: "server: { kind: \"postgres\" or \"mysql\" (also MariaDB); host; port?; database; user; \
             tls?: \"verify\" (default), \"unchecked\" or \"off\" }; password?: else the one in the keychain \
             — on the command line give params with a password on standard input: run storage.check -",
    run: check,
};
pub const CHANGE: CommandSpec = CommandSpec {
    id: "storage.change",
    label: "Use the database on a server, or the local file; no data is copied",
    params: "server: as in storage.check, or null for the local file; password?: kept in the keychain",
    run: change,
};

/// The given password, else the kept one.
fn password(s: &Session, server: &Server, given: Option<String>) -> Result<Option<String>, Error> {
    given.map_or_else(|| s.keychain.get(server), |p| Ok(Some(p)))
}

fn check(s: &Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        server: Server,
        password: Option<String>,
    }
    let p: Params = params(p)?;
    let _connecting = s.lock_connecting();
    let password = password(s, &p.server, p.password)?;
    Store::check(&p.server, password.as_deref())?;
    Ok(Value::Null)
}

/// Nothing changes unless the new database can be opened and the settings saved.
fn change(s: &Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        // Without a default: leaving it out by mistake must not switch to the local file.
        #[serde(deserialize_with = "Option::deserialize")]
        server: Option<Server>,
        password: Option<String>,
    }
    let p: Params = params(p)?;
    let _connecting = s.lock_connecting();
    // A broken file is an error before the password is kept.
    Settings::load(&s.config_dir)?;
    // Without locking the data: connecting may take long, and the other commands go on with the old database.
    let store = match &p.server {
        None => s.open_file()?,
        Some(server) => {
            let used = password(s, server, p.password.clone())?;
            Store::connect(server, used.as_deref())?
        }
    };
    // Before the settings: they must not name a server whose password could not be kept.
    let given = p.server.as_ref().zip(p.password.as_deref());
    let mut before = None;
    if let Some((server, password)) = given {
        before = s.keychain.get(server)?;
        s.keychain.set(server, Some(password))?;
    }
    let mut current = s.lock_to_switch();
    let saved = Settings::update(&s.config_dir, |c| c.server = p.server.clone());
    let new = match saved {
        Ok(new) => new,
        Err(e) => {
            if let Some((server, _)) = given {
                // `e` is the error to report.
                let _ = s.keychain.set(server, before.as_deref());
            }
            return Err(e);
        }
    };
    s.switch(&mut current, Some(store));
    Ok(json!(new))
}
