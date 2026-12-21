//! Price periods of a circuit and what consumption costs under them.
//! Money is whole millionths of a euro (µ€), a price per kWh or per month likewise.

use serde::{Deserialize, Serialize};
use time::{Date, Duration};

use crate::{Error, Split};

/// 100 € per kWh.
pub const MAX_PRICE: i64 = 100_000_000;
/// A million euro per month.
pub const MAX_BASE: i64 = 1_000_000_000_000;

/// Energy price in µ€ per kWh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    untagged,
    deny_unknown_fields,
    expecting = "energy must be {\"normal\": µ€} or {\"ht\": µ€, \"nt\": µ€} in whole millionths of a euro per kWh"
)]
pub enum Energy {
    /// One price for everything, also for the HT and NT of a two-register meter (D13).
    Single { normal: i64 },
    /// Prices HT and NT only (D13).
    HtNt { ht: i64, nt: i64 },
}

impl Energy {
    fn amounts(self) -> [i64; 2] {
        match self {
            Energy::Single { normal } => [normal, normal],
            Energy::HtNt { ht, nt } => [ht, nt],
        }
    }

    /// Price of normal, HT and NT consumption.
    fn by_tariff(self) -> [Option<i64>; 3] {
        match self {
            Energy::Single { normal } => [Some(normal); 3],
            Energy::HtNt { ht, nt } => [None, Some(ht), Some(nt)],
        }
    }
}

/// Valid from `from` until the next period of the circuit starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Price {
    pub id: i64,
    pub from: Date,
    pub energy: Energy,
    /// µ€ per calendar month.
    pub base: i64,
}

/// Every day and month of a calculation looks through the periods, so their number is capped.
pub const MAX_PRICES: usize = 1000;

/// Checks all price periods of a circuit: run it on the state after a change.
pub fn check_prices(prices: &[Price]) -> Result<(), Error> {
    if prices.len() > MAX_PRICES {
        return Err(Error::PriceCount);
    }
    for p in prices {
        if !(1900..=2199).contains(&p.from.year()) {
            return Err(Error::DateRange(p.from));
        }
        if let Some(bad) = p.energy.amounts().into_iter().find(|a| !(0..=MAX_PRICE).contains(a)) {
            return Err(Error::PriceRange(bad));
        }
        if !(0..=MAX_BASE).contains(&p.base) {
            return Err(Error::PriceRange(p.base));
        }
    }
    let mut days: Vec<_> = prices.iter().map(|p| p.from).collect();
    days.sort_unstable();
    match days.windows(2).find(|w| w.first() == w.last()).and_then(<[Date]>::first) {
        Some(day) => Err(Error::PriceDay(*day)),
        None => Ok(()),
    }
}

/// The period valid on `day`, and the day the next one starts.
fn valid(prices: &[Price], day: Date) -> (Option<&Price>, Option<Date>) {
    let now = prices.iter().filter(|p| p.from <= day).max_by_key(|p| p.from);
    let next = prices.iter().map(|p| p.from).filter(|from| *from > day).min();
    (now, next)
}

/// Cost in µ€.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Cost {
    pub normal: i64,
    pub ht: i64,
    pub nt: i64,
    pub base: i64,
    pub total: i64,
}

impl Cost {
    pub(crate) fn add(&mut self, o: Cost) {
        self.normal = self.normal.saturating_add(o.normal);
        self.ht = self.ht.saturating_add(o.ht);
        self.nt = self.nt.saturating_add(o.nt);
        self.base = self.base.saturating_add(o.base);
        self.total = self.total.saturating_add(o.total);
    }
}

/// What is collected for one reading year.
#[derive(Default)]
pub(crate) struct Bill {
    cost: Cost,
    has_price: bool,
    pub missing: bool,
    /// Consumption was spread over days with different prices.
    pub calculated: bool,
}

impl Bill {
    /// None when no day has a price; then there is nothing to show, not even 0.
    pub fn cost(&self) -> Option<Cost> {
        self.has_price.then_some(self.cost)
    }

    /// Adds the energy cost of `used`, spread evenly over the days of `[from, to)`.
    pub fn energy(&mut self, prices: &[Price], from: Date, to: Date, used: Split) {
        let days = (to - from).whole_days().max(1);
        let amounts = [used.normal, used.ht, used.nt];
        let mut seen: [Option<Option<i64>>; 3] = [None; 3];
        let (mut day, mut done) = (from, 0);
        while done < days {
            let (now, next) = valid(prices, day);
            let until = next.map_or(days, |n| (n - from).whole_days().min(days));
            let by_tariff = now.map_or([None; 3], |p| p.energy.by_tariff());
            let mut part = [0; 3];
            for (((part, amount), price), seen) in part.iter_mut().zip(amounts).zip(by_tariff).zip(&mut seen) {
                if amount == 0 {
                    continue;
                }
                self.calculated |= seen.replace(price).is_some_and(|before| before != price);
                // Running bounds, so the parts add up to the whole amount.
                let upto = |d: i64| i128::from(amount) * i128::from(d) / i128::from(days);
                match price {
                    Some(price) => {
                        self.has_price = true;
                        *part = crate::consumption::rounded((upto(until) - upto(done)) * i128::from(price), 1000);
                    }
                    None => self.missing = true,
                }
            }
            let [normal, ht, nt] = part;
            self.cost.add(Cost { normal, ht, nt, base: 0, total: normal + ht + nt });
            day = from + Duration::days(until);
            done = until;
        }
    }

