use chrono::NaiveDate;
use domain::{
    ActionId, ActionLink, ActionState, Activity, AspirationDashboard, Goal, GoalId, GoalStatus,
    LifeAspiration, LifeAspirationId, MonthDayError, OpenActionCounts, Priority, Routine,
    RoutineDays, RoutineDaysError, RoutineError, RoutineId, RoutineStatus, Title, TopicSet,
    Weekdays, WeekdaysError,
};

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn routine(goal: GoalId, title: &str) -> Routine {
    Routine::create(
        RoutineId::new(),
        Some(goal),
        Title::parse(title).unwrap(),
        RoutineDays::NONE,
        None,
        date(2027, 1, 4),
    )
}

#[test]
fn a_created_routine_is_active_with_the_given_fields() {
    let id = RoutineId::new();
    let goal = GoalId::new();
    let r = Routine::create(
        id,
        Some(goal),
        Title::parse("Morning run").unwrap(),
        RoutineDays::NONE,
        None,
        date(2027, 1, 4),
    );
    assert_eq!(r.created_on(), date(2027, 1, 4));
    assert_eq!(r.id(), id);
    assert_eq!(r.goal(), Some(goal));
    assert_eq!(r.title().as_str(), "Morning run");
    assert_eq!(r.status(), RoutineStatus::Active);
}

#[test]
fn a_dropped_routine_comes_back_only_as_active() {
    use RoutineStatus::{Active, Dropped, Paused};
    let mut r = routine(GoalId::new(), "Morning run");
    for to in [Paused, Active, Dropped, Active, Paused, Dropped] {
        // The second is a retry.
        for _ in 0..2 {
            r.change_status(to).unwrap();
            assert_eq!(r.status(), to);
        }
    }

    let refused = RoutineError::InvalidTransition {
        from: Dropped,
        to: Paused,
    };
    assert_eq!(r.change_status(Paused), Err(refused));

    let never = RoutineError::NeverDropped(Dropped);
    assert_eq!(r.take_back_drop(Dropped), Err(never));
    r.take_back_drop(Paused).unwrap();
    assert_eq!(r.status(), Paused);
    r.take_back_drop(Active).unwrap();
    assert_eq!(r.status(), Paused, "it is no longer dropped");
}

#[test]
fn action_for_makes_an_open_action_linked_to_the_routine_and_dated_today() {
    let r = routine(GoalId::new(), "Morning run");
    let id = ActionId::new();
    let today = date(2027, 1, 11);

    let action = r.action_for(id, today, Priority::P2).unwrap();

    assert_eq!(action.id(), id);
    assert_eq!(action.title().as_str(), "Morning run");
    assert_eq!(action.do_date(), today);
    assert_eq!(action.priority(), Priority::P2);
    assert_eq!(action.state(), ActionState::Open);
    assert_eq!(action.link(), ActionLink::Routine(r.id()));
}

#[test]
fn only_an_active_routine_makes_actions() {
    for status in [RoutineStatus::Paused, RoutineStatus::Dropped] {
        let mut r = routine(GoalId::new(), "Morning run");
        r.change_status(status).unwrap();
        let result = r.action_for(ActionId::new(), date(2027, 1, 11), Priority::P2);
        assert_eq!(result.unwrap_err(), RoutineError::NotActive(status));
    }
}

#[test]
fn a_resumed_routine_makes_actions_again() {
    let mut r = routine(GoalId::new(), "Morning run");
    r.change_status(RoutineStatus::Paused).unwrap();
    r.change_status(RoutineStatus::Active).unwrap();
    assert!(
        r.action_for(ActionId::new(), date(2027, 1, 11), Priority::P2)
            .is_ok()
    );
}

#[test]
fn matches_creation_ignores_the_status_and_compares_the_rest() {
    let r = routine(GoalId::new(), "Morning run");
    let mut paused = r.clone();
    paused.change_status(RoutineStatus::Paused).unwrap();
    assert!(paused.matches_creation(&r));

    let retitled = Routine::create(
        r.id(),
        r.goal(),
        Title::parse("Evening run").unwrap(),
        r.days(),
        None,
        r.created_on(),
    );
    assert!(!r.matches_creation(&retitled));
    let moved = Routine::create(
        r.id(),
        Some(GoalId::new()),
        r.title().clone(),
        r.days(),
        None,
        r.created_on(),
    );
    assert!(!r.matches_creation(&moved));
}

