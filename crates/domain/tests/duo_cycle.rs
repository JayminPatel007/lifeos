use chrono::NaiveDate;
use domain::{DuoCycle, DuoCycleError, DuoCycleId, DuoPriority, GoalId, Title, WeekStart};

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

/// Monday 4 January 2027. Week 1 ends Sunday 10 January, week 8 ends
/// Sunday 28 February.
fn start() -> WeekStart {
    WeekStart::parse(date(2027, 1, 4)).unwrap()
}

fn priority(title: &str) -> DuoPriority {
    DuoPriority {
        title: Title::parse(title).unwrap(),
        goal: None,
        achieved: false,
    }
}

fn priorities(titles: &[&str]) -> Vec<DuoPriority> {
    titles.iter().map(|t| priority(t)).collect()
}

fn cycle(titles: &[&str]) -> DuoCycle {
    DuoCycle::create(DuoCycleId::new(), start(), priorities(titles)).unwrap()
}

fn titles(cycle: &DuoCycle) -> Vec<&str> {
    cycle
        .priorities()
        .iter()
        .map(|p| p.title.as_str())
        .collect()
}

#[test]
fn a_created_cycle_is_at_version_1_with_its_priorities_in_order() {
    let id = DuoCycleId::new();
    let goal = GoalId::new();
    let mut run = priority("Run a 10K under 60 minutes");
    run.goal = Some(goal);

    let c = DuoCycle::create(id, start(), vec![run.clone(), priority("Ship phase 4")]).unwrap();

    assert_eq!(c.id(), id);
    assert_eq!(c.start(), start());
    assert_eq!(c.version(), 1);
    assert_eq!(c.priorities(), [run, priority("Ship phase 4")]);
}

#[test]
fn creating_with_0_or_4_priorities_fails() {
    for (titles, error) in [
        (&[][..], DuoCycleError::Empty),
        (&["A", "B", "C", "D"][..], DuoCycleError::TooMany),
    ] {
        let result = DuoCycle::create(DuoCycleId::new(), start(), priorities(titles));
        assert_eq!(result, Err(error));
    }
}

#[test]
fn setting_0_or_4_priorities_fails_and_changes_nothing() {
    let mut c = cycle(&["A"]);
    let before = c.clone();

    for (titles, error) in [
        (&[][..], DuoCycleError::Empty),
        (&["A", "B", "C", "D"][..], DuoCycleError::TooMany),
    ] {
        assert_eq!(
            c.set_priorities(priorities(titles), start().monday()),
            Err(error)
        );
    }

    assert_eq!(c, before);
}

#[test]
fn three_priorities_are_accepted() {
    let mut c = cycle(&["A"]);
    c.set_priorities(priorities(&["A", "B", "C"]), start().monday())
        .unwrap();
    assert_eq!(titles(&c), ["A", "B", "C"]);
    assert_eq!(c.version(), 2);
}

#[test]
fn priorities_change_on_the_last_day_of_week_1() {
    let mut c = cycle(&["A"]);
    c.set_priorities(priorities(&["B", "A"]), date(2027, 1, 10))
        .unwrap();
    assert_eq!(titles(&c), ["B", "A"]);
}

#[test]
fn priorities_are_locked_on_the_first_day_of_week_2() {
    let mut c = cycle(&["A", "B"]);
    let before = c.clone();

    for changed in [&["A"][..], &["B", "A"], &["A", "B", "C"], &["A", "Bee"]] {
        assert_eq!(
            c.set_priorities(priorities(changed), date(2027, 1, 11)),
            Err(DuoCycleError::Locked),
            "{changed:?}"
        );
    }

    assert_eq!(c, before);
}

#[test]
fn a_locked_cycle_refuses_a_changed_goal() {
    let mut c = cycle(&["A"]);
    let mut linked = priority("A");
    linked.goal = Some(GoalId::new());

    assert_eq!(
        c.set_priorities(vec![linked], date(2027, 2, 1)),
        Err(DuoCycleError::Locked)
    );
}

#[test]
fn a_locked_cycle_accepts_a_save_that_changes_only_achieved_flags() {
    let mut c = cycle(&["A", "B"]);
    let mut marked = priorities(&["A", "B"]);
    marked[1].achieved = true;

    c.set_priorities(marked.clone(), date(2027, 2, 28)).unwrap();

    assert_eq!(c.priorities(), marked);
    assert_eq!(c.version(), 2);
}

