use chrono::NaiveDate;
use domain::{Action, ActionId, ActionLink, DailyEntry, DailyEntryError, Priority, Title};

fn date(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, 1, d).unwrap()
}

fn action_on(day: NaiveDate) -> Action {
    Action::create(
        ActionId::new(),
        Title::parse("Write the plan").unwrap(),
        day,
        Priority::P1,
        ActionLink::None,
    )
}

fn today() -> NaiveDate {
    date(11)
}

#[test]
fn a_date_never_saved_is_empty_at_version_0() {
    let entry = DailyEntry::empty(today());
    assert_eq!(entry.date(), today());
    assert!(entry.success().is_empty());
    assert_eq!(entry.reflection(), "");
    assert_eq!(entry.version(), 0);
}

#[test]
fn stars_keep_the_order_they_were_starred_in() {
    let (a, b, c) = (action_on(today()), action_on(today()), action_on(today()));
    let mut entry = DailyEntry::empty(today());

    for action in [&b, &c, &a] {
        entry.star(action).unwrap();
    }

    assert_eq!(entry.success(), [b.id(), c.id(), a.id()]);
    assert_eq!(entry.version(), 3);
}

#[test]
fn a_fourth_star_is_too_many_and_changes_nothing() {
    let mut entry = DailyEntry::empty(today());
    for _ in 0..3 {
        entry.star(&action_on(today())).unwrap();
    }
    let three = entry.clone();

    assert_eq!(
        entry.star(&action_on(today())),
        Err(DailyEntryError::TooMany)
    );
    assert_eq!(entry, three);
}

#[test]
fn starring_an_action_on_another_day_is_the_wrong_day() {
    let tomorrow = action_on(date(12));
    let mut entry = DailyEntry::empty(today());

    assert_eq!(
        entry.star(&tomorrow),
        Err(DailyEntryError::WrongDay {
            action: tomorrow.id(),
            do_date: date(12)
        })
    );
    assert_eq!(entry, DailyEntry::empty(today()));
}

#[test]
fn starring_twice_keeps_one_star_and_one_version() {
    let action = action_on(today());
    let mut entry = DailyEntry::empty(today());

    entry.star(&action).unwrap();
    entry.star(&action).unwrap();

    assert_eq!(entry.success(), [action.id()]);
    assert_eq!(entry.version(), 1);
}

#[test]
fn starring_a_starred_action_when_full_is_not_too_many() {
    let first = action_on(today());
    let mut entry = DailyEntry::empty(today());
    entry.star(&first).unwrap();
    entry.star(&action_on(today())).unwrap();
    entry.star(&action_on(today())).unwrap();

    assert_eq!(entry.star(&first), Ok(()));
    assert_eq!(entry.version(), 3);
}

#[test]
fn a_done_action_on_the_day_can_be_starred() {
    let mut action = action_on(today());
    action.complete(today());
    let mut entry = DailyEntry::empty(today());

    entry.star(&action).unwrap();

    assert_eq!(entry.success(), [action.id()]);
}

#[test]
fn unstar_removes_the_star_and_keeps_the_others_in_order() {
    let (a, b, c) = (action_on(today()), action_on(today()), action_on(today()));
    let mut entry = DailyEntry::empty(today());
    for action in [&a, &b, &c] {
        entry.star(action).unwrap();
    }

    entry.unstar(b.id());

    assert_eq!(entry.success(), [a.id(), c.id()]);
    assert_eq!(entry.version(), 4);
}

#[test]
fn unstarring_an_action_that_is_not_starred_changes_nothing() {
    let mut entry = DailyEntry::empty(today());
    entry.star(&action_on(today())).unwrap();
    let before = entry.clone();

    entry.unstar(ActionId::new());

    assert_eq!(entry, before);
}

#[test]
fn a_moved_action_loses_its_star_and_one_still_on_the_day_keeps_it() {
    let mut action = action_on(today());
    let mut entry = DailyEntry::empty(today());
    entry.star(&action).unwrap();

    entry.unstar_if_gone(&action);
    assert_eq!(entry.success(), [action.id()]);
    assert_eq!(entry.version(), 1);

    action.reschedule(date(12), today()).unwrap();
    entry.unstar_if_gone(&action);
    assert!(entry.success().is_empty());
    assert_eq!(entry.version(), 2);
}

