use chrono::{Datelike, Days, NaiveDate};

use crate::{Weekdays, WeekdaysError};

/// A day of every month, 1 to 31. In a month without it, that is the last day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MonthDay(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0} is not a day of the month, which go from 1 to 31")]
pub struct MonthDayError(pub u32);

impl MonthDay {
    pub fn new(number: u32) -> Result<Self, MonthDayError> {
        if (1..=31).contains(&number) {
            Ok(MonthDay(number))
        } else {
            Err(MonthDayError(number))
        }
    }

    pub fn number(self) -> u32 {
        self.0
    }

    /// Whether some months end before this day.
    pub fn can_be_missing(self) -> bool {
        self.0 > 28
    }

    pub fn falls_on(self, date: NaiveDate) -> bool {
        let ends_month = date.succ_opt().is_none_or(|next| next.day() == 1);
        date.day() == self.0 || ends_month && date.day() < self.0
    }
}

/// The days a Routine comes by itself: some days of the week, or one day of
/// every month. Never both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoutineDays {
    /// With none of them, each Action is added by hand.
    Weekly(Weekdays),
    Monthly(MonthDay),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RoutineDaysError {
    #[error(transparent)]
    Weekdays(#[from] WeekdaysError),
    #[error(transparent)]
    MonthDay(#[from] MonthDayError),
    #[error("a Routine comes on days of the week or on a day of the month, not both")]
    Both,
}

impl RoutineDays {
    pub const NONE: RoutineDays = RoutineDays::Weekly(Weekdays::NONE);

    /// Reads the two fields that a row and a message have for it, the ISO
    /// numbers of the days of the week and the day of the month.
    pub fn from_fields(
        weekdays: impl IntoIterator<Item = u32>,
        month_day: Option<u32>,
    ) -> Result<Self, RoutineDaysError> {
        let weekdays = Weekdays::from_iso(weekdays)?;
        match month_day {
            None => Ok(RoutineDays::Weekly(weekdays)),
            Some(day) if weekdays == Weekdays::NONE => {
                Ok(RoutineDays::Monthly(MonthDay::new(day)?))
            }
            Some(_) => Err(RoutineDaysError::Both),
        }
    }

    /// None for one that comes by the month.
    pub fn weekdays(self) -> Weekdays {
        match self {
            RoutineDays::Weekly(days) => days,
            RoutineDays::Monthly(_) => Weekdays::NONE,
        }
    }

    pub fn month_day(self) -> Option<MonthDay> {
        match self {
            RoutineDays::Weekly(_) => None,
            RoutineDays::Monthly(day) => Some(day),
        }
    }

    /// The day that is due on `today`, when everything through `planned` is
    /// done with. A day of the month that passed since then still is, so that
    /// a bill is not missed. A day of the week is due only on itself, so that
    /// missed ones do not pile up.
    pub fn due(self, planned: NaiveDate, today: NaiveDate) -> Option<NaiveDate> {
        match self {
            RoutineDays::Weekly(days) => days.include(today).then_some(today),
            // No two of its days are more than 31 apart.
            RoutineDays::Monthly(day) => (0..31)
                .filter_map(|back| today.checked_sub_days(Days::new(back)))
                .take_while(|date| *date > planned)
                .find(|date| day.falls_on(*date)),
        }
    }

    pub fn include(self, date: NaiveDate) -> bool {
        match self {
            RoutineDays::Weekly(days) => days.include(date),
            RoutineDays::Monthly(day) => day.falls_on(date),
        }
    }
}
