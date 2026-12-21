use powercon_model::clean_name;
use serde::Deserialize;
use serde_json::{Value, json};

use super::params;
use crate::{CommandSpec, Error, Session};

pub const LIST: CommandSpec = CommandSpec { id: "circuit.list", label: "List the circuits", params: "", run: list };
pub const SHOW: CommandSpec = CommandSpec {
    id: "circuit.show",
    label: "Show a circuit with its meters and readings",
    params: "circuit: id",
    run: show,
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
    let circuits = s.begin(&mut s.lock())?.circuits()?;
    Ok(circuits.into_iter().map(|(id, name)| json!({ "id": id, "name": name })).collect())
}

fn show(s: &Session, p: &Value) -> Result<Value, Error> {
    let Id { circuit } = params(p)?;
    let mut store = s.lock();
    let mut tx = s.begin(&mut store)?;
    Ok(json!({ "id": circuit, "name": tx.circuit_name(circuit)?, "meters": tx.meters(circuit)? }))
}

fn create(s: &Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        name: String,
    }
    let p: Params = params(p)?;
    let mut store = s.lock();
    let mut tx = s.begin(&mut store)?;
    let id = tx.insert_circuit(clean_name(&p.name)?)?;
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
    let mut store = s.lock();
    let mut tx = s.begin(&mut store)?;
    tx.circuit_name(p.circuit)?;
    tx.rename_circuit(p.circuit, clean_name(&p.name)?)?;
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
    let mut store = s.lock();
    let mut tx = s.begin(&mut store)?;
    let name = tx.circuit_name(p.circuit)?;
    let meters = tx.meters(p.circuit)?;
    let prices = tx.prices(p.circuit)?.len();
    if !p.confirm && (!meters.is_empty() || prices > 0) {
        let readings = meters.iter().map(|m| m.readings.len()).sum();
        return Err(Error::Confirm { name, meters: meters.len(), readings, prices });
    }
    tx.delete_circuit(p.circuit)?;
    tx.commit()?;
    Ok(Value::Null)
}
