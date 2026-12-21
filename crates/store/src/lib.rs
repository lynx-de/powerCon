//! Storage of the model. The async runtime of the database driver stays private to this crate (decision D6).
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]

use std::future::Future;
use std::path::Path;
use std::time::Duration;

use powercon_model::{Energy, HtRegister, Meter, Price, Reading, Removal, Values};
use sqlx::sqlite::{SqliteConnectOptions, SqliteRow};
use sqlx::{ConnectOptions, Connection, Row, Sqlite, SqliteConnection, Transaction};
use time::Date;
use tokio::runtime::Runtime;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("there is no {0} {1}")]
    NotFound(&'static str, i64),
    #[error("storage: {0}")]
    Io(#[from] std::io::Error),
    #[error("database: {0}")]
    Database(#[from] sqlx::Error),
    #[error("database: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
}

/// An open database.
pub struct Store {
    // Before the runtime: closing the connection may still need it.
    conn: SqliteConnection,
    rt: Runtime,
}

impl Store {
    /// Opens the SQLite file `path`, creates it when missing and brings its tables up to date.
    pub fn open(path: &Path) -> Result<Store, Error> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let rt = tokio::runtime::Builder::new_current_thread().enable_time().build()?;
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(5));
        let mut conn = rt.block_on(options.connect())?;
        rt.block_on(sqlx::migrate!("migrations/sqlite").run(&mut conn))?;
        Ok(Store { conn, rt })
    }

    /// Everything happens in a transaction. It takes the write lock at once, so what a command read and checked
    /// is still true when it writes, also with a second powerCon on the same file.
    pub fn begin(&mut self) -> Result<Tx<'_>, Error> {
        let tx = self.rt.block_on(self.conn.begin_with("BEGIN IMMEDIATE"))?;
        Ok(Tx { tx, rt: &self.rt })
    }
}

/// A transaction; dropped without `commit` it changes nothing.
pub struct Tx<'a> {
    tx: Transaction<'a, Sqlite>,
    rt: &'a Runtime,
}

/// The two value columns of a table.
fn columns(values: Values) -> (i64, Option<i64>) {
    match values {
        Values::Normal { total } => (total, None),
        Values::HtNt { first, second } => (first, Some(second)),
    }
}

fn values(first: i64, second: Option<i64>) -> Values {
    match second {
        None => Values::Normal { total: first },
        Some(second) => Values::HtNt { first, second },
    }
}

/// The two price columns.
fn price_columns(energy: Energy) -> (i64, Option<i64>) {
    match energy {
        Energy::Single { normal } => (normal, None),
        Energy::HtNt { ht, nt } => (ht, Some(nt)),
    }
}

fn meter(row: &SqliteRow) -> Result<Meter, sqlx::Error> {
    let removed = match row.try_get::<Option<Date>, _>("removed")? {
        Some(date) => Some(Removal { date, values: values(row.try_get("end_1")?, row.try_get("end_2")?) }),
        None => None,
    };
    Ok(Meter {
        id: row.try_get("id")?,
        number: row.try_get("number")?,
        ht: if row.try_get("ht_second")? { HtRegister::Second } else { HtRegister::First },
        installed: row.try_get("installed")?,
        start: values(row.try_get("start_1")?, row.try_get("start_2")?),
        removed,
        readings: Vec::new(),
    })
}

