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

pub use consumption::{
    Entry, EntryKind, High, ReadingYear, ReadingYears, Since, Split, entries, reading_years, since_last, unusually_high,
};
pub use meter::{HtRegister, MAX_WH, Meter, Reading, Removal, Values, check, clean_name};
use time::Date;

/// Why data was refused. Dates are ISO, values are watt-hours.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("a name or number must have 1 to 100 characters and no control characters")]
    Name,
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
}
