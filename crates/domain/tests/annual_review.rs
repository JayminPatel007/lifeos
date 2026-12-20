use std::collections::BTreeSet;

use chrono::NaiveDate;
use domain::{
    Action, ActionId, ActionLink, ActionState, AnnualReflection, AnnualReview, AnnualReviewError,
    DuoCycle, DuoCycleId, DuoPriority, Goal, GoalId, GoalStatus, LifeAspirationId, NotableKind,
    Priority, ReflectionText, ReflectionTextError, Title, TopicSet, WeekStart, WeeklyReview, Year,
    YearData, YearRollup,
};

fn year(y: i32) -> Year {
    Year::new(y).unwrap()
}

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn title(raw: &str) -> Title {
    Title::parse(raw).unwrap()
}

fn text(raw: &str) -> ReflectionText {
    ReflectionText::parse(raw).unwrap()
}

fn reflection(highlights: &str, lessons: &str, next_focus: &str) -> AnnualReflection {
    AnnualReflection {
        highlights: text(highlights),
        lessons: text(lessons),
        next_focus: text(next_focus),
    }
}

/// The review of 2027 after one save of `reflection`, open, at version 1.
fn written(reflection: AnnualReflection) -> AnnualReview {
    let mut review = AnnualReview::empty(year(2027)).unwrap();
    review.replace(reflection, false).unwrap();
    review
}

// --- ReflectionText ----------------------------------------------------------

#[test]
fn reflection_text_is_trimmed_keeps_its_lines_and_may_be_empty() {
    assert_eq!(
        text("  Ran a 10K\nMoved house \n").as_str(),
        "Ran a 10K\nMoved house"
    );
    assert_eq!(text(" \n ").as_str(), "");
}

#[test]
fn reflection_text_is_at_most_10_000_characters_after_trimming() {
    let longest = "é".repeat(ReflectionText::MAX_CHARS);
    assert_eq!(text(&format!(" {longest} ")).as_str(), longest);
    assert_eq!(
        ReflectionText::parse(&format!("{longest}e")),
        Err(ReflectionTextError::TooLong)
    );
}

// --- AnnualReview ------------------------------------------------------------

#[test]
fn a_year_never_saved_is_an_empty_open_review_at_version_0() {
    let review = AnnualReview::empty(year(2027)).unwrap();
    assert_eq!(review.year(), year(2027));
    assert_eq!(review.reflection(), &AnnualReflection::default());
    assert!(!review.completed());
    assert_eq!(review.version(), 0);
}

#[test]
fn an_annual_review_belongs_to_a_year_from_1_to_9999() {
    assert!(AnnualReview::empty(year(1)).is_ok());
    assert!(AnnualReview::empty(year(9999)).is_ok());
    for y in [0, -1, 10_000] {
        assert_eq!(
            AnnualReview::empty(year(y)),
            Err(AnnualReviewError::YearOutOfRange { year: y })
        );
    }
}

#[test]
fn a_save_that_changes_the_reflection_adds_one_to_the_version() {
    let mut review = written(reflection("Ran a 10K", "", ""));
    assert_eq!(review.version(), 1);

    review
        .replace(reflection("Ran a 10K", "Rest matters", "A marathon"), false)
        .unwrap();

    assert_eq!(
        review.reflection(),
        &reflection("Ran a 10K", "Rest matters", "A marathon")
    );
    assert_eq!(review.version(), 2);
}

#[test]
fn a_save_equal_to_the_review_changes_nothing() {
    let mut review = written(reflection("Ran a 10K", "", ""));
    let before = review.clone();

    review
        .replace(reflection("Ran a 10K", "", ""), false)
        .unwrap();

    assert_eq!(review, before);
}

#[test]
fn writing_and_completing_in_one_save_adds_one_to_the_version() {
    let mut review = AnnualReview::empty(year(2027)).unwrap();

    review
        .replace(reflection("Ran a 10K", "", ""), true)
        .unwrap();

    assert!(review.completed());
    assert_eq!(review.reflection(), &reflection("Ran a 10K", "", ""));
    assert_eq!(review.version(), 1);
}

