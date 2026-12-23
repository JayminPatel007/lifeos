use chrono::{Datelike, NaiveDate};

/// Some of the seven days of the week. It may be none of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Weekdays {
    /// Bit 0 is Monday.
    bits: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0} is not a day of the week, which go from 1 for Monday to 7 for Sunday")]
pub struct WeekdaysError(pub u32);

impl Weekdays {
    pub const NONE: Weekdays = Weekdays { bits: 0 };

    /// Reads ISO numbers, 1 for Monday to 7 for Sunday, in any order.
    pub fn from_iso(numbers: impl IntoIterator<Item = u32>) -> Result<Self, WeekdaysError> {
        let mut bits = 0;
        for number in numbers {
            if !(1..=7).contains(&number) {
                return Err(WeekdaysError(number));
            }
            bits |= 1 << (number - 1);
        }
        Ok(Weekdays { bits })
    }

    /// The ISO numbers, Monday first.
    pub fn iso_numbers(self) -> impl Iterator<Item = u32> {
        (1..=7).filter(move |number| self.bits & (1 << (number - 1)) != 0)
    }

    pub fn include(self, date: NaiveDate) -> bool {
        self.bits & (1 << date.weekday().num_days_from_monday()) != 0
    }
}
