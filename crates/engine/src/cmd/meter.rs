use powercon_model::{HtRegister, Meter, Removal, Values, check, clean_name, unusually_high};
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};
use time::Date;

use super::{params, stored};
use crate::{CommandSpec, Error, Session};

pub const CREATE: CommandSpec = CommandSpec {
    id: "meter.create",
    label: "Add a meter to a circuit, the active one or an earlier one",
    params: "circuit: id; number: text; installed: date; start: values; removed?: {date, values}; ht?: \"1.8.1\" (default) or \"1.8.2\" \
             — dates are \"YYYY-MM-DD\"; values are whole watt-hours and set the kind of the meter: \
             {\"1.8.0\": Wh} or {\"1.8.1\": Wh, \"1.8.2\": Wh}",
    run: create,
};
pub const CHANGE: CommandSpec = CommandSpec {
    id: "meter.change",
    label: "Correct the data of a meter",
    params: "meter: id; number?: text; installed?: date; start?: values; ht?: register; \
             removed?: {date, values} or null — null puts it back in use",
    run: change,
};
pub const REPLACE: CommandSpec = CommandSpec {
    id: "meter.replace",
    label: "Replace the active meter of a circuit",
    params: "circuit: id; date: date; end: values of the old meter; number: text; start: values of the new meter; \
             ht?: register",
    run: replace,
};
pub const DELETE: CommandSpec = CommandSpec {
    id: "meter.delete",
    label: "Delete a meter with its readings",
    params: "meter: id; confirm?: true — needed when it has readings",
    run: delete,
};

fn create(s: &mut Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        circuit: i64,
        number: String,
        installed: Date,
        start: Values,
        removed: Option<Removal>,
        #[serde(default)]
        ht: HtRegister,
    }
    let p: Params = params(p)?;
    let mut tx = s.store()?.begin()?;
    tx.circuit_name(p.circuit)?;
    let mut meters = tx.meters(p.circuit)?;
    let new = Meter { removed: p.removed, ..new_meter(&p.number, p.ht, p.installed, p.start)? };
    meters.push(new.clone());
    check(&meters)?;
    let id = tx.insert_meter(p.circuit, &new)?;
    tx.commit()?;
    Ok(json!({ "id": id }))
}

fn new_meter(number: &str, ht: HtRegister, installed: Date, start: Values) -> Result<Meter, Error> {
    let number = clean_name(number)?.to_string();
    Ok(Meter { id: 0, number, ht, installed, start, removed: None, readings: Vec::new() })
}

/// Tells `null` from a missing field.
fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<Removal>>, D::Error> {
    Option::deserialize(d).map(Some)
}

fn change(s: &mut Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        meter: i64,
        number: Option<String>,
        installed: Option<Date>,
        start: Option<Values>,
        ht: Option<HtRegister>,
        #[serde(default, deserialize_with = "present")]
        removed: Option<Option<Removal>>,
    }
    let p: Params = params(p)?;
    let mut tx = s.store()?.begin()?;
    let circuit = tx.circuit_of_meter(p.meter)?;
    let mut meters = tx.meters(circuit)?;
    let m = meters.iter_mut().find(|m| m.id == p.meter).ok_or(powercon_store::Error::NotFound("meter", p.meter))?;
    if let Some(number) = p.number {
        m.number = clean_name(&number)?.to_string();
    }
    m.installed = p.installed.unwrap_or(m.installed);
    m.start = p.start.unwrap_or(m.start);
    m.ht = p.ht.unwrap_or(m.ht);
    m.removed = p.removed.unwrap_or(m.removed);
    let changed = m.clone();
    check(&meters)?;
    tx.update_meter(&changed)?;
    tx.commit()?;
    Ok(Value::Null)
}

fn replace(s: &mut Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        circuit: i64,
        date: Date,
        end: Values,
        number: String,
        start: Values,
        #[serde(default)]
        ht: HtRegister,
    }
    let p: Params = params(p)?;
    let mut tx = s.store()?.begin()?;
    let name = tx.circuit_name(p.circuit)?;
    let mut meters = tx.meters(p.circuit)?;
    let old = meters.iter_mut().find(|m| m.removed.is_none()).ok_or(Error::NoActiveMeter(name))?;
    old.removed = Some(Removal { date: p.date, values: p.end });
    let old = old.clone();
    let new = new_meter(&p.number, p.ht, p.date, p.start)?;
    meters.push(new.clone());
    let high = unusually_high(&meters, old.id, p.date)?;
    tx.update_meter(&old)?;
    let id = tx.insert_meter(p.circuit, &new)?;
    tx.commit()?;
    Ok(stored(id, high))
}

fn delete(s: &mut Session, p: &Value) -> Result<Value, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        meter: i64,
        #[serde(default)]
        confirm: bool,
    }
    let p: Params = params(p)?;
    let mut tx = s.store()?.begin()?;
    let circuit = tx.circuit_of_meter(p.meter)?;
    if let Some(m) = tx.meters(circuit)?.into_iter().find(|m| m.id == p.meter)
        && !p.confirm
        && !m.readings.is_empty()
    {
        return Err(Error::Confirm { name: m.number, meters: 1, readings: m.readings.len() });
    }
    tx.delete_meter(p.meter)?;
    tx.commit()?;
    Ok(Value::Null)
}