fn aspiration() -> LifeAspiration {
    LifeAspiration::restore(
        LifeAspirationId::new(),
        Title::parse("Health that lasts").unwrap(),
        "",
        Activity::Active,
    )
}

fn goal(of: &LifeAspiration, title: &str) -> Goal {
    goal_from(of, title, GoalStatus::Active, None)
}

/// The Goal of a Routine, for what it plans.
fn goal_in(status: GoalStatus) -> Goal {
    goal_from(&aspiration(), "Run a 10K", status, None)
}

fn goal_from(
    of: &LifeAspiration,
    title: &str,
    status: GoalStatus,
    starts_on: Option<NaiveDate>,
) -> Goal {
    Goal::restore(
        GoalId::new(),
        of.id(),
        Title::parse(title).unwrap(),
        date(2027, 6, 30),
        status,
        TopicSet::empty(),
        date(2027, 1, 4),
        None,
        starts_on,
        None,
    )
}

fn titles(routines: &[Routine]) -> Vec<&str> {
    routines.iter().map(|r| r.title().as_str()).collect()
}

#[test]
fn the_dashboard_lists_each_goals_routines_in_creation_order() {
    let a = aspiration();
    let run = goal(&a, "Run a 10K");
    let sleep = goal(&a, "Sleep 8 hours");
    // Created in this order, so their v7 ids sort in this order.
    let stretch = routine(run.id(), "Stretch");
    let lights_out = routine(sleep.id(), "Lights out at 22:30");
    let morning_run = routine(run.id(), "Morning run");
    let (run_id, sleep_id) = (run.id(), sleep.id());

    let view = AspirationDashboard::build(
        a,
        [run, sleep],
        [],
        [morning_run, lights_out, stretch],
        &OpenActionCounts::new(),
    );

    assert_eq!(view.goals[0].goal.id(), run_id);
    assert_eq!(titles(&view.goals[0].routines), ["Stretch", "Morning run"]);
    assert_eq!(view.goals[1].goal.id(), sleep_id);
    assert_eq!(titles(&view.goals[1].routines), ["Lights out at 22:30"]);
}

#[test]
fn routines_of_goals_not_shown_are_left_out() {
    let a = aspiration();
    let run = goal(&a, "Run a 10K");
    let other = goal(&aspiration(), "Learn Rust");
    let run_id = run.id();

    let view = AspirationDashboard::build(
        a,
        [run],
        [],
        [routine(other.id(), "Read a chapter")],
        &OpenActionCounts::new(),
    );

    assert_eq!(view.goals.len(), 1);
    assert_eq!(view.goals[0].goal.id(), run_id);
    assert!(view.goals[0].routines.is_empty());
}

/// Thursday 28 January 2027 is day 4.
fn on(days: &[u32]) -> Routine {
    let days = RoutineDays::from_fields(days.iter().copied(), None).unwrap();
    let title = Title::parse("Spanish").unwrap();
    Routine::create(
        RoutineId::new(),
        Some(GoalId::new()),
        title,
        days,
        None,
        date(2027, 1, 4),
    )
}

#[test]
fn weekdays_go_from_monday_to_sunday() {
    let days = Weekdays::from_iso([7, 1, 1]).unwrap();
    assert_eq!(days.iso_numbers().collect::<Vec<_>>(), [1, 7]);
    assert!(days.include(date(2027, 1, 25)) && days.include(date(2027, 1, 31)));
    assert!(!days.include(date(2027, 1, 26)));
    assert_eq!(Weekdays::from_iso([0]), Err(WeekdaysError(0)));
    assert_eq!(Weekdays::from_iso([8]), Err(WeekdaysError(8)));
}

