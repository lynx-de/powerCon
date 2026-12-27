//! The session and the command registry. Everything the user can do is a `CommandSpec` here;
//! the window and the command line dispatch by id through `Session::run`.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]

mod changelog;
mod cmd;
mod keychain;
mod settings;
mod update;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use keychain::Keychain;
use powercon_store::{Store, Tx};
use serde_json::{Value, json};
use settings::Settings;
use update::Update;

pub use cmd::commands;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("unknown command: {0}")]
    UnknownCommand(String),
    #[error("internal error in {0}")]
    Panic(String),
    #[error("params: {0}")]
    Params(serde_json::Error),
    #[error(
        "deleting {name} also deletes {meters} meter(s) and {readings} reading(s){}; repeat with \"confirm\": true",
        if *prices > 0 { format!(" as well as {prices} price period(s)") } else { String::new() }
    )]
    Confirm { name: String, meters: usize, readings: usize, prices: usize },
    #[error("{0} has no active meter to replace")]
    NoActiveMeter(String),
    #[error("there is already a circuit named {0}")]
    NameTaken(String),
    #[error("the system names no folder for app data; set POWERCON_DATA_DIR and POWERCON_CONFIG_DIR")]
    NoDataDir,
    #[error("config.json: {0}")]
    Config(std::io::Error),
    #[error("keychain of the system: {0}")]
    Keychain(String),
    #[error(
        "this computer holds {circuits} circuit(s), {meters} meter(s), {readings} reading(s) and {prices} price \
         period(s) and the database on the server is empty; repeat with \"local\": \"copy\" to take them along or \
         \"leave\" to start empty"
    )]
    LocalData { circuits: usize, meters: usize, readings: usize, prices: usize },
    #[error("the database on the server already holds data; nothing was copied")]
    NotEmpty,
    #[error("the storage was changed in the meantime; nothing was done")]
    Switched,
    /// Data of one circuit fails a sum over all of them.
    #[error("{0}: {1}")]
    InCircuit(String, Box<Error>),
    #[error(transparent)]
    Model(#[from] powercon_model::Error),
    #[error(transparent)]
    Store(#[from] powercon_store::Error),
    #[error(transparent)]
    Update(#[from] powercon_update::Error),
}

impl Error {
    /// For the window: a code it has a text for in every language, the values for that text, and the English message
    /// for the codes that need it. Dates are ISO, values are watt-hours.
    pub fn to_json(&self) -> Value {
        use powercon_model::Error as M;
        use powercon_store::Error as S;
        let (code, args) = match self {
            Error::Confirm { name, meters, readings, prices } => {
                ("confirm", json!({ "name": name, "meters": meters, "readings": readings, "prices": prices }))
            }
            // The code of what is wrong, plus where.
            Error::InCircuit(name, inner) => {
                let mut error = inner.to_json();
                error["args"]["circuit"] = json!(name);
                return error;
            }
            Error::NoActiveMeter(name) => ("no_active_meter", json!({ "name": name })),
            Error::NameTaken(name) => ("name_taken", json!({ "name": name })),
            Error::NoDataDir => ("no_data_dir", json!({})),
            Error::Config(_) => ("config", json!({})),
            Error::Keychain(_) => ("keychain", json!({})),
            Error::LocalData { circuits, meters, readings, prices } => (
                "local_data",
                json!({ "circuits": circuits, "meters": meters, "readings": readings, "prices": prices }),
            ),
            Error::NotEmpty => ("not_empty", json!({})),
            Error::Switched => ("switched", json!({})),
            Error::Store(e) => match e {
                S::NotFound(..) => ("not_found", json!({})),
                S::Count => return Error::Model(M::Count).to_json(),
                S::Server(_) => ("server", json!({})),
                S::Unreachable(_) => ("unreachable", json!({})),
                S::Tls(_) => ("tls", json!({})),
                S::Login(_) => ("login", json!({})),
                S::Newer => ("newer", json!({})),
                S::Busy => ("busy", json!({})),
                S::Unconfirmed => ("unconfirmed", json!({})),
                S::Denied(_) => ("denied", json!({})),
                S::Foreign => ("foreign", json!({})),
                S::Half => ("half", json!({})),
                S::Io(_) | S::Database(_) | S::Migration(_) => ("storage", json!({})),
            },
            Error::Model(e) => match e {
                M::Name => ("name", json!({})),
                M::Number => ("number", json!({})),
                M::Count => (
                    "count",
                    json!({
                        "circuits": powercon_model::MAX_CIRCUITS, "meters": powercon_model::MAX_METERS,
                        "readings": powercon_model::MAX_READINGS,
                    }),
                ),
                M::DateRange(date) => ("date_range", json!({ "date": date })),
                M::ValueRange(_) => ("value_range", json!({ "max": powercon_model::MAX_WH })),
                M::Kind(date, number) => ("kind", json!({ "date": date, "number": number })),
                M::OutsideMeter { date, number } => ("outside_meter", json!({ "date": date, "number": number })),
                M::SameDay(date, number) => ("same_day", json!({ "date": date, "number": number })),
                M::Below { register, date, value, previous_date, previous } => (
                    "below",
                    json!({
                        "register": register, "date": date, "value": value,
                        "previous_date": previous_date, "previous": previous,
                    }),
                ),
                M::Overlap(a, b) => ("overlap", json!({ "a": a, "b": b })),
                M::PriceRange(_) => ("price_range", json!({})),
                M::PriceCount => ("price_count", json!({ "max": powercon_model::MAX_PRICES })),
                M::PriceDay(date) => ("price_day", json!({ "date": date })),
            },
            Error::Update(e) => {
                use powercon_update::Error as U;
                let code = match e {
                    U::Http(_) => "update_network",
                    U::Format(_) | U::NoFile(_) => "update_release",
                    U::Checksum(_) => "update_checksum",
                    U::Signature(_) => "update_signature",
                    U::Io(_) => "update_io",
                    U::DevelopmentBuild => "update_development",
                    U::SystemInstall => "update_system",
                    U::NotAnAppImage => "update_appimage",
                    U::NotTheWindow => "update_window",
                    U::ReadOnly(_) => "update_readonly",
                };
                (code, json!({}))
            }
            // Bugs of the window, not mistakes of the user.
            Error::UnknownCommand(_) | Error::Panic(_) | Error::Params(_) => ("internal", json!({})),
        };
        json!({ "code": code, "args": args, "message": self.to_string() })
    }
}

/// One command: id, English label for the command line, documentation of its params, and what it does.
pub struct CommandSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub params: &'static str,
    pub run: fn(&Session, &Value) -> Result<Value, Error>,
}

/// The app's state; the window reads it, commands change it. Commands may run at the same time: only those that need
/// the data wait for each other (D23).
pub struct Session {
    data_dir: PathBuf,
    config_dir: PathBuf,
    /// Held by `storage.check` and `storage.change` from start to end: of two changes the later one counts. Whoever
    /// takes several locks takes them in the order of these fields; the lock of `config.json` (`Settings::update`)
    /// comes last and is never held while waiting for a server.
    connecting: Mutex<()>,
    /// Opened by the first command that needs it.
    store: Mutex<Option<Store>>,
    /// How often another database took the place of `store`.
    switches: AtomicU64,
    keychain: Keychain,
    update: Update,
}

impl Session {
    /// A session on the user's data and settings: in `POWERCON_DATA_DIR` and `POWERCON_CONFIG_DIR`, else in the
    /// system's folders for them.
    pub fn open() -> Result<Session, Error> {
        let dir = |variable: &str, system: Option<PathBuf>| -> Result<PathBuf, Error> {
            match std::env::var_os(variable).filter(|d| !d.is_empty()) {
                Some(dir) => Ok(dir.into()),
                None => Ok(system.ok_or(Error::NoDataDir)?.join("powercon")),
            }
        };
        Ok(Session::new(dir("POWERCON_DATA_DIR", dirs::data_dir())?, dir("POWERCON_CONFIG_DIR", dirs::config_dir())?))
    }

    pub fn new(data_dir: PathBuf, config_dir: PathBuf) -> Session {
        Session {
            data_dir,
            config_dir,
            store: Mutex::default(),
            switches: AtomicU64::default(),
            connecting: Mutex::default(),
            keychain: Keychain::default(),
            update: Update::default(),
        }
    }

    /// The window calls it at start: only the window can be updated.
    pub fn allow_update(&mut self) {
        self.update.window = true;
    }

    /// Removes what an earlier update left next to the program; the window calls it at start.
    pub fn cleanup_update(&self) {
        self.update.cleanup();
    }

    /// Where the local data is; the window locks it (D28).
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// The data, for one command at a time. A panic leaves it usable: its transaction was rolled back.
    /// An error when the storage changed while the command waited: its ids belong to the old database.
    pub(crate) fn lock(&self) -> Result<MutexGuard<'_, Option<Store>>, Error> {
        let switches = self.switches.load(Ordering::SeqCst);
        let store = self.lock_to_switch();
        if self.switches.load(Ordering::SeqCst) == switches { Ok(store) } else { Err(Error::Switched) }
    }

    /// As `lock`, for a command that uses no ids but changes the storage with `switch`.
    pub(crate) fn lock_to_switch(&self) -> MutexGuard<'_, Option<Store>> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts another database, or the one the settings name, in the place of the locked one.
    pub(crate) fn switch(&self, current: &mut Option<Store>, new: Option<Store>) {
        *current = new;
        self.switches.fetch_add(1, Ordering::SeqCst);
    }

    pub(crate) fn lock_connecting(&self) -> MutexGuard<'_, ()> {
        self.connecting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Begins a transaction on the locked `store` and opens it when needed.
    pub(crate) fn begin<'a>(&self, store: &'a mut Option<Store>) -> Result<Tx<'a>, Error> {
        self.transaction(store, Store::begin)
    }

    /// As `begin`, for a command that only reads: it does not wait for another powerCon that is saving.
    pub(crate) fn read<'a>(&self, store: &'a mut Option<Store>) -> Result<Tx<'a>, Error> {
        self.transaction(store, Store::read)
    }

    /// Refuses when another powerCon has changed the storage, until `storage.reopen`: ids of the old database may still
    /// be on their way. Looks only once the transaction has begun: until then a copy to a server may hold it up (D30).
    fn transaction<'a>(
        &self,
        store: &'a mut Option<Store>,
        begin: fn(&'a mut Store) -> Result<Tx<'a>, powercon_store::Error>,
    ) -> Result<Tx<'a>, Error> {
        let store = self.opened(store)?;
        let server = store.server().cloned();
        let tx = begin(store);
        // Settings that cannot be read do not say that it has changed.
        if Settings::load(&self.config_dir).is_ok_and(|settings| settings.server != server) {
            return Err(Error::Switched);
        }
        Ok(tx?)
    }

    fn opened<'a>(&self, store: &'a mut Option<Store>) -> Result<&'a mut Store, Error> {
        let open = match store.take() {
            Some(store) => store,
            None => match Settings::load(&self.config_dir)?.server {
                None => self.open_file()?,
                Some(server) => Store::connect(&server, self.keychain.get(&server)?.as_deref())?,
            },
        };
        Ok(store.insert(open))
    }

    fn open_file(&self) -> Result<Store, Error> {
        Ok(Store::open(&self.data_dir.join("powercon.db"))?)
    }

    /// Runs command `id`. A panic that escapes a command becomes an error (last-resort guard).
    pub fn run(&self, id: &str, params: &Value) -> Result<Value, Error> {
        let spec = commands().iter().find(|c| c.id == id).ok_or_else(|| Error::UnknownCommand(id.into()))?;
        self.run_spec(spec, params)
    }

    fn run_spec(&self, spec: &CommandSpec, params: &Value) -> Result<Value, Error> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (spec.run)(self, params)))
            .unwrap_or_else(|_| Err(Error::Panic(spec.id.into())))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A session on an empty folder; the folder goes when the first value is dropped.
    fn session() -> (tempfile::TempDir, Session) {
        let dir = tempfile::tempdir().unwrap();
        let session = Session::new(dir.path().join("data"), dir.path().join("config"));
        (dir, session)
    }

    fn fails(s: &Session, id: &str, params: Value) -> String {
        s.run(id, &params).unwrap_err().to_string()
    }

    #[test]
    fn ids_are_unique_and_labelled() {
        let mut ids: Vec<_> = commands().iter().map(|c| c.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), commands().len());
        assert!(commands().iter().all(|c| !c.label.is_empty() && c.id.contains('.')));
    }

    #[test]
    fn version_and_unknown_commands() {
        let (dir, s) = session();
        assert_eq!(s.run("app.version", &Value::Null).unwrap(), env!("CARGO_PKG_VERSION"));
        let notes = s.run("app.releaseNotes", &Value::Null).unwrap();
        assert!(notes.as_array().unwrap().iter().any(|v| v["running"] == true));
        assert!(matches!(s.run("nope", &Value::Null), Err(Error::UnknownCommand(_))));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0, "the version needs no database");
    }

    #[test]
    fn a_panic_is_an_error_and_undoes_the_command() {
        let (_dir, s) = session();
        let spec = CommandSpec {
            id: "test.panic",
            label: "",
            params: "",
            run: |s, _| {
                let mut store = s.lock()?;
                let mut tx = s.begin(&mut store)?;
                tx.insert_circuit("half done")?;
                panic!("on purpose")
            },
        };
        assert!(matches!(s.run_spec(&spec, &Value::Null), Err(Error::Panic(_))));
        assert_eq!(s.run("circuit.list", &Value::Null).unwrap(), json!([]));
    }

    #[test]
    fn a_circuit_with_a_replaced_meter() {
        let (_dir, s) = session();
        let run = |id: &str, params: Value| s.run(id, &params).unwrap();
        let circuit = run("circuit.create", json!({ "name": " Haushalt " }))["id"].clone();
        let start = json!({ "1.8.0": 1_000_000 });
        let old = json!({ "circuit": circuit, "number": "A", "installed": "2024-12-31", "start": start });
        let old = run("meter.create", old)["id"].clone();
        run("reading.create", json!({ "meter": old, "date": "2025-03-31", "values": { "1.8.0": 1_900_000 } }));
        let new = run(
            "meter.replace",
            json!({
                "circuit": circuit, "date": "2025-07-01", "end": { "1.8.0": 2_800_000 },
                "number": "B", "start": { "1.8.1": 0, "1.8.2": 0 }, "ht": "1.8.2",
            }),
        )["id"]
            .clone();
        let values = json!({ "1.8.1": 650_000, "1.8.2": 1_200_000 });
        let r = run("reading.create", json!({ "meter": new, "date": "2025-12-31", "values": values }));
        assert_eq!(r["unusually_high"], Value::Null);
        assert_eq!(
            run("consumption.years", json!({ "circuit": circuit })),
            json!({
                "years": [{
                    "first_year": 2025, "year": 2025, "from": "2024-12-31", "to": "2025-12-31", "days": 365,
                    "normal": 1_800_000, "ht": 1_200_000, "nt": 650_000, "total": 3_650_000,
                    "per_day": 10_000, "per_365_days": 3_650_000, "nt_share": 351, "cost": null,
                    "cost_per_day": null, "price_missing": true, "calculated": false, "change": null,
                    "cost_change": null,
                }],
                "open_since": "2025-12-31",
            })
        );
        let shown = run("circuit.show", json!({ "circuit": circuit }));
        assert_eq!(shown["name"], "Haushalt");
        assert_eq!(shown["meters"][0]["removed"], json!({ "date": "2025-07-01", "values": { "1.8.0": 2_800_000 } }));
        assert_eq!(shown["meters"][1]["readings"][0]["values"], values);
    }

    #[test]
    fn corrections_and_refusals() {
        let (_dir, s) = session();
        s.run("circuit.create", &json!({ "name": "a" })).unwrap();
        assert!(fails(&s, "meter.replace", json!({ "circuit": 1, "date": "2026-02-01", "end": { "1.8.0": 1 }, "number": "B", "start": { "1.8.0": 0 } })).contains("no active meter"));
        let meter = json!({ "circuit": 1, "number": "A", "installed": "2026-01-01", "start": { "1.8.0": 0 } });
        s.run("meter.create", &meter).unwrap();
        assert!(fails(&s, "meter.create", meter).contains("one active meter"));
        let reading = |date: &str, wh: i64| json!({ "meter": 1, "date": date, "values": { "1.8.0": wh } });
        s.run("reading.create", &reading("2026-02-01", 310)).unwrap();
        let high = s.run("reading.create", &reading("2026-03-01", 3110)).unwrap();
        assert_eq!(high["unusually_high"], json!({ "per_day": 100, "usual_per_day": 10 }));
        assert!(fails(&s, "reading.create", reading("2026-04-01", 3000)).contains("below the 3110 Wh"));
        assert!(fails(&s, "reading.change", json!({ "reading": 1, "values": { "1.8.0": 4000 } })).contains("below"));
        s.run("reading.change", &json!({ "reading": 2, "date": "2026-03-02", "values": { "1.8.0": 600 } })).unwrap();

        // Replace, take it back, and change the kind of a meter without readings.
        let replace = json!({
            "circuit": 1, "date": "2026-04-01", "end": { "1.8.0": 9000 }, "number": "B", "start": { "1.8.0": 0 },
        });
        let high = s.run("meter.replace", &replace).unwrap();
        assert_eq!(high["unusually_high"], json!({ "per_day": 280, "usual_per_day": 10 }));
        assert!(fails(&s, "meter.change", json!({ "meter": 1, "removed": null })).contains("overlap"));
        s.run("meter.change", &json!({ "meter": 2, "start": { "1.8.1": 0, "1.8.2": 0 } })).unwrap();
        s.run("meter.delete", &json!({ "meter": 2 })).unwrap();
        s.run("meter.change", &json!({ "meter": 1, "number": "A2" })).unwrap();
        let shown = s.run("circuit.show", &json!({ "circuit": 1 })).unwrap();
        assert_eq!(shown["meters"][0]["removed"]["date"], "2026-04-01", "a field left out stays");
        s.run("meter.change", &json!({ "meter": 1, "removed": null })).unwrap();
        let shown = s.run("circuit.show", &json!({ "circuit": 1 })).unwrap();
        assert_eq!(shown["meters"][0]["removed"], Value::Null);
        assert_eq!(shown["meters"][0]["readings"][1]["date"], "2026-03-02");

        // The meter before the first one, entered later.
        let earlier = json!({
            "circuit": 1, "number": "Z", "installed": "2025-01-01", "start": { "1.8.0": 5 },
            "removed": { "date": "2026-01-01", "values": { "1.8.0": 9 } },
        });
        let earlier = s.run("meter.create", &earlier).unwrap()["id"].clone();
        s.run("meter.delete", &json!({ "meter": earlier })).unwrap();

        assert!(fails(&s, "meter.delete", json!({ "meter": 1 })).contains("2 reading(s)"));
        assert!(fails(&s, "circuit.delete", json!({ "circuit": 1 })).contains("1 meter(s) and 2 reading(s)"));
        s.run("reading.delete", &json!({ "reading": 1 })).unwrap();
        s.run("circuit.rename", &json!({ "circuit": 1, "name": "b" })).unwrap();
        assert_eq!(s.run("circuit.list", &Value::Null).unwrap(), json!([{ "id": 1, "name": "b" }]));
        s.run("circuit.delete", &json!({ "circuit": 1, "confirm": true })).unwrap();
        assert_eq!(s.run("circuit.list", &Value::Null).unwrap(), json!([]));
    }

    /// The worked example of `docs/concept.md`, through the commands.
    #[test]
    fn prices_give_cost_per_year_and_over_all_circuits() {
        let (_dir, s) = session();
        s.run("circuit.create", &json!({ "name": "a" })).unwrap();
        let meter = json!({ "circuit": 1, "number": "A", "installed": "2024-12-31", "start": { "1.8.0": 1_000_000 } });
        s.run("meter.create", &meter).unwrap();
        s.run("reading.create", &json!({ "meter": 1, "date": "2025-12-31", "values": { "1.8.0": 4_650_000 } }))
            .unwrap();
        let price = |from: &str, normal: i64| json!({ "circuit": 1, "from": from, "energy": { "normal": normal }, "base": 10_000_000 });
        s.run("price.create", &price("2024-12-31", 300_000)).unwrap();
        s.run("price.create", &price("2025-07-01", 400_000)).unwrap();
        assert!(fails(&s, "price.create", price("2025-07-01", 1)).contains("already a price period"));
        assert!(fails(&s, "price.change", json!({ "price": 2, "from": "2024-12-31" })).contains("already"));
        let years = s.run("consumption.years", &json!({ "circuit": 1 })).unwrap();
        assert_eq!(years["years"][0]["cost"]["total"], 1_398_000_000i64);
        assert_eq!(years["years"][0]["calculated"], true);
        let all = s.run("consumption.all", &Value::Null).unwrap();
        assert_eq!(all[0]["cost"]["total"], 1_398_000_000i64);
        assert_eq!(all[0]["circuits"][0]["share"], 1000);

        s.run("price.change", &json!({ "price": 2, "energy": { "normal": 300_000 } })).unwrap();
        let listed = s.run("price.list", &json!({ "circuit": 1 })).unwrap();
        assert_eq!(
            listed[1],
            json!({ "id": 2, "from": "2025-07-01", "energy": { "normal": 300_000 }, "base": 10_000_000 })
        );
        s.run("price.delete", &json!({ "price": 2 })).unwrap();
        assert!(fails(&s, "price.delete", json!({ "price": 2 })).contains("no price 2"));

        // A circuit with nothing but prices is not deleted without asking.
        s.run("circuit.create", &json!({ "name": "b" })).unwrap();
        s.run(
            "price.create",
            &json!({ "circuit": 2, "from": "2025-01-01", "energy": { "ht": 1, "nt": 1 }, "base": 0 }),
        )
        .unwrap();
        assert!(fails(&s, "circuit.delete", json!({ "circuit": 2 })).contains("1 price period(s)"));
    }

    #[test]
    fn a_failing_sum_names_the_circuit() {
        let (_dir, s) = session();
        s.run("circuit.create", &json!({ "name": "Wallbox" })).unwrap();
        // Past the commands: a row no command would store.
        let mut store = s.lock().unwrap();
        let mut tx = s.begin(&mut store).unwrap();
        let energy = powercon_model::Energy::Single { normal: 1 };
        tx.insert_price(
            1,
            &powercon_model::Price { id: 0, from: time::macros::date!(2025 - 01 - 01), energy, base: -1 },
        )
        .unwrap();
        tx.commit().unwrap();
        drop(store);
        let error = s.run("consumption.all", &Value::Null).unwrap_err();
        assert!(error.to_string().starts_with("Wallbox: "), "{error}");
        assert_eq!(error.to_json()["args"]["circuit"], "Wallbox");
    }

    #[test]
    fn checking_a_reading_stores_nothing() {
        let (_dir, s) = session();
        s.run("circuit.create", &json!({ "name": "a" })).unwrap();
        let meter = json!({ "circuit": 1, "number": "A", "installed": "2026-01-01", "start": { "1.8.0": 0 } });
        s.run("meter.create", &meter).unwrap();
        let reading = |date: &str, wh: i64| json!({ "meter": 1, "date": date, "values": { "1.8.0": wh } });
        let got = s.run("reading.check", &reading("2026-02-01", 310)).unwrap();
        let since = json!({ "from": "2026-01-01", "days": 31, "total": 310, "per_day": 10 });
        assert_eq!(got, json!({ "since_last": since, "unusually_high": null }));
        s.run("reading.create", &reading("2026-02-01", 310)).unwrap();
        let got = s.run("reading.check", &reading("2026-03-01", 3110)).unwrap();
        assert_eq!(got["unusually_high"], json!({ "per_day": 100, "usual_per_day": 10 }));
        assert!(fails(&s, "reading.check", reading("2026-03-01", 300)).contains("below"));
        let entries = s.run("consumption.entries", &json!({ "circuit": 1 })).unwrap();
        assert_eq!(
            entries,
            json!([
                { "kind": "start", "meter": 1, "reading": null, "date": "2026-01-01", "values": { "1.8.0": 0 },
                  "used": null },
                { "kind": "reading", "meter": 1, "reading": 1, "date": "2026-02-01", "values": { "1.8.0": 310 },
                  "used": 310 },
            ])
        );
    }

    #[test]
    fn settings_are_kept_and_a_broken_file_is_not_overwritten() {
        let (dir, s) = session();
        let none = json!({ "language": null, "accent": null, "dark": null, "server": null });
        assert_eq!(s.run("settings.show", &Value::Null).unwrap(), none);
        s.run("settings.change", &json!({ "language": "de", "dark": true })).unwrap();
        s.run("settings.change", &json!({ "accent": "orange", "dark": null })).unwrap();
        let shown = s.run("settings.show", &Value::Null).unwrap();
        assert_eq!(shown, json!({ "language": "de", "accent": "orange", "dark": null, "server": null }));
        assert!(fails(&s, "settings.change", json!({ "language": "fr" })).contains("fr"));

        let file = dir.path().join("config/config.json");
        std::fs::write(&file, "{ broken").unwrap();
        assert!(fails(&s, "settings.show", Value::Null).starts_with("config.json: "));
        assert!(fails(&s, "settings.change", json!({ "language": "en" })).starts_with("config.json: "));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ broken");

        let large = format!("{{}}{}", " ".repeat(64 * 1024));
        std::fs::write(&file, &large).unwrap();
        assert_eq!(fails(&s, "settings.change", json!({ "language": "en" })), "config.json: larger than 64 KiB");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), large);
    }

    #[test]
    fn a_broken_config_is_replaced_and_kept() {
        let (dir, s) = session();
        let config = dir.path().join("config");
        s.run("settings.change", &json!({ "language": "de" })).unwrap();
        assert_eq!(s.run("settings.reset", &Value::Null).unwrap()["language"], "de", "a good file stays");
        std::fs::write(config.join("config.json"), "{ broken").unwrap();
        assert!(fails(&s, "circuit.list", Value::Null).starts_with("config.json: "));
        assert_eq!(s.run("settings.reset", &Value::Null).unwrap()["language"], Value::Null);
        assert_eq!(s.run("circuit.list", &Value::Null).unwrap(), json!([]));
        let kept = std::fs::read_dir(&config)
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.to_string_lossy().contains("config.json.broken-"))
            .unwrap();
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "{ broken");
    }

    #[test]
    fn a_server_that_fails_changes_nothing() {
        let (dir, s) = session();
        s.run("circuit.create", &json!({ "name": "a" })).unwrap();
        // Bound and closed again: nobody listens.
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let server = json!({ "kind": "postgres", "host": "127.0.0.1", "port": port, "database": "d", "user": "u" });
        let p = json!({ "server": server, "password": "marker-password" });
        for id in ["storage.check", "storage.change"] {
            let e = s.run(id, &p).unwrap_err();
            assert_eq!(e.to_json()["code"], "unreachable");
            assert!(!format!("{e} {e:?} {}", e.to_json()).contains("marker-password"));
        }
        assert!(matches!(s.run("storage.change", &json!({})), Err(Error::Params(_))));
        let e = s.run("storage.check", &json!({ "server": server, "password": 4711 })).unwrap_err();
        assert!(!e.to_string().contains("4711"), "{e}");
        assert_eq!(s.run("settings.show", &Value::Null).unwrap()["server"], Value::Null);
        assert_eq!(s.run("circuit.list", &Value::Null).unwrap(), json!([{ "id": 1, "name": "a" }]));

        // With an unreachable server in the settings, the settings still open and the local file can be chosen.
        std::fs::create_dir_all(dir.path().join("config")).unwrap();
        std::fs::write(dir.path().join("config/config.json"), json!({ "server": server }).to_string()).unwrap();
        let s = Session::new(dir.path().join("data"), dir.path().join("config"));
        assert_eq!(s.run("circuit.list", &Value::Null).unwrap_err().to_json()["code"], "unreachable");
        s.run("settings.change", &json!({ "language": "de" })).unwrap();
        let shown = s.run("settings.show", &Value::Null).unwrap();
        assert_eq!((&shown["server"]["port"], &shown["server"]["tls"]), (&json!(port), &json!("verify")));
        s.run("storage.change", &json!({ "server": null })).unwrap();
        assert_eq!(s.run("circuit.list", &Value::Null).unwrap(), json!([{ "id": 1, "name": "a" }]));
    }

    #[test]
    fn a_slow_database_holds_up_only_what_needs_it() {
        let (_dir, s) = session();
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let server = json!({ "kind": "postgres", "host": "127.0.0.1", "port": port, "database": "d", "user": "u" });
        // As a command that waits for its server.
        let slow = s.lock().unwrap();
        std::thread::scope(|scope| {
            let (done, wait) = std::sync::mpsc::channel();
            let s = &s;
            scope.spawn(move || {
                s.run("app.version", &Value::Null).unwrap();
                s.run("settings.change", &json!({ "language": "de" })).unwrap();
                s.run("settings.show", &Value::Null).unwrap();
                for id in ["storage.check", "storage.change"] {
                    assert_eq!(s.run(id, &json!({ "server": server })).unwrap_err().to_json()["code"], "unreachable");
                }
                done.send(()).unwrap();
            });
            let result = wait.recv_timeout(std::time::Duration::from_secs(30));
            // Before the assertion, else a failure would wait for the thread forever.
            drop(slow);
            result.unwrap();
        });
        assert_eq!(s.run("circuit.list", &Value::Null).unwrap(), json!([]));
    }

    #[test]
    fn settings_changed_while_the_storage_changes_are_kept() {
        let (dir, s) = session();
        let slow = s.lock().unwrap();
        std::thread::scope(|scope| {
            let s = &s;
            let storage = scope.spawn(|| s.run("storage.change", &json!({ "server": null })).unwrap());
            // It has opened the file and now waits for the data.
            let started = std::time::Instant::now();
            while !dir.path().join("data/powercon.db").exists() && started.elapsed().as_secs() < 10 {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
            let (done, wait) = std::sync::mpsc::channel();
            scope.spawn(move || done.send(s.run("settings.change", &json!({ "language": "de" })).is_ok()));
            let result = wait.recv_timeout(std::time::Duration::from_secs(10));
            drop(slow);
            assert_eq!(result, Ok(true));
            assert_eq!(storage.join().unwrap()["language"], "de");
        });
    }

    #[test]
    fn a_command_that_waited_for_the_old_database_does_not_run_on_the_new_one() {
        let (_dir, s) = session();
        s.run("circuit.create", &json!({ "name": "a" })).unwrap();
        let mut slow = s.lock().unwrap();
        std::thread::scope(|scope| {
            let s = &s;
            let delete = scope.spawn(move || s.run("circuit.delete", &json!({ "circuit": 1, "confirm": true })));
            // It now waits for the data.
            std::thread::sleep(std::time::Duration::from_millis(200));
            s.switch(&mut slow, None);
            drop(slow);
            assert!(matches!(delete.join().unwrap(), Err(Error::Switched)));
        });
        assert_eq!(s.run("circuit.list", &Value::Null).unwrap(), json!([{ "id": 1, "name": "a" }]));
    }

    /// As another powerCon would: only the settings change. Nobody listens at the server they then name.
    fn change_elsewhere(s: &Session, to_server: bool) {
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let server = json!({ "kind": "postgres", "host": "127.0.0.1", "port": port, "database": "d", "user": "u" });
        let server = to_server.then(|| serde_json::from_value(server).unwrap());
        Settings::update(&s.config_dir, |c| c.server = server).unwrap();
    }

    #[test]
    fn a_storage_changed_elsewhere_is_used_only_after_reopening() {
        let (dir, s) = session();
        s.run("circuit.create", &json!({ "name": "a" })).unwrap();
        assert_eq!(s.run("storage.reopen", &Value::Null).unwrap(), Value::Null, "nothing has changed");
        change_elsewhere(&s, true);
        // Every command, not only the first: ids of the old database may still be on their way.
        for _ in 0..2 {
            assert!(matches!(s.run("circuit.create", &json!({ "name": "b" })), Err(Error::Switched)));
            assert!(matches!(s.run("circuit.list", &Value::Null), Err(Error::Switched)));
        }
        assert_eq!(s.run("storage.reopen", &Value::Null).unwrap()["server"]["host"], "127.0.0.1");
        assert_eq!(s.run("circuit.list", &Value::Null).unwrap_err().to_json()["code"], "unreachable");
        change_elsewhere(&s, false);
        assert_eq!(s.run("circuit.list", &Value::Null).unwrap(), json!([{ "id": 1, "name": "a" }]), "no b");

        // Settings that cannot be read do not say that the storage has changed.
        std::fs::write(dir.path().join("config/config.json"), "{ broken").unwrap();
        s.run("circuit.create", &json!({ "name": "c" })).unwrap();
    }

    #[test]
    fn nothing_is_written_to_a_file_another_powercon_has_just_left() {
        let (_dir, s) = session();
        s.run("circuit.create", &json!({ "name": "a" })).unwrap();
        // The other one copies the file and holds its lock until the settings are saved.
        let mut other = s.open_file().unwrap();
        let copying = other.begin().unwrap();
        std::thread::scope(|scope| {
            let create = scope.spawn(|| s.run("circuit.create", &json!({ "name": "b" })));
            // It now waits for the lock.
            std::thread::sleep(std::time::Duration::from_millis(300));
            change_elsewhere(&s, true);
            drop(copying);
            assert!(matches!(create.join().unwrap(), Err(Error::Switched)));
        });
        assert_eq!(other.read().unwrap().circuits().unwrap().len(), 1);
    }

    #[test]
    fn a_circuit_that_cannot_be_read_can_be_deleted() {
        let (_dir, s) = session();
        s.run("circuit.create", &json!({ "name": "a" })).unwrap();
        let mut store = s.lock().unwrap();
        let mut tx = s.begin(&mut store).unwrap();
        let meter = powercon_model::Meter {
            id: 0,
            number: "A".into(),
            ht: powercon_model::HtRegister::First,
            installed: time::macros::date!(2025 - 01 - 01),
            start: powercon_model::Values::Normal { total: 0 },
            removed: None,
            readings: Vec::new(),
        };
        for _ in 0..=powercon_model::MAX_METERS {
            tx.insert_meter(1, &meter).unwrap();
        }
        tx.commit().unwrap();
        drop(store);
        for id in ["circuit.show", "circuit.delete"] {
            assert_eq!(s.run(id, &json!({ "circuit": 1 })).unwrap_err().to_json()["code"], "count", "{id}");
        }
        s.run("circuit.delete", &json!({ "circuit": 1, "confirm": true })).unwrap();
        assert_eq!(s.run("circuit.list", &Value::Null).unwrap(), json!([]));
        let again = s.run("circuit.delete", &json!({ "circuit": 1, "confirm": true })).unwrap_err();
        assert_eq!(again.to_json()["code"], "not_found");
    }

    #[test]
    fn a_password_belongs_to_one_login_and_kind_of_connection() {
        let (dir, s) = session();
        let server = |more: Value| -> powercon_store::Server {
            let mut v = json!({ "kind": "mysql", "host": "db.local", "database": "d", "user": "u" });
            v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            serde_json::from_value(v).unwrap()
        };
        let checked = server(json!({}));
        assert_eq!(keychain::account(&checked), r#"["mysql","u","db.local",3306,"d"]"#, "as 26.52.01 stored it");
        s.keychain.set(&checked, Some("p")).unwrap();
        assert_eq!(s.keychain.get(&server(json!({ "host": "DB.local" }))).unwrap().as_deref(), Some("p"));
        for other in [json!({ "tls": "off" }), json!({ "tls": "unchecked" }), json!({ "host": "db2.local" })] {
            assert_eq!(s.keychain.get(&server(other)).unwrap(), None);
        }

        // The one of a server that is no longer used stays (D20).
        std::fs::create_dir_all(dir.path().join("config")).unwrap();
        std::fs::write(dir.path().join("config/config.json"), json!({ "server": checked }).to_string()).unwrap();
        s.run("storage.change", &json!({ "server": null })).unwrap();
        assert_eq!(s.keychain.get(&checked).unwrap().as_deref(), Some("p"));
    }

    /// The window shows no English message to a German user where it can say it itself.
    #[test]
    fn every_error_has_a_text_in_the_window() {
        use powercon_model::Error as M;
        let day = time::macros::date!(2026 - 01 - 01);
        let a = || "a".to_string();
        let errors: Vec<Error> = vec![
            Error::UnknownCommand(a()),
            Error::Panic(a()),
            Error::Confirm { name: a(), meters: 1, readings: 1, prices: 1 },
            Error::NoActiveMeter(a()),
            Error::NameTaken(a()),
            Error::NoDataDir,
            Error::Config(std::io::Error::other("x")),
            powercon_store::Error::NotFound("meter", 1).into(),
            powercon_store::Error::Io(std::io::Error::other("x")).into(),
            powercon_store::Error::Server("host").into(),
            powercon_store::Error::Unreachable(a()).into(),
            powercon_store::Error::Tls(a()).into(),
            powercon_store::Error::Login(a()).into(),
            powercon_store::Error::Newer.into(),
            powercon_store::Error::Busy.into(),
            Error::Keychain(a()),
            Error::Switched,
            powercon_store::Error::Unconfirmed.into(),
            powercon_store::Error::Denied(a()).into(),
            powercon_store::Error::Foreign.into(),
            Error::LocalData { circuits: 1, meters: 1, readings: 1, prices: 1 },
            Error::NotEmpty,
            powercon_store::Error::Half.into(),
            powercon_store::Error::Count.into(),
            M::Name.into(),
            M::Number.into(),
            M::Count.into(),
            M::DateRange(day).into(),
            M::ValueRange(1).into(),
            M::Kind(day, a()).into(),
            M::OutsideMeter { date: day, number: a() }.into(),
            M::SameDay(day, a()).into(),
            M::Below { register: "1.8.0", date: day, value: 1, previous_date: day, previous: 2 }.into(),
            M::Overlap(a(), a()).into(),
            M::PriceRange(1).into(),
            M::PriceCount.into(),
            M::PriceDay(day).into(),
            powercon_update::Error::Http(a()).into(),
            powercon_update::Error::Format(a()).into(),
            powercon_update::Error::Checksum(a()).into(),
            powercon_update::Error::Signature(a()).into(),
            powercon_update::Error::Io(a()).into(),
            powercon_update::Error::DevelopmentBuild.into(),
            powercon_update::Error::SystemInstall.into(),
            powercon_update::Error::NotAnAppImage.into(),
            powercon_update::Error::NotTheWindow.into(),
            powercon_update::Error::ReadOnly("x".into()).into(),
        ];
        for catalog in [
            include_str!("../../../frontend/src/locales/de.json"),
            include_str!("../../../frontend/src/locales/en.json"),
        ] {
            let catalog: Value = serde_json::from_str(catalog).unwrap();
            for e in &errors {
                let e = e.to_json();
                let text = catalog["errors"][e["code"].as_str().unwrap()].as_str();
                let text = text.unwrap_or_else(|| panic!("no text for {e}"));
                // Every value a text asks for is there.
                for name in text.split('{').skip(1).filter_map(|t| t.split('}').next()) {
                    assert!(name == "message" || !e["args"][name].is_null(), "{name} of {e}");
                }
            }
        }
    }

    #[test]
    fn no_two_circuits_get_the_same_name() {
        let (_dir, s) = session();
        s.run("circuit.create", &json!({ "name": "a" })).unwrap();
        s.run("circuit.create", &json!({ "name": "A" })).unwrap();
        for (id, params) in
            [("circuit.create", json!({ "name": " a " })), ("circuit.rename", json!({ "circuit": 2, "name": "a" }))]
        {
            assert_eq!(s.run(id, &params).unwrap_err().to_json()["code"], "name_taken", "{id}");
        }
        s.run("circuit.rename", &json!({ "circuit": 1, "name": "a " })).unwrap();

        // A database from before may hold two of one name: both work on, and each keeps it.
        let mut store = s.lock().unwrap();
        let mut tx = s.begin(&mut store).unwrap();
        tx.rename_circuit(2, "a").unwrap();
        tx.commit().unwrap();
        drop(store);
        s.run("circuit.rename", &json!({ "circuit": 2, "name": "a" })).unwrap();
        let both = json!([{ "id": 1, "name": "a" }, { "id": 2, "name": "a" }]);
        assert_eq!(s.run("circuit.list", &Value::Null).unwrap(), both);
    }

    #[test]
    fn a_name_that_does_not_fit_says_which_and_circuits_are_capped() {
        let (_dir, s) = session();
        assert!(fails(&s, "circuit.create", json!({ "name": " " })).contains("circuit name"));
        s.run("circuit.create", &json!({ "name": "a" })).unwrap();
        let meter = json!({ "circuit": 1, "number": " ", "installed": "2026-01-01", "start": { "1.8.0": 0 } });
        assert!(fails(&s, "meter.create", meter).contains("meter number"));

        let mut store = s.lock().unwrap();
        let mut tx = s.begin(&mut store).unwrap();
        for _ in 2..=powercon_model::MAX_CIRCUITS {
            tx.insert_circuit("x").unwrap();
        }
        tx.commit().unwrap();
        drop(store);
        assert!(fails(&s, "circuit.create", json!({ "name": "b" })).contains("at most 1000 circuits"));
    }

    #[test]
    fn too_many_circuits_are_listed_so_they_can_be_deleted() {
        let (_dir, s) = session();
        s.run("circuit.list", &Value::Null).unwrap();
        let mut store = s.lock().unwrap();
        let mut tx = s.begin(&mut store).unwrap();
        for _ in 0..=powercon_model::MAX_CIRCUITS {
            tx.insert_circuit("x").unwrap();
        }
        tx.commit().unwrap();
        drop(store);
        let list = s.run("circuit.list", &Value::Null).unwrap();
        assert_eq!(list.as_array().unwrap().len(), powercon_model::MAX_CIRCUITS + 1);
        assert_eq!(s.run("consumption.all", &Value::Null).unwrap_err().to_json()["code"], "count");
        let all = s.run("circuit.all", &Value::Null).unwrap();
        assert_eq!(all["circuits"].as_array().unwrap().len(), powercon_model::MAX_CIRCUITS + 1);
        assert_eq!((&all["totals"], &all["totals_error"]["code"]), (&json!([]), &json!("count")));
        s.run("circuit.delete", &json!({ "circuit": list[0]["id"] })).unwrap();
        s.run("consumption.all", &Value::Null).unwrap();
    }

    #[test]
    fn the_sum_names_the_circuit_with_too_many_meters() {
        use powercon_model::{HtRegister, MAX_METERS, Meter, Removal, Values};
        let (_dir, s) = session();
        s.run("circuit.create", &json!({ "name": "a" })).unwrap();
        let day = time::macros::date!(2026 - 01 - 01);
        let zero = Values::Normal { total: 0 };
        let meter = Meter {
            id: 0,
            number: "A".into(),
            ht: HtRegister::First,
            installed: day,
            start: zero,
            removed: Some(Removal { date: day, values: zero }),
            readings: Vec::new(),
        };
        let mut store = s.lock().unwrap();
        let mut tx = s.begin(&mut store).unwrap();
        for _ in 0..=MAX_METERS {
            tx.insert_meter(1, &meter).unwrap();
        }
        tx.commit().unwrap();
        drop(store);
        let e = s.run("consumption.all", &Value::Null).unwrap_err().to_json();
        assert_eq!((&e["code"], &e["args"]["circuit"]), (&json!("count"), &json!("a")));
        let all = s.run("circuit.all", &Value::Null).unwrap();
        let a = &all["circuits"][0];
        assert_eq!((&a["unreadable"], &a["error"]["code"], &a["meters"]), (&json!(true), &json!("count"), &json!([])));
        assert_eq!(all["totals_error"], e);
    }

    /// One circuit with a meter, a reading and a price period, each with the id 1.
    fn one_of_each() -> (tempfile::TempDir, Session) {
        let (dir, s) = session();
        let meter = json!({ "circuit": 1, "number": "A", "installed": "2026-01-01", "start": { "1.8.0": 0 } });
        for (id, params) in [
            ("circuit.create", json!({ "name": "a" })),
            ("meter.create", meter),
            ("reading.create", json!({ "meter": 1, "date": "2026-02-01", "values": { "1.8.0": 1 } })),
            ("price.create", json!({ "circuit": 1, "from": "2025-01-01", "energy": { "normal": 5 }, "base": 5 })),
        ] {
            s.run(id, &params).unwrap();
        }
        (dir, s)
    }

    #[test]
    fn all_at_once_is_what_the_single_commands_give_and_an_error_stays_with_its_circuit() {
        let (_dir, s) = one_of_each();
        let run = |id: &str, params: Value| s.run(id, &params).unwrap();
        run("reading.create", json!({ "meter": 1, "date": "2026-12-31", "values": { "1.8.0": 9 } }));
        let same = |circuit: &Value| {
            let id = json!({ "circuit": circuit["id"] });
            let shown = run("circuit.show", id.clone());
            for key in ["id", "name", "meters"] {
                assert_eq!(circuit[key], shown[key], "{key}");
            }
            for (key, command) in
                [("prices", "price.list"), ("years", "consumption.years"), ("entries", "consumption.entries")]
            {
                assert_eq!(circuit[key], run(command, id.clone()), "{key}");
            }
            assert_eq!((&circuit["error"], &circuit["unreadable"]), (&Value::Null, &json!(false)));
        };
        let all = run("circuit.all", Value::Null);
        same(&all["circuits"][0]);
        assert_eq!(all["circuits"][0]["years"]["years"].as_array().unwrap().len(), 1);
        assert_eq!((&all["totals"], &all["totals_error"]), (&run("consumption.all", Value::Null), &Value::Null));

        // Past the commands: a price no command would store, in the circuit between two others.
        run("circuit.create", json!({ "name": "b" }));
        run("circuit.create", json!({ "name": "c" }));
        let mut store = s.lock().unwrap();
        let mut tx = s.begin(&mut store).unwrap();
        let energy = powercon_model::Energy::Single { normal: 1 };
        let from = time::macros::date!(2025 - 01 - 01);
        tx.insert_price(2, &powercon_model::Price { id: 0, from, energy, base: -1 }).unwrap();
        tx.commit().unwrap();
        drop(store);
        let all = run("circuit.all", Value::Null);
        same(&all["circuits"][0]);
        same(&all["circuits"][2]);
        let b = &all["circuits"][1];
        assert_eq!((&b["error"]["code"], &b["unreadable"]), (&json!("price_range"), &json!(false)));
        assert_eq!(b["prices"], run("price.list", json!({ "circuit": 2 })), "to correct it");
        assert_eq!((&all["totals"], &all["totals_error"]["args"]["circuit"]), (&json!([]), &json!("b")));
    }

    #[test]
    fn hostile_params_never_panic() {
        let junk = [
            json!(null),
            json!(-1),
            json!(i64::MAX),
            json!(1e308),
            json!("x"),
            json!("9999-12-31"),
            json!("-9999-01-01"),
            json!([]),
            json!({}),
            json!({ "1.8.0": i64::MAX }),
            json!({ "1.8.0": i64::MIN }),
        ];
        let keys = [
            "name",
            "number",
            "installed",
            "date",
            "start",
            "end",
            "values",
            "ht",
            "removed",
            "confirm",
            "language",
            "accent",
            "dark",
            "from",
            "energy",
            "base",
            "server",
            "password",
        ];
        for c in commands() {
            for j in &junk {
                // Else the deleting commands would leave nothing for the calls after them.
                let (_dir, s) = one_of_each();
                let _ = s.run(c.id, j);
                for id in [json!(1), j.clone()] {
                    for key in keys {
                        let mut p = json!({ "date": "2026-03-01", "values": { "1.8.0": 5 }, "end": { "1.8.0": 5 },
                            "start": { "1.8.0": 5 }, "installed": "2026-01-01", "number": "x", "name": "x",
                            "from": "2026-01-01", "energy": { "normal": 5 }, "base": 5 });
                        // Only the fields the command knows, else every call would stop at the first unknown one.
                        let known = |k: &str| c.params.split("; ").any(|d| d.split([':', '?']).next() == Some(k));
                        p[key] = j.clone();
                        for target in ["circuit", "meter", "reading", "price"] {
                            p[target] = id.clone();
                        }
                        let p = p.as_object().unwrap().iter().filter(|(k, _)| known(k));
                        let r = s.run(c.id, &Value::Object(p.map(|(k, v)| (k.clone(), v.clone())).collect()));
                        assert!(!matches!(r, Err(Error::Panic(_))), "{} with {key} = {j}", c.id);
                    }
                }
            }
        }
    }
}
