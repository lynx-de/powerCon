use powercon_store::{Server, Store, Tx};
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
    label: "Use the database on a server, or the local file",
    params: "server: as in storage.check, or null for the local file; password?: kept in the keychain; \
             local?: \"copy\" takes the data of the local file along to an empty server, \"leave\" does not \
             — needed when the server is empty and the local file in use is not",
    run: change,
};
pub const REOPEN: CommandSpec = CommandSpec {
    id: "storage.reopen",
    label: "Go on with the storage another powerCon changed to; answers the settings, or null when it has not changed",
    params: "",
    run: reopen,
};

fn reopen(s: &Session, _: &Value) -> Result<Value, Error> {
    let mut store = s.lock_to_switch();
    let settings = Settings::load(&s.config_dir)?;
    if store.as_ref().is_none_or(|store| store.server() == settings.server.as_ref()) {
        return Ok(Value::Null);
    }
    // Opened by the next command.
    s.switch(&mut store, None);
    Ok(json!(settings))
}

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

/// What becomes of the data in the local file when a server takes its place.
#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Local {
    Copy,
    Leave,
}

/// The question whether to take the data of the local file along; None when it is empty.
fn local_data(file: &mut Store) -> Result<Option<Error>, Error> {
    let mut tx = file.read()?;
    let list = tx.circuits()?;
    let (mut meters, mut readings, mut prices) = (0, 0, 0);
    for (id, _) in &list {
        let of_circuit = tx.meters(*id)?;
        meters += of_circuit.len();
        readings += of_circuit.iter().map(|m| m.readings.len()).sum::<usize>();
        prices += tx.prices(*id)?.len();
    }
    let circuits = list.len();
    Ok((circuits > 0).then_some(Error::LocalData { circuits, meters, readings, prices }))
}

/// Copies the local file to an empty database, all or nothing. While the returned transaction is open, no other
/// powerCon writes to the file; one that goes on using it afterwards still can.
fn copy<'a>(file: &'a mut Store, server: &mut Store) -> Result<Tx<'a>, Error> {
    let mut from = file.begin()?;
    let mut to = server.begin()?;
    if !to.circuits()?.is_empty() {
        return Err(Error::NotEmpty);
    }
    from.copy_to(&mut to)?;
    to.commit()?;
    Ok(from)
}

/// Nothing changes unless the new database can be opened and the settings saved. Only when saving them fails after a
/// copy, the copy stays on the server; the next attempt finds it there and uses it.
fn change(s: &Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        // Without a default: leaving it out by mistake must not switch to the local file.
        #[serde(deserialize_with = "Option::deserialize")]
        server: Option<Server>,
        password: Option<String>,
        local: Option<Local>,
    }
    let p: Params = params(p)?;
    let _connecting = s.lock_connecting();
    // A broken file is an error before the password is kept.
    let before_change = Settings::load(&s.config_dir)?;
    // Else it would copy an old file nobody uses any more, or nothing without saying so.
    if p.local == Some(Local::Copy) && (p.server.is_none() || before_change.server.is_some()) {
        return Err(Error::Params(serde::de::Error::custom(
            "\"copy\" goes only from the local file in use to a server",
        )));
    }
    // Without locking the data: connecting may take long, and the other commands go on with the old database.
    let mut store = match &p.server {
        None => s.open_file()?,
        Some(server) => {
            let used = password(s, server, p.password.clone())?;
            Store::connect(server, used.as_deref())?
        }
    };
    let mut file = None;
    if p.server.is_some() {
        if p.local == Some(Local::Copy) {
            file = Some(s.open_file()?);
        } else if p.local.is_none()
            && before_change.server.is_none()
            && store.read()?.circuits()?.is_empty()
            // A file that cannot be read must not keep anybody from leaving it.
            && let Ok(Some(question)) = s.open_file().and_then(|mut file| local_data(&mut file))
        {
            return Err(question);
        }
    }
    // Before the settings: they must not name a server whose password could not be kept.
    let given = p.server.as_ref().zip(p.password.as_deref());
    let mut before = None;
    if let Some((server, password)) = given {
        before = s.keychain.get(server)?;
        s.keychain.set(server, Some(password))?;
    }
    let mut current = s.lock_to_switch();
    let copied = file.as_mut().map(|file| copy(file, &mut store)).transpose();
    // The copy's lock on the file is held until the settings are saved.
    let saved = copied.and_then(|_lock| Settings::update(&s.config_dir, |c| c.server = p.server.clone()));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_local_file_in_use_is_copied() {
        let dir = tempfile::tempdir().unwrap();
        let s = Session::new(dir.path().join("data"), dir.path().join("config"));
        let refused = |server: Value| {
            let e = s.run("storage.change", &json!({ "server": server, "local": "copy" })).unwrap_err();
            assert!(matches!(e, Error::Params(_)), "{e}");
        };
        refused(Value::Null);
        // Nobody is asked: the refusal comes before any connection.
        let server = json!({ "kind": "postgres", "host": "h", "port": 1, "database": "d", "user": "u" });
        Settings::update(&s.config_dir, |c| c.server = serde_json::from_value(server.clone()).unwrap()).unwrap();
        refused(server);
    }

    #[test]
    fn the_local_file_is_copied_only_to_an_empty_database() {
        let dir = tempfile::tempdir().unwrap();
        let open = |name: &str| Store::open(&dir.path().join(name)).unwrap();
        // A second file stands in for the server.
        let (mut file, mut server) = (open("file.db"), open("server.db"));
        assert!(local_data(&mut file).unwrap().is_none(), "nothing to ask");
        let mut tx = file.begin().unwrap();
        tx.insert_circuit("a").unwrap();
        tx.commit().unwrap();
        let question = local_data(&mut file).unwrap();
        assert!(matches!(question, Some(Error::LocalData { circuits: 1, meters: 0, readings: 0, prices: 0 })));

        let lock = copy(&mut file, &mut server).unwrap();
        assert!(open("file.db").begin().is_err(), "nobody else writes to the file");
        drop(lock);
        assert!(matches!(copy(&mut file, &mut server), Err(Error::NotEmpty)));
        assert_eq!(server.read().unwrap().circuits().unwrap().len(), 1);
        assert_eq!(file.read().unwrap().circuits().unwrap().len(), 1);
    }
}
