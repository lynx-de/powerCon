//! Meters with their readings, and the one check every change has to pass.

use serde::{Deserialize, Serialize};
use time::Date;

use crate::Error;

/// Highest accepted counter value. With `MAX_METERS` it keeps every sum of a circuit inside `i64`.
pub const MAX_WH: i64 = 1_000_000_000_000;

pub const MAX_CIRCUITS: usize = 1000;
/// Per circuit.
pub const MAX_METERS: usize = 1000;
/// Per circuit: one a day for more than 270 years.
pub const MAX_READINGS: usize = 100_000;

/// Counter values in watt-hours, by the register printed on the meter. They also tell the kind of the meter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    untagged,
    deny_unknown_fields,
    expecting = "values must be {\"1.8.0\": Wh} or {\"1.8.1\": Wh, \"1.8.2\": Wh} in whole watt-hours"
)]
pub enum Values {
    Normal {
        #[serde(rename = "1.8.0")]
        total: i64,
    },
    HtNt {
        #[serde(rename = "1.8.1")]
        first: i64,
        #[serde(rename = "1.8.2")]
        second: i64,
    },
}

impl Values {
    fn registers(self) -> Vec<(&'static str, i64)> {
        match self {
            Values::Normal { total } => vec![("1.8.0", total)],
            Values::HtNt { first, second } => vec![("1.8.1", first), ("1.8.2", second)],
        }
    }
}

/// Which register of an HT/NT meter counts HT; depends on the grid operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum HtRegister {
    #[default]
    #[serde(rename = "1.8.1")]
    First,
    #[serde(rename = "1.8.2")]
    Second,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reading {
    pub id: i64,
    pub date: Date,
    pub values: Values,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Removal {
    pub date: Date,
    pub values: Values,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Meter {
    pub id: i64,
    pub number: String,
    /// Means nothing for a normal meter.
    pub ht: HtRegister,
    pub installed: Date,
    pub start: Values,
    pub removed: Option<Removal>,
    pub readings: Vec<Reading>,
}

impl Meter {
    /// Start, readings by date, end.
    pub(crate) fn points(&self) -> Vec<(Date, Values)> {
        let mut readings: Vec<_> = self.readings.iter().map(|r| (r.date, r.values)).collect();
        readings.sort_by_key(|(date, _)| *date);
        std::iter::once((self.installed, self.start))
            .chain(readings)
            .chain(self.removed.map(|r| (r.date, r.values)))
            .collect()
    }

    fn check(&self) -> Result<(), Error> {
        clean_number(&self.number)?;
        let points = self.points();
        for (date, values) in &points {
            if !(1900..=2199).contains(&date.year()) {
                return Err(Error::DateRange(*date));
            }
            if let Some((_, wh)) = values.registers().into_iter().find(|(_, wh)| !(0..=MAX_WH).contains(wh)) {
                return Err(Error::ValueRange(wh));
            }
            if std::mem::discriminant(values) != std::mem::discriminant(&self.start) {
                return Err(Error::Kind(*date, self.number.clone()));
            }
            if *date < self.installed || self.removed.is_some_and(|r| *date > r.date) {
                return Err(Error::OutsideMeter { date: *date, number: self.number.clone() });
            }
        }
        let mut days: Vec<_> = self.readings.iter().map(|r| r.date).collect();
        days.sort_unstable();
        if let Some(w) = days.windows(2).find(|w| w.first() == w.last()) {
            return Err(Error::SameDay(w.first().copied().unwrap_or(self.installed), self.number.clone()));
        }
        for ((previous_date, before), (date, after)) in points.iter().zip(points.iter().skip(1)) {
            for ((register, previous), (_, value)) in before.registers().into_iter().zip(after.registers()) {
                if value < previous {
                    return Err(Error::Below { register, date: *date, value, previous_date: *previous_date, previous });
                }
            }
        }
        Ok(())
    }
}

/// Checks all meters of a circuit: run it on the state after a change, before that state is stored.
pub fn check(meters: &[Meter]) -> Result<(), Error> {
    if meters.len() > MAX_METERS || meters.iter().map(|m| m.readings.len()).sum::<usize>() > MAX_READINGS {
        return Err(Error::Count);
    }
    for m in meters {
        m.check()?;
    }
    let mut by_time: Vec<_> = meters.iter().collect();
    by_time.sort_by_key(|m| (m.installed, m.removed.map_or(Date::MAX, |r| r.date), m.id));
    for (a, b) in by_time.iter().zip(by_time.iter().skip(1)) {
        if a.removed.is_none_or(|r| r.date > b.installed) {
            return Err(Error::Overlap(a.number.clone(), b.number.clone()));
        }
    }
    Ok(())
}

/// The name of a circuit without surrounding spaces.
pub fn clean_name(name: &str) -> Result<&str, Error> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
        return Err(Error::Name);
    }
    Ok(name)
}

