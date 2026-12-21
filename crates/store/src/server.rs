//! Connections to a database server.

use serde::{Deserialize, Serialize};
use sqlx::mysql::{MySqlConnectOptions, MySqlSslMode};
use sqlx::postgres::{PgConnectOptions, PgSslMode};
use sqlx::{ConnectOptions, MySqlConnection, PgConnection};

use crate::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Postgres,
    /// MySQL and MariaDB.
    Mysql,
}

/// How the connection is secured.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tls {
    /// TLS with a valid certificate for the host.
    #[default]
    Verify,
    /// TLS with any certificate: nobody who only listens sees anything, but someone in between can.
    Unchecked,
    /// No TLS: everyone in the network can read the password and the data.
    Off,
}

/// Where a database is. The password is not part of it: this goes into the config file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Server {
    pub kind: Kind,
    pub host: String,
    /// None: the usual one of the kind.
    #[serde(default)]
    pub port: Option<u16>,
    pub database: String,
    pub user: String,
    #[serde(default)]
    pub tls: Tls,
}

impl Server {
    pub fn port(&self) -> u16 {
        self.port.unwrap_or(match self.kind {
            Kind::Postgres => 5432,
            Kind::Mysql => 3306,
        })
    }

    /// Control characters would end a field early in the protocols.
    fn check(&self) -> Result<(), Error> {
        for (field, text) in [("host", &self.host), ("database", &self.database), ("user", &self.user)] {
            if text.trim().is_empty() || text.len() > 255 || text.contains(char::is_control) {
                return Err(Error::Server(field));
            }
        }
        Ok(())
    }

    pub(crate) fn postgres(&self, password: Option<&str>) -> Result<PgConnectOptions, Error> {
        self.check()?;
        // Not `new`: it would look for a password in ~/.pgpass. What else sqlx takes from the environment (PGHOSTADDR,
        // PGSSLROOTCERT, PGSSLCERT, PGSSLKEY, PGOPTIONS) cannot be unset here; who can set it can also change the config.
        let options = PgConnectOptions::new_without_pgpass()
            .host(&self.host)
            .port(self.port())
            .database(&self.database)
            .username(&self.user)
            .ssl_mode(match self.tls {
                Tls::Verify => PgSslMode::VerifyFull,
                Tls::Unchecked => PgSslMode::Require,
                Tls::Off => PgSslMode::Disable,
            })
            .application_name("powerCon");
        // Never none: sqlx would send the one in PGPASSWORD, which is meant for another server.
        Ok(options.password(password.unwrap_or_default()))
    }

    pub(crate) fn mysql(&self, password: Option<&str>) -> Result<MySqlConnectOptions, Error> {
        self.check()?;
        let options = MySqlConnectOptions::new()
            .host(&self.host)
            .port(self.port())
            .database(&self.database)
            .username(&self.user)
            .ssl_mode(match self.tls {
                Tls::Verify => MySqlSslMode::VerifyIdentity,
                Tls::Unchecked => MySqlSslMode::Required,
                Tls::Off => MySqlSslMode::Disabled,
            });
        Ok(match password {
            Some(password) => options.password(password),
            None => options,
        })
    }
}

/// How long a command waits for another powerCon that is writing.
pub(crate) async fn connect_postgres(options: PgConnectOptions) -> Result<PgConnection, sqlx::Error> {
    let mut conn = options.connect().await?;
    sqlx::query("SET lock_timeout = '5s'").execute(&mut conn).await?;
    Ok(conn)
}

/// As `connect_postgres`.
pub(crate) async fn connect_mysql(options: MySqlConnectOptions) -> Result<MySqlConnection, sqlx::Error> {
    let mut conn = options.connect().await?;
    sqlx::query("SET SESSION innodb_lock_wait_timeout = 5").execute(&mut conn).await?;
    Ok(conn)
}