#[test]
fn an_action_dropped_that_day_loses_its_star_and_cannot_get_one() {
    let mut action = action_on(today());
    let mut entry = DailyEntry::empty(today());
    entry.star(&action).unwrap();

    action.drop_on(today()).unwrap();
    entry.unstar_if_gone(&action);

    assert!(entry.success().is_empty());
    assert_eq!(
        entry.star(&action),
        Err(DailyEntryError::Dropped(action.id()))
    );
}

#[test]
fn an_action_dropped_after_the_day_keeps_its_star_and_the_entry_can_still_be_saved() {
    let mut action = action_on(today());
    let mut entry = DailyEntry::empty(today());
    entry.star(&action).unwrap();

    action.drop_on(date(12)).unwrap();
    entry.unstar_if_gone(&action);
    entry
        .replace(&[action.clone()], "Too much planned.")
        .unwrap();

    assert_eq!(entry.success(), [action.id()]);
}

#[test]
fn an_action_moved_after_the_day_keeps_its_star_and_the_entry_can_still_be_saved() {
    let mut action = action_on(today());
    let mut entry = DailyEntry::empty(today());
    entry.star(&action).unwrap();

    action.reschedule(date(12), date(12)).unwrap();
    entry.unstar_if_gone(&action);
    entry
        .replace(std::slice::from_ref(&action), "The run was too long.")
        .unwrap();

    assert_eq!(entry.success(), [action.id()]);
    assert_eq!(entry.reflection(), "The run was too long.");
}

#[test]
fn the_reflection_is_trimmed_and_only_a_change_counts_a_version() {
    let mut entry = DailyEntry::empty(today());

    entry.reflect("  Good run, slow start. \n");
    entry.reflect("Good run, slow start.");

    assert_eq!(entry.reflection(), "Good run, slow start.");
    assert_eq!(entry.version(), 1);
    entry.reflect("   ");
    assert_eq!(entry.reflection(), "");
    assert_eq!(entry.version(), 2);
}

#[test]
fn replace_sets_stars_and_reflection_as_one_version() {
    let (a, b) = (action_on(today()), action_on(today()));
    let mut entry = DailyEntry::empty(today());

    entry
        .replace(&[b.clone(), a.clone(), b.clone()], " Good run ")
        .unwrap();

    assert_eq!(entry.success(), [b.id(), a.id()]);
    assert_eq!(entry.reflection(), "Good run");
    assert_eq!(entry.version(), 1);
}

#[test]
fn replacing_with_the_same_content_keeps_the_version() {
    let a = action_on(today());
    let mut entry = DailyEntry::empty(today());
    entry.replace(std::slice::from_ref(&a), "Good run").unwrap();

    entry.replace(&[a], " Good run ").unwrap();

    assert_eq!(entry.version(), 1);
}

#[test]
fn replacing_with_an_empty_entry_at_version_0_changes_nothing() {
    let mut entry = DailyEntry::empty(today());
    entry.replace(&[], "  ").unwrap();
    assert_eq!(entry, DailyEntry::empty(today()));
}

#[test]
fn a_bad_replace_changes_nothing() {
    let a = action_on(today());
    let mut entry = DailyEntry::empty(today());
    entry.replace(std::slice::from_ref(&a), "Good run").unwrap();
    let before = entry.clone();
    let four: Vec<Action> = (0..4).map(|_| action_on(today())).collect();
    let tomorrow = action_on(date(12));

    assert_eq!(entry.replace(&four, "x"), Err(DailyEntryError::TooMany));
    assert!(matches!(
        entry.replace(&[a, tomorrow], "x"),
        Err(DailyEntryError::WrongDay { .. })
    ));
    assert_eq!(entry, before);
}

#[test]
fn restore_refuses_four_stars_and_a_repeated_star() {
    let ids: Vec<ActionId> = (0..4).map(|_| ActionId::new()).collect();

    assert_eq!(
        DailyEntry::restore(today(), ids.clone(), "", 4),
        Err(DailyEntryError::TooMany)
    );
    assert_eq!(
        DailyEntry::restore(today(), vec![ids[0], ids[1], ids[0]], "", 3),
        Err(DailyEntryError::Repeated(ids[0]))
    );
    let restored = DailyEntry::restore(today(), ids[..3].to_vec(), " Done ", 3).unwrap();
    assert_eq!(restored.success(), &ids[..3]);
    assert_eq!(restored.reflection(), "Done");
    assert_eq!(restored.version(), 3);
}