/// The number of a meter without surrounding spaces.
pub fn clean_number(number: &str) -> Result<&str, Error> {
    clean_name(number).map_err(|_| Error::Number)
}

#[cfg(test)]
pub(crate) mod tests {
    use time::macros::date;

    use super::*;

    pub fn one(total: i64) -> Values {
        Values::Normal { total }
    }

    pub fn two(first: i64, second: i64) -> Values {
        Values::HtNt { first, second }
    }

    pub fn meter(id: i64, installed: Date, start: Values, readings: &[(Date, Values)]) -> Meter {
        let readings = readings.iter().map(|&(date, values)| Reading { id: 0, date, values }).collect();
        Meter { id, number: format!("M{id}"), ht: HtRegister::First, installed, start, removed: None, readings }
    }

    #[test]
    fn values_as_json() {
        let parse = serde_json::from_str::<Values>;
        assert_eq!(parse(r#"{"1.8.0": 5}"#).unwrap(), one(5));
        assert_eq!(parse(r#"{"1.8.2": 6, "1.8.1": 5}"#).unwrap(), two(5, 6));
        assert_eq!(serde_json::to_string(&two(5, 6)).unwrap(), r#"{"1.8.1":5,"1.8.2":6}"#);
        for bad in ["{}", r#"{"1.8.1": 5}"#, r#"{"1.8.0": 5, "1.8.1": 5}"#, r#"{"1.8.0": 1.5}"#, "7"] {
            assert!(parse(bad).unwrap_err().to_string().contains("whole watt-hours"), "{bad}");
        }
    }

    #[test]
    fn refuses_wrong_readings() {
        let start = date!(2026 - 01 - 01);
        let day = date!(2026 - 02 - 01);
        let with = |readings: &[(Date, Values)]| check(&[meter(1, start, one(100), readings)]);
        assert_eq!(with(&[(day, one(100)), (start, one(100))]), Ok(()));
        assert!(matches!(with(&[(day, one(99))]), Err(Error::Below { value: 99, previous: 100, .. })));
        // A correction is held against the reading after it, too.
        assert!(matches!(
            with(&[(day, one(300)), (date!(2026 - 03 - 01), one(200))]),
            Err(Error::Below { value: 200, previous: 300, .. })
        ));
        assert!(matches!(with(&[(day, one(200)), (day, one(200))]), Err(Error::SameDay(..))));
        assert!(matches!(with(&[(day, two(200, 200))]), Err(Error::Kind(..))));
        assert!(matches!(with(&[(date!(2025 - 12 - 31), one(200))]), Err(Error::OutsideMeter { .. })));
        assert!(matches!(with(&[(date!(2200 - 01 - 01), one(200))]), Err(Error::DateRange(_))));
        assert!(matches!(with(&[(day, one(MAX_WH + 1))]), Err(Error::ValueRange(_))));
        assert!(matches!(check(&[meter(1, start, one(-1), &[])]), Err(Error::ValueRange(-1))));
        // Each register counts on its own.
        assert!(matches!(
            check(&[meter(1, start, two(10, 10), &[(day, two(50, 9))])]),
            Err(Error::Below { register: "1.8.2", .. })
        ));
    }

    #[test]
    fn one_active_meter_at_a_time() {
        let mut old = meter(1, date!(2026 - 01 - 01), one(0), &[]);
        let new = meter(2, date!(2026 - 02 - 01), one(0), &[]);
        assert!(matches!(check(&[old.clone(), new.clone()]), Err(Error::Overlap(..))));
        old.removed = Some(Removal { date: date!(2026 - 02 - 01), values: one(5) });
        assert_eq!(check(&[new.clone(), old.clone()]), Ok(()));
        // Replaced twice on one day; the order of the ids does not matter.
        let mut broken = meter(3, date!(2026 - 02 - 01), one(0), &[]);
        broken.removed = Some(Removal { date: date!(2026 - 02 - 01), values: one(0) });
        assert_eq!(check(&[new.clone(), broken, old.clone()]), Ok(()));
        old.removed = Some(Removal { date: date!(2026 - 02 - 02), values: one(5) });
        assert!(matches!(check(&[old, new]), Err(Error::Overlap(..))));
    }

    #[test]
    fn names() {
        assert_eq!(clean_name("  Haushalt "), Ok("Haushalt"));
        for bad in ["", "  ", "a\nb", &"x".repeat(101)] {
            assert_eq!(clean_name(bad), Err(Error::Name));
            assert_eq!(clean_number(bad), Err(Error::Number));
        }
    }

    #[test]
    fn the_amount_of_data_is_capped() {
        let start = date!(2026 - 01 - 01);
        assert_eq!(check(&vec![meter(1, start, one(0), &[]); MAX_METERS + 1]), Err(Error::Count));
        assert_eq!(check(&[meter(1, start, one(0), &vec![(start, one(0)); MAX_READINGS + 1])]), Err(Error::Count));
    }
}
