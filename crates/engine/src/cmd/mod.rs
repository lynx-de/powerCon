mod app;
mod circuit;
mod consumption;
mod meter;
mod price;
mod reading;
mod settings;
mod storage;

use powercon_model::High;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};

use crate::{CommandSpec, Error};

/// Every command, in menu order.
pub fn commands() -> &'static [CommandSpec] {
    &[
        app::VERSION,
        app::RELEASE_NOTES,
        app::CHECK_UPDATE,
        app::INSTALL_UPDATE,
        app::UPDATE_STATUS,
        circuit::LIST,
        circuit::SHOW,
        circuit::ALL,
        circuit::CREATE,
        circuit::RENAME,
        circuit::DELETE,
        meter::CREATE,
        meter::CHANGE,
        meter::REPLACE,
        meter::DELETE,
        reading::CHECK,
        reading::CREATE,
        reading::CHANGE,
        reading::DELETE,
        price::LIST,
        price::CREATE,
        price::CHANGE,
        price::DELETE,
        consumption::YEARS,
        consumption::ALL,
        consumption::ENTRIES,
        settings::SHOW,
        settings::CHANGE,
        settings::RESET,
        storage::CHECK,
        storage::CHANGE,
        storage::REOPEN,
    ]
}

/// The params of a command; none counts as `{}`.
fn params<T: DeserializeOwned>(params: &Value) -> Result<T, Error> {
    let params = if params.is_null() { json!({}) } else { params.clone() };
    serde_json::from_value(params).map_err(Error::Params)
}

/// Tells `null` from a missing field; with `#[serde(default, deserialize_with = "present")]`.
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(d).map(Some)
}

/// Whether the data of a circuit is wrong, not the connection or the storage as a whole.
fn is_of_data(e: &Error) -> bool {
    use powercon_store::Error as S;
    matches!(e, Error::Model(_) | Error::Store(S::Database(_) | S::Count))
}

/// The answer to stored values: the id, and the warning when they are unusually high.
fn stored(id: i64, high: Option<High>) -> Value {
    json!({ "id": id, "unusually_high": high })
}
