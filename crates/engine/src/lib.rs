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

use serde_json::Value;

pub use cmd::commands;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("unknown command: {0}")]
    UnknownCommand(String),
    #[error("internal error in {0}")]
    Panic(String),
}

/// One command: id, English label for the command line, documentation of its params, and what it does.
pub struct CommandSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub params: &'static str,
    pub run: fn(&mut Session, &Value) -> Result<Value, Error>,
}

/// The app's state; the window reads it, commands change it.
#[derive(Default)]
pub struct Session {}

impl Session {
    /// Runs command `id`. A panic that escapes a command becomes an error (last-resort guard).
    pub fn run(&mut self, id: &str, params: &Value) -> Result<Value, Error> {
        let spec = commands().iter().find(|c| c.id == id).ok_or_else(|| Error::UnknownCommand(id.into()))?;
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (spec.run)(self, params)))
            .unwrap_or_else(|_| Err(Error::Panic(id.into())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let mut s = Session::default();
        assert_eq!(s.run("app.version", &Value::Null).unwrap(), env!("CARGO_PKG_VERSION"));
        assert!(matches!(s.run("nope", &Value::Null), Err(Error::UnknownCommand(_))));
    }
}
