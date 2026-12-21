//! The database password in the keychain of the system. It is kept nowhere else.

use powercon_store::Server;

use crate::Error;

#[derive(Default)]
pub struct Keychain {
    /// The keychains of Windows and Linux may fail when several threads ask at once.
    #[cfg(not(test))]
    access: std::sync::Mutex<()>,
    /// Tests never touch the real one.
    #[cfg(test)]
    memory: std::sync::Mutex<std::collections::HashMap<String, String>>,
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
        let _access = self.access.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match Self::entry(server)?.get_password() {
            Ok(password) => Ok(Some(password)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(Error::Keychain(e.to_string())),
        }
    }

    pub fn set(&self, server: &Server, password: &str) -> Result<(), Error> {
        let _access = self.access.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        Self::entry(server)?.set_password(password).map_err(|e| Error::Keychain(e.to_string()))
    }
}

#[cfg(test)]
impl Keychain {
    pub fn get(&self, server: &Server) -> Result<Option<String>, Error> {
        Ok(self.memory.lock().unwrap().get(&account(server)).cloned())
    }

    pub fn set(&self, server: &Server, password: &str) -> Result<(), Error> {
        self.memory.lock().unwrap().insert(account(server), password.into());
        Ok(())
    }
}
