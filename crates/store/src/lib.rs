//! Storage of the model. The async runtime of the database driver stays private to this crate (decision D6).
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]

mod server;

use std::cell::Cell;
use std::future::Future;
use std::path::Path;
use std::time::Duration;

use futures_util::{StreamExt, TryStreamExt};
use powercon_model::{Energy, HtRegister, MAX_METERS, Meter, Price, Reading, Removal, Values};
use sqlx::migrate::{MigrateError, Migrator};
use sqlx::mysql::MySqlRow;
use sqlx::postgres::PgRow;
use sqlx::sqlite::{SqliteConnectOptions, SqliteRow};
use sqlx::{AssertSqlSafe, ConnectOptions, FromRow, MySqlConnection, PgConnection, SqliteConnection};
use time::Date;
use tokio::runtime::Runtime;

pub use server::{Kind, Server, Tls};

static SQLITE: Migrator = sqlx::migrate!("migrations/sqlite");
static POSTGRES: Migrator = sqlx::migrate!("migrations/postgres");
static MYSQL: Migrator = sqlx::migrate!("migrations/mysql");

/// How long a server may take for one step before it counts as unreachable. Longer than its wait for a lock.
const LIMIT: Duration = Duration::from_secs(10);
/// Creating the tables; MySQL cannot undo half of it.
const MIGRATION_LIMIT: Duration = Duration::from_secs(60);
/// Twice the readings a circuit may have; a database that sends more does not fill the memory.
const MAX_ROWS: usize = 2 * powercon_model::MAX_READINGS;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("there is no {0} {1}")]
    NotFound(&'static str, i64),
    #[error("storage: {0}")]
    Io(#[from] std::io::Error),
    #[error("database: {0}")]
    Database(sqlx::Error),
    #[error("database: {0}")]
    Migration(MigrateError),
    #[error("the {0} of the database server is missing or not valid")]
    Server(&'static str),
    #[error("the database server cannot be reached: {0}")]
    Unreachable(String),
    #[error("no secure connection to the database server: {0}")]
    Tls(String),
    #[error("the database server refused user or password: {0}")]
    Login(String),
    #[error("the database belongs to a newer version of powerCon")]
    Newer,
    #[error("another powerCon is saving; try again")]
    Busy,
    #[error("the connection was lost while saving; look whether the change is there before you repeat it")]
    Unconfirmed,
    #[error("the user lacks a right on the database: {0}")]
    Denied(String),
    #[error("another program uses the database; powerCon needs one of its own")]
    Foreign,
    #[error("creating the tables was interrupted; use a new, empty database or empty this one")]
    Half,
    /// More circuits or meters than the model allows; nothing more is read for them.
    #[error("{}", powercon_model::Error::Count)]
    Count,
}

/// Text a server sends, cut to one short line: it comes from outside.
fn short(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(300).collect()
}

impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Error {
        match e {
            // How rustls reports a certificate it does not accept.
            sqlx::Error::Io(e) if e.kind() == std::io::ErrorKind::InvalidData => Error::Tls(short(&e.to_string())),
            sqlx::Error::Io(e) => Error::Unreachable(short(&e.to_string())),
            sqlx::Error::Tls(e) => Error::Tls(short(&e.to_string())),
            sqlx::Error::Database(e) => {
                let mysql = e.try_downcast_ref::<sqlx::mysql::MySqlDatabaseError>().map(|e| e.number());
                match (e.code().as_deref().unwrap_or_default(), mysql) {
                    // SQLSTATE class 28: invalid authorization.
                    (code, _) if code.starts_with("28") => Error::Login(short(e.message())),
                    // The connection was ended: 08 connection exception, 57P0x PostgreSQL shut down or terminated
                    // it, 70100 MySQL killed it.
                    (code, _) if code.starts_with("08") || code.starts_with("57P0") || code == "70100" => {
                        Error::Unreachable(short(e.message()))
                    }
                    // A lock the command waited for in vain; 5, 261 and 517 are SQLITE_BUSY.
                    ("55P03" | "5" | "261" | "517", _) | (_, Some(1205)) => Error::Busy,
                    ("42501", _) | (_, Some(1044 | 1142)) => Error::Denied(short(e.message())),
                    _ => Error::Database(sqlx::Error::Database(e)),
                }
            }
            e => Error::Database(e),
        }
    }
}

impl From<MigrateError> for Error {
    fn from(e: MigrateError) -> Error {
        match e {
            MigrateError::VersionMissing(_) => Error::Newer,
            MigrateError::Dirty(_) => Error::Half,
            MigrateError::Execute(e) | MigrateError::ExecuteMigration(e, _) => e.into(),
            e => Error::Migration(e),
        }
    }
}

enum Conn {
    Sqlite(SqliteConnection),
    Postgres(PgConnection),
    MySql(MySqlConnection),
}

/// Does the same on the connection of every kind, with the SQL text as the kind wants it.
macro_rules! each {
    ($any:expr, |$conn:ident, $sql:ident| $run:expr) => {
        match $any {
            Conn::Sqlite($conn) => $run,
            Conn::MySql($conn) => $run,
            Conn::Postgres($conn) => {
                let $sql = AssertSqlSafe(numbered($sql));
                $run
            }
        }
    };
}

/// Binds `args` to a query of any kind.
macro_rules! bind {
    ($query:expr, $args:expr) => {{
        let mut query = $query;
        for arg in $args {
            query = match *arg {
                Arg::Int(v) => query.bind(v),
                Arg::Date(v) => query.bind(v),
                Arg::Text(v) => query.bind(v),
                Arg::Bool(v) => query.bind(v),
            };
        }
        query
    }};
}

/// PostgreSQL has `$1`, `$2` … where the others have `?`. No text of this crate holds a `?` otherwise.
fn numbered(sql: &str) -> String {
    let mut out = String::new();
    for (i, part) in sql.split('?').enumerate() {
        if i > 0 {
            out += &format!("${i}");
        }
        out += part;
    }
    out
}

/// The runtime, and what it knows about the connection.
struct Link {
    rt: Runtime,
    limit: Duration,
    /// The connection is gone or in an unknown state.
    broken: Cell<bool>,
}

impl Link {
    fn new(limit: Duration) -> Result<Link, Error> {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        Ok(Link { rt, limit, broken: Cell::new(false) })
    }

    fn wait<T, E: Into<Error>>(&self, f: impl Future<Output = Result<T, E>>) -> Result<T, Error> {
        self.wait_for(self.limit, f)
    }

    fn wait_for<T, E: Into<Error>>(&self, limit: Duration, f: impl Future<Output = Result<T, E>>) -> Result<T, Error> {
        let result = match self.rt.block_on(async { tokio::time::timeout(limit, f).await }) {
            Ok(result) => result.map_err(Into::into),
            Err(_) => Err(Error::Unreachable(format!("no answer within {} seconds", limit.as_secs()))),
        };
        if matches!(result, Err(Error::Unreachable(_) | Error::Tls(_))) {
            self.broken.set(true);
        }
        result
    }
}

/// An open database.
pub struct Store {
    // Before the runtime: closing the connection may still need it.
    conn: Conn,
    link: Link,
    /// To connect again; None for a file.
    server: Option<(Server, Option<String>)>,
    /// After a failed attempt to connect again, the next waits a while: the window sends many commands at once.
    retry_after: Option<std::time::Instant>,
}

impl Store {
    /// Opens the SQLite file `path`, creates it when missing, for this user only, and brings its tables up to date.
    pub fn open(path: &Path) -> Result<Store, Error> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // SQLite gives its journal the permissions of the file. An existing file must not even be opened here:
        // closing it would drop the locks another connection of this process holds.
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            match std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path) {
                Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(e.into()),
                _ => {}
            }
        }
        let link = Link::new(Duration::MAX)?;
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true)
            // The file may come from anywhere: its schema calls no functions with side effects.
            .pragma("trusted_schema", "OFF")
            .busy_timeout(Duration::from_secs(5));
        let mut conn = link.wait(options.connect())?;
        link.wait(SQLITE.run(&mut conn))?;
        Ok(Store { conn: Conn::Sqlite(conn), link, server: None, retry_after: None })
    }

    /// Connects to a database on a server and brings its tables up to date.
    pub fn connect(server: &Server, password: Option<&str>) -> Result<Store, Error> {
        let (mut conn, link) = Self::link(server, password)?;
        match used(&mut conn, &link) {
            // Another powerCon may be creating the tables right now; the migration waits for it and looks again.
            Ok(_) | Err(Error::Half) => {}
            Err(e) => return Err(e),
        }
        match &mut conn {
            Conn::Sqlite(_) => {}
            Conn::Postgres(conn) => link.wait_for(MIGRATION_LIMIT, POSTGRES.run(conn))?,
            Conn::MySql(conn) => link.wait_for(MIGRATION_LIMIT, MYSQL.run(conn))?,
        }
        Ok(Store { conn, link, server: Some((server.clone(), password.map(String::from))), retry_after: None })
    }

    /// Whether `connect` would work, without creating tables.
    pub fn check(server: &Server, password: Option<&str>) -> Result<(), Error> {
        let (mut conn, link) = Self::link(server, password)?;
        if used(&mut conn, &link)? {
            return Ok(());
        }
        // May the user create the tables?
        match conn {
            Conn::Sqlite(_) => Ok(()),
            Conn::Postgres(_) => {
                let sql = "SELECT has_schema_privilege(current_schema(), 'CREATE')";
                match fetch::<(Option<bool>,)>(&mut conn, &link, sql, &[])?.first() {
                    Some((Some(true),)) => Ok(()),
                    _ => Err(Error::Denied("it may not create tables".into())),
                }
            }
            // Never creates anything: the same column twice is an error, which comes after the one for the right.
            Conn::MySql(_) => match statement(&mut conn, &link, "CREATE TABLE powercon_check (a INT, a INT)") {
                Err(Error::Database(sqlx::Error::Database(e))) if e.code().as_deref() == Some("42S21") => Ok(()),
                result => result,
            },
        }
    }

    fn link(server: &Server, password: Option<&str>) -> Result<(Conn, Link), Error> {
        let link = Link::new(LIMIT)?;
        let conn = match server.kind {
            Kind::Postgres => link.wait(server::connect_postgres(server.postgres(password)?)).map(Conn::Postgres),
            Kind::Mysql => link.wait(server::connect_mysql(server.mysql(password)?)).map(Conn::MySql),
        };
        match conn {
            Ok(conn) => Ok((conn, link)),
            Err(e) => {
                // Dropping it would wait for a name lookup that is still running.
                link.rt.shutdown_background();
                Err(e)
            }
        }
    }

    /// The server it is on; None for a file.
    pub fn server(&self) -> Option<&Server> {
        self.server.as_ref().map(|(server, _)| server)
    }

    /// Begins a transaction that may write. It takes the write lock at once, so what a command read and checked
    /// is still true when it writes, also with a second powerCon on the same database.
    pub fn begin(&mut self) -> Result<Tx<'_>, Error> {
        self.transaction(true)
    }

    /// Begins a transaction that only reads: it sees one state of the data and does not wait for one that writes.
    pub fn read(&mut self) -> Result<Tx<'_>, Error> {
        self.transaction(false)
    }

    fn transaction(&mut self, write: bool) -> Result<Tx<'_>, Error> {
        // A connection that ended since the last command: nothing was sent yet, so a new one is safe.
        let mut started =
            if self.link.broken.get() { Err(Error::Unreachable(String::new())) } else { self.start(write) };
        if let (Err(_), true, Some((server, password))) = (&started, self.link.broken.get(), &self.server) {
            if self.retry_after.is_some_and(|t| std::time::Instant::now() < t) {
                return Err(Error::Unreachable(format!("tried less than {} seconds ago", LIMIT.as_secs())));
            }
            match Store::connect(server, password.as_deref()) {
                Ok(store) => *self = store,
                Err(e) => {
                    self.retry_after = Some(std::time::Instant::now() + LIMIT);
                    return Err(e);
                }
            }
            started = self.start(write);
        }
        started?;
        Ok(Tx { conn: &mut self.conn, link: &self.link, open: true })
    }
}

