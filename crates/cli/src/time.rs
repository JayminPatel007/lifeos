use chrono::NaiveTime;
use domain::TimeOfDay;

/// Reads a time as a person writes one: "15:30", "9:05", "3pm", or
/// "3:30 pm". `docs/dates.md` says how. A bare "3" is not a time.
pub fn parse_time(raw: &str) -> Result<TimeOfDay, &'static str> {
    read(raw).ok_or("use a time such as 15:30, 3pm, or '3:30 pm'")
}

fn read(raw: &str) -> Option<TimeOfDay> {
    let text = raw.to_lowercase().replace(' ', "");
    let halves = [("am", 0), ("a.m.", 0), ("pm", 12), ("p.m.", 12)];
    let (clock, half) = halves
        .into_iter()
        .find_map(|(name, hours)| Some((text.strip_suffix(name)?, Some(hours))))
        .unwrap_or((&text, None));
    let (hour, minute) = match clock.split_once([':', '.']) {
        Some((hour, minute)) if minute.len() == 2 => (hour, Some(number(minute)?)),
        Some(_) => return None,
        None => (clock, None),
    };
    let hour = match (number(hour)?, half) {
        (hour @ 1..=12, Some(half)) => hour % 12 + half,
        (hour, None) if minute.is_some() => hour,
        _ => return None,
    };
    let time = NaiveTime::from_hms_opt(hour, minute.unwrap_or(0), 0)?;
    TimeOfDay::try_from(time).ok()
}

/// One or two digits.
fn number(digits: &str) -> Option<u32> {
    let is_number = digits.len() <= 2 && digits.bytes().all(|b| b.is_ascii_digit());
    is_number.then(|| digits.parse().ok())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_read_as_the_docs_say() {
        let page = include_str!("../../../docs/dates.md");
        let rows: Vec<_> = page
            .lines()
            .filter(|line| line.starts_with("| `"))
            .collect();
        assert!(rows.len() > 5);
        for row in rows {
            let cells: Vec<_> = row.trim_matches('|').split('|').map(str::trim).collect();
            let time = parse_time(cells[0].trim_matches('`')).unwrap();
            assert_eq!(time.to_string(), cells[1], "{row}");
        }
    }

    #[test]
    fn other_words_are_no_time() {
        for raw in [
            "",
            "3",
            "24:00",
            "12:60",
            "13 pm",
            "0 am",
            "half three",
            "3:3",
            "pm",
            ":30",
            "+3pm",
            "3:30:00",
            "123:00",
        ] {
            assert!(parse_time(raw).is_err(), "{raw:?}");
        }
    }
}