#[test]
fn a_routine_plans_one_p2_action_on_each_of_its_days() {
    let mut r = on(&[4]);
    let action = r
        .plan(
            ActionId::new(),
            Some((&goal_in(GoalStatus::Active), Activity::Active)),
            date(2027, 1, 28),
        )
        .unwrap();
    assert_eq!(action.title().as_str(), "Spanish");
    assert_eq!(action.do_date(), date(2027, 1, 28));
    assert_eq!(action.priority(), Priority::P2);
    assert_eq!(action.link(), ActionLink::Routine(r.id()));
    assert!(
        r.plan(
            ActionId::new(),
            Some((&goal_in(GoalStatus::Active), Activity::Active)),
            date(2027, 1, 28)
        )
        .is_none()
    );
    assert!(
        r.plan(
            ActionId::new(),
            Some((&goal_in(GoalStatus::Active), Activity::Active)),
            date(2027, 1, 29)
        )
        .is_none()
    );
    assert!(
        r.plan(
            ActionId::new(),
            Some((&goal_in(GoalStatus::Active), Activity::Active)),
            date(2027, 2, 4)
        )
        .is_some()
    );
    assert_eq!(r.planned_through(), Some(date(2027, 2, 4)));
}

#[test]
fn a_routine_without_days_or_on_pause_plans_nothing() {
    assert!(
        on(&[])
            .plan(
                ActionId::new(),
                Some((&goal_in(GoalStatus::Active), Activity::Active)),
                date(2027, 1, 28)
            )
            .is_none()
    );
    let mut paused = on(&[4]);
    paused.change_status(RoutineStatus::Paused).unwrap();
    assert!(
        paused
            .plan(
                ActionId::new(),
                Some((&goal_in(GoalStatus::Active), Activity::Active)),
                date(2027, 1, 28)
            )
            .is_none()
    );
    paused.change_status(RoutineStatus::Active).unwrap();
    assert!(
        paused
            .plan(
                ActionId::new(),
                Some((&goal_in(GoalStatus::Active), Activity::Active)),
                date(2027, 1, 28)
            )
            .is_some()
    );
}

#[test]
fn an_edit_changes_the_title_and_the_days() {
    let mut r = on(&[4]);
    r.edit(
        Title::parse("Spanish lesson").unwrap(),
        RoutineDays::from_fields([5], None).unwrap(),
        None,
    );
    assert!(
        r.plan(
            ActionId::new(),
            Some((&goal_in(GoalStatus::Active), Activity::Active)),
            date(2027, 1, 28)
        )
        .is_none()
    );
    let action = r
        .plan(
            ActionId::new(),
            Some((&goal_in(GoalStatus::Active), Activity::Active)),
            date(2027, 1, 29),
        )
        .unwrap();
    assert_eq!(action.title().as_str(), "Spanish lesson");
}

/// Brings the Action of every day from `first` to `last` that has one.
fn monthly(day: u32, first: NaiveDate, last: NaiveDate) -> Vec<NaiveDate> {
    let days = RoutineDays::from_fields([], Some(day)).unwrap();
    let title = Title::parse("Pay rent").unwrap();
    let mut r = Routine::create(
        RoutineId::new(),
        Some(GoalId::new()),
        title,
        days,
        None,
        date(2027, 1, 4),
    );
    (first.iter_days().take_while(|date| *date <= last))
        .filter_map(|date| {
            r.plan(
                ActionId::new(),
                Some((&goal_in(GoalStatus::Active), Activity::Active)),
                date,
            )
        })
        .map(|action| action.do_date())
        .collect()
}

#[test]
fn a_monthly_routine_comes_on_its_day_and_on_the_last_one_of_a_shorter_month() {
    let (first, last) = (date(2027, 1, 2), date(2027, 5, 1));
    assert_eq!(
        monthly(1, first, last),
        [(2, 1), (3, 1), (4, 1), (5, 1)].map(|(month, day)| date(2027, month, day))
    );
    assert_eq!(
        monthly(31, first, last),
        [(1, 31), (2, 28), (3, 31), (4, 30)].map(|(month, day)| date(2027, month, day))
    );
    assert_eq!(
        monthly(30, first, last),
        [(1, 30), (2, 28), (3, 30), (4, 30)].map(|(month, day)| date(2027, month, day)),
        "once a month, also where the month is longer"
    );
    assert_eq!(
        monthly(29, date(2028, 2, 1), date(2028, 2, 29)),
        [date(2028, 2, 29)],
        "the leap day"
    );
}

