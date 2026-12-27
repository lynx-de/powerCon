use powercon_model::{
    Entry, MAX_CIRCUITS, Meter, Price, ReadingYears, clean_name, entries, reading_years, total_years,
};
use powercon_store::Tx;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{is_of_data, params};
use crate::{CommandSpec, Error, Session};

pub const LIST: CommandSpec = CommandSpec { id: "circuit.list", label: "List the circuits", params: "", run: list };
pub const SHOW: CommandSpec = CommandSpec {
    id: "circuit.show",
    label: "Show a circuit with its meters and readings",
    params: "circuit: id",
    run: show,
};
pub const ALL: CommandSpec = CommandSpec {
    id: "circuit.all",
    label: "Show everything at once: each circuit with its data, consumption and cost, and all circuits added up",
    params: "",
    run: all,
};
pub const CREATE: CommandSpec =
    CommandSpec { id: "circuit.create", label: "Create a circuit", params: "name: text", run: create };
pub const RENAME: CommandSpec =
    CommandSpec { id: "circuit.rename", label: "Rename a circuit", params: "circuit: id; name: text", run: rename };
pub const DELETE: CommandSpec = CommandSpec {
    id: "circuit.delete",
    label: "Delete a circuit with its meters, readings and price periods",
    params: "circuit: id; confirm?: true — needed when it has meters or price periods",
    run: delete,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Id {
    pub circuit: i64,
}

fn list(s: &Session, _: &Value) -> Result<Value, Error> {
    let mut store = s.lock()?;
    let circuits = s.read(&mut store)?.circuits()?;
    Ok(circuits.into_iter().map(|(id, name)| json!({ "id": id, "name": name })).collect())
}

/// Shows data that fails the check too, so it can be corrected; the consumption commands report the error.
fn show(s: &Session, p: &Value) -> Result<Value, Error> {
    let Id { circuit } = params(p)?;
    let mut store = s.lock()?;
    let mut tx = s.read(&mut store)?;
    Ok(json!({ "id": circuit, "name": tx.circuit_name(circuit)?, "meters": tx.meters(circuit)? }))
}

/// All that is shown of a circuit.
#[derive(Serialize)]
struct Circuit {
    id: i64,
    name: String,
    meters: Vec<Meter>,
    prices: Vec<Price>,
    years: ReadingYears,
    entries: Vec<Entry>,
    /// What is wrong with its data; what could be read before it is there.
    error: Option<Value>,
    /// Not even the meters can be read: `meters` is empty, but there may be some.
    unreadable: bool,
}

impl Circuit {
    fn read(&mut self, tx: &mut Tx) -> Result<(), Error> {
        self.meters = tx.meters(self.id)?;
        self.unreadable = false;
        self.prices = tx.prices(self.id)?;
        self.years = reading_years(&self.meters, &self.prices)?;
        self.entries = entries(&self.meters)?;
        Ok(())
    }
}

/// What the window shows, in one command: on a server every transaction and every query costs a round trip.
/// An error of its data stays with the circuit; the sum then fails as in `consumption.all`.
// shortcut: three queries per circuit; read many circuits with one when somebody has hundreds on a distant server.
fn all(s: &Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {}
    let Params {} = params(p)?;
    let mut store = s.lock()?;
    let mut tx = s.read(&mut store)?;
    let list = tx.circuits()?;
    let mut fault = (list.len() > MAX_CIRCUITS).then(|| Error::from(powercon_model::Error::Count));
    let mut circuits = Vec::new();
    let mut sum = Vec::new();
    for (id, name) in list {
        let years = ReadingYears { years: Vec::new(), open_since: None };
        let (meters, prices, entries) = (Vec::new(), Vec::new(), Vec::new());
        let mut c = Circuit { id, name, meters, prices, years, entries, error: None, unreadable: true };
        match c.read(&mut tx) {
            Ok(()) => sum.push((id, c.name.clone(), c.years.years.clone())),
            Err(e) if is_of_data(&e) => {
                c.error = Some(e.to_json());
                fault = fault.or_else(|| Some(Error::InCircuit(c.name.clone(), Box::new(e))));
                // PostgreSQL answers nothing more in a transaction in which a query has failed.
                drop(tx);
                tx = s.read(&mut store)?;
            }
            Err(e) => return Err(e),
        }
        circuits.push(c);
    }
    let totals = if fault.is_none() { total_years(&sum) } else { Vec::new() };
    Ok(json!({ "circuits": circuits, "totals": totals, "totals_error": fault.map(|e| e.to_json()) }))
}

fn create(s: &Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        name: String,
    }
    let p: Params = params(p)?;
    let mut store = s.lock()?;
    let mut tx = s.begin(&mut store)?;
    let circuits = tx.circuits()?;
    if circuits.len() >= MAX_CIRCUITS {
        return Err(powercon_model::Error::Count.into());
    }
    let name = clean_name(&p.name)?;
    if circuits.iter().any(|(_, other)| other == name) {
        return Err(Error::NameTaken(name.into()));
    }
    let id = tx.insert_circuit(name)?;
    tx.commit()?;
    Ok(json!({ "id": id }))
}

fn rename(s: &Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        circuit: i64,
        name: String,
    }
    let p: Params = params(p)?;
    let mut store = s.lock()?;
    let mut tx = s.begin(&mut store)?;
    let old = tx.circuit_name(p.circuit)?;
    let name = clean_name(&p.name)?;
    // Its own name stays allowed, also one that it already shares (D24).
    if old != name && tx.circuits()?.iter().any(|(_, other)| other == name) {
        return Err(Error::NameTaken(name.into()));
    }
    tx.rename_circuit(p.circuit, name)?;
    tx.commit()?;
    Ok(Value::Null)
}

fn delete(s: &Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        circuit: i64,
        #[serde(default)]
        confirm: bool,
    }
    let p: Params = params(p)?;
    let mut store = s.lock()?;
    let mut tx = s.begin(&mut store)?;
    let name = tx.circuit_name(p.circuit)?;
    // Confirmed, it also deletes what cannot be read.
    if !p.confirm {
        let meters = tx.meters(p.circuit)?;
        let prices = tx.prices(p.circuit)?.len();
        if !meters.is_empty() || prices > 0 {
            let readings = meters.iter().map(|m| m.readings.len()).sum();
            return Err(Error::Confirm { name, meters: meters.len(), readings, prices });
        }
    }
    tx.delete_circuit(p.circuit)?;
    tx.commit()?;
    Ok(Value::Null)
}
