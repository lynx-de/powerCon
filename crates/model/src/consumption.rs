//! Consumption between readings, and per reading year (D7).

use std::collections::BTreeMap;

use serde::Serialize;
use time::{Date, Month};

use crate::price::Bill;
use crate::{Cost, Error, HtRegister, Meter, Price, Values, check, check_prices};

/// Watt-hours by tariff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Split {
    pub normal: i64,
    pub ht: i64,
    pub nt: i64,
}

impl Split {
    fn total(self) -> i64 {
        self.normal + self.ht + self.nt
    }
}

fn nt_share(used: Split) -> Option<i64> {
    let both = used.ht.saturating_add(used.nt);
    (both > 0).then(|| rounded(i128::from(used.nt) * 1000, both))
}

/// From one annual reading to the next; all values are measured watt-hours.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReadingYear {
    /// Earlier than `year` when annual readings are missing in between.
    pub first_year: i32,
    /// The year it closes and is named after.
    pub year: i32,
    pub from: Date,
    pub to: Date,
    /// Days with a meter in use; fewer than the whole period when there was none for a while.
    pub days: i64,
    #[serde(flatten)]
    pub used: Split,
    pub total: i64,
    pub per_day: i64,
    /// None for an incomplete year (D10); such a year is no base for a comparison either.
    pub per_365_days: Option<i64>,
    /// NT in thousandths of HT and NT together; none without HT/NT consumption.
    pub nt_share: Option<i64>,
    /// None when no day has a price.
    pub cost: Option<Cost>,
    pub cost_per_day: Option<i64>,
    /// Some days or consumption have no price; `cost` covers the rest.
    pub price_missing: bool,
    /// Consumption was spread over a change of price.
    pub calculated: bool,
    /// Consumption per day against the year before, in thousandths; only between two complete years.
    pub change: Option<i64>,
    /// The same for the cost per day; only when both years are fully priced.
    pub cost_change: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReadingYears {
    pub years: Vec<ReadingYear>,
    /// Since when an annual reading is still to come; none when no meter was in use after the last one.
    pub open_since: Option<Date>,
}

/// Consumption between two neighbouring readings of one meter.
struct Interval {
    meter: i64,
    from: Date,
    to: Date,
    used: Split,
}

impl Interval {
    /// At least one: two readings on the same day count for that day.
    fn days(&self) -> i64 {
        (self.to - self.from).whole_days().max(1)
    }
}

/// All intervals of a circuit. Checks the meters first, so differences are never negative and dates and
/// values are small enough for the calculations below.
fn intervals(meters: &[Meter]) -> Result<Vec<Interval>, Error> {
    check(meters)?;
    let mut out = Vec::new();
    for m in meters {
        let points = m.points();
        for (&(from, a), &(to, b)) in points.iter().zip(points.iter().skip(1)) {
            let used = match (a, b) {
                (Values::Normal { total: a }, Values::Normal { total: b }) => {
                    Split { normal: b - a, ..Split::default() }
                }
                (Values::HtNt { first: a1, second: a2 }, Values::HtNt { first: b1, second: b2 }) => match m.ht {
                    HtRegister::First => Split { normal: 0, ht: b1 - a1, nt: b2 - a2 },
                    HtRegister::Second => Split { normal: 0, ht: b2 - a2, nt: b1 - a1 },
                },
                _ => return Err(Error::Kind(to, m.number.clone())),
            };
            out.push(Interval { meter: m.id, from, to, used });
        }
    }
    Ok(out)
}

/// The year a reading on this day can be the annual reading of, and its distance from 31 December.
fn annual(date: Date) -> Option<(i32, u8)> {
    match date.month() {
        Month::December => Some((date.year(), 31 - date.day())),
        Month::January => Some((date.year() - 1, date.day())),
        _ => None,
    }
}

