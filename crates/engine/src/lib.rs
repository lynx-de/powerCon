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

mod cmd;

use std::path::PathBuf;

use powercon_store::Store;
use serde_json::Value;

pub use cmd::commands;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("unknown command: {0}")]
    UnknownCommand(String),
    #[error("internal error in {0}")]
    Panic(String),
    #[error("params: {0}")]
    Params(serde_json::Error),
    #[error("deleting {name} also deletes {meters} meter(s) and {readings} reading(s); repeat with \"confirm\": true")]
    Confirm { name: String, meters: usize, readings: usize },
    #[error("{0} has no active meter to replace")]
    NoActiveMeter(String),
    #[error("the system names no folder for app data; set POWERCON_DATA_DIR")]
    NoDataDir,
    #[error(transparent)]
    Model(#[from] powercon_model::Error),
    #[error(transparent)]
    Store(#[from] powercon_store::Error),
}

/// One command: id, English label for the command line, documentation of its params, and what it does.
pub struct CommandSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub params: &'static str,
    pub run: fn(&mut Session, &Value) -> Result<Value, Error>,
}

/// The app's state; the window reads it, commands change it.
pub struct Session {
    data_dir: PathBuf,
    /// Opened by the first command that needs it.
    store: Option<Store>,
}

impl Session {
    /// A session on the user's data: in `POWERCON_DATA_DIR`, else in the system's folder for app data.
    pub fn open() -> Result<Session, Error> {
        let data_dir = match std::env::var_os("POWERCON_DATA_DIR").filter(|d| !d.is_empty()) {
            Some(dir) => dir.into(),
            None => dirs::data_dir().ok_or(Error::NoDataDir)?.join("powercon"),
        };
        Ok(Session::new(data_dir))
    }

    pub fn new(data_dir: PathBuf) -> Session {
        Session { data_dir, store: None }
    }

    pub(crate) fn store(&mut self) -> Result<&mut Store, Error> {
        match &mut self.store {
            Some(store) => Ok(store),
            none => Ok(none.insert(Store::open(&self.data_dir.join("powercon.db"))?)),
        }
    }

    /// Runs command `id`. A panic that escapes a command becomes an error (last-resort guard).
    pub fn run(&mut self, id: &str, params: &Value) -> Result<Value, Error> {
        let spec = commands().iter().find(|c| c.id == id).ok_or_else(|| Error::UnknownCommand(id.into()))?;
        self.run_spec(spec, params)
    }

    fn run_spec(&mut self, spec: &CommandSpec, params: &Value) -> Result<Value, Error> {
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
        let session = Session::new(dir.path().into());
        (dir, session)
    }

