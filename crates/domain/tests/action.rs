use std::collections::BTreeSet;

use chrono::NaiveDate;
use domain::{
    Action, ActionDetails, ActionError, ActionId, ActionLink, ActionState, NeuroBitId, PersonId,
    Priority, ProjectId, Title, TopicSet,
};

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn open_action(do_date: NaiveDate) -> Action {
    Action::create(
        ActionId::new(),
        Title::parse("Buy coffee").unwrap(),
        do_date,
        Priority::Quick,
        ActionLink::None,
    )
}

/// Every field a caller can read, so a test can assert that nothing changed.
fn fields(
    a: &Action,
) -> (
    ActionId,
    Title,
    NaiveDate,
    Priority,
    ActionState,
    ActionLink,
) {
    (
        a.id(),
        a.title().clone(),
        a.do_date(),
        a.priority(),
        a.state(),
        a.link(),
    )
}

#[test]
fn a_created_action_is_open_with_the_given_fields() {
    let id = ActionId::new();
    let link = ActionLink::Project(ProjectId::new());
    let a = Action::create(
        id,
        Title::parse("Call bank").unwrap(),
        date(2027, 1, 11),
        Priority::Urgent,
        link,
    );
    assert_eq!(
        fields(&a),
        (
            id,
            Title::parse("Call bank").unwrap(),
            date(2027, 1, 11),
            Priority::Urgent,
            ActionState::Open,
            link
        )
    );
}

#[test]
fn a_note_is_trimmed_and_stays_whatever_becomes_of_the_action() {
    let mut a = open_action(date(2027, 1, 11));
    assert_eq!(a.note(), "");

    a.set_note("  Ask about:\n- pricing \n");
    a.reschedule(date(2027, 1, 12), date(2027, 1, 11)).unwrap();
    a.drop_on(date(2027, 1, 11)).unwrap();
    a.reopen();
    a.complete(date(2027, 1, 12));
    assert_eq!(a.note(), "Ask about:\n- pricing");

    a.set_note(" \n ");
    assert_eq!(a.note(), "");
}

#[test]
fn an_action_keeps_the_person_it_is_about_and_a_retry_names_the_same_one() {
    let mut a = open_action(date(2027, 1, 11));
    let without = a.clone();
    let priya = PersonId::new();
    assert_eq!(a.person(), None);

    a.set_person(Some(priya));
    assert!(!a.matches_creation(&without));
    assert!(a.matches_creation(&a.clone()));
    a.drop_on(date(2027, 1, 11)).unwrap();
    a.reopen();
    a.complete(date(2027, 1, 11));
    assert_eq!(a.person(), Some(priya));

    a.set_person(None);
    assert_eq!(a.person(), None);
}

#[test]
fn an_action_waits_from_the_first_day_until_it_stops() {
    let (monday, tuesday) = (date(2027, 1, 11), date(2027, 1, 12));
    let mut a = open_action(monday);
    assert_eq!(a.waiting_since(), None);

    a.wait(tuesday).unwrap();
    a.wait(date(2027, 1, 20)).unwrap();
    assert_eq!(a.waiting_since(), Some(tuesday), "it waits already");
    a.wait(monday).unwrap();
    assert_eq!(a.waiting_since(), Some(monday), "it began before");
    a.reschedule(tuesday, monday).unwrap();
    assert_eq!(a.waiting_since(), Some(monday), "a move keeps it");

    a.stop_waiting();
    assert_eq!(a.waiting_since(), None);
}

#[test]
fn only_an_open_action_waits() {
    let day = date(2027, 1, 11);
    let mut a = open_action(day);
    a.wait(day).unwrap();

    a.complete(day);
    assert_eq!(a.waiting_since(), None);
    assert_eq!(a.wait(day), Err(ActionError::AlreadyDone));
    a.reopen();
    assert_eq!(a.waiting_since(), Some(day), "as it was before");
    a.drop_on(day).unwrap();
    assert_eq!(a.waiting_since(), None);
    assert_eq!(a.wait(day), Err(ActionError::Dropped));
}

