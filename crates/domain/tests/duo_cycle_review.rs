use chrono::NaiveDate;
use domain::{
    DuoCycle, DuoCycleError, DuoCycleId, DuoCycleReview, DuoCycleReviewError, DuoPriority,
    ReflectionText, Title, WeekStart,
};

fn text(raw: &str) -> ReflectionText {
    ReflectionText::parse(raw).unwrap()
}

#[test]
fn a_duo_cycle_can_be_reviewed_from_the_day_after_its_last() {
    let date = |m, d| NaiveDate::from_ymd_opt(2027, m, d).unwrap();
    let priority = DuoPriority {
        title: Title::parse("Run").unwrap(),
        goal: None,
        achieved: false,
    };
    let start = WeekStart::parse(date(1, 4)).unwrap();
    let cycle = DuoCycle::create(DuoCycleId::new(), start, vec![priority]).unwrap();

    for day in [date(1, 3), date(1, 4), date(2, 28)] {
        assert_eq!(cycle.check_over(day), Err(DuoCycleError::NotOver), "{day}");
    }
    assert_eq!(cycle.check_over(date(3, 1)), Ok(()));
}

#[test]
fn a_complete_review_is_read_only_until_it_is_reopened() {
    let mut review = DuoCycleReview::empty(DuoCycleId::new());
    assert_eq!((review.notes().as_str(), review.version()), ("", 0));

    review.replace(text("Ran most weeks."), true).unwrap();
    assert!(review.completed());
    let complete = review.clone();
    assert_eq!(
        review.replace(text("Other"), true),
        Err(DuoCycleReviewError::Completed)
    );
    assert_eq!(review, complete);

    review.replace(text("Other"), false).unwrap();
    assert!(!review.completed());
    assert_eq!((review.notes().as_str(), review.version()), ("Other", 2));
}

#[test]
fn a_save_that_changes_nothing_keeps_the_version() {
    let mut review = DuoCycleReview::empty(DuoCycleId::new());
    review.replace(text(""), false).unwrap();
    assert_eq!(review.version(), 0);

    review.replace(text("Ran."), true).unwrap();
    review.replace(text(" Ran. "), true).unwrap();
    assert_eq!(review.version(), 1);
}