    /// Adds the base price of `[from, to)`: per calendar month, by days where it changes within one.
    pub fn base(&mut self, prices: &[Price], from: Date, to: Date) {
        let mut day = from;
        while day < to {
            let length = i64::from(day.month().length(day.year()));
            let month_end = day + Duration::days(length - i64::from(day.day()) + 1);
            let (now, next) = valid(prices, day);
            let until = month_end.min(to).min(next.unwrap_or(to));
            match now {
                Some(p) => {
                    self.has_price = true;
                    let days = (until - day).whole_days();
                    let base = crate::consumption::rounded(i128::from(p.base) * i128::from(days), length);
                    self.cost.add(Cost { base, total: base, ..Cost::default() });
                }
                None => self.missing = true,
            }
            day = until;
        }
    }
}

#[cfg(test)]
mod tests {
    use time::macros::date;

    use super::*;

    fn price(from: Date, energy: Energy) -> Price {
        Price { id: 0, from, energy, base: 0 }
    }

    #[test]
    fn energy_as_json() {
        let parse = serde_json::from_str::<Energy>;
        assert_eq!(parse(r#"{"normal": 5}"#).unwrap(), Energy::Single { normal: 5 });
        assert_eq!(parse(r#"{"nt": 2, "ht": 5}"#).unwrap(), Energy::HtNt { ht: 5, nt: 2 });
        for bad in ["{}", r#"{"ht": 5}"#, r#"{"normal": 5, "ht": 1, "nt": 1}"#, r#"{"normal": 0.3}"#] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn refuses_wrong_prices() {
        let day = date!(2025 - 01 - 01);
        let one = |normal| price(day, Energy::Single { normal });
        assert_eq!(check_prices(&[one(0)]), Ok(()));
        assert_eq!(check_prices(&[one(-1)]), Err(Error::PriceRange(-1)));
        assert_eq!(check_prices(&[one(MAX_PRICE + 1)]), Err(Error::PriceRange(MAX_PRICE + 1)));
        assert_eq!(check_prices(&[Price { base: -1, ..one(0) }]), Err(Error::PriceRange(-1)));
        assert_eq!(check_prices(&[one(1), one(2)]), Err(Error::PriceDay(day)));
    }

    #[test]
    fn a_base_price_changed_within_a_month_is_split_by_days() {
        let one = |from, base| Price { base, ..price(from, Energy::Single { normal: 0 }) };
        let p = [one(date!(2025 - 01 - 01), 31_000_000), one(date!(2025 - 01 - 11), 62_000_000)];
        let mut bill = Bill::default();
        bill.base(&p, date!(2025 - 01 - 01), date!(2025 - 02 - 01));
        // 10 days at 1 € and 21 at 2 €.
        assert_eq!(bill.cost().unwrap().base, 52_000_000);
    }

    #[test]
    fn a_circuit_has_at_most_so_many_periods() {
        let day = date!(2000 - 01 - 01);
        let p: Vec<_> =
            (0..=MAX_PRICES as i64).map(|i| price(day + Duration::days(i), Energy::Single { normal: 1 })).collect();
        assert_eq!(check_prices(&p), Err(Error::PriceCount));
        assert_eq!(check_prices(&p[1..]), Ok(()));
    }

    #[test]
    fn a_leap_february_is_one_month() {
        let p = [Price { base: 29_000_000, ..price(date!(2024 - 01 - 01), Energy::Single { normal: 0 }) }];
        let mut bill = Bill::default();
        bill.base(&p, date!(2024 - 02 - 01), date!(2024 - 03 - 01));
        assert_eq!(bill.cost().unwrap().base, 29_000_000);
    }

    #[test]
    fn a_reading_on_the_day_of_the_change_is_exact() {
        let p = [
            price(date!(2025 - 01 - 01), Energy::Single { normal: 300_000 }),
            price(date!(2025 - 01 - 11), Energy::Single { normal: 400_000 }),
        ];
        let used = Split { normal: 10_000, ..Split::default() };
        let mut bill = Bill::default();
        bill.energy(&p, date!(2025 - 01 - 01), date!(2025 - 01 - 11), used);
        bill.energy(&p, date!(2025 - 01 - 11), date!(2025 - 01 - 21), used);
        assert_eq!((bill.cost().unwrap().total, bill.calculated, bill.missing), (7_000_000, false, false));
        // A new period with the same price spreads nothing.
        let same = [p[0].clone(), Price { from: date!(2025 - 01 - 11), ..p[0].clone() }];
        let mut bill = Bill::default();
        bill.energy(&same, date!(2025 - 01 - 01), date!(2025 - 01 - 21), used);
        assert_eq!((bill.cost().unwrap().total, bill.calculated), (3_000_000, false));
    }

    #[test]
    fn ht_and_nt_have_their_own_price_and_a_single_one_covers_both() {
        let (from, to) = (date!(2025 - 01 - 01), date!(2025 - 02 - 01));
        let used = Split { normal: 0, ht: 1000, nt: 2000 };
        let bill = |energy, used| {
            let mut bill = Bill::default();
            bill.energy(&[price(from, energy)], from, to, used);
            (bill.cost().map(|c| (c.normal, c.ht, c.nt)), bill.missing)
        };
        assert_eq!(bill(Energy::HtNt { ht: 400_000, nt: 200_000 }, used), (Some((0, 400_000, 400_000)), false));
        assert_eq!(bill(Energy::Single { normal: 300_000 }, used), (Some((0, 300_000, 600_000)), false));
        let normal = Split { normal: 1000, ..Split::default() };
        assert_eq!(bill(Energy::HtNt { ht: 1, nt: 1 }, normal), (None, true));
    }
}
