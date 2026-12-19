use chrono::NaiveDate;
use domain::{WeekStart, WeekStartError};

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

#[test]
fn of_returns_the_monday_for_each_of_the_seven_days() {
    // 2027-01-11 is a Monday.
    for d in 11..=17 {
        assert_eq!(
            WeekStart::of(date(2027, 1, d)).monday(),
            date(2027, 1, 11),
            "day {d}"
        );
    }
    assert_eq!(WeekStart::of(date(2027, 1, 18)).monday(), date(2027, 1, 18));
}

#[test]
fn of_reaches_back_across_a_year() {
    // 2027-01-01 is a Friday.
    assert_eq!(WeekStart::of(date(2027, 1, 1)).monday(), date(2026, 12, 28));
}

#[test]
fn parse_accepts_a_monday_and_refuses_every_other_day() {
    assert_eq!(
        WeekStart::parse(date(2027, 1, 11)).unwrap(),
        WeekStart::of(date(2027, 1, 11))
    );
    for d in 12..=17 {
        assert_eq!(
            WeekStart::parse(date(2027, 1, d)),
            Err(WeekStartError::NotMonday),
            "day {d}"
        );
    }
}

#[test]
fn days_run_monday_to_sunday() {
    let week = WeekStart::of(date(2027, 3, 3));
    let expected: Vec<NaiveDate> = (1..=7).map(|d| date(2027, 3, d)).collect();
    assert_eq!(week.days().to_vec(), expected);
}

#[test]
fn plus_weeks_moves_by_whole_weeks() {
    let week = WeekStart::of(date(2026, 11, 16));
    assert_eq!(week.plus_weeks(0), week);
    assert_eq!(week.plus_weeks(1).monday(), date(2026, 11, 23));
    assert_eq!(week.plus_weeks(8).monday(), date(2027, 1, 11));
}

#[test]
fn weeks_sort_by_their_monday() {
    let week = WeekStart::of(date(2027, 1, 11));
    assert!(week < week.plus_weeks(1));
}