/// The annual reading of each year: the one closest to 31 December, the earlier one of two equally close.
fn annual_readings(meters: &[Meter]) -> BTreeMap<i32, Date> {
    let mut dates: Vec<Date> = meters.iter().flat_map(Meter::points).map(|(date, _)| date).collect();
    dates.sort_unstable();
    let mut best: BTreeMap<i32, (u8, Date)> = BTreeMap::new();
    for date in dates {
        if let Some((year, distance)) = annual(date) {
            let b = best.entry(year).or_insert((distance, date));
            if distance < b.0 {
                *b = (distance, date);
            }
        }
    }
    best.into_iter().map(|(year, (_, date))| (year, date)).collect()
}

/// How far `now / now_days` lies from `before / before_days`, in thousandths; none when there was nothing before.
fn change(now: i64, now_days: i64, before: i64, before_days: i64) -> Option<i64> {
    let base = before.saturating_mul(now_days);
    (base > 0).then(|| rounded(i128::from(now) * i128::from(before_days) * 1000, base) - 1000)
}

/// `a / b` rounded to the nearest whole number, for `a >= 0` and `b > 0`.
pub(crate) fn rounded(a: i128, b: i64) -> i64 {
    let b = i128::from(b);
    i64::try_from((2 * a + b) / (2 * b)).unwrap_or(i64::MAX)
}

/// The shortest time between two annual readings, 31 January to 1 December. A shorter year is incomplete (D10).
const FULL_YEAR_DAYS: i64 = 304;

/// Consumption and cost of a circuit per reading year, oldest first.
pub fn reading_years(meters: &[Meter], prices: &[Price]) -> Result<ReadingYears, Error> {
    check_prices(prices)?;
    let intervals = intervals(meters)?;
    let Some(start) = meters.iter().map(|m| m.installed).min() else {
        return Ok(ReadingYears { years: Vec::new(), open_since: None });
    };
    let mut years: Vec<ReadingYear> = Vec::new();
    let mut from = start;
    let mut first_year = start.year();
    for (year, to) in annual_readings(meters) {
        // The first start reading opens a year, but closes none.
        if to > start {
            let mut used = Split::default();
            let mut days = 0;
            let mut bill = Bill::default();
            bill.base(prices, from, to);
            // A meter has a reading on each annual date, so no interval reaches across one.
            for i in intervals.iter().filter(|i| i.to <= to && (i.to > from || from == start)) {
                used.normal += i.used.normal;
                used.ht += i.used.ht;
                used.nt += i.used.nt;
                days += (i.to - i.from).whole_days();
                bill.energy(prices, i.from, i.to, i.used);
            }
            let total = used.total();
            let is_complete = days >= FULL_YEAR_DAYS && days == (to - from).whole_days();
            let cost = bill.cost();
            let length = (to - from).whole_days();
            let cost_per_day = cost.map(|c| rounded(c.total.into(), length));
            let before = years.last().filter(|p| p.per_365_days.is_some() && is_complete);
            let change_used = before.and_then(|p| change(total, days, p.total, p.days));
            let cost_change = before
                .filter(|p| !p.price_missing && !bill.missing)
                .and_then(|p| change(cost?.total, length, p.cost?.total, (p.to - p.from).whole_days()));
            years.push(ReadingYear {
                first_year,
                year,
                from,
                to,
                days,
                used,
                total,
                // No day at all: the old meter was removed on one annual date, the new one installed on the next.
                per_day: rounded(total.into(), days.max(1)),
                per_365_days: is_complete.then(|| rounded(i128::from(total) * 365, days)),
                nt_share: nt_share(used),
                cost,
                cost_per_day,
                price_missing: bill.missing,
                calculated: bill.calculated,
                change: change_used,
                cost_change,
            });
            from = to;
        }
        first_year = year + 1;
    }
    let is_open = meters.iter().any(|m| m.removed.is_none_or(|r| r.date > from));
    Ok(ReadingYears { years, open_since: is_open.then_some(from) })
}

