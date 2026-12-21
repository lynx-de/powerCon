use powercon_model::{entries, reading_years};
use serde_json::{Value, json};

use super::circuit::Id;
use super::params;
use crate::{CommandSpec, Error, Session};

pub const YEARS: CommandSpec = CommandSpec {
    id: "consumption.years",
    label: "Show the consumption of a circuit per reading year, in watt-hours",
    params: "circuit: id",
    run: years,
};

pub const ENTRIES: CommandSpec = CommandSpec {
    id: "consumption.entries",
    label: "Show every start, reading and end of a circuit with the consumption since the one before, in watt-hours",
    params: "circuit: id",
    run: list_entries,
};

fn list_entries(s: &mut Session, p: &Value) -> Result<Value, Error> {
    let Id { circuit } = params(p)?;
    let mut tx = s.store()?.begin()?;
    tx.circuit_name(circuit)?;
    Ok(json!(entries(&tx.meters(circuit)?)?))
}

fn years(s: &mut Session, p: &Value) -> Result<Value, Error> {
    let Id { circuit } = params(p)?;
    let mut tx = s.store()?.begin()?;
    tx.circuit_name(circuit)?;
    Ok(json!(reading_years(&tx.meters(circuit)?)?))
}
