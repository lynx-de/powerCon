use powercon_model::{Reading, Values, unusually_high};
use serde::Deserialize;
use serde_json::Value;
use time::Date;

use super::{params, stored};
use crate::{CommandSpec, Error, Session};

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

fn create(s: &mut Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        meter: i64,
        date: Date,
        values: Values,
    }
    let p: Params = params(p)?;
    let mut tx = s.store()?.begin()?;
    let circuit = tx.circuit_of_meter(p.meter)?;
    let mut meters = tx.meters(circuit)?;
    for m in meters.iter_mut().filter(|m| m.id == p.meter) {
        m.readings.push(Reading { id: 0, date: p.date, values: p.values });
    }
    let high = unusually_high(&meters, p.meter, p.date)?;
    let id = tx.insert_reading(p.meter, p.date, p.values)?;
    tx.commit()?;
    Ok(stored(id, high))
}

fn change(s: &mut Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        reading: i64,
        date: Option<Date>,
        values: Option<Values>,
    }
    let p: Params = params(p)?;
    let mut tx = s.store()?.begin()?;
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

fn delete(s: &mut Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        reading: i64,
    }
    let p: Params = params(p)?;
    let mut tx = s.store()?.begin()?;
    tx.meter_of_reading(p.reading)?;
    tx.delete_reading(p.reading)?;
    tx.commit()?;
    Ok(Value::Null)
}
