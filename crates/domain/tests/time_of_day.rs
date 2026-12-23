use chrono::NaiveTime;
use domain::{TimeOfDay, TimeOfDayError};

#[test]
fn a_time_reads_back_as_it_was_written() {
    for raw in ["00:00", "09:05", "15:30", "23:59"] {
        assert_eq!(TimeOfDay::parse(raw).unwrap().to_string(), raw);
    }
}

#[test]
fn only_two_digits_on_each_side_is_a_time() {
    for raw in ["", "24:00", "12:60", "9:05", "3:30 pm", "15.30", "15:30:00"] {
        assert_eq!(
            TimeOfDay::parse(raw),
            Err(TimeOfDayError::Unreadable),
            "{raw:?}"
        );
    }
}

#[test]
fn a_time_has_no_seconds() {
    let time = NaiveTime::from_hms_opt(15, 30, 1).unwrap();
    assert_eq!(
        TimeOfDay::try_from(time),
        Err(TimeOfDayError::NotWholeMinutes)
    );
}