#[test]
fn a_complete_review_refuses_a_change_and_keeps_everything() {
    let mut review = written(reflection("Ran a 10K", "Rest", "Marathon"));
    review
        .replace(reflection("Ran a 10K", "Rest", "Marathon"), true)
        .unwrap();
    let complete = review.clone();

    for change in [
        reflection("Ran a half", "Rest", "Marathon"),
        reflection("Ran a 10K", "", "Marathon"),
        reflection("Ran a 10K", "Rest", "Swim"),
    ] {
        assert_eq!(
            review.replace(change, true),
            Err(AnnualReviewError::Completed)
        );
        assert_eq!(review, complete);
    }
}

#[test]
fn completing_a_complete_review_again_changes_nothing() {
    let mut review = written(reflection("Ran a 10K", "", ""));
    review
        .replace(reflection("Ran a 10K", "", ""), true)
        .unwrap();
    let complete = review.clone();

    review
        .replace(reflection(" Ran a 10K ", "", ""), true)
        .unwrap();

    assert_eq!(review, complete);
}

#[test]
fn reopening_unlocks_and_may_change_in_the_same_save() {
    let mut review = written(reflection("Ran a 10K", "", ""));
    review
        .replace(reflection("Ran a 10K", "", ""), true)
        .unwrap();
    assert_eq!(review.version(), 2);

    review
        .replace(reflection("Ran a 10K", "Rest matters", ""), false)
        .unwrap();

    assert!(!review.completed());
    assert_eq!(
        review.reflection(),
        &reflection("Ran a 10K", "Rest matters", "")
    );
    assert_eq!(review.version(), 3);
}

// --- YearRollup --------------------------------------------------------------

fn action(completed_on: Option<NaiveDate>) -> Action {
    let state = match completed_on {
        Some(on) => ActionState::Done { completed_on: on },
        None => ActionState::Open,
    };
    Action::restore(
        ActionId::new(),
        title("Seeded Action"),
        date(2027, 6, 1),
        Priority::P2,
        state,
        ActionLink::None,
        TopicSet::empty(),
    )
}

fn goal(name: &str, target: NaiveDate, status: GoalStatus) -> Goal {
    Goal::restore(
        GoalId::new(),
        LifeAspirationId::new(),
        title(name),
        target,
        status,
        TopicSet::empty(),
    )
}

fn duo_cycle(start: NaiveDate, achieved: &[bool]) -> DuoCycle {
    let priorities = achieved
        .iter()
        .enumerate()
        .map(|(i, achieved)| DuoPriority {
            title: title(&format!("Priority {i}")),
            goal: None,
            achieved: *achieved,
        })
        .collect();
    DuoCycle::restore(
        DuoCycleId::new(),
        WeekStart::parse(start).unwrap(),
        priorities,
        1,
    )
    .unwrap()
}

fn weekly_review(monday: NaiveDate, completed: bool) -> WeeklyReview {
    WeeklyReview::restore(
        WeekStart::parse(monday).unwrap(),
        BTreeSet::new(),
        "",
        completed,
        1,
    )
}

const NO_NOTABLES: [(NotableKind, u32); 5] = [
    (NotableKind::Action, 0),
    (NotableKind::Goal, 0),
    (NotableKind::Project, 0),
    (NotableKind::NeuroBit, 0),
    (NotableKind::Person, 0),
];

fn rollup_2027(data: YearData<'_>) -> YearRollup {
    YearRollup::build(year(2027), data)
}

fn no_data() -> YearData<'static> {
    YearData {
        actions: &[],
        goals: &[],
        duo_cycles: &[],
        weekly_reviews: &[],
        notables_by_kind: NO_NOTABLES,
    }
}