impl Store {
    /// Begins a transaction; one to `write` holds the write lock.
    fn start(&mut self, write: bool) -> Result<(), Error> {
        let (conn, link) = (&mut self.conn, &self.link);
        if !write {
            let sql = match conn {
                Conn::Sqlite(_) => "BEGIN",
                Conn::Postgres(_) => "BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY",
                Conn::MySql(_) => {
                    // The default, unless the server was set to less. For the next transaction only.
                    statement(conn, link, "SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")?;
                    "START TRANSACTION READ ONLY"
                }
            };
            return statement(conn, link, sql);
        }
        if let Conn::Sqlite(_) = conn {
            return statement(conn, link, "BEGIN IMMEDIATE");
        }
        statement(conn, link, "BEGIN")?;
        // A server has no lock for the whole database, so everyone locks the same rows first; they are always there.
        let locked = statement(conn, link, "SELECT version FROM _sqlx_migrations ORDER BY version FOR UPDATE");
        if locked.is_err() && !link.broken.get() && statement(conn, link, "ROLLBACK").is_err() {
            link.broken.set(true);
        }
        locked
    }
}

/// Whether powerCon has used the database on a server before. An error when it cannot use it.
fn used(conn: &mut Conn, link: &Link) -> Result<bool, Error> {
    let migrator = match conn {
        Conn::Sqlite(_) => &SQLITE,
        Conn::Postgres(_) => &POSTGRES,
        Conn::MySql(_) => &MYSQL,
    };
    let sql = "SELECT version, checksum, success FROM _sqlx_migrations";
    let rows: Vec<(i64, Vec<u8>, bool)> = match fetch(conn, link, sql, &[]) {
        // No such table.
        Err(Error::Database(sqlx::Error::Database(e))) if matches!(e.code().as_deref(), Some("42P01" | "42S02")) => {
            return Ok(false);
        }
        rows => rows?,
    };
    if rows.is_empty() {
        return Ok(false);
    }
    // Other programs with sqlx have a table of this name too, but not with the first migration of powerCon.
    let first = migrator.iter().next();
    if !rows.iter().any(|(version, sum, _)| first.is_some_and(|m| m.version == *version && *m.checksum == **sum)) {
        return Err(Error::Foreign);
    }
    if rows.iter().any(|(version, ..)| !migrator.version_exists(*version)) {
        return Err(Error::Newer);
    }
    if rows.iter().any(|(.., success)| !success) {
        return Err(Error::Half);
    }
    Ok(true)
}