    fn fails(s: &mut Session, id: &str, params: Value) -> String {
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
        let (dir, mut s) = session();
        assert_eq!(s.run("app.version", &Value::Null).unwrap(), env!("CARGO_PKG_VERSION"));
        assert!(matches!(s.run("nope", &Value::Null), Err(Error::UnknownCommand(_))));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0, "the version needs no database");
    }

    #[test]
    fn a_panic_is_an_error_and_undoes_the_command() {
        let (_dir, mut s) = session();
        let spec = CommandSpec {
            id: "test.panic",
            label: "",
            params: "",
            run: |s, _| {
                let mut tx = s.store()?.begin()?;
                tx.insert_circuit("half done")?;
                panic!("on purpose")
            },
        };
        assert!(matches!(s.run_spec(&spec, &Value::Null), Err(Error::Panic(_))));
        assert_eq!(s.run("circuit.list", &Value::Null).unwrap(), json!([]));
    }

    #[test]
    fn a_circuit_with_a_replaced_meter() {
        let (_dir, mut s) = session();
        let mut run = |id: &str, params: Value| s.run(id, &params).unwrap();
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
                    "per_day": 10_000, "per_365_days": 3_650_000,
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
        let (_dir, mut s) = session();
        s.run("circuit.create", &json!({ "name": "a" })).unwrap();
        assert!(fails(&mut s, "meter.replace", json!({ "circuit": 1, "date": "2026-02-01", "end": { "1.8.0": 1 }, "number": "B", "start": { "1.8.0": 0 } })).contains("no active meter"));
        let meter = json!({ "circuit": 1, "number": "A", "installed": "2026-01-01", "start": { "1.8.0": 0 } });
        s.run("meter.create", &meter).unwrap();
        assert!(fails(&mut s, "meter.create", meter).contains("one active meter"));
        let reading = |date: &str, wh: i64| json!({ "meter": 1, "date": date, "values": { "1.8.0": wh } });
        s.run("reading.create", &reading("2026-02-01", 310)).unwrap();
        let high = s.run("reading.create", &reading("2026-03-01", 3110)).unwrap();
        assert_eq!(high["unusually_high"], json!({ "per_day": 100, "usual_per_day": 10 }));
        assert!(fails(&mut s, "reading.create", reading("2026-04-01", 3000)).contains("below the 3110 Wh"));
        assert!(
            fails(&mut s, "reading.change", json!({ "reading": 1, "values": { "1.8.0": 4000 } })).contains("below")
        );
        s.run("reading.change", &json!({ "reading": 2, "date": "2026-03-02", "values": { "1.8.0": 600 } })).unwrap();

        // Replace, take it back, and change the kind of a meter without readings.
        let replace = json!({
            "circuit": 1, "date": "2026-04-01", "end": { "1.8.0": 9000 }, "number": "B", "start": { "1.8.0": 0 },
        });
        let high = s.run("meter.replace", &replace).unwrap();
        assert_eq!(high["unusually_high"], json!({ "per_day": 280, "usual_per_day": 10 }));
        assert!(fails(&mut s, "meter.change", json!({ "meter": 1, "removed": null })).contains("overlap"));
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

        assert!(fails(&mut s, "meter.delete", json!({ "meter": 1 })).contains("2 reading(s)"));
        assert!(fails(&mut s, "circuit.delete", json!({ "circuit": 1 })).contains("1 meter(s) and 2 reading(s)"));
        s.run("reading.delete", &json!({ "reading": 1 })).unwrap();
        s.run("circuit.rename", &json!({ "circuit": 1, "name": "b" })).unwrap();
        assert_eq!(s.run("circuit.list", &Value::Null).unwrap(), json!([{ "id": 1, "name": "b" }]));
        s.run("circuit.delete", &json!({ "circuit": 1, "confirm": true })).unwrap();
        assert_eq!(s.run("circuit.list", &Value::Null).unwrap(), json!([]));
    }

    #[test]
    fn hostile_params_never_panic() {
        let (_dir, mut s) = session();
        s.run("circuit.create", &json!({ "name": "a" })).unwrap();
        s.run(
            "meter.create",
            &json!({ "circuit": 1, "number": "A", "installed": "2026-01-01", "start": { "1.8.0": 0 } }),
        )
        .unwrap();
        s.run("reading.create", &json!({ "meter": 1, "date": "2026-02-01", "values": { "1.8.0": 1 } })).unwrap();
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
        let keys = ["name", "number", "installed", "date", "start", "end", "values", "ht", "removed", "confirm"];
        for c in commands() {
            for j in &junk {
                let _ = s.run(c.id, j);
                for id in [json!(1), j.clone()] {
                    for key in keys {
                        let mut p = json!({ "date": "2026-03-01", "values": { "1.8.0": 5 }, "end": { "1.8.0": 5 },
                            "start": { "1.8.0": 5 }, "installed": "2026-01-01", "number": "x", "name": "x" });
                        // Only the fields the command knows, else every call would stop at the first unknown one.
                        let known = |k: &str| c.params.split("; ").any(|d| d.split([':', '?']).next() == Some(k));
                        p[key] = j.clone();
                        for target in ["circuit", "meter", "reading"] {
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
