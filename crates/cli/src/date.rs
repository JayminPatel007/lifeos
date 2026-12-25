use chrono::{Datelike, Days, Local, NaiveDate, Weekday};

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

/// A day as a person names it. `docs/dates.md` says what each means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Day {
    Yesterday,
    Today,
    Tomorrow,
    /// The first one from today on.
    Coming(Weekday),
    /// The one in next week, which starts on a Monday.
    NextWeek(Weekday),
    InDays(u16),
    On(NaiveDate),
}

impl Day {
    pub fn date(self, today: NaiveDate) -> NaiveDate {
        match self {
            Day::Yesterday => today - Days::new(1),
            Day::Today => today,
            Day::Tomorrow => today + Days::new(1),
            Day::Coming(weekday) => today + Days::new(weekday.days_since(today.weekday()).into()),
            Day::NextWeek(weekday) => {
                let monday = today.week(Weekday::Mon).first_day();
                monday + Days::new(7 + u64::from(weekday.num_days_from_monday()))
            }
            Day::InDays(days) => today + Days::new(days.into()),
            Day::On(date) => date,
        }
    }

    /// `None` for what is no word for a day, such as a full date.
    fn from_words(raw: &str) -> Option<Self> {
        let raw = raw.to_lowercase();
        match raw.split_whitespace().collect::<Vec<_>>()[..] {
            ["yesterday"] => Some(Day::Yesterday),
            ["today"] => Some(Day::Today),
            ["tomorrow"] => Some(Day::Tomorrow),
            ["next", name] => weekday(name).map(Day::NextWeek),
            ["in", count, unit] => days_ahead(count, unit).map(Day::InDays),
            [word] => weekday(word)
                .map(Day::Coming)
                .or_else(|| in_days(word).map(Day::InDays)),
            _ => None,
        }
    }
}

/// "+2d"
fn in_days(word: &str) -> Option<u16> {
    let days = word.strip_prefix('+')?.strip_suffix('d')?;
    // `parse` takes a second plus.
    (!days.starts_with('+')).then(|| days.parse().ok())?
}

/// "10 days", "3 weeks", or "a week"
fn days_ahead(count: &str, unit: &str) -> Option<u16> {
    let unit = match unit {
        "day" | "days" => 1,
        "week" | "weeks" => 7,
        _ => return None,
    };
    let is_number = count.len() <= 3 && count.bytes().all(|c| c.is_ascii_digit());
    let count: u16 = match count {
        "a" => 1,
        _ if is_number => count.parse().ok()?,
        _ => return None,
    };
    Some(count * unit)
}

/// "thu" to "thursday"
fn weekday(word: &str) -> Option<Weekday> {
    let names = [
        ("monday", Weekday::Mon),
        ("tuesday", Weekday::Tue),
        ("wednesday", Weekday::Wed),
        ("thursday", Weekday::Thu),
        ("friday", Weekday::Fri),
        ("saturday", Weekday::Sat),
        ("sunday", Weekday::Sun),
    ];
    let (_, day) =
        (names.into_iter()).find(|(name, _)| word.len() >= 3 && name.starts_with(word))?;
    Some(day)
}

/// Reads a day that may be past or coming. A weekday always means a coming
/// day, and here it could be meant as a past one, so it is refused.
pub fn parse_day(raw: &str) -> Result<Day, String> {
    let takes = |day: &Day| !matches!(day, Day::Coming(_) | Day::NextWeek(_));
    read(raw, takes, "today, yesterday, tomorrow, +2d")
}

/// Reads a day to plan something for. A full date can still be a past one.
pub fn parse_coming_day(raw: &str) -> Result<Day, String> {
    let words = "today, tomorrow, a weekday such as monday or 'next monday', 'in 3 weeks', +2d";
    read(raw, |day| *day != Day::Yesterday, words)
}

/// Reads the day on which something was done.
pub fn parse_past_day(raw: &str) -> Result<Day, String> {
    let takes = |day: &Day| matches!(day, Day::Today | Day::Yesterday);
    read(raw, takes, "today, yesterday")
}