/// The rows of a query, at most `MAX_ROWS`.
// shortcut: a single row may be as large as the server likes, sqlx reads it whole; cap it when sqlx can.
fn fetch<T: Record>(conn: &mut Conn, link: &Link, sql: &'static str, args: &[Arg]) -> Result<Vec<T>, Error> {
    let rows: Vec<T> = each!(conn, |conn, sql| {
        link.wait(bind!(sqlx::query_as(sql), args).fetch(conn).take(MAX_ROWS + 1).try_collect())
    })?;
    if rows.len() > MAX_ROWS {
        return Err(Error::Database(sqlx::Error::Decode(format!("more than {MAX_ROWS} rows").into())));
    }
    Ok(rows)
}

fn statement(conn: &mut Conn, link: &Link, sql: &'static str) -> Result<(), Error> {
    match conn {
        Conn::Sqlite(conn) => link.wait(sqlx::raw_sql(sql).execute(conn)).map(|_| ()),
        Conn::Postgres(conn) => link.wait(sqlx::raw_sql(sql).execute(conn)).map(|_| ()),
        Conn::MySql(conn) => link.wait(sqlx::raw_sql(sql).execute(conn)).map(|_| ()),
    }
}

/// A transaction; dropped without `commit` it changes nothing.
pub struct Tx<'a> {
    conn: &'a mut Conn,
    link: &'a Link,
    open: bool,
}

impl Drop for Tx<'_> {
    /// Told to the server at once: until then it keeps the lock and holds up everyone else.
    fn drop(&mut self) {
        if self.open && !self.link.broken.get() && statement(self.conn, self.link, "ROLLBACK").is_err() {
            self.link.broken.set(true);
        }
    }
}

/// A value for a `?`.
enum Arg<'a> {
    Int(Option<i64>),
    Date(Option<Date>),
    Text(&'a str),
    Bool(bool),
}

