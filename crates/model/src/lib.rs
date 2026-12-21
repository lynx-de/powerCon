//! Circuits, meters, readings, prices and all calculations; pure, no I/O.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]

mod consumption;
mod meter;
mod price;

pub use consumption::{
    Entry, EntryKind, High, Part, ReadingYear, ReadingYears, Since, Split, TotalYear, entries, reading_years,
    since_last, total_years, unusually_high,
};
pub use meter::{
    HtRegister, MAX_CIRCUITS, MAX_METERS, MAX_READINGS, MAX_WH, Meter, Reading, Removal, Values, check, clean_name,
    clean_number,
};
pub use price::{Cost, Energy, MAX_BASE, MAX_PRICE, MAX_PRICES, Price, check_prices};
use time::Date;

/// Why data was refused. Dates are ISO, values are watt-hours.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("a circuit name must have 1 to 100 characters and no control characters")]
    Name,
    #[error("a meter number must have 1 to 100 characters and no control characters")]
    Number,
    #[error(
        "too much data: at most {MAX_CIRCUITS} circuits, and per circuit {MAX_METERS} meters and {MAX_READINGS} readings"
    )]
    Count,
    #[error("{0} is outside the years 1900 to 2199")]
    DateRange(Date),
    #[error("{0} Wh is outside 0 to {MAX_WH} Wh")]
    ValueRange(i64),
    #[error("the values of {0} do not fit the kind of meter {1}")]
    Kind(Date, String),
    #[error("{date} is outside the time meter {number} was in use")]
    OutsideMeter { date: Date, number: String },
    #[error("meter {1} already has a reading on {0}")]
    SameDay(Date, String),
    #[error(
        "{register} on {date} is {value} Wh, below the {previous} Wh of {previous_date}; if the meter was replaced, record the replacement"
    )]
    Below { register: &'static str, date: Date, value: i64, previous_date: Date, previous: i64 },
    #[error("meters {0} and {1} overlap; a circuit has one active meter at a time, a new one replaces the old one")]
    Overlap(String, String),
    #[error(
        "{0} is outside the allowed prices; an energy price is 0 to {MAX_PRICE}, a base price 0 to {MAX_BASE} millionths of a euro"
    )]
    PriceRange(i64),
    #[error("a circuit has at most {MAX_PRICES} price periods")]
    PriceCount,
    #[error("there is already a price period from {0}")]
    PriceDay(Date),
}
