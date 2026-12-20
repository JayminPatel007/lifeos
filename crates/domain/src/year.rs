use std::ops::RangeInclusive;

use chrono::{Datelike, NaiveDate};

/// A calendar year whose every day is a `NaiveDate`, so its first and last
/// days always exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Year(i32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("year {0} is outside the supported range")]
pub struct YearError(i32);

impl Year {
    pub fn new(year: i32) -> Result<Self, YearError> {
        let whole = NaiveDate::from_ymd_opt(year, 1, 1).is_some()
            && NaiveDate::from_ymd_opt(year, 12, 31).is_some();
        whole.then_some(Self(year)).ok_or(YearError(year))
    }

    /// Every supported date falls in a whole year, so this cannot fail.
    pub fn of(date: NaiveDate) -> Self {
        Self(date.year())
    }

    pub fn get(self) -> i32 {
        self.0
    }

    /// 1 January to 31 December.
    pub fn days(self) -> RangeInclusive<NaiveDate> {
        let day = |m, d| NaiveDate::from_ymd_opt(self.0, m, d).expect("a Year is a whole year");
        day(1, 1)..=day(12, 31)
    }
}