#[test]
fn a_deadline_stays_when_the_do_date_goes_past_it() {
    let (monday, friday) = (date(2027, 1, 11), date(2027, 1, 15));
    let mut a = open_action(monday);
    a.set_deadline(Some(friday));

    a.reschedule(date(2027, 1, 18), monday).unwrap();
    assert_eq!(a.deadline(), Some(friday));
    a.complete(date(2027, 1, 18));
    a.set_deadline(None);
    assert_eq!(a.deadline(), None);
}

#[test]
fn a_restored_action_keeps_its_stored_fields() {
    let id = ActionId::new();
    let done = ActionState::Done {
        completed_on: date(2027, 1, 9),
    };
    let link = ActionLink::Project(ProjectId::new());
    let a = Action::restore(
        id,
        Title::parse("Call bank").unwrap(),
        date(2027, 1, 11),
        Priority::P3,
        done,
        link,
        None,
        TopicSet::empty(),
        None,
        BTreeSet::new(),
        ActionDetails::default(),
    );
    assert_eq!(
        fields(&a),
        (
            id,
            Title::parse("Call bank").unwrap(),
            date(2027, 1, 11),
            Priority::P3,
            done,
            link
        )
    );
}

#[test]
fn rescheduling_an_open_action_moves_its_do_date() {
    let mut a = open_action(date(2027, 1, 11));
    assert_eq!(a.reschedule(date(2027, 1, 12), date(2027, 1, 11)), Ok(()));
    assert_eq!(a.do_date(), date(2027, 1, 12));
    assert_eq!(a.state(), ActionState::Open);
}

#[test]
fn rescheduling_to_the_same_date_changes_nothing() {
    let mut a = open_action(date(2027, 1, 11));
    let before = fields(&a);
    assert_eq!(a.reschedule(date(2027, 1, 11), date(2027, 1, 11)), Ok(()));
    assert_eq!(fields(&a), before);
}

