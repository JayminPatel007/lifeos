use chrono::{Days, Local, NaiveDate};

/// Where the CLI gets "today". The server never reads a clock for it.
pub trait Clock {
    fn today(&self) -> NaiveDate;
}

/// Today's date in the machine's local time zone.
pub struct SystemClock;

impl Clock for SystemClock {
    fn today(&self) -> NaiveDate {
        Local::now().date_naive()
    }
}

/// A day as a person names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Day {
    Today,
    Tomorrow,
    On(NaiveDate),
}

impl Day {
    pub fn date(self, today: NaiveDate) -> NaiveDate {
        match self {
            Day::Today => today,
            Day::Tomorrow => today + Days::new(1),
            Day::On(date) => date,
        }
    }
}

pub fn parse_day(raw: &str) -> Result<Day, String> {
    match raw {
        "today" => Ok(Day::Today),
        "tomorrow" => Ok(Day::Tomorrow),
        _ => parse_date(raw)
            .map(Day::On)
            .map_err(|e| format!("use today or tomorrow, or {e}")),
    }
}

/// Accepts exactly `YYYY-MM-DD`.
pub fn parse_date(raw: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .ok()
        .filter(|date| date.to_string() == raw)
        .ok_or_else(|| "use a date such as 2027-01-31".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_named_or_dated() {
        let new_years_eve = NaiveDate::from_ymd_opt(2027, 12, 31).unwrap();
        let on = |raw| parse_day(raw).unwrap().date(new_years_eve).to_string();

        assert_eq!(on("today"), "2027-12-31");
        assert_eq!(on("tomorrow"), "2028-01-01");
        assert_eq!(on("2027-01-11"), "2027-01-11");
        assert!(parse_day("yesterday").is_err());
    }

    #[test]
    fn a_date_has_exactly_one_form() {
        assert_eq!(
            parse_date("2028-02-29"),
            Ok(NaiveDate::from_ymd_opt(2028, 2, 29).unwrap())
        );
        for raw in [
            "2027-02-29",
            "2027-1-11",
            "+2027-01-11",
            "11.01.2027",
            " 2027-01-11",
            "",
        ] {
            assert!(parse_date(raw).is_err(), "{raw:?}");
        }
    }
}