impl Tx<'_> {
    fn wait<T>(rt: &Runtime, f: impl Future<Output = Result<T, sqlx::Error>>) -> Result<T, Error> {
        Ok(rt.block_on(f)?)
    }

    pub fn commit(self) -> Result<(), Error> {
        Self::wait(self.rt, self.tx.commit())
    }

    /// Ids and names, by name.
    pub fn circuits(&mut self) -> Result<Vec<(i64, String)>, Error> {
        let q = sqlx::query_as("SELECT id, name FROM circuit ORDER BY name, id");
        Self::wait(self.rt, q.fetch_all(&mut *self.tx))
    }

    pub fn circuit_name(&mut self, id: i64) -> Result<String, Error> {
        let q = sqlx::query_scalar("SELECT name FROM circuit WHERE id = ?").bind(id);
        Self::wait(self.rt, q.fetch_optional(&mut *self.tx))?.ok_or(Error::NotFound("circuit", id))
    }

    pub fn circuit_of_meter(&mut self, id: i64) -> Result<i64, Error> {
        let q = sqlx::query_scalar("SELECT circuit_id FROM meter WHERE id = ?").bind(id);
        Self::wait(self.rt, q.fetch_optional(&mut *self.tx))?.ok_or(Error::NotFound("meter", id))
    }

    pub fn meter_of_reading(&mut self, id: i64) -> Result<i64, Error> {
        let q = sqlx::query_scalar("SELECT meter_id FROM reading WHERE id = ?").bind(id);
        Self::wait(self.rt, q.fetch_optional(&mut *self.tx))?.ok_or(Error::NotFound("reading", id))
    }

    /// The meters of a circuit with their readings, both by date.
    pub fn meters(&mut self, circuit: i64) -> Result<Vec<Meter>, Error> {
        let q = sqlx::query("SELECT * FROM meter WHERE circuit_id = ? ORDER BY installed, id").bind(circuit);
        let rows = Self::wait(self.rt, q.fetch_all(&mut *self.tx))?;
        let mut out = Vec::new();
        for row in &rows {
            let mut m = meter(row)?;
            let q = sqlx::query_as("SELECT id, day, value_1, value_2 FROM reading WHERE meter_id = ? ORDER BY day");
            let readings: Vec<(i64, Date, i64, Option<i64>)> =
                Self::wait(self.rt, q.bind(m.id).fetch_all(&mut *self.tx))?;
            m.readings =
                readings.into_iter().map(|(id, date, a, b)| Reading { id, date, values: values(a, b) }).collect();
            out.push(m);
        }
        Ok(out)
    }

    pub fn circuit_of_price(&mut self, id: i64) -> Result<i64, Error> {
        let q = sqlx::query_scalar("SELECT circuit_id FROM price WHERE id = ?").bind(id);
        Self::wait(self.rt, q.fetch_optional(&mut *self.tx))?.ok_or(Error::NotFound("price", id))
    }

    /// The price periods of a circuit, by date.
    pub fn prices(&mut self, circuit: i64) -> Result<Vec<Price>, Error> {
        let q = sqlx::query_as("SELECT id, day, price_1, price_2, base FROM price WHERE circuit_id = ? ORDER BY day")
            .bind(circuit);
        let rows: Vec<(i64, Date, i64, Option<i64>, i64)> = Self::wait(self.rt, q.fetch_all(&mut *self.tx))?;
        Ok(rows
            .into_iter()
            .map(|(id, from, a, b, base)| {
                let energy = match b {
                    None => Energy::Single { normal: a },
                    Some(nt) => Energy::HtNt { ht: a, nt },
                };
                Price { id, from, energy, base }
            })
            .collect())
    }

    /// Stores a new price period; `p.id` is ignored.
    pub fn insert_price(&mut self, circuit: i64, p: &Price) -> Result<i64, Error> {
        let (a, b) = price_columns(p.energy);
        let q = sqlx::query("INSERT INTO price (circuit_id, day, price_1, price_2, base) VALUES (?, ?, ?, ?, ?)");
        let q = q.bind(circuit).bind(p.from).bind(a).bind(b).bind(p.base);
        Ok(Self::wait(self.rt, q.execute(&mut *self.tx))?.last_insert_rowid())
    }

    pub fn update_price(&mut self, p: &Price) -> Result<(), Error> {
        let (a, b) = price_columns(p.energy);
        let q = sqlx::query("UPDATE price SET day = ?, price_1 = ?, price_2 = ?, base = ? WHERE id = ?");
        let q = q.bind(p.from).bind(a).bind(b).bind(p.base).bind(p.id);
        Self::wait(self.rt, q.execute(&mut *self.tx)).map(|_| ())
    }

    pub fn delete_price(&mut self, id: i64) -> Result<(), Error> {
        let q = sqlx::query("DELETE FROM price WHERE id = ?").bind(id);
        Self::wait(self.rt, q.execute(&mut *self.tx)).map(|_| ())
    }

    pub fn insert_circuit(&mut self, name: &str) -> Result<i64, Error> {
        let q = sqlx::query("INSERT INTO circuit (name) VALUES (?)").bind(name);
        Ok(Self::wait(self.rt, q.execute(&mut *self.tx))?.last_insert_rowid())
    }

    pub fn rename_circuit(&mut self, id: i64, name: &str) -> Result<(), Error> {
        let q = sqlx::query("UPDATE circuit SET name = ? WHERE id = ?").bind(name).bind(id);
        Self::wait(self.rt, q.execute(&mut *self.tx)).map(|_| ())
    }

    /// Deletes a circuit with its meters, readings and price periods.
    pub fn delete_circuit(&mut self, id: i64) -> Result<(), Error> {
        let q = sqlx::query("DELETE FROM circuit WHERE id = ?").bind(id);
        Self::wait(self.rt, q.execute(&mut *self.tx)).map(|_| ())
    }

    /// Stores a new meter without its readings; `m.id` is ignored.
    pub fn insert_meter(&mut self, circuit: i64, m: &Meter) -> Result<i64, Error> {
        let (start_1, start_2) = columns(m.start);
        let end = m.removed.map(|r| columns(r.values));
        let q = sqlx::query(
            "INSERT INTO meter (circuit_id, number, ht_second, installed, start_1, start_2, removed, end_1, end_2) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(circuit)
        .bind(&m.number)
        .bind(m.ht == HtRegister::Second)
        .bind(m.installed)
        .bind(start_1)
        .bind(start_2)
        .bind(m.removed.map(|r| r.date))
        .bind(end.map(|e| e.0))
        .bind(end.and_then(|e| e.1));
        Ok(Self::wait(self.rt, q.execute(&mut *self.tx))?.last_insert_rowid())
    }

    /// Stores everything about a meter except its readings.
    pub fn update_meter(&mut self, m: &Meter) -> Result<(), Error> {
        let (start_1, start_2) = columns(m.start);
        let end = m.removed.map(|r| columns(r.values));
        let q = sqlx::query(
            "UPDATE meter SET number = ?, ht_second = ?, installed = ?, start_1 = ?, start_2 = ?, removed = ?, \
             end_1 = ?, end_2 = ? WHERE id = ?",
        )
        .bind(&m.number)
        .bind(m.ht == HtRegister::Second)
        .bind(m.installed)
        .bind(start_1)
        .bind(start_2)
        .bind(m.removed.map(|r| r.date))
        .bind(end.map(|e| e.0))
        .bind(end.and_then(|e| e.1))
        .bind(m.id);
        Self::wait(self.rt, q.execute(&mut *self.tx)).map(|_| ())
    }

    /// Deletes a meter with its readings.
    pub fn delete_meter(&mut self, id: i64) -> Result<(), Error> {
        let q = sqlx::query("DELETE FROM meter WHERE id = ?").bind(id);
        Self::wait(self.rt, q.execute(&mut *self.tx)).map(|_| ())
    }

    pub fn insert_reading(&mut self, meter: i64, date: Date, values: Values) -> Result<i64, Error> {
        let (a, b) = columns(values);
        let q = sqlx::query("INSERT INTO reading (meter_id, day, value_1, value_2) VALUES (?, ?, ?, ?)");
        let q = q.bind(meter).bind(date).bind(a).bind(b);
        Ok(Self::wait(self.rt, q.execute(&mut *self.tx))?.last_insert_rowid())
    }

    pub fn update_reading(&mut self, r: &Reading) -> Result<(), Error> {
        let (a, b) = columns(r.values);
        let q = sqlx::query("UPDATE reading SET day = ?, value_1 = ?, value_2 = ? WHERE id = ?");
        let q = q.bind(r.date).bind(a).bind(b).bind(r.id);
        Self::wait(self.rt, q.execute(&mut *self.tx)).map(|_| ())
    }

    pub fn delete_reading(&mut self, id: i64) -> Result<(), Error> {
        let q = sqlx::query("DELETE FROM reading WHERE id = ?").bind(id);
        Self::wait(self.rt, q.execute(&mut *self.tx)).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use time::macros::date;

    use super::*;

    fn sample() -> Meter {
        Meter {
            id: 0,
            number: "1 ESY 4711".into(),
            ht: HtRegister::Second,
            installed: date!(2026 - 01 - 01),
            start: Values::HtNt { first: 1, second: 2 },
            removed: Some(Removal { date: date!(2026 - 03 - 01), values: Values::HtNt { first: 30, second: 40 } }),
            readings: Vec::new(),
        }
    }

    #[test]
    fn keeps_everything_across_opening_and_deletes_with_the_circuit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new/powercon.db");
        let mut store = Store::open(&path).unwrap();
        let mut tx = store.begin().unwrap();
        let circuit = tx.insert_circuit("Wärmepumpe").unwrap();
        let mut m = sample();
        m.id = tx.insert_meter(circuit, &m).unwrap();
        let (date, values) = (date!(2026 - 02 - 01), Values::HtNt { first: 10, second: 20 });
        let id = tx.insert_reading(m.id, date, values).unwrap();
        m.readings.push(Reading { id, date, values });
        tx.commit().unwrap();
        drop(store);

        let mut store = Store::open(&path).unwrap();
        let mut tx = store.begin().unwrap();
        assert_eq!(tx.circuits().unwrap(), [(circuit, "Wärmepumpe".to_string())]);
        assert_eq!(tx.meters(circuit).unwrap(), [m.clone()]);
        let normal = Values::Normal { total: 7 };
        m = Meter { id: m.id, number: "2".into(), ht: HtRegister::First, start: normal, removed: None, ..m };
        tx.update_meter(&m).unwrap();
        m.readings = vec![Reading { id, date: date!(2026 - 02 - 02), values: normal }];
        tx.update_reading(&m.readings[0]).unwrap();
        assert_eq!(tx.meters(circuit).unwrap(), [m.clone()]);
        let energy = Energy::HtNt { ht: 300_000, nt: 200_000 };
        let mut p = Price { id: 0, from: date, energy, base: 9 };
        p.id = tx.insert_price(circuit, &p).unwrap();
        assert_eq!(tx.prices(circuit).unwrap(), [p.clone()]);
        p = Price { energy: Energy::Single { normal: 1 }, base: 0, ..p };
        tx.update_price(&p).unwrap();
        assert_eq!(tx.prices(circuit).unwrap(), [p.clone()]);
        tx.delete_circuit(circuit).unwrap();
        assert!(matches!(tx.circuit_of_price(p.id), Err(Error::NotFound("price", _))));
        assert!(matches!(tx.circuit_of_meter(m.id), Err(Error::NotFound("meter", _))));
        assert!(matches!(tx.meter_of_reading(id), Err(Error::NotFound("reading", _))));
    }

    #[test]
    fn a_dropped_transaction_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(&dir.path().join("p.db")).unwrap();
        store.begin().unwrap().insert_circuit("x").unwrap();
        assert!(store.begin().unwrap().circuits().unwrap().is_empty());
    }

    #[test]
    fn a_damaged_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("p.db");
        std::fs::write(&path, "not a database, but long enough to look at").unwrap();
        assert!(Store::open(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"not a database, but long enough to look at");
    }
}