#[test]
fn rescheduling_a_done_action_fails_and_keeps_its_do_date() {
    let mut a = open_action(date(2027, 1, 11));
    a.complete(date(2027, 1, 11));
    assert_eq!(
        a.reschedule(date(2027, 1, 12), date(2027, 1, 11)),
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
fn completing_twice_keeps_the_earlier_completion_date() {
    for (first, second) in [(11, 12), (12, 11)] {
        let mut a = open_action(date(2027, 1, 11));
        a.complete(date(2027, 1, first));
        a.complete(date(2027, 1, second));
        assert_eq!(
            a.state(),
            ActionState::Done {
                completed_on: date(2027, 1, 11)
            }
        );
    }
}

#[test]
fn an_action_is_done_by_its_completion_date_and_every_day_after() {
    let mut a = open_action(date(2027, 1, 11));
    assert!(!a.is_done_by(date(2027, 1, 12)));
    a.complete(date(2027, 1, 12));
    let done_by = [11, 12, 13].map(|d| a.is_done_by(date(2027, 1, d)));
    assert_eq!(done_by, [false, true, true]);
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
fn dropping_lets_an_open_action_go_and_keeps_everything_else() {
    let mut a = open_action(date(2027, 1, 8));
    let (id, title, do_date, priority, _, link) = fields(&a);
    assert_eq!(a.drop_on(date(2027, 1, 11)), Ok(()));
    let dropped = ActionState::Dropped {
        dropped_on: date(2027, 1, 11),
    };
    assert_eq!(fields(&a), (id, title, do_date, priority, dropped, link));
}

#[test]
fn dropping_twice_keeps_the_first_day() {
    let mut a = open_action(date(2027, 1, 11));
    a.drop_on(date(2027, 1, 11)).unwrap();
    assert_eq!(a.drop_on(date(2027, 1, 12)), Ok(()));
    assert_eq!(
        a.state(),
        ActionState::Dropped {
            dropped_on: date(2027, 1, 11)
        }
    );
}

#[test]
fn a_done_action_cannot_be_dropped_so_what_was_done_stays() {
    let mut a = open_action(date(2027, 1, 11));
    a.complete(date(2027, 1, 11));
    let before = fields(&a);
    assert_eq!(a.drop_on(date(2027, 1, 11)), Err(ActionError::AlreadyDone));
    assert_eq!(fields(&a), before);
}

#[test]
fn reopening_a_dropped_action_brings_it_back_as_it_was() {
    let mut a = open_action(date(2027, 1, 10));
    let before = fields(&a);
    a.drop_on(date(2027, 1, 11)).unwrap();
    a.reopen();
    assert_eq!(fields(&a), before);
}

#[test]
fn a_dropped_action_cannot_be_moved_but_can_be_done_after_all() {
    let mut a = open_action(date(2027, 1, 11));
    a.drop_on(date(2027, 1, 11)).unwrap();
    assert_eq!(
        a.reschedule(date(2027, 1, 12), date(2027, 1, 11)),
        Err(ActionError::Dropped)
    );
    assert_eq!(a.do_date(), date(2027, 1, 11));

    a.complete(date(2027, 1, 12));
    assert_eq!(
        a.state(),
        ActionState::Done {
            completed_on: date(2027, 1, 12)
        }
    );
}

#[test]
fn a_dropped_action_stays_on_a_day_that_had_passed_and_leaves_any_other() {
    let day = date(2027, 1, 11);
    let dropped_on = |on| {
        let mut a = open_action(day);
        a.drop_on(on).unwrap();
        a
    };
    assert!(open_action(day).is_on(day));
    assert!(!open_action(day).is_on(date(2027, 1, 12)));
    assert!(!dropped_on(date(2027, 1, 10)).is_on(day), "before its day");
    assert!(!dropped_on(day).is_on(day), "on its day");
    assert!(dropped_on(date(2027, 1, 12)).is_on(day), "after its day");
}

#[test]
fn moving_an_action_before_its_day_has_passed_is_a_change_of_plan() {
    let (day, next) = (date(2027, 1, 11), date(2027, 1, 12));
    for today in [date(2027, 1, 10), day] {
        let mut a = open_action(day);
        a.reschedule(next, today).unwrap();
        assert!(!a.is_on(day), "moved on {today}");
        assert!(a.is_on(next));
        assert!(a.passed_days().is_empty());
    }
}

#[test]
fn every_day_that_passed_keeps_an_action_moved_after_it() {
    let (monday, wednesday) = (date(2027, 1, 11), date(2027, 1, 13));
    let mut a = open_action(monday);
    a.reschedule(wednesday, date(2027, 1, 12)).unwrap();
    // Left open on Wednesday too.
    a.reschedule(date(2027, 1, 20), date(2027, 1, 14)).unwrap();

    let on: Vec<_> = (11..=20).filter(|d| a.is_on(date(2027, 1, *d))).collect();
    assert_eq!(on, [11, 13, 20]);

    a.drop_on(date(2027, 1, 15)).unwrap();
    assert!(a.is_on(monday) && a.is_on(wednesday));
    assert!(!a.is_on(date(2027, 1, 20)));
}

#[test]
fn moving_back_to_a_day_that_kept_the_action_undoes_the_move() {
    let (friday, monday) = (date(2027, 1, 8), date(2027, 1, 11));
    let mut a = open_action(friday);
    a.reschedule(monday, monday).unwrap();
    a.reschedule(friday, monday).unwrap();
    assert_eq!(a.do_date(), friday);
    assert!(a.passed_days().is_empty());
    assert!(a.is_on(friday) && !a.is_on(monday));
}

#[test]
fn renaming_and_prioritizing_change_only_that_in_every_state() {
    let end: [fn(&mut Action); 3] = [
        |_| {},
        |a| a.complete(date(2027, 1, 11)),
        |a| a.drop_on(date(2027, 1, 11)).unwrap(),
    ];
    for end in end {
        let mut a = open_action(date(2027, 1, 11));
        end(&mut a);
        let (id, _, do_date, _, state, link) = fields(&a);
        a.rename(Title::parse("Buy tea").unwrap());
        a.prioritize(Priority::P1);
        let title = Title::parse("Buy tea").unwrap();
        assert_eq!(fields(&a), (id, title, do_date, Priority::P1, state, link));
    }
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
    let with = |title: &str, do_date, priority, link| {
        Action::create(
            stored.id(),
            Title::parse(title).unwrap(),
            do_date,
            priority,
            link,
        )
    };
    let none = ActionLink::None;
    for other in [
        with("Buy tea", date(2027, 1, 11), Priority::Quick, none),
        with("Buy coffee", date(2027, 1, 12), Priority::Quick, none),
        with("Buy coffee", date(2027, 1, 11), Priority::P1, none),
        with(
            "Buy coffee",
            date(2027, 1, 11),
            Priority::Quick,
            ActionLink::Project(ProjectId::new()),
        ),
        open_action(date(2027, 1, 11)),
    ] {
        assert!(!stored.matches_creation(&other), "{other:?}");
    }
}

#[test]
fn an_action_keeps_its_neurobit_when_moved_done_dropped_and_reopened() {
    let mut a = open_action(date(2027, 1, 11));
    assert_eq!(a.neurobit(), None, "a new Action has none");
    let note = NeuroBitId::new();
    let project = ActionLink::Project(ProjectId::new());

    a.use_neurobit(Some(note));
    a.link_to(project);
    a.reschedule(date(2027, 1, 13), date(2027, 1, 12)).unwrap();
    assert_eq!(a.neurobit(), Some(note));
    a.complete(date(2027, 1, 13));
    assert_eq!(a.neurobit(), Some(note));
    a.reopen();
    a.drop_on(date(2027, 1, 13)).unwrap();
    assert_eq!(a.neurobit(), Some(note));

    a.use_neurobit(None);
    assert_eq!((a.neurobit(), a.link()), (None, project));
}

#[test]
fn a_create_with_another_neurobit_does_not_match() {
    let mut stored = open_action(date(2027, 1, 11));
    stored.use_neurobit(Some(NeuroBitId::new()));
    let mut other = stored.clone();
    assert!(stored.matches_creation(&other));
    other.use_neurobit(None);
    assert!(!stored.matches_creation(&other));
}

#[test]
fn a_create_with_the_same_project_matches() {
    let project = ActionLink::Project(ProjectId::new());
    let mut stored = open_action(date(2027, 1, 11));
    stored.link_to(project);
    let retry = stored.clone();
    assert!(stored.matches_creation(&retry));
}

#[test]
fn linking_an_open_action_sets_and_clears_its_project() {
    let mut a = open_action(date(2027, 1, 11));
    let project = ActionLink::Project(ProjectId::new());

    a.link_to(project);
    assert_eq!(a.link(), project);
    assert_eq!(a.state(), ActionState::Open);

    a.link_to(ActionLink::None);
    assert_eq!(a.link(), ActionLink::None);
}

#[test]
fn linking_a_done_action_changes_only_its_link() {
    let mut a = open_action(date(2027, 1, 11));
    a.complete(date(2027, 1, 11));
    let project = ActionLink::Project(ProjectId::new());
    let (id, title, do_date, priority, state, _) = fields(&a);

    a.link_to(project);

    assert_eq!(fields(&a), (id, title, do_date, priority, state, project));
}

#[test]
fn linking_to_the_current_link_changes_nothing() {
    let mut a = open_action(date(2027, 1, 11));
    a.link_to(ActionLink::Project(ProjectId::new()));
    let before = fields(&a);
    a.link_to(a.link());
    assert_eq!(fields(&a), before);
}