impl From<i64> for Arg<'_> {
    fn from(v: i64) -> Self {
        Arg::Int(Some(v))
    }
}

impl From<Date> for Arg<'_> {
    fn from(v: Date) -> Self {
        Arg::Date(Some(v))
    }
}

/// A row that can be read from every kind of database.
trait Record:
    for<'r> FromRow<'r, SqliteRow> + for<'r> FromRow<'r, PgRow> + for<'r> FromRow<'r, MySqlRow> + Send + Unpin
{
}
impl<T> Record for T where
    T: for<'r> FromRow<'r, SqliteRow> + for<'r> FromRow<'r, PgRow> + for<'r> FromRow<'r, MySqlRow> + Send + Unpin
{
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

impl Tx<'_> {
    pub fn commit(mut self) -> Result<(), Error> {
        statement(self.conn, self.link, "COMMIT").map_err(|e| match e {
            // The server may have saved it, only its answer is missing.
            Error::Unreachable(_) | Error::Tls(_) => Error::Unconfirmed,
            e => e,
        })?;
        self.open = false;
        Ok(())
    }

    fn rows<T: Record>(&mut self, sql: &'static str, args: &[Arg]) -> Result<Vec<T>, Error> {
        fetch(self.conn, self.link, sql, args)
    }

    fn execute(&mut self, sql: &'static str, args: &[Arg]) -> Result<(), Error> {
        each!(self.conn, |conn, sql| self.link.wait(bind!(sqlx::query(sql), args).execute(conn)).map(|_| ()))
    }

    /// Runs an INSERT and returns the new id.
    fn insert(&mut self, sql: &'static str, args: &[Arg]) -> Result<i64, Error> {
        match self.conn {
            Conn::Sqlite(conn) => Ok(self.link.wait(bind!(sqlx::query(sql), args).execute(conn))?.last_insert_rowid()),
            Conn::MySql(conn) => {
                let id = self.link.wait(bind!(sqlx::query(sql), args).execute(conn))?.last_insert_id();
                i64::try_from(id).map_err(|e| Error::Database(sqlx::Error::Decode(e.into())))
            }
            Conn::Postgres(conn) => {
                let sql = AssertSqlSafe(numbered(sql) + " RETURNING id");
                self.link.wait(bind!(sqlx::query_scalar(sql), args).fetch_one(conn))
            }
        }
    }

    /// The first column of the row `id`.
    fn one<T>(&mut self, what: &'static str, sql: &'static str, id: i64) -> Result<T, Error>
    where
        (T,): Record,
    {
        self.rows::<(T,)>(sql, &[id.into()])?.pop().map(|row| row.0).ok_or(Error::NotFound(what, id))
    }

    /// Ids and names, by name; also more than `MAX_CIRCUITS`, so they can be deleted. Sorted here: every database has its own order of letters.
    pub fn circuits(&mut self) -> Result<Vec<(i64, String)>, Error> {
        let mut rows: Vec<(i64, String)> = self.rows("SELECT id, name FROM circuit", &[])?;
        rows.sort_by(|a, b| (&a.1, a.0).cmp(&(&b.1, b.0)));
        Ok(rows)
    }

    /// Copies every circuit with its meters, readings and price periods to another database; the ids there are new.
    // shortcut: one round trip per row; insert many at once when somebody has tens of thousands of readings.
    pub fn copy_to(&mut self, target: &mut Tx) -> Result<(), Error> {
        for (circuit, name) in self.circuits()? {
            let new = target.insert_circuit(&name)?;
            for m in self.meters(circuit)? {
                let meter = target.insert_meter(new, &m)?;
                for r in &m.readings {
                    target.insert_reading(meter, r.date, r.values)?;
                }
            }
            for p in self.prices(circuit)? {
                target.insert_price(new, &p)?;
            }
        }
        Ok(())
    }

    pub fn circuit_name(&mut self, id: i64) -> Result<String, Error> {
        self.one("circuit", "SELECT name FROM circuit WHERE id = ?", id)
    }

    pub fn circuit_of_meter(&mut self, id: i64) -> Result<i64, Error> {
        self.one("meter", "SELECT circuit_id FROM meter WHERE id = ?", id)
    }

    pub fn meter_of_reading(&mut self, id: i64) -> Result<i64, Error> {
        self.one("reading", "SELECT meter_id FROM reading WHERE id = ?", id)
    }

    /// The meters of a circuit with their readings, both by date.
    pub fn meters(&mut self, circuit: i64) -> Result<Vec<Meter>, Error> {
        type Row = (i64, String, bool, Date, i64, Option<i64>, Option<Date>, Option<i64>, Option<i64>);
        let rows: Vec<Row> = self.rows(
            "SELECT id, number, ht_second, installed, start_1, start_2, removed, end_1, end_2 FROM meter \
             WHERE circuit_id = ? ORDER BY installed, id",
            &[circuit.into()],
        )?;
        // Before the readings: each of them is looked up among the meters.
        if rows.len() > MAX_METERS {
            return Err(Error::Count);
        }
        let mut meters = Vec::new();
        for (id, number, ht_second, installed, start_1, start_2, removed, end_1, end_2) in rows {
            let removed = match (removed, end_1) {
                (None, _) => None,
                (Some(date), Some(end_1)) => Some(Removal { date, values: values(end_1, end_2) }),
                (Some(_), None) => {
                    let e = format!("meter {id} was removed without an end reading");
                    return Err(Error::Database(sqlx::Error::Decode(e.into())));
                }
            };
            let ht = if ht_second { HtRegister::Second } else { HtRegister::First };
            let start = values(start_1, start_2);
            meters.push(Meter { id, number, ht, installed, start, removed, readings: Vec::new() });
        }
        // One query for all meters: on a server each one costs a round trip.
        let readings: Vec<(i64, i64, Date, i64, Option<i64>)> = self.rows(
            "SELECT reading.meter_id, reading.id, reading.day, reading.value_1, reading.value_2 FROM reading \
             JOIN meter ON meter.id = reading.meter_id WHERE meter.circuit_id = ? ORDER BY reading.day",
            &[circuit.into()],
        )?;
        for (meter, id, date, a, b) in readings {
            if let Some(m) = meters.iter_mut().find(|m| m.id == meter) {
                m.readings.push(Reading { id, date, values: values(a, b) });
            }
        }
        Ok(meters)
    }

    pub fn circuit_of_price(&mut self, id: i64) -> Result<i64, Error> {
        self.one("price", "SELECT circuit_id FROM price WHERE id = ?", id)
    }

    /// The price periods of a circuit, by date.
    pub fn prices(&mut self, circuit: i64) -> Result<Vec<Price>, Error> {
        let rows: Vec<(i64, Date, i64, Option<i64>, i64)> = self.rows(
            "SELECT id, day, price_1, price_2, base FROM price WHERE circuit_id = ? ORDER BY day",
            &[circuit.into()],
        )?;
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
        self.insert(
            "INSERT INTO price (circuit_id, day, price_1, price_2, base) VALUES (?, ?, ?, ?, ?)",
            &[circuit.into(), p.from.into(), a.into(), Arg::Int(b), p.base.into()],
        )
    }

    pub fn update_price(&mut self, p: &Price) -> Result<(), Error> {
        let (a, b) = price_columns(p.energy);
        self.execute(
            "UPDATE price SET day = ?, price_1 = ?, price_2 = ?, base = ? WHERE id = ?",
            &[p.from.into(), a.into(), Arg::Int(b), p.base.into(), p.id.into()],
        )
    }

    pub fn delete_price(&mut self, id: i64) -> Result<(), Error> {
        self.execute("DELETE FROM price WHERE id = ?", &[id.into()])
    }

    pub fn insert_circuit(&mut self, name: &str) -> Result<i64, Error> {
        self.insert("INSERT INTO circuit (name) VALUES (?)", &[Arg::Text(name)])
    }

    pub fn rename_circuit(&mut self, id: i64, name: &str) -> Result<(), Error> {
        self.execute("UPDATE circuit SET name = ? WHERE id = ?", &[Arg::Text(name), id.into()])
    }

    /// Deletes a circuit with its meters, readings and price periods.
    pub fn delete_circuit(&mut self, id: i64) -> Result<(), Error> {
        self.execute("DELETE FROM circuit WHERE id = ?", &[id.into()])
    }

    /// Stores a new meter without its readings; `m.id` is ignored.
    pub fn insert_meter(&mut self, circuit: i64, m: &Meter) -> Result<i64, Error> {
        let (start_1, start_2) = columns(m.start);
        let end = m.removed.map(|r| columns(r.values));
        self.insert(
            "INSERT INTO meter (circuit_id, number, ht_second, installed, start_1, start_2, removed, end_1, end_2) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                circuit.into(),
                Arg::Text(&m.number),
                Arg::Bool(m.ht == HtRegister::Second),
                m.installed.into(),
                start_1.into(),
                Arg::Int(start_2),
                Arg::Date(m.removed.map(|r| r.date)),
                Arg::Int(end.map(|e| e.0)),
                Arg::Int(end.and_then(|e| e.1)),
            ],
        )
    }

    /// Stores everything about a meter except its readings.
    pub fn update_meter(&mut self, m: &Meter) -> Result<(), Error> {
        let (start_1, start_2) = columns(m.start);
        let end = m.removed.map(|r| columns(r.values));
        self.execute(
            "UPDATE meter SET number = ?, ht_second = ?, installed = ?, start_1 = ?, start_2 = ?, removed = ?, \
             end_1 = ?, end_2 = ? WHERE id = ?",
            &[
                Arg::Text(&m.number),
                Arg::Bool(m.ht == HtRegister::Second),
                m.installed.into(),
                start_1.into(),
                Arg::Int(start_2),
                Arg::Date(m.removed.map(|r| r.date)),
                Arg::Int(end.map(|e| e.0)),
                Arg::Int(end.and_then(|e| e.1)),
                m.id.into(),
            ],
        )
    }

    /// Deletes a meter with its readings.
    pub fn delete_meter(&mut self, id: i64) -> Result<(), Error> {
        self.execute("DELETE FROM meter WHERE id = ?", &[id.into()])
    }

    pub fn insert_reading(&mut self, meter: i64, date: Date, values: Values) -> Result<i64, Error> {
        let (a, b) = columns(values);
        self.insert(
            "INSERT INTO reading (meter_id, day, value_1, value_2) VALUES (?, ?, ?, ?)",
            &[meter.into(), date.into(), a.into(), Arg::Int(b)],
        )
    }

    pub fn update_reading(&mut self, r: &Reading) -> Result<(), Error> {
        let (a, b) = columns(r.values);
        self.execute(
            "UPDATE reading SET day = ?, value_1 = ?, value_2 = ? WHERE id = ?",
            &[r.date.into(), a.into(), Arg::Int(b), r.id.into()],
        )
    }

    pub fn delete_reading(&mut self, id: i64) -> Result<(), Error> {
        self.execute("DELETE FROM reading WHERE id = ?", &[id.into()])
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

    /// The same on every kind of database.
    fn keeps_everything(open: &dyn Fn() -> Store) {
        let mut store = open();
        let mut tx = store.begin().unwrap();
        let circuit = tx.insert_circuit("Wärmepumpe").unwrap();
        let mut m = sample();
        m.id = tx.insert_meter(circuit, &m).unwrap();
        let (date, values) = (date!(2026 - 02 - 01), Values::HtNt { first: 10, second: 20 });
        let id = tx.insert_reading(m.id, date, values).unwrap();
        m.readings.push(Reading { id, date, values });
        tx.commit().unwrap();
        drop(store);

        let mut store = open();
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
        tx.commit().unwrap();
    }

    /// As `keeps_everything`: a dropped transaction changes nothing and lets others in at once.
    fn undoes_what_is_not_committed(open: &dyn Fn() -> Store) {
        let (mut store, mut other) = (open(), open());
        store.begin().unwrap().insert_circuit("x").unwrap();
        assert!(other.begin().unwrap().circuits().unwrap().is_empty());
        let mut tx = store.begin().unwrap();
        tx.insert_circuit("y").unwrap();
        assert!(matches!(other.begin(), Err(Error::Busy)), "someone else is writing");
        // Reading goes on, also in a powerCon that starts now.
        for reader in [&mut other, &mut open()] {
            assert!(reader.read().unwrap().circuits().unwrap().is_empty());
        }
        drop(tx);
        let mut tx = other.begin().unwrap();
        let b = tx.insert_circuit("b").unwrap();
        let a = tx.insert_circuit("Ä").unwrap();
        let c = tx.insert_circuit("C").unwrap();
        tx.commit().unwrap();
        let mut tx = store.begin().unwrap();
        let names = tx.circuits().unwrap();
        assert_eq!(names, [(c, "C".to_string()), (b, "b".to_string()), (a, "Ä".to_string())]);
        for id in [a, b, c] {
            tx.delete_circuit(id).unwrap();
        }
        tx.commit().unwrap();
    }

    /// Only on a server: a read sees one state, also when the server is set to `READ-COMMITTED` (xtask sets MySQL and
    /// MariaDB so). Leaves the database empty.
    fn reads_one_state(open: &dyn Fn() -> Store) {
        let (mut store, mut other) = (open(), open());
        let mut reader = store.read().unwrap();
        // The state is taken at the first query, not at the start.
        assert!(reader.circuits().unwrap().is_empty());
        let mut tx = other.begin().unwrap();
        let id = tx.insert_circuit("x").unwrap();
        tx.commit().unwrap();
        assert!(reader.circuits().unwrap().is_empty());
        drop(reader);
        assert_eq!(store.read().unwrap().circuits().unwrap().len(), 1);
        let mut tx = other.begin().unwrap();
        tx.delete_circuit(id).unwrap();
        tx.commit().unwrap();
    }

    /// As `keeps_everything`: takes over all of a local file, with other ids. Leaves the database empty.
    fn takes_a_copy(open: &dyn Fn() -> Store) {
        let dir = tempfile::tempdir().unwrap();
        let mut file = Store::open(&dir.path().join("p.db")).unwrap();
        let mut from = file.begin().unwrap();
        let gone = from.insert_circuit("gone").unwrap();
        from.delete_circuit(gone).unwrap();
        let (day, later) = (date!(2026 - 02 - 01), date!(2026 - 03 - 01));
        let a = from.insert_circuit("Wärmepumpe").unwrap();
        let old = from.insert_meter(a, &sample()).unwrap();
        from.insert_reading(old, day, Values::HtNt { first: 10, second: 20 }).unwrap();
        let (number, start) = ("B".into(), Values::Normal { total: 7 });
        let used = Meter { number, start, ht: HtRegister::First, installed: later, removed: None, ..sample() };
        let used = from.insert_meter(a, &used).unwrap();
        from.insert_reading(used, date!(2026 - 04 - 01), Values::Normal { total: 9 }).unwrap();
        let energy = Energy::HtNt { ht: 300_000, nt: 200_000 };
        from.insert_price(a, &Price { id: 0, from: day, energy, base: 9 }).unwrap();
        from.insert_price(a, &Price { id: 0, from: later, energy: Energy::Single { normal: 1 }, base: 0 }).unwrap();
        from.insert_circuit("leer").unwrap();

        /// Everything but the ids.
        fn all(tx: &mut Tx) -> Vec<(String, Vec<Meter>, Vec<Price>)> {
            let circuits = tx.circuits().unwrap();
            let without_ids = |(id, name)| {
                let (mut meters, mut prices) = (tx.meters(id).unwrap(), tx.prices(id).unwrap());
                for m in &mut meters {
                    m.id = 0;
                    m.readings.iter_mut().for_each(|r| r.id = 0);
                }
                prices.iter_mut().for_each(|p| p.id = 0);
                (name, meters, prices)
            };
            circuits.into_iter().map(without_ids).collect()
        }
        let mut store = open();
        let mut to = store.begin().unwrap();
        from.copy_to(&mut to).unwrap();
        to.commit().unwrap();
        let mut to = store.begin().unwrap();
        let copy = all(&mut to);
        assert_eq!((copy.len(), copy[0].1.len(), copy[0].2.len()), (2, 2, 2));
        assert_eq!(copy, all(&mut from), "and the file still has it");
        for (id, _) in to.circuits().unwrap() {
            to.delete_circuit(id).unwrap();
        }
        to.commit().unwrap();
    }

    #[test]
    fn sqlite() {
        let dir = tempfile::tempdir().unwrap();
        let open = || Store::open(&dir.path().join("new/powercon.db")).unwrap();
        keeps_everything(&open);
        undoes_what_is_not_committed(&open);
        takes_a_copy(&open);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join("new/powercon.db")).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "nobody else reads it");
        }
        statement_on(
            &mut open(),
            "INSERT INTO _sqlx_migrations SELECT 99999, description, installed_on, success, checksum, execution_time FROM _sqlx_migrations WHERE version = 1",
        );
        assert!(matches!(Store::open(&dir.path().join("new/powercon.db")), Err(Error::Newer)));
    }

    #[test]
    fn a_result_has_a_limit() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(&dir.path().join("p.db")).unwrap();
        let endless = "WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT i FROM n";
        let mut tx = store.read().unwrap();
        assert!(tx.rows::<(i64,)>(endless, &[]).unwrap_err().to_string().contains("rows"));
        assert!(tx.circuits().unwrap().is_empty(), "the connection still works");
    }

    #[test]
    fn more_meters_than_the_model_allows_are_not_read_but_circuits_are() {
        assert_eq!(MAX_METERS, 1000, "as in the statements");
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(&dir.path().join("p.db")).unwrap();
        statement_on(
            &mut store,
            "WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1001) \
             INSERT INTO circuit (id, name) SELECT i, 'c' FROM n",
        );
        statement_on(
            &mut store,
            "WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1001) \
             INSERT INTO meter (circuit_id, number, ht_second, installed, start_1, removed, end_1) \
             SELECT 1, 'm', 0, '2026-01-01', 0, '2026-01-02', 0 FROM n",
        );
        let mut tx = store.read().unwrap();
        assert_eq!(tx.circuits().unwrap().len(), 1001);
        assert!(matches!(tx.meters(1), Err(Error::Count)));
    }

    fn statement_on(store: &mut Store, sql: &'static str) {
        statement(&mut store.conn, &store.link, sql).unwrap();
    }

    /// The server `cargo xtask databases` started for `name`, and its password.
    fn test_server(kind: Kind, name: &str) -> (Server, String) {
        let port = std::env::var(format!("POWERCON_TEST_{name}")).expect("run cargo xtask databases");
        let text = |t: &str| t.to_string();
        let server = Server {
            kind,
            host: text("localhost"),
            port: Some(port.parse().unwrap()),
            database: text("powercon"),
            user: text("powercon"),
            tls: Tls::Unchecked,
        };
        (server, std::env::var("POWERCON_TEST_PASSWORD").unwrap())
    }

    fn on_a_server(server: &Server, password: &str) {
        let check = |server: &Server, password: &str| Store::check(server, Some(password));
        // The container takes a while to start.
        let started = std::time::Instant::now();
        while let Err(e) = check(server, password) {
            assert!(started.elapsed() < Duration::from_secs(120), "{e}");
            std::thread::sleep(Duration::from_millis(500));
        }
        let e = check(server, "marker-password").unwrap_err();
        assert!(matches!(e, Error::Login(_)) && !format!("{e} {e:?}").contains("marker-password"), "{e:?}");

        // Without TLS too; MySQL 8 then needs the RSA exchange for the password.
        check(&Server { tls: Tls::Off, ..server.clone() }, password).unwrap();

        let open = || Store::connect(server, Some(password)).unwrap();
        keeps_everything(&open);
        undoes_what_is_not_committed(&open);
        takes_a_copy(&open);
        reads_one_state(&open);

        // A connection that ended while the app was idle is replaced.
        let (mut store, mut other) = (open(), open());
        let (own_id, kill) = match server.kind {
            Kind::Postgres => ("SELECT pg_backend_pid()::BIGINT", "SELECT pg_terminate_backend(?::INT)"),
            Kind::Mysql => ("SELECT CAST(CONNECTION_ID() AS SIGNED)", "KILL ?"),
        };
        let mut end = |id: i64| {
            let kill = AssertSqlSafe(kill.replace('?', &id.to_string()));
            match &mut other.conn {
                Conn::Sqlite(_) => {}
                Conn::Postgres(conn) => drop(other.link.wait(sqlx::raw_sql(kill).execute(conn)).unwrap()),
                Conn::MySql(conn) => drop(other.link.wait(sqlx::raw_sql(kill).execute(conn)).unwrap()),
            }
        };
        let id = store.begin().unwrap().rows::<(i64,)>(own_id, &[]).unwrap()[0].0;
        end(id);
        assert!(store.begin().unwrap().circuits().unwrap().is_empty());

        // One that ends while saving leaves open whether the change is there.
        let mut tx = store.begin().unwrap();
        tx.insert_circuit("x").unwrap();
        let id = tx.rows::<(i64,)>(own_id, &[]).unwrap()[0].0;
        end(id);
        assert!(matches!(tx.commit(), Err(Error::Unconfirmed)));
        assert!(store.begin().unwrap().circuits().unwrap().is_empty());

        // Creating the tables was interrupted, and the tables of another program with sqlx.
        let is_half = |r: Result<(), Error>| assert!(matches!(r, Err(Error::Half)), "{r:?}");
        statement_on(&mut other, "UPDATE _sqlx_migrations SET success = FALSE");
        is_half(check(server, password));
        is_half(Store::connect(server, Some(password)).map(drop));
        statement_on(&mut other, "UPDATE _sqlx_migrations SET success = TRUE, version = 2");
        let is_foreign = |r: Result<(), Error>| assert!(matches!(r, Err(Error::Foreign)), "{r:?}");
        is_foreign(check(server, password));
        is_foreign(Store::connect(server, Some(password)).map(drop));
        statement_on(&mut other, "UPDATE _sqlx_migrations SET version = 1");

        // Written by a newer version.
        statement_on(
            &mut other,
            "INSERT INTO _sqlx_migrations SELECT 99999, description, installed_on, success, checksum, execution_time FROM _sqlx_migrations WHERE version = 1",
        );
        assert!(matches!(check(server, password), Err(Error::Newer)));
        assert!(matches!(Store::connect(server, Some(password)), Err(Error::Newer)));
        statement_on(&mut other, "DELETE FROM _sqlx_migrations WHERE version = 99999");
        check(server, password).unwrap();
    }

    fn verified(server: Server, host: &str) -> Server {
        Server { host: host.into(), tls: Tls::Verify, ..server }
    }

    #[test]
    #[ignore = "needs cargo xtask databases"]
    fn postgres() {
        let (server, password) = test_server(Kind::Postgres, "POSTGRES");
        on_a_server(&server, &password);
        // xtask makes the certificate for "localhost" and has it trusted.
        Store::check(&verified(server.clone(), "localhost"), Some(&password)).unwrap();
        let e = Store::check(&verified(server.clone(), "127.0.0.1"), Some(&password)).unwrap_err();
        assert!(matches!(e, Error::Tls(_)), "{e:?}");

        // A user who may connect but not create tables.
        let mut store = Store::connect(&server, Some(&password)).unwrap();
        statement_on(&mut store, "CREATE DATABASE bare");
        let sql = AssertSqlSafe(format!("CREATE ROLE reader LOGIN PASSWORD '{password}'"));
        let Conn::Postgres(conn) = &mut store.conn else { panic!("not PostgreSQL") };
        store.link.wait(sqlx::raw_sql(sql).execute(conn)).unwrap();
        let bare = Server { database: "bare".into(), ..server };
        Store::check(&bare, Some(&password)).unwrap();
        may_not_create(&Server { user: "reader".into(), ..bare }, &password);
    }

    fn may_not_create(server: &Server, password: &str) {
        for result in [Store::check(server, Some(password)), Store::connect(server, Some(password)).map(drop)] {
            assert!(matches!(result, Err(Error::Denied(_))), "{result:?}");
        }
    }

    #[test]
    #[ignore = "needs cargo xtask databases"]
    fn mysql() {
        let (server, password) = test_server(Kind::Mysql, "MYSQL");
        on_a_server(&server, &password);
        // Nobody may create tables there.
        may_not_create(&Server { database: "information_schema".into(), ..server.clone() }, &password);
        // Its own certificate, which nobody trusts.
        let e = Store::check(&verified(server, "localhost"), Some(&password)).unwrap_err();
        assert!(matches!(e, Error::Tls(_)), "{e:?}");
    }

    #[test]
    #[ignore = "needs cargo xtask databases"]
    fn mariadb() {
        let (server, password) = test_server(Kind::Mysql, "MARIADB");
        on_a_server(&server, &password);
        may_not_create(&Server { database: "information_schema".into(), ..server.clone() }, &password);
        let e = Store::check(&verified(server, "localhost"), Some(&password)).unwrap_err();
        assert!(matches!(e, Error::Tls(_)), "{e:?}");
    }

    #[test]
    fn a_server_that_is_not_there_or_not_named() {
        // Bound and closed again: nobody listens.
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        for kind in [Kind::Postgres, Kind::Mysql] {
            let text = |t: &str| t.to_string();
            let server = Server {
                kind,
                host: text("127.0.0.1"),
                port: Some(port),
                database: text("d"),
                user: text("u"),
                tls: Tls::Verify,
            };
            let e = Store::check(&server, Some("marker-password")).unwrap_err();
            assert!(matches!(e, Error::Unreachable(_)), "{e:?}");
            assert!(!format!("{e} {e:?}").contains("marker-password"));
            for user in ["", " ", "a\0database\0other"] {
                let server = Server { user: user.into(), ..server.clone() };
                assert!(matches!(Store::check(&server, None), Err(Error::Server("user"))));
            }
        }
    }

    #[test]
    fn a_lost_server_is_tried_again_only_after_a_while() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(&dir.path().join("p.db")).unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let text = |t: &str| t.to_string();
        let server = Server {
            kind: Kind::Postgres,
            host: text("127.0.0.1"),
            port: Some(port),
            database: text("d"),
            user: text("u"),
            tls: Tls::Verify,
        };
        store.server = Some((server, None));
        store.link.broken.set(true);
        let e = store.begin().err().unwrap();
        assert!(matches!(&e, Error::Unreachable(m) if !m.starts_with("tried")), "{e:?}");
        let e = store.begin().err().unwrap();
        assert!(matches!(&e, Error::Unreachable(m) if m.starts_with("tried")), "{e:?}");
        store.retry_after = Some(std::time::Instant::now());
        let e = store.begin().err().unwrap();
        assert!(matches!(&e, Error::Unreachable(m) if !m.starts_with("tried")), "{e:?}");
    }

    #[test]
    #[ignore = "takes as long as the limit; cargo xtask databases runs it"]
    fn a_server_that_says_nothing_counts_as_unreachable() {
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Server {
            kind: Kind::Postgres,
            host: "127.0.0.1".into(),
            port: Some(silent.local_addr().unwrap().port()),
            database: "d".into(),
            user: "u".into(),
            tls: Tls::Unchecked,
        };
        assert!(matches!(Store::check(&server, None), Err(Error::Unreachable(_))));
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
