mod app;
mod circuit;
mod consumption;
mod meter;
mod reading;

use powercon_model::High;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::{CommandSpec, Error};

/// Every command, in menu order.
pub fn commands() -> &'static [CommandSpec] {
    &[
        app::VERSION,
        circuit::LIST,
        circuit::SHOW,
        circuit::CREATE,
        circuit::RENAME,
        circuit::DELETE,
        meter::CREATE,
        meter::CHANGE,
        meter::REPLACE,
        meter::DELETE,
        reading::CREATE,
        reading::CHANGE,
        reading::DELETE,
        consumption::YEARS,
    ]
}

/// The params of a command; none counts as `{}`.
fn params<T: DeserializeOwned>(params: &Value) -> Result<T, Error> {
    let params = if params.is_null() { json!({}) } else { params.clone() };
    serde_json::from_value(params).map_err(Error::Params)
}

/// The answer to stored values: the id, and the warning when they are unusually high.
fn stored(id: i64, high: Option<High>) -> Value {
    json!({ "id": id, "unusually_high": high })
}