#[test]
fn an_action_counts_in_the_year_of_the_day_it_was_completed() {
    let actions = [
        action(Some(date(2026, 12, 31))),
        action(Some(date(2027, 1, 1))),
        action(Some(date(2027, 12, 31))),
        action(Some(date(2028, 1, 1))),
        action(None),
    ];
    let completed = |year| {
        YearRollup::build(
            year,
            YearData {
                actions: &actions,
                ..no_data()
            },
        )
        .actions_completed
    };

    assert_eq!(completed(year(2026)), 1);
    assert_eq!(completed(year(2027)), 2);
    assert_eq!(completed(year(2028)), 1);
}

#[test]
fn a_goal_counts_when_completed_with_its_target_date_in_the_year() {
    let goals = [
        goal("Run a 10K", date(2027, 6, 30), GoalStatus::Completed),
        goal("Learn to swim", date(2027, 1, 1), GoalStatus::Completed),
        goal("Run a marathon", date(2028, 1, 1), GoalStatus::Completed),
        goal("Ride a century", date(2026, 12, 31), GoalStatus::Completed),
        goal("Climb a 5.10", date(2027, 3, 1), GoalStatus::Active),
        goal("Read 20 books", date(2027, 3, 1), GoalStatus::Dropped),
    ];

    let rollup = rollup_2027(YearData {
        goals: &goals,
        ..no_data()
    });

    let titles: Vec<&str> = rollup
        .goals_completed
        .iter()
        .map(|g| g.title().as_str())
        .collect();
    assert_eq!(titles, ["Learn to swim", "Run a 10K"]);
}

#[test]
fn a_duo_cycle_counts_in_the_year_it_starts_with_its_achieved_priorities() {
    // Starts in 2026 and runs into 2027.
    let before = duo_cycle(date(2026, 12, 7), &[true]);
    let first = duo_cycle(date(2027, 1, 4), &[true, false, true]);
    // Starts in 2027 and runs into 2028.
    let last = duo_cycle(date(2027, 11, 29), &[false]);
    let after = duo_cycle(date(2028, 1, 3), &[true]);
    let cycles = [last.clone(), after, first.clone(), before];

    let rollup = rollup_2027(YearData {
        duo_cycles: &cycles,
        ..no_data()
    });

    assert_eq!(rollup.duo_cycles, vec![(first, 2), (last, 0)]);
}

#[test]
fn the_weeks_of_a_year_are_its_mondays() {
    let weeks = |y| YearRollup::build(year(y), no_data()).weeks;
    // 2026 starts on a Thursday, 2029 on a Monday, 2024 is a leap year that
    // starts on a Monday, and 2040 is a leap year that starts on a Sunday.
    assert_eq!(weeks(2026), 52);
    assert_eq!(weeks(2027), 52);
    assert_eq!(weeks(2029), 53);
    assert_eq!(weeks(2024), 53);
    assert_eq!(weeks(2040), 53);
}

#[test]
fn a_weekly_review_counts_when_complete_and_its_monday_is_in_the_year() {
    let reviews = [
        // Its week ends on 3 January 2027 but starts in 2026.
        weekly_review(date(2026, 12, 28), true),
        weekly_review(date(2027, 1, 4), true),
        weekly_review(date(2027, 1, 11), false),
        // Its week ends on 2 January 2028 but starts in 2027.
        weekly_review(date(2027, 12, 27), true),
    ];

    let rollup = rollup_2027(YearData {
        weekly_reviews: &reviews,
        ..no_data()
    });

    assert_eq!(rollup.weekly_reviews_completed, 2);
}

#[test]
fn the_notable_counts_pass_through_in_kind_order() {
    let counts = NotableKind::ALL.map(|kind| (kind, kind as u32 + 1));

    let rollup = rollup_2027(YearData {
        notables_by_kind: counts,
        ..no_data()
    });

    assert_eq!(rollup.notables_by_kind, counts);
}