/// One circuit's part of a year of all circuits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    pub circuit: i64,
    pub name: String,
    pub total: i64,
    /// In thousandths of the year's total.
    pub share: Option<i64>,
    pub cost: Option<i64>,
    pub price_missing: bool,
}

/// The reading years of the same name of all circuits, added up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TotalYear {
    pub first_year: i32,
    pub year: i32,
    #[serde(flatten)]
    pub used: Split,
    pub total: i64,
    pub per_day: i64,
    pub nt_share: Option<i64>,
    pub cost: Option<Cost>,
    pub cost_per_day: Option<i64>,
    pub price_missing: bool,
    pub calculated: bool,
    /// One of the circuits has an incomplete year.
    pub incomplete: bool,
    /// Against the year before, only when both hold the same circuits, all complete (D16).
    pub change: Option<i64>,
    pub cost_change: Option<i64>,
    pub circuits: Vec<Part>,
}

/// Adds up the reading years of all circuits, given as (id, name, years), oldest first.
pub fn total_years(circuits: &[(i64, String, Vec<ReadingYear>)]) -> Vec<TotalYear> {
    let mut names: BTreeMap<(i32, i32), Vec<(i64, &str, &ReadingYear)>> = BTreeMap::new();
    for (id, name, years) in circuits {
        for y in years {
            names.entry((y.year, y.first_year)).or_default().push((*id, name, y));
        }
    }
    let mut out: Vec<TotalYear> = Vec::new();
    for ((year, first_year), members) in names {
        let mut used = Split::default();
        let (mut total, mut per_day, mut cost_per_day) = (0i64, 0i64, 0i64);
        let mut cost: Option<Cost> = None;
        let (mut price_missing, mut calculated, mut incomplete) = (false, false, false);
        for (_, _, y) in &members {
            used.normal = used.normal.saturating_add(y.used.normal);
            used.ht = used.ht.saturating_add(y.used.ht);
            used.nt = used.nt.saturating_add(y.used.nt);
            total = total.saturating_add(y.total);
            per_day = per_day.saturating_add(y.per_day);
            cost_per_day = cost_per_day.saturating_add(y.cost_per_day.unwrap_or(0));
            if let Some(c) = y.cost {
                cost.get_or_insert_default().add(c);
            }
            price_missing |= y.price_missing;
            calculated |= y.calculated;
            incomplete |= y.per_365_days.is_none();
        }
        let ids: Vec<_> = members.iter().map(|m| m.0).collect();
        // The year before may not be the entry before: a merged period of other circuits can sit between.
        let comparable = out.iter().rev().find(|b| {
            b.year.checked_add(1) == Some(first_year)
                && !incomplete
                && !b.incomplete
                && b.circuits.iter().map(|p| p.circuit).eq(ids.iter().copied())
        });
        let change_used = comparable.and_then(|b| change(per_day, 1, b.per_day, 1));
        let cost_change = comparable
            .filter(|b| !price_missing && !b.price_missing)
            .and_then(|b| change(cost_per_day, 1, b.cost_per_day?, 1));
        out.push(TotalYear {
            first_year,
            year,
            used,
            total,
            per_day,
            nt_share: nt_share(used),
            cost,
            cost_per_day: cost.map(|_| cost_per_day),
            price_missing,
            calculated,
            incomplete,
            change: change_used,
            cost_change,
            circuits: members
                .iter()
                .map(|&(circuit, name, y)| Part {
                    circuit,
                    name: name.to_string(),
                    total: y.total,
                    share: (total > 0).then(|| rounded(i128::from(y.total) * 1000, total)),
                    cost: y.cost.map(|c| c.total),
                    price_missing: y.price_missing,
                })
                .collect(),
        });
    }
    out
}

/// Consumption up to one reading, since the one before it on the same meter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Since {
    pub from: Date,
    pub days: i64,
    pub total: i64,
    pub per_day: i64,
}