#[test]
fn saving_the_same_priorities_keeps_the_version_even_when_locked() {
    let mut c = cycle(&["A", "B"]);
    for today in [start().monday(), date(2027, 3, 1)] {
        c.set_priorities(priorities(&["A", "B"]), today).unwrap();
        assert_eq!(c.version(), 1);
    }
}

#[test]
fn mark_achieved_works_when_locked_and_counts_only_real_changes() {
    let mut c = cycle(&["A", "B"]);
    assert!(c.is_locked(date(2027, 2, 15)));

    c.mark_achieved(1, true).unwrap();
    c.mark_achieved(1, true).unwrap();

    assert!(!c.priorities()[0].achieved);
    assert!(c.priorities()[1].achieved);
    assert_eq!(c.version(), 2);

    c.mark_achieved(1, false).unwrap();
    assert!(!c.priorities()[1].achieved);
    assert_eq!(c.version(), 3);
}

#[test]
fn mark_achieved_past_the_last_priority_fails() {
    let mut c = cycle(&["A", "B"]);
    assert_eq!(
        c.mark_achieved(2, true),
        Err(DuoCycleError::IndexOutOfRange { index: 2 })
    );
    assert_eq!(c.version(), 1);
}

#[test]
fn a_cycle_moves_until_its_first_day() {
    let (sunday, monday) = (date(2027, 1, 3), start().monday());
    let to = start().plus_weeks(2);

    let mut moved = cycle(&["A"]);
    moved.replan(to, priorities(&["B"]), sunday).unwrap();
    assert_eq!((moved.start(), titles(&moved)), (to, vec!["B"]));
    assert_eq!(moved.version(), 2, "both are one change");
    moved.replan(to, priorities(&["B"]), sunday).unwrap();
    assert_eq!(moved.version(), 2, "nothing changed");

    let mut begun = cycle(&["A"]);
    let before = begun.clone();
    assert_eq!(
        begun.replan(to, priorities(&["B"]), monday),
        Err(DuoCycleError::Begun)
    );
    assert_eq!(begun, before);
    begun.replan(start(), priorities(&["B"]), monday).unwrap();
    assert_eq!(titles(&begun), ["B"], "its first week can still change");
}

#[test]
fn a_cycle_can_be_removed_until_its_first_day() {
    let c = cycle(&["A"]);
    assert_eq!(c.check_ahead(date(2027, 1, 3)), Ok(()));
    for day in [start().monday(), date(2027, 1, 11), date(2028, 1, 1)] {
        assert_eq!(c.check_ahead(day), Err(DuoCycleError::Begun), "{day}");
    }
}

#[test]
fn weeks_are_eight_mondays_in_a_row() {
    let c = cycle(&["A"]);
    let mondays: Vec<NaiveDate> = c.weeks().iter().map(WeekStart::monday).collect();
    assert_eq!(
        mondays,
        [
            date(2027, 1, 4),
            date(2027, 1, 11),
            date(2027, 1, 18),
            date(2027, 1, 25),
            date(2027, 2, 1),
            date(2027, 2, 8),
            date(2027, 2, 15),
            date(2027, 2, 22),
        ]
    );
}

#[test]
fn week_of_counts_from_1_on_the_start_to_8_on_the_56th_day() {
    let c = cycle(&["A"]);
    for (day, week) in [
        (date(2027, 1, 3), None),
        (date(2027, 1, 4), Some(1)),
        (date(2027, 1, 10), Some(1)),
        (date(2027, 1, 11), Some(2)),
        (date(2027, 2, 28), Some(8)),
        (date(2027, 3, 1), None),
    ] {
        assert_eq!(c.week_of(day), week, "{day}");
        assert_eq!(c.contains(day), week.is_some(), "{day}");
    }
}

#[test]
fn a_retry_matches_after_a_save_but_not_with_another_start() {
    let mut stored = cycle(&["A"]);
    let retry = DuoCycle::create(stored.id(), start(), priorities(&["A"])).unwrap();
    stored
        .set_priorities(priorities(&["B"]), start().monday())
        .unwrap();
    let moved = DuoCycle::create(stored.id(), start().plus_weeks(1), priorities(&["A"])).unwrap();

    assert!(stored.matches_creation(&retry));
    assert!(!stored.matches_creation(&moved));
}

#[test]
fn restore_refuses_what_create_refuses() {
    assert_eq!(
        DuoCycle::restore(DuoCycleId::new(), start(), vec![], 4),
        Err(DuoCycleError::Empty)
    );
}
