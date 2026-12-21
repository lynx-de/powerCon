use powercon_model::{entries, reading_years, total_years};
use serde::Deserialize;
use serde_json::{Value, json};

use super::circuit::Id;
use super::params;
use crate::{CommandSpec, Error, Session};

pub const YEARS: CommandSpec = CommandSpec {
    id: "consumption.years",
    label: "Show consumption and cost of a circuit per reading year, in watt-hours and millionths of a euro",
    params: "circuit: id",
    run: years,
};

pub const ALL: CommandSpec = CommandSpec {
    id: "consumption.all",
    label: "Show all circuits added up per reading year, with each circuit's part",
    params: "",
    run: all,
};

pub const ENTRIES: CommandSpec = CommandSpec {
    id: "consumption.entries",
    label: "Show every start, reading and end of a circuit with the consumption since the one before, in watt-hours",
    params: "circuit: id",
    run: list_entries,
};

fn list_entries(s: &Session, p: &Value) -> Result<Value, Error> {
    let Id { circuit } = params(p)?;
    let mut store = s.lock();
    let mut tx = s.begin(&mut store)?;
    tx.circuit_name(circuit)?;
    Ok(json!(entries(&tx.meters(circuit)?)?))
}

fn years(s: &Session, p: &Value) -> Result<Value, Error> {
    let Id { circuit } = params(p)?;
    let mut store = s.lock();
    let mut tx = s.begin(&mut store)?;
    tx.circuit_name(circuit)?;
    Ok(json!(reading_years(&tx.meters(circuit)?, &tx.prices(circuit)?)?))
}

/// A circuit whose data fails the check makes the whole sum fail: a total without it would mislead.
fn all(s: &Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {}
    let Params {} = params(p)?;
    let mut store = s.lock();
    let mut tx = s.begin(&mut store)?;
    let mut circuits = Vec::new();
    for (id, name) in tx.circuits()? {
        let years = reading_years(&tx.meters(id)?, &tx.prices(id)?)?.years;
        circuits.push((id, name, years));
    }
    Ok(json!(total_years(&circuits)))
}