/// The consumption up to the reading of `meter` on `date`; none without such a reading.
pub fn since_last(meters: &[Meter], meter: i64, date: Date) -> Result<Option<Since>, Error> {
    Ok(intervals(meters)?.iter().find(|i| i.meter == meter && i.to == date).map(|i| {
        let (days, total) = (i.days(), i.used.total());
        Since { from: i.from, days, total, per_day: rounded(total.into(), days) }
    }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    Start,
    Reading,
    End,
}

/// One line in the history of a circuit: the start or end of a meter, or a reading.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub kind: EntryKind,
    pub meter: i64,
    /// Only for a reading.
    pub reading: Option<i64>,
    pub date: Date,
    pub values: Values,
    /// Watt-hours since the entry before it on the same meter; none for a start.
    pub used: Option<i64>,
}

/// Every start, reading and end of a circuit, meter by meter in the given order, each by date.
pub fn entries(meters: &[Meter]) -> Result<Vec<Entry>, Error> {
    let intervals = intervals(meters)?;
    let mut out = Vec::new();
    for m in meters {
        let mut readings: Vec<_> = m.readings.iter().collect();
        readings.sort_by_key(|r| r.date);
        // As in `Meter::points`: start, readings by date, end; one interval up to each but the first.
        let mut used = intervals.iter().filter(|i| i.meter == m.id).map(|i| i.used.total());
        let mut add = |kind, reading, date, values, used| {
            out.push(Entry { kind, meter: m.id, reading, date, values, used });
        };
        add(EntryKind::Start, None, m.installed, m.start, None);
        for r in readings {
            add(EntryKind::Reading, Some(r.id), r.date, r.values, used.next());
        }
        if let Some(r) = m.removed {
            add(EntryKind::End, None, r.date, r.values, used.next());
        }
    }
    Ok(out)
}

/// Consumption per day far above what the circuit used before, in watt-hours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct High {
    pub per_day: i64,
    pub usual_per_day: i64,
}

/// Whether the consumption up to the point of `meter` on `date`, else the one from there to the next, is more than
/// three times the daily average before it (D8): a value too low shows only in what follows.
/// Says nothing with less than 30 days to compare with.
pub fn unusually_high(meters: &[Meter], meter: i64, date: Date) -> Result<Option<High>, Error> {
    let all = intervals(meters)?;
    Ok(all.iter().filter(|i| i.meter == meter && (i.to == date || i.from == date)).find_map(|i| {
        let before = || all.iter().filter(|b| b.to <= i.from);
        // Not `Interval::days`: further readings on a day add no time.
        let before_days: i64 = before().map(|b| (b.to - b.from).whole_days()).sum();
        let before_total: i64 = before().map(|b| b.used.total()).sum();
        let (days, total) = (i.days(), i.used.total());
        let is_high = i128::from(total) * i128::from(before_days) > 3 * i128::from(before_total) * i128::from(days);
        (before_days >= 30 && before_total > 0 && is_high).then(|| High {
            per_day: rounded(total.into(), days),
            usual_per_day: rounded(before_total.into(), before_days),
        })
    }))
}

#[cfg(test)]
mod tests {
    use time::macros::date;

    use super::*;
    use crate::meter::tests::{meter, one, two};
    use crate::{Energy, Removal};

    /// (first year, year, days, total) of each reading year.
    fn brief(meters: &[Meter]) -> Vec<(i32, i32, i64, i64)> {
        reading_years(meters, &[]).unwrap().years.iter().map(|y| (y.first_year, y.year, y.days, y.total)).collect()
    }