fn rent(day: u32) -> Routine {
    let days = RoutineDays::from_fields([], Some(day)).unwrap();
    let title = Title::parse("Pay rent").unwrap();
    Routine::create(
        RoutineId::new(),
        Some(GoalId::new()),
        title,
        days,
        None,
        date(2027, 1, 4),
    )
}

/// The day of the Action that `routine` brings when LifeOS is opened on `today`.
fn opened(routine: &mut Routine, goal: GoalStatus, today: NaiveDate) -> Option<NaiveDate> {
    let action = routine.plan(
        ActionId::new(),
        Some((&goal_in(goal), Activity::Active)),
        today,
    )?;
    Some(action.do_date())
}

#[test]
fn a_day_of_the_month_that_passed_unseen_comes_on_its_own_date() {
    use GoalStatus::Active;
    let mut r = rent(1);
    assert_eq!(opened(&mut r, Active, date(2027, 1, 28)), None);
    let first = date(2027, 2, 1);
    assert_eq!(opened(&mut r, Active, date(2027, 2, 3)), Some(first));
    assert_eq!(opened(&mut r, Active, date(2027, 2, 3)), None, "once");
    assert_eq!(opened(&mut r, Active, date(2027, 2, 4)), None, "once");
    // After three months away only the last one, so that they do not pile up.
    let last = date(2027, 5, 1);
    assert_eq!(opened(&mut r, Active, date(2027, 5, 20)), Some(last));

    let mut r = rent(31);
    assert_eq!(opened(&mut r, Active, date(2027, 2, 27)), None);
    let short = date(2027, 2, 28);
    assert_eq!(opened(&mut r, Active, date(2027, 3, 30)), Some(short));
}

#[test]
fn a_day_of_the_month_before_the_routine_ran_does_not_come() {
    use GoalStatus::{Active, NotStarted};
    assert_eq!(opened(&mut rent(1), Active, date(2027, 1, 5)), None, "new");

    for stopped in [RoutineStatus::Paused, RoutineStatus::Dropped] {
        let mut r = rent(1);
        r.change_status(stopped).unwrap();
        for day in [date(2027, 1, 28), date(2027, 2, 3)] {
            assert_eq!(opened(&mut r, Active, day), None);
        }
        r.change_status(RoutineStatus::Active).unwrap();
        assert_eq!(opened(&mut r, Active, date(2027, 2, 3)), None);
    }

    let mut waiting = rent(1);
    for day in [date(2027, 1, 28), date(2027, 2, 3)] {
        assert_eq!(opened(&mut waiting, NotStarted, day), None);
    }
    assert_eq!(opened(&mut waiting, Active, date(2027, 2, 3)), None);
}

#[test]
fn a_routine_stands_still_while_its_life_aspiration_is_inactive() {
    let goal = goal_in(GoalStatus::Active);
    let plan = |r: &mut Routine, activity, today| {
        Some(
            r.plan(ActionId::new(), Some((&goal, activity)), today)?
                .do_date(),
        )
    };
    let (weekly, monthly) = (&mut on(&[4]), &mut rent(1));
    let (thursday, february) = (date(2027, 1, 28), date(2027, 2, 3));

    assert_eq!(plan(weekly, Activity::Inactive, thursday), None);
    assert_eq!(plan(monthly, Activity::Inactive, thursday), None);
    assert_eq!(plan(monthly, Activity::Inactive, february), None);

    assert_eq!(weekly.status(), RoutineStatus::Active);
    assert_eq!(plan(weekly, Activity::Active, thursday), Some(thursday));
    let rent_day = date(2027, 3, 1);
    assert_eq!(plan(monthly, Activity::Active, february), None, "passed");
    assert_eq!(plan(monthly, Activity::Active, rent_day), Some(rent_day));
}

