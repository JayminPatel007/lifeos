use chrono::{Local, NaiveDate};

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