    #[test]
    fn a_replacement_with_another_kind_stays_in_its_year() {
        let mut old = meter(1, date!(2024 - 12 - 31), one(1000), &[]);
        old.removed = Some(Removal { date: date!(2025 - 07 - 01), values: one(2800) });
        let mut new = meter(2, date!(2025 - 07 - 01), two(5, 7), &[(date!(2025 - 12 - 31), two(1205, 657))]);
        let got = reading_years(&[new.clone(), old.clone()], &[]).unwrap();
        let year = ReadingYear {
            first_year: 2025,
            year: 2025,
            from: date!(2024 - 12 - 31),
            to: date!(2025 - 12 - 31),
            days: 365,
            used: Split { normal: 1800, ht: 1200, nt: 650 },
            total: 3650,
            per_day: 10,
            per_365_days: Some(3650),
            nt_share: Some(351),
            cost: None,
            cost_per_day: None,
            price_missing: true,
            calculated: false,
            change: None,
            cost_change: None,
        };
        assert_eq!(got, ReadingYears { years: vec![year], open_since: Some(date!(2025 - 12 - 31)) });
        new.ht = HtRegister::Second;
        let got = reading_years(&[old, new], &[]).unwrap();
        assert_eq!(got.years[0].used, Split { normal: 1800, ht: 650, nt: 1200 });
    }

    #[test]
    fn a_replacement_can_be_the_annual_reading() {
        let mut old = meter(1, date!(2025 - 01 - 01), one(0), &[]);
        old.removed = Some(Removal { date: date!(2025 - 12 - 20), values: one(100) });
        let new = meter(2, date!(2025 - 12 - 20), one(0), &[(date!(2026 - 12 - 20), one(70))]);
        assert_eq!(brief(&[old, new]), [(2025, 2025, 353, 100), (2026, 2026, 365, 70)]);
    }

    #[test]
    fn the_reading_closest_to_the_end_of_december_counts() {
        let m = meter(
            1,
            date!(2024 - 05 - 01),
            one(0),
            &[
                (date!(2024 - 12 - 01), one(10)),
                (date!(2025 - 01 - 03), one(20)), // annual reading of 2024
                (date!(2025 - 01 - 31), one(25)),
                (date!(2025 - 08 - 01), one(50)), // interim
                (date!(2025 - 12 - 30), one(90)), // as close as 1 January: the earlier one
                (date!(2026 - 01 - 01), one(95)),
                (date!(2026 - 11 - 30), one(180)), // a day too early
            ],
        );
        assert_eq!(brief(std::slice::from_ref(&m)), [(2024, 2024, 247, 20), (2025, 2025, 361, 70)]);
        assert_eq!(reading_years(&[m], &[]).unwrap().open_since, Some(date!(2025 - 12 - 30)));
    }

    #[test]
    fn years_without_an_annual_reading_become_one_period() {
        let m = meter(
            1,
            date!(2022 - 06 - 01),
            one(0),
            &[(date!(2023 - 12 - 31), one(500)), (date!(2025 - 12 - 31), one(1231))],
        );
        let got = reading_years(&[m], &[]).unwrap().years;
        // 731 days with the leap day of 2024.
        let last = &got[1];
        assert_eq!(
            (last.first_year, last.year, last.days, last.per_day, last.per_365_days),
            (2024, 2025, 731, 1, Some(365))
        );
        assert_eq!((got[0].first_year, got[0].year), (2022, 2023));
    }

