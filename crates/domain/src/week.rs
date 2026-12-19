use chrono::{Datelike, Days, NaiveDate, Weekday};

/// A week, named by its Monday. A week runs Monday to Sunday.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WeekStart(NaiveDate);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WeekStartError {
    #[error("a week starts on a Monday")]
    NotMonday,
}

impl WeekStart {
    /// The week that holds `day`: the Monday on or before it.
    pub fn of(day: NaiveDate) -> Self {
        let since_monday = day.weekday().num_days_from_monday();
        Self(day - Days::new(since_monday.into()))
    }

    pub fn parse(monday: NaiveDate) -> Result<Self, WeekStartError> {
        if monday.weekday() == Weekday::Mon {
            Ok(Self(monday))
        } else {
            Err(WeekStartError::NotMonday)
        }
    }

    pub fn monday(&self) -> NaiveDate {
        self.0
    }

    /// Monday to Sunday.
    pub fn days(&self) -> [NaiveDate; 7] {
        std::array::from_fn(|i| self.0 + Days::new(i as u64))
    }

    /// The week `n` weeks later.
    pub fn plus_weeks(&self, n: u32) -> Self {
        Self(self.0 + Days::new(7 * u64::from(n)))
    }
}
