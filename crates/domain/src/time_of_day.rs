use std::fmt;

use chrono::{NaiveTime, Timelike};

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TimeOfDayError {
    #[error("a time is in HH:MM form, such as 15:30")]
    Unreadable,
    #[error("a time has whole minutes")]
    NotWholeMinutes,
}

/// A minute of the day on the client's clock, such as 15:30.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeOfDay(NaiveTime);

impl TimeOfDay {
    /// Reads "15:30". It has two digits on each side.
    pub fn parse(raw: &str) -> Result<Self, TimeOfDayError> {
        if raw.len() != 5 {
            return Err(TimeOfDayError::Unreadable);
        }
        let time =
            NaiveTime::parse_from_str(raw, "%H:%M").map_err(|_| TimeOfDayError::Unreadable)?;
        Self::try_from(time)
    }

    pub fn time(self) -> NaiveTime {
        self.0
    }
}

impl TryFrom<NaiveTime> for TimeOfDay {
    type Error = TimeOfDayError;

    fn try_from(time: NaiveTime) -> Result<Self, TimeOfDayError> {
        if time.second() == 0 && time.nanosecond() == 0 {
            Ok(Self(time))
        } else {
            Err(TimeOfDayError::NotWholeMinutes)
        }
    }
}

impl fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.format("%H:%M"))
    }
}
