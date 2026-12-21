use powercon_model::{Meter, Reading, Values, since_last, unusually_high};
use powercon_store::Tx;
use serde::Deserialize;
use serde_json::{Value, json};
use time::Date;

use super::{params, stored};
use crate::{CommandSpec, Error, Session};

pub const CHECK: CommandSpec = CommandSpec {
    id: "reading.check",
    label: "Show what a reading would give, without entering it",
    params: "meter: id; date: date; values: values (see meter.create)",
    run: check,
};
pub const CREATE: CommandSpec = CommandSpec {
    id: "reading.create",
    label: "Enter a reading",
    params: "meter: id; date: date; values: values (see meter.create)",
    run: create,
};
pub const CHANGE: CommandSpec = CommandSpec {
    id: "reading.change",
    label: "Correct a reading",
    params: "reading: id; date?: date; values?: values",
    run: change,
};
pub const DELETE: CommandSpec =
    CommandSpec { id: "reading.delete", label: "Delete a reading", params: "reading: id", run: delete };

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct New {
    meter: i64,
    date: Date,
    values: Values,
}

/// The meters of the circuit with the new reading, not stored yet.
fn with_new(tx: &mut Tx, p: &New) -> Result<Vec<Meter>, Error> {
    let circuit = tx.circuit_of_meter(p.meter)?;
    let mut meters = tx.meters(circuit)?;
    for m in meters.iter_mut().filter(|m| m.id == p.meter) {
        m.readings.push(Reading { id: 0, date: p.date, values: p.values });
    }
    Ok(meters)
}

fn check(s: &Session, p: &Value) -> Result<Value, Error> {
    let p: New = params(p)?;
    let mut store = s.lock()?;
    let meters = with_new(&mut s.read(&mut store)?, &p)?;
    let high = unusually_high(&meters, p.meter, p.date)?;
    Ok(json!({ "since_last": since_last(&meters, p.meter, p.date)?, "unusually_high": high }))
}

fn create(s: &Session, p: &Value) -> Result<Value, Error> {
    let p: New = params(p)?;
    let mut store = s.lock()?;
    let mut tx = s.begin(&mut store)?;
    let meters = with_new(&mut tx, &p)?;
    let high = unusually_high(&meters, p.meter, p.date)?;
    let id = tx.insert_reading(p.meter, p.date, p.values)?;
    tx.commit()?;
    Ok(stored(id, high))
}

fn change(s: &Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        reading: i64,
        date: Option<Date>,
        values: Option<Values>,
    }
    let p: Params = params(p)?;
    let mut store = s.lock()?;
    let mut tx = s.begin(&mut store)?;
    let meter = tx.meter_of_reading(p.reading)?;
    let circuit = tx.circuit_of_meter(meter)?;
    let mut meters = tx.meters(circuit)?;
    let r = meters
        .iter_mut()
        .flat_map(|m| &mut m.readings)
        .find(|r| r.id == p.reading)
        .ok_or(powercon_store::Error::NotFound("reading", p.reading))?;
    r.date = p.date.unwrap_or(r.date);
    r.values = p.values.unwrap_or(r.values);
    let changed = r.clone();
    let high = unusually_high(&meters, meter, changed.date)?;
    tx.update_reading(&changed)?;
    tx.commit()?;
    Ok(stored(changed.id, high))
}

fn delete(s: &Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        reading: i64,
    }
    let p: Params = params(p)?;
    let mut store = s.lock()?;
    let mut tx = s.begin(&mut store)?;
    tx.meter_of_reading(p.reading)?;
    tx.delete_reading(p.reading)?;
    tx.commit()?;
    Ok(Value::Null)
}