/// `words` names what `takes` lets through.
fn read(raw: &str, takes: impl FnOnce(&Day) -> bool, words: &str) -> Result<Day, String> {
    if let Some(day) = Day::from_words(raw).filter(takes) {
        return Ok(day);
    }
    parse_date(raw).map(Day::On).map_err(|e| match e {
        DateError::Unreadable => format!("use {words}, or a date such as 2027-01-31"),
        DateError::NoSuchDay(_) => e.to_string(),
    })
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum DateError {
    #[error("use a date such as 2027-01-31")]
    Unreadable,
    /// Such as "February has no 31st"
    #[error("{0}")]
    NoSuchDay(String),
}

/// Accepts exactly `YYYY-MM-DD`.
pub fn parse_date(raw: &str) -> Result<NaiveDate, DateError> {
    exact_date(raw)
        .ok_or_else(|| no_such_day(raw).map_or(DateError::Unreadable, DateError::NoSuchDay))
}

fn exact_date(raw: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .ok()
        .filter(|date| date.to_string() == raw)
}

/// What to say of a date with a real month that is not that long.
fn no_such_day(raw: &str) -> Option<String> {
    let (month, day) = raw.split_at_checked("2027-01-".len())?;
    let month = exact_date(&format!("{month}01"))?;
    let day = (1..=99).find(|n| format!("{n:02}") == day)?;
    // Another year has the 29th.
    let month = if day == 29 {
        month.format("%B %Y")
    } else {
        month.format("%B")
    };
    let ending = match (day / 10, day % 10) {
        (1, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    Some(format!("{month} has no {day}{ending}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(iso: &str) -> NaiveDate {
        parse_date(iso).unwrap()
    }

    #[test]
    fn a_day_is_read_as_the_docs_say() {
        let page = include_str!("../../../docs/dates.md");
        let rows: Vec<_> = page
            .lines()
            .filter(|line| line.starts_with("| 2"))
            .collect();
        assert!(rows.len() > 20);
        for row in rows {
            let cells: Vec<_> = row.trim_matches('|').split('|').map(str::trim).collect();
            let [today, written, read_as] = cells[..] else {
                panic!("{row}");
            };
            let day = parse_coming_day(written.trim_matches('`')).ok();
            let day = day.map(|day| day.date(date(&today[..10])));
            let expected = (read_as != "no date").then(|| date(read_as));
            assert_eq!(day, expected, "{row}");
        }
    }

    #[test]
    fn days_are_counted_over_the_end_of_a_month_and_a_year() {
        for (raw, today, day) in [
            ("+2d", "2027-01-28", "2027-01-30"),
            ("+2d", "2027-01-30", "2027-02-01"),
            ("+2d", "2027-12-31", "2028-01-02"),
            ("+1d", "2028-02-28", "2028-02-29"),
            ("+366d", "2028-01-01", "2029-01-01"),
            ("+0D", "2027-01-28", "2027-01-28"),
            ("yesterday", "2027-02-01", "2027-01-31"),
            ("Yesterday", "2027-01-01", "2026-12-31"),
            ("yesterday", "2028-03-01", "2028-02-29"),
        ] {
            let read = parse_day(raw).unwrap().date(date(today));
            assert_eq!(read, date(day), "{raw} on {today}");
        }
    }

    #[test]
    fn a_day_takes_only_the_words_that_fit_it() {
        let coming = ["tomorrow", "+2d", "in 3 weeks", "monday", "next monday"];
        for raw in ["today", "2027-01-11"] {
            assert!(parse_day(raw).is_ok(), "{raw}");
            assert!(parse_coming_day(raw).is_ok(), "{raw}");
            assert!(parse_past_day(raw).is_ok(), "{raw}");
        }
        for raw in coming {
            assert!(parse_coming_day(raw).is_ok(), "{raw}");
            assert!(parse_past_day(raw).is_err(), "{raw}");
        }
        assert!(parse_coming_day("yesterday").is_err());
        assert!(parse_past_day("yesterday").is_ok());
        for (raw, is_read) in coming.into_iter().zip([true, true, true, false, false]) {
            assert_eq!(parse_day(raw).is_ok(), is_read, "{raw}");
        }
    }

    #[test]
    fn other_words_are_no_day() {
        for raw in [
            "",
            "soon",
            "mo",
            "next",
            "next week",
            "last monday",
            "2d",
            "+d",
            "++2d",
            "+2",
            "+2w",
            "+99999d",
            "-1d",
            "monday noon",
        ] {
            assert!(parse_coming_day(raw).is_err(), "{raw:?}");
        }
    }

    #[test]
    fn a_date_has_exactly_one_form() {
        assert_eq!(
            parse_date("2028-02-29"),
            Ok(NaiveDate::from_ymd_opt(2028, 2, 29).unwrap())
        );
        for raw in [
            "2027-13-01",
            "2027-02-00",
            "2027-1-11",
            "+2027-01-11",
            "11.01.2027",
            " 2027-01-11",
            "2027-01-1é",
            "",
        ] {
            assert_eq!(parse_date(raw), Err(DateError::Unreadable), "{raw:?}");
        }
    }

    #[test]
    fn a_day_that_its_month_does_not_have_is_named() {
        for (raw, says) in [
            ("2027-02-31", "February has no 31st"),
            ("2027-04-31", "April has no 31st"),
            ("2027-05-32", "May has no 32nd"),
            ("2027-05-43", "May has no 43rd"),
            ("2027-02-29", "February 2027 has no 29th"),
            ("2100-02-29", "February 2100 has no 29th"),
        ] {
            assert_eq!(parse_date(raw).unwrap_err().to_string(), says);
            assert_eq!(parse_coming_day(raw).unwrap_err(), says);
        }
    }
}