    #[test]
    fn an_incomplete_year_is_not_converted_to_365_days() {
        // (days, per day, per 365 days) of each reading year.
        let figures = |meters: &[Meter]| -> Vec<_> {
            reading_years(meters, &[]).unwrap().years.iter().map(|y| (y.days, y.per_day, y.per_365_days)).collect()
        };
        // Data from November on, then a full year.
        let m = meter(
            1,
            date!(2024 - 11 - 01),
            one(0),
            &[(date!(2024 - 12 - 31), one(1200)), (date!(2025 - 12 - 31), one(4850))],
        );
        assert_eq!(figures(&[m]), [(60, 20, None), (365, 10, Some(3650))]);
        // The shortest time between two annual readings is a full year, one day less is not.
        let m = |start: Date| meter(1, start, one(0), &[(date!(2025 - 12 - 01), one(3040))]);
        assert_eq!(figures(&[m(date!(2025 - 01 - 31))]), [(304, 10, Some(3650))]);
        assert_eq!(figures(&[m(date!(2025 - 02 - 01))]), [(303, 10, None)]);
        // No meter in use for a month.
        let mut old = meter(1, date!(2024 - 12 - 31), one(0), &[]);
        old.removed = Some(Removal { date: date!(2025 - 03 - 01), values: one(600) });
        let new = meter(2, date!(2025 - 04 - 01), one(0), &[(date!(2025 - 12 - 31), one(2740))]);
        assert_eq!(figures(&[old.clone(), new]), [(334, 10, None)]);
        // No meter in use for a whole reading year.
        old.removed = Some(Removal { date: date!(2025 - 12 - 31), values: one(3650) });
        let new = meter(2, date!(2026 - 12 - 31), one(0), &[]);
        assert_eq!(figures(&[old, new]), [(365, 10, Some(3650)), (0, 0, None)]);
    }

    #[test]
    fn without_an_annual_reading_nothing_is_closed() {
        assert_eq!(reading_years(&[], &[]).unwrap(), ReadingYears { years: vec![], open_since: None });
        let start = date!(2025 - 12 - 05);
        let mut m = meter(1, start, one(0), &[(date!(2026 - 06 - 01), one(9))]);
        let open = ReadingYears { years: vec![], open_since: Some(start) };
        assert_eq!(reading_years(&[m.clone()], &[]).unwrap(), open);
        m.removed = Some(Removal { date: date!(2026 - 12 - 31), values: one(10) });
        let got = reading_years(&[m], &[]).unwrap();
        assert_eq!((got.years[0].year, got.years[0].total, got.open_since), (2026, 10, None));
    }

    #[test]
    fn two_readings_on_one_day_lose_nothing() {
        let day = date!(2025 - 12 - 31);
        let mut m = meter(1, date!(2024 - 12 - 31), one(0), &[(date!(2024 - 12 - 31), one(2)), (day, one(300))]);
        m.removed = Some(Removal { date: day, values: one(302) });
        assert_eq!(brief(&[m]), [(2025, 2025, 365, 302)]);
    }

    #[test]
    fn the_largest_values_fit() {
        let m = meter(1, date!(1900 - 01 - 01), one(0), &[(date!(2199 - 12 - 31), one(crate::MAX_WH))]);
        assert_eq!(brief(&[m]), [(1900, 2199, 109_572, crate::MAX_WH)]);
    }

    #[test]
    fn every_entry_has_the_consumption_since_the_one_before() {
        let (start, day) = (date!(2026 - 01 - 01), date!(2026 - 01 - 11));
        // Stored out of order.
        let mut old = meter(1, start, two(5, 5), &[(date!(2026 - 02 - 01), two(30, 15)), (day, two(20, 10))]);
        old.removed = Some(Removal { date: date!(2026 - 03 - 01), values: two(31, 15) });
        let new = meter(2, date!(2026 - 03 - 01), one(100), &[]);
        let meters = [old, new];
        let got: Vec<_> = entries(&meters).unwrap().iter().map(|e| (e.kind, e.meter, e.date.day(), e.used)).collect();
        use EntryKind::{End, Reading, Start};
        assert_eq!(
            got,
            [
                (Start, 1, 1, None),
                (Reading, 1, 11, Some(20)),
                (Reading, 1, 1, Some(15)),
                (End, 1, 1, Some(1)),
                (Start, 2, 1, None)
            ]
        );
        let since = Since { from: start, days: 10, total: 20, per_day: 2 };
        assert_eq!(since_last(&meters, 1, day).unwrap(), Some(since));
        assert_eq!(since_last(&meters, 2, day).unwrap(), None);
    }

