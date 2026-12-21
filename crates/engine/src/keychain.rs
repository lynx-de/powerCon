//! The database password in the keychain of the system. It is kept nowhere else.

use powercon_store::Server;

use crate::Error;

#[derive(Default)]
pub struct Keychain {
    /// Tests never touch the real one.
    #[cfg(test)]
    memory: std::collections::HashMap<String, String>,
}

/// A password belongs to one login on one server, so a changed address never gets the password of another.
fn account(s: &Server) -> String {
    // As JSON: no user or host name can look like part of another one.
    serde_json::json!([s.kind, s.user, s.host, s.port(), s.database]).to_string()
}

#[cfg(not(test))]
impl Keychain {
    fn entry(server: &Server) -> Result<keyring::Entry, Error> {
        keyring::Entry::new("powercon", &account(server)).map_err(|e| Error::Keychain(e.to_string()))
    }

    pub fn get(&self, server: &Server) -> Result<Option<String>, Error> {
        match Self::entry(server)?.get_password() {
            Ok(password) => Ok(Some(password)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(Error::Keychain(e.to_string())),
        }
    }

    pub fn set(&mut self, server: &Server, password: &str) -> Result<(), Error> {
        Self::entry(server)?.set_password(password).map_err(|e| Error::Keychain(e.to_string()))
    }
}

#[cfg(test)]
impl Keychain {
    pub fn get(&self, server: &Server) -> Result<Option<String>, Error> {
        Ok(self.memory.get(&account(server)).cloned())
    }

    pub fn set(&mut self, server: &Server, password: &str) -> Result<(), Error> {
        self.memory.insert(account(server), password.into());
        Ok(())
    }
}