#[test]
fn an_edit_to_a_day_of_the_month_counts_from_today() {
    let today = date(2027, 1, 28);
    // It came last on a Monday.
    let mut r = on(&[1]);
    assert!(opened(&mut r, GoalStatus::Active, date(2027, 1, 25)).is_some());
    assert_eq!(opened(&mut r, GoalStatus::Active, today), None);
    let monthly = |day| RoutineDays::from_fields([], Some(day)).unwrap();
    r.edit(r.title().clone(), monthly(26), None);
    assert_eq!(opened(&mut r, GoalStatus::Active, today), None);
    r.edit(r.title().clone(), monthly(28), None);
    assert_eq!(opened(&mut r, GoalStatus::Active, today), Some(today));
}

#[test]
fn a_day_of_the_week_that_passed_unseen_does_not_come() {
    let mut r = on(&[1]);
    assert!(opened(&mut r, GoalStatus::Active, date(2027, 1, 25)).is_some());
    assert_eq!(opened(&mut r, GoalStatus::Active, date(2027, 2, 3)), None);
}

#[test]
fn a_routine_comes_by_the_week_or_by_the_month() {
    assert_eq!(RoutineDays::from_fields([], None), Ok(RoutineDays::NONE));
    assert_eq!(
        RoutineDays::from_fields([1], Some(1)),
        Err(RoutineDaysError::Both)
    );
    for day in [0, 32] {
        assert_eq!(
            RoutineDays::from_fields([], Some(day)),
            Err(MonthDayError(day).into())
        );
    }
}

/// Starts are 1 March, a Monday.
#[test]
fn nothing_comes_before_the_start_of_the_routine_or_of_its_goal() {
    let start = date(2027, 3, 1);
    let begun = goal_from(&aspiration(), "Spanish", GoalStatus::Active, Some(start));
    let later = |days: RoutineDays| {
        let title = Title::parse("Spanish").unwrap();
        let made = date(2027, 1, 4);
        Routine::create(
            RoutineId::new(),
            Some(GoalId::new()),
            title,
            days,
            Some(start),
            made,
        )
    };
    let plan = |r: &mut Routine, goal: &Goal, today| {
        let action = r.plan(ActionId::new(), Some((goal, Activity::Active)), today)?;
        Some(action.do_date())
    };
    let every_day = RoutineDays::from_fields(1..=7, None).unwrap();
    let mut r = later(every_day);
    assert_eq!(opened(&mut r, GoalStatus::Active, date(2027, 2, 28)), None);
    assert_eq!(opened(&mut r, GoalStatus::Active, start), Some(start));

    // LifeOS is opened on 20 February, and then on 5 March.
    let (before, after) = (date(2027, 2, 20), date(2027, 3, 5));
    for (day, comes) in [(25, None), (1, Some(start)), (3, Some(date(2027, 3, 3)))] {
        let monthly = RoutineDays::from_fields([], Some(day)).unwrap();
        let mut own = later(monthly);
        assert_eq!(opened(&mut own, GoalStatus::Active, before), None);
        assert_eq!(opened(&mut own, GoalStatus::Active, after), comes, "{day}");

        let mut of_goal = rent(day);
        assert_eq!(opened(&mut of_goal, GoalStatus::NotStarted, before), None);
        assert_eq!(plan(&mut of_goal, &begun, after), comes, "{day}");
    }
}

#[test]
fn a_routine_without_a_goal_waits_only_for_its_own_status_and_start() {
    let title = Title::parse("Take the bins out").unwrap();
    let days = RoutineDays::from_fields([2], None).unwrap();
    let (made, start) = (date(2027, 1, 4), date(2027, 2, 1));
    let mut bins = Routine::create(RoutineId::new(), None, title, days, Some(start), made);
    let on = |r: &mut Routine, today| Some(r.plan(ActionId::new(), None, today)?.do_date());
    assert_eq!(bins.goal(), None);

    assert_eq!(on(&mut bins, date(2027, 1, 26)), None, "before its start");
    let tuesday = date(2027, 2, 2);
    assert_eq!(on(&mut bins, tuesday), Some(tuesday));
    assert_eq!(on(&mut bins, tuesday), None, "once");
    bins.change_status(RoutineStatus::Paused).unwrap();
    assert_eq!(on(&mut bins, date(2027, 2, 9)), None);
    bins.change_status(RoutineStatus::Active).unwrap();
    let next = date(2027, 2, 16);
    assert_eq!(on(&mut bins, next), Some(next));
}
