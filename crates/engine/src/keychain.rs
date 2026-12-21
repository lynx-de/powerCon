//! The database password in the keychain of the system. It is kept nowhere else.

use powercon_store::{Server, Tls};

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

/// A password belongs to one login on one server, so a changed address never gets the password of another. Nor does a
/// less secure connection get the one of a checked connection.
pub fn account(s: &Server) -> String {
    // As JSON: no user or host name can look like part of another one.
    let mut account = serde_json::json!([s.kind, s.user, s.host.to_ascii_lowercase(), s.port(), s.database]);
    // Left out for `verify`: 26.52.01 stored every password without it.
    if let (Some(fields), true) = (account.as_array_mut(), s.tls != Tls::Verify) {
        fields.push(serde_json::json!(s.tls));
    }
    account.to_string()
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

    /// None deletes it.
    pub fn set(&self, server: &Server, password: Option<&str>) -> Result<(), Error> {
        let _access = self.access.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let entry = Self::entry(server)?;
        match password.map_or_else(|| entry.delete_credential(), |p| entry.set_password(p)) {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(Error::Keychain(e.to_string())),
        }
    }
}

#[cfg(test)]
impl Keychain {
    pub fn get(&self, server: &Server) -> Result<Option<String>, Error> {
        Ok(self.memory.lock().unwrap().get(&account(server)).cloned())
    }

    pub fn set(&self, server: &Server, password: Option<&str>) -> Result<(), Error> {
        let mut memory = self.memory.lock().unwrap();
        match password {
            Some(password) => memory.insert(account(server), password.into()),
            None => memory.remove(&account(server)),
        };
        Ok(())
    }
}
