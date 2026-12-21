use powercon_model::{Energy, Price, check_prices};
use serde::Deserialize;
use serde_json::{Value, json};
use time::Date;

use super::circuit::Id;
use super::params;
use crate::{CommandSpec, Error, Session};

pub const LIST: CommandSpec =
    CommandSpec { id: "price.list", label: "List the price periods of a circuit", params: "circuit: id", run: list };
pub const CREATE: CommandSpec = CommandSpec {
    id: "price.create",
    label: "Add a price period to a circuit",
    params: "circuit: id; from: date; energy: {\"normal\": µ€} or {\"ht\": µ€, \"nt\": µ€} — whole millionths of a euro \
             per kWh, 0.30 € = 300000; base: µ€ per month",
    run: create,
};
pub const CHANGE: CommandSpec = CommandSpec {
    id: "price.change",
    label: "Correct a price period",
    params: "price: id; from?: date; energy?: energy (see price.create); base?: µ€ per month",
    run: change,
};
pub const DELETE: CommandSpec =
    CommandSpec { id: "price.delete", label: "Delete a price period", params: "price: id", run: delete };

fn list(s: &Session, p: &Value) -> Result<Value, Error> {
    let Id { circuit } = params(p)?;
    let mut store = s.lock()?;
    let mut tx = s.read(&mut store)?;
    tx.circuit_name(circuit)?;
    Ok(json!(tx.prices(circuit)?))
}

fn create(s: &Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        circuit: i64,
        from: Date,
        energy: Energy,
        base: i64,
    }
    let p: Params = params(p)?;
    let mut store = s.lock()?;
    let mut tx = s.begin(&mut store)?;
    tx.circuit_name(p.circuit)?;
    let mut prices = tx.prices(p.circuit)?;
    let new = Price { id: 0, from: p.from, energy: p.energy, base: p.base };
    prices.push(new.clone());
    check_prices(&prices)?;
    let id = tx.insert_price(p.circuit, &new)?;
    tx.commit()?;
    Ok(json!({ "id": id }))
}

fn change(s: &Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        price: i64,
        from: Option<Date>,
        energy: Option<Energy>,
        base: Option<i64>,
    }
    let p: Params = params(p)?;
    let mut store = s.lock()?;
    let mut tx = s.begin(&mut store)?;
    let circuit = tx.circuit_of_price(p.price)?;
    let mut prices = tx.prices(circuit)?;
    let found = prices.iter_mut().find(|x| x.id == p.price).ok_or(powercon_store::Error::NotFound("price", p.price))?;
    found.from = p.from.unwrap_or(found.from);
    found.energy = p.energy.unwrap_or(found.energy);
    found.base = p.base.unwrap_or(found.base);
    let changed = found.clone();
    check_prices(&prices)?;
    tx.update_price(&changed)?;
    tx.commit()?;
    Ok(Value::Null)
}

fn delete(s: &Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        price: i64,
    }
    let p: Params = params(p)?;
    let mut store = s.lock()?;
    let mut tx = s.begin(&mut store)?;
    tx.circuit_of_price(p.price)?;
    tx.delete_price(p.price)?;
    tx.commit()?;
    Ok(Value::Null)
}