    #[test]
    fn since_the_one_before_across_two_ht_nt_meters() {
        let (start, change, day) = (date!(2026 - 01 - 01), date!(2026 - 01 - 11), date!(2026 - 01 - 21));
        // Only one register moves on each.
        let mut old = meter(1, start, two(100, 200), &[]);
        old.removed = Some(Removal { date: change, values: two(100, 230) });
        let mut new = meter(2, change, two(7, 3), &[(day, two(47, 3))]);
        new.ht = HtRegister::Second;
        let meters = [old, new];
        let got: Vec<_> = entries(&meters).unwrap().iter().map(|e| (e.kind, e.meter, e.used)).collect();
        use EntryKind::{End, Reading, Start};
        assert_eq!(got, [(Start, 1, None), (End, 1, Some(30)), (Start, 2, None), (Reading, 2, Some(40))]);
        let since = |from, total, per_day| Some(Since { from, days: 10, total, per_day });
        assert_eq!(since_last(&meters, 1, change).unwrap(), since(start, 30, 3));
        assert_eq!(since_last(&meters, 2, day).unwrap(), since(change, 40, 4));
        assert_eq!(since_last(&meters, 2, change).unwrap(), None);
    }

    #[test]
    fn warns_about_high_values() {
        let day = date!(2026 - 03 - 03);
        let high = |second: Date, per_day: i64| {
            // 10 Wh a day before.
            let days = (second - date!(2026 - 01 - 01)).whole_days();
            let value = 10 * days + per_day * (day - second).whole_days();
            let m = meter(1, date!(2026 - 01 - 01), one(0), &[(second, one(10 * days)), (day, one(value))]);
            unusually_high(&[m], 1, day).unwrap()
        };
        assert_eq!(high(date!(2026 - 02 - 01), 30), None);
        assert_eq!(high(date!(2026 - 02 - 01), 31), Some(High { per_day: 31, usual_per_day: 10 }));
        assert_eq!(high(date!(2026 - 01 - 31), 31), Some(High { per_day: 31, usual_per_day: 10 }));
        assert_eq!(high(date!(2026 - 01 - 30), 3000), None, "29 days are too few to compare with");
    }

    #[test]
    fn warns_about_what_follows_a_low_value() {
        let (day, next) = (date!(2026 - 03 - 02), date!(2026 - 03 - 12));
        let high = |value: i64| {
            let readings = [(date!(2026 - 01 - 31), one(300)), (day, one(value)), (next, one(700))];
            unusually_high(&[meter(1, date!(2026 - 01 - 01), one(0), &readings)], 1, day).unwrap()
        };
        assert_eq!(high(600), None);
        // 310 Wh in 60 days, then 390 Wh in 10.
        assert_eq!(high(310), Some(High { per_day: 39, usual_per_day: 5 }));
    }

    #[test]
    fn several_readings_on_a_day_add_no_day_to_the_average() {
        let (start, removed) = (date!(2026 - 01 - 01), date!(2026 - 01 - 30));
        let mut old = meter(1, start, one(0), &[(start, one(0)), (removed, one(290))]);
        old.removed = Some(Removal { date: removed, values: one(290) });
        let new = meter(2, removed, one(0), &[(date!(2026 - 02 - 09), one(1000))]);
        assert_eq!(unusually_high(&[old, new], 2, date!(2026 - 02 - 09)).unwrap(), None, "29 days, not 31");
    }
    fn price(from: Date, normal: i64) -> Price {
        Price { id: 0, from, energy: Energy::Single { normal }, base: 10_000_000 }
    }

