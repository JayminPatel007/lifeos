use chrono::NaiveDate;
use domain::{
    Action, ActionError, ActionGroup, ActionId, ActionLink, ActionState, DailyEntry, Priority,
    SharedChange, Title, Was,
};

fn day(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, 1, day).unwrap()
}

const TODAY: u32 = 28;

fn action(title: &str, due: u32) -> Action {
    let title = Title::parse(title).unwrap();
    Action::create(
        ActionId::new(),
        title,
        day(due),
        Priority::P2,
        ActionLink::None,
    )
}

fn entry(date: u32, success: &[&Action]) -> DailyEntry {
    let ids = success.iter().map(|action| action.id()).collect();
    DailyEntry::restore(day(date), ids, "A good day", 4).unwrap()
}

fn to(date: u32) -> SharedChange {
    SharedChange::Move {
        to: day(date),
        today: day(TODAY),
    }
}

/// What the group says of its Actions and days, but for the versions.
fn shown(group: &ActionGroup) -> String {
    let actions: Vec<_> = (group.actions.iter())
        .map(|a| (a.do_date(), a.state(), a.passed_days().clone()))
        .collect();
    let days: Vec<_> = (group.entries.iter())
        .map(|entry| (entry.date(), entry.success().to_vec()))
        .collect();
    format!("{actions:?} {days:?}")
}

#[test]
fn each_star_that_a_move_takes_comes_back_in_its_place() {
    let (first, second, third) = (action("A", TODAY), action("B", TODAY), action("C", TODAY));
    let late = action("Late", 26);
    let group = ActionGroup {
        entries: vec![
            entry(26, &[&late]),
            entry(TODAY, &[&first, &second, &third]),
        ],
        actions: vec![third.clone(), late.clone(), first.clone()],
    };

    let (moved, before) = group.changed(to(30)).unwrap();

    assert!(moved.actions.iter().all(|a| a.do_date() == day(30)));
    assert_eq!(moved.entries[1].success(), [second.id()]);
    // The day that had passed keeps its record.
    assert_eq!(moved.entries[0].success(), [late.id()]);
    let stars: Vec<_> = before.iter().map(|before| before.star).collect();
    assert_eq!(stars, [Some(2), None, Some(0)]);

    let back = moved.taken_back(&before, None, day(TODAY)).unwrap();
    assert_eq!(shown(&back), shown(&group));
}

#[test]
fn what_is_already_so_is_not_part_of_the_change() {
    let (here, there) = (action("Here", 30), action("There", TODAY));
    let mut done = action("Done", TODAY);
    done.complete(day(27));
    let group = |actions: &[&Action]| ActionGroup {
        actions: actions.iter().map(|action| (*action).clone()).collect(),
        entries: vec![],
    };

    let (_, before) = group(&[&here, &there]).changed(to(30)).unwrap();
    assert_eq!(before.len(), 1);
    assert_eq!(
        (before[0].id, before[0].was),
        (there.id(), Was::On(day(TODAY)))
    );

    let complete = SharedChange::Complete { on: day(TODAY) };
    let (all, before) = group(&[&done, &there]).changed(complete).unwrap();
    assert_eq!((before.len(), before[0].id), (1, there.id()));
    let completed_on = day(27);
    assert_eq!(all.actions[0].state(), ActionState::Done { completed_on });
}

#[test]
fn one_that_cannot_change_stops_all_of_them() {
    let mut done = action("Call Mum", TODAY);
    done.complete(day(TODAY));
    let group = ActionGroup {
        actions: vec![action("Open", TODAY), done],
        entries: vec![],
    };
    // Also on the day that it is on already.
    for change in [to(30), to(TODAY), SharedChange::Drop { on: day(TODAY) }] {
        let refused = group.changed(change).unwrap_err();
        assert_eq!(refused.title.as_str(), "Call Mum");
        assert_eq!(refused.reason, ActionError::AlreadyDone);
    }
}

#[test]
fn a_completion_and_a_drop_go_back_to_what_was_there() {
    let mut waits = action("Waits", TODAY);
    waits.wait(day(20)).unwrap();
    let open = action("Open", TODAY);
    let group = ActionGroup {
        entries: vec![entry(TODAY, &[&open, &waits])],
        actions: vec![waits, open],
    };
    for (change, stars) in [
        (SharedChange::Complete { on: day(TODAY) }, 2),
        (SharedChange::Drop { on: day(TODAY) }, 0),
    ] {
        let (changed, before) = group.changed(change).unwrap();
        assert_eq!(changed.entries[0].success().len(), stars);
        assert_eq!(changed.actions[0].waiting_since(), None);

        let back = changed.taken_back(&before, None, day(TODAY)).unwrap();
        assert_eq!(shown(&back), shown(&group));
        assert_eq!(back.actions[0].waiting_since(), Some(day(20)));
    }
}

#[test]
fn a_late_completion_that_was_corrected_gets_its_day_back() {
    let mut late = action("Late", 26);
    late.complete(day(27));
    let group = ActionGroup {
        actions: vec![late],
        entries: vec![],
    };
    let on = day(26);
    let (corrected, before) = group.changed(SharedChange::Complete { on }).unwrap();
    assert_eq!(
        corrected.actions[0].state(),
        ActionState::Done { completed_on: on }
    );
    let back = corrected.taken_back(&before, None, day(TODAY)).unwrap();
    assert_eq!(shown(&back), shown(&group));
}

#[test]
fn what_was_done_elsewhere_meanwhile_does_not_move_back() {
    let group = ActionGroup {
        actions: vec![action("Call Mum", 26)],
        entries: vec![],
    };
    let (mut moved, before) = group.changed(to(30)).unwrap();
    moved.actions[0].complete(day(TODAY));

    let refused = moved.taken_back(&before, None, day(TODAY)).unwrap_err();

    assert_eq!(refused.reason, ActionError::AlreadyDone);
}

#[test]
fn an_action_that_changed_since_does_not_go_back() {
    let (call, run) = (action("Call Mum", TODAY), action("Run", TODAY));
    let group = ActionGroup {
        actions: vec![call.clone(), run.clone()],
        entries: vec![entry(TODAY, &[&call]), entry(30, &[])],
    };
    let refuses = |now: &ActionGroup, before: &[_], change| {
        let refused = now
            .taken_back(before, Some(change), day(TODAY))
            .unwrap_err();
        assert_eq!(
            refused.to_string(),
            "“Run”: it changed after that, so it cannot go back"
        );
    };
    for change in [
        to(30),
        SharedChange::Complete { on: day(TODAY) },
        SharedChange::Drop { on: day(TODAY) },
    ] {
        let (changed, before) = group.changed(change).unwrap();
        let back = changed.taken_back(&before, Some(change), day(TODAY));
        assert_eq!(shown(&back.unwrap()), shown(&group));

        // Someone brought it back, or did something else with it.
        let mut now = changed.clone();
        now.actions[1] = run.clone();
        refuses(&now, &before, change);
        now.actions[1].complete(day(27));
        refuses(&now, &before, change);
    }

    let (mut moved, before) = group.changed(to(30)).unwrap();
    moved.entries[1] = entry(30, &[&moved.actions[1]]);
    refuses(&moved, &before, to(30));
}
