use chrono::NaiveDate;
use domain::{Action, ActionError, ActionId, ActionState, Priority, Title};

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn open_action(do_date: NaiveDate) -> Action {
    Action::create(
        ActionId::new(),
        Title::parse("Buy coffee").unwrap(),
        do_date,
        Priority::Quick,
    )
}

/// Every field a caller can read, so a test can assert that nothing changed.
fn fields(a: &Action) -> (ActionId, Title, NaiveDate, Priority, ActionState) {
    (
        a.id(),
        a.title().clone(),
        a.do_date(),
        a.priority(),
        a.state(),
    )
}

#[test]
fn a_created_action_is_open_with_the_given_fields() {
    let id = ActionId::new();
    let a = Action::create(
        id,
        Title::parse("Call bank").unwrap(),
        date(2027, 1, 11),
        Priority::Urgent,
    );
    assert_eq!(
        fields(&a),
        (
            id,
            Title::parse("Call bank").unwrap(),
            date(2027, 1, 11),
            Priority::Urgent,
            ActionState::Open
        )
    );
}

#[test]
fn a_restored_action_keeps_its_stored_fields() {
    let id = ActionId::new();
    let done = ActionState::Done {
        completed_on: date(2027, 1, 9),
    };
    let a = Action::restore(
        id,
        Title::parse("Call bank").unwrap(),
        date(2027, 1, 11),
        Priority::P3,
        done,
    );
    assert_eq!(
        fields(&a),
        (
            id,
            Title::parse("Call bank").unwrap(),
            date(2027, 1, 11),
            Priority::P3,
            done
        )
    );
}

#[test]
fn rescheduling_an_open_action_moves_its_do_date() {
    let mut a = open_action(date(2027, 1, 11));
    assert_eq!(a.reschedule(date(2027, 1, 12)), Ok(()));
    assert_eq!(a.do_date(), date(2027, 1, 12));
    assert_eq!(a.state(), ActionState::Open);
}

#[test]
fn rescheduling_to_the_same_date_changes_nothing() {
    let mut a = open_action(date(2027, 1, 11));
    let before = fields(&a);
    assert_eq!(a.reschedule(date(2027, 1, 11)), Ok(()));
    assert_eq!(fields(&a), before);
}

#[test]
fn rescheduling_a_done_action_fails_and_keeps_its_do_date() {
    let mut a = open_action(date(2027, 1, 11));
    a.complete(date(2027, 1, 11));
    assert_eq!(
        a.reschedule(date(2027, 1, 12)),
        Err(ActionError::AlreadyDone)
    );
    assert_eq!(a.do_date(), date(2027, 1, 11));
}

#[test]
fn completing_marks_the_action_done_on_that_date() {
    let mut a = open_action(date(2027, 1, 11));
    a.complete(date(2027, 1, 11));
    assert_eq!(
        a.state(),
        ActionState::Done {
            completed_on: date(2027, 1, 11)
        }
    );
}

#[test]
fn completing_twice_keeps_the_first_completion_date() {
    let mut a = open_action(date(2027, 1, 11));
    a.complete(date(2027, 1, 11));
    a.complete(date(2027, 1, 12));
    assert_eq!(
        a.state(),
        ActionState::Done {
            completed_on: date(2027, 1, 11)
        }
    );
}

#[test]
fn reopening_a_done_action_makes_it_open_with_the_same_do_date() {
    let mut a = open_action(date(2027, 1, 10));
    a.complete(date(2027, 1, 11));
    a.reopen();
    assert_eq!(a.state(), ActionState::Open);
    assert_eq!(a.do_date(), date(2027, 1, 10));
}

#[test]
fn reopening_an_open_action_changes_nothing() {
    let mut a = open_action(date(2027, 1, 11));
    let before = fields(&a);
    a.reopen();
    assert_eq!(fields(&a), before);
}

#[test]
fn priorities_sort_in_focus_zone_order() {
    let mut priorities = vec![
        Priority::Reminder,
        Priority::P4,
        Priority::Quick,
        Priority::P1,
        Priority::Scheduled,
        Priority::P3,
        Priority::Urgent,
        Priority::P2,
    ];
    priorities.sort();
    assert_eq!(
        priorities,
        [
            Priority::Urgent,
            Priority::Scheduled,
            Priority::P1,
            Priority::P2,
            Priority::P3,
            Priority::P4,
            Priority::Quick,
            Priority::Reminder,
        ]
    );
}

#[test]
fn a_create_with_the_same_fields_matches_even_after_completion() {
    let mut stored = open_action(date(2027, 1, 11));
    let retry = stored.clone();
    stored.complete(date(2027, 1, 11));
    assert!(stored.matches_creation(&retry));
}

#[test]
fn a_create_that_differs_in_any_creation_field_does_not_match() {
    let stored = open_action(date(2027, 1, 11));
    let with = |title: &str, do_date, priority| {
        Action::create(stored.id(), Title::parse(title).unwrap(), do_date, priority)
    };
    for other in [
        with("Buy tea", date(2027, 1, 11), Priority::Quick),
        with("Buy coffee", date(2027, 1, 12), Priority::Quick),
        with("Buy coffee", date(2027, 1, 11), Priority::P1),
        open_action(date(2027, 1, 11)),
    ] {
        assert!(!stored.matches_creation(&other), "{other:?}");
    }
}