    /// The worked example of `docs/concept.md`: 3650 kWh over 365 days, 10 kWh a day. 30 ct for the 182 days
    /// before 1 July 2025, 40 ct for the 183 days from then on, 10 € base price a month.
    /// 1820 kWh × 0.30 € + 1830 kWh × 0.40 € = 1278 €, plus 12 × 10 € = 1398 €.
    #[test]
    fn the_worked_example() {
        let prices = [price(date!(2025 - 07 - 01), 400_000), price(date!(2024 - 12 - 31), 300_000)];
        let end = (date!(2025 - 12 - 31), one(4_650_000));
        let m = meter(1, date!(2024 - 12 - 31), one(1_000_000), &[end]);
        let got = reading_years(std::slice::from_ref(&m), &prices).unwrap().years.remove(0);
        let cost = Cost { normal: 1_278_000_000, base: 120_000_000, total: 1_398_000_000, ..Cost::default() };
        assert_eq!((got.cost, got.calculated, got.price_missing), (Some(cost), true, false));
        assert_eq!(got.cost_per_day, Some(3_830_137));
        // Read on the day of the change: the same money, no longer calculated.
        let read = meter(1, date!(2024 - 12 - 31), one(1_000_000), &[(date!(2025 - 07 - 01), one(2_820_000)), end]);
        let got = reading_years(&[read], &prices).unwrap().years.remove(0);
        assert_eq!((got.cost, got.calculated), (Some(cost), false));
        // Without the first period: 1830 kWh × 0.40 € and the base price from 1 July to 30 December.
        let got = reading_years(&[m], &prices[..1]).unwrap().years.remove(0);
        assert_eq!((got.cost.unwrap().total, got.price_missing), (791_677_419, true));
    }

    #[test]
    fn years_compare_only_between_complete_ones() {
        let m = meter(
            1,
            date!(2024 - 11 - 01),
            one(0),
            &[
                (date!(2024 - 12 - 31), one(600)),
                (date!(2025 - 12 - 31), one(4250)),
                (date!(2026 - 12 - 31), one(8265)),
            ],
        );
        let prices = [price(date!(2024 - 01 - 01), 300_000)];
        let years = reading_years(&[m], &prices).unwrap().years;
        let got: Vec<_> = years.iter().map(|y| (y.change, y.cost_change.is_some())).collect();
        // 11 Wh a day after 10: ten percent more.
        assert_eq!(got, [(None, false), (None, false), (Some(100), true)]);
    }

    #[test]
    fn all_circuits_add_up_by_name() {
        let prices = [price(date!(2024 - 01 - 01), 300_000)];
        let years = |a: i64, b: i64, prices: &[Price]| {
            let m = meter(
                1,
                date!(2024 - 12 - 31),
                one(0),
                &[(date!(2025 - 12 - 31), one(a)), (date!(2026 - 12 - 31), one(a + b))],
            );
            reading_years(&[m], prices).unwrap().years
        };
        let circuits = [(1, "a".to_string(), years(3650, 3650, &prices)), (2, "b".to_string(), years(1095, 2190, &[]))];
        let got = total_years(&circuits);
        assert_eq!(got.len(), 2);
        assert_eq!((got[0].total, got[0].price_missing, got[0].change), (4745, true, None));
        assert_eq!(got[0].cost.map(|c| c.base), Some(120_000_000), "of the priced circuit");
        // 16 Wh a day after 13.
        assert_eq!((got[1].total, got[1].change, got[1].cost_change), (5840, Some(231), None));
        assert_eq!(got[1].circuits.iter().map(|p| p.share).collect::<Vec<_>>(), [Some(625), Some(375)]);
        // Another set of circuits is no base for a comparison.
        let alone = [
            (1, "a".to_string(), years(3650, 3650, &prices)),
            (2, "b".to_string(), years(1095, 2190, &[])[1..].to_vec()),
        ];
        assert_eq!(total_years(&alone)[1].change, None);
        // A merged period of another circuit sorts between a year and the year before it.
        let mut merged = years(365, 1095, &[])[1..].to_vec();
        merged[0].first_year = 2025;
        let got = total_years(&[(1, "a".to_string(), years(3650, 3650, &[])), (2, "b".to_string(), merged)]);
        assert_eq!((got[1].first_year, got[1].year), (2025, 2026));
        assert_eq!(got[2].change, Some(0));
    }
}
