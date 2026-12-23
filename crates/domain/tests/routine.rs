use chrono::NaiveDate;
use domain::{
    ActionId, ActionLink, ActionState, Activity, AspirationDashboard, Goal, GoalId, GoalStatus,
    LifeAspiration, LifeAspirationId, OpenActionCounts, Priority, Routine, RoutineError, RoutineId,
    RoutineStatus, Title, TopicSet, Weekdays, WeekdaysError,
};

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn routine(goal: GoalId, title: &str) -> Routine {
    Routine::create(
        RoutineId::new(),
        goal,
        Title::parse(title).unwrap(),
        Weekdays::NONE,
    )
}

#[test]
fn a_created_routine_is_active_with_the_given_fields() {
    let id = RoutineId::new();
    let goal = GoalId::new();
    let r = Routine::create(
        id,
        goal,
        Title::parse("Morning run").unwrap(),
        Weekdays::NONE,
    );
    assert_eq!(r.id(), id);
    assert_eq!(r.goal(), goal);
    assert_eq!(r.title().as_str(), "Morning run");
    assert_eq!(r.status(), RoutineStatus::Active);
}

#[test]
fn pause_and_resume_are_idempotent() {
    let mut r = routine(GoalId::new(), "Morning run");
    r.pause();
    r.pause();
    assert_eq!(r.status(), RoutineStatus::Paused);
    r.resume();
    r.resume();
    assert_eq!(r.status(), RoutineStatus::Active);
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
fn a_paused_routine_refuses_action_for() {
    let mut r = routine(GoalId::new(), "Morning run");
    r.pause();
    let result = r.action_for(ActionId::new(), date(2027, 1, 11), Priority::P2);
    assert!(matches!(result, Err(RoutineError::Paused)));
}

#[test]
fn a_resumed_routine_makes_actions_again() {
    let mut r = routine(GoalId::new(), "Morning run");
    r.pause();
    r.resume();
    assert!(
        r.action_for(ActionId::new(), date(2027, 1, 11), Priority::P2)
            .is_ok()
    );
}

#[test]
fn matches_creation_ignores_the_status_and_compares_the_rest() {
    let r = routine(GoalId::new(), "Morning run");
    let mut paused = r.clone();
    paused.pause();
    assert!(paused.matches_creation(&r));

    let retitled = Routine::create(
        r.id(),
        r.goal(),
        Title::parse("Evening run").unwrap(),
        r.weekdays(),
    );
    assert!(!r.matches_creation(&retitled));
    let moved = Routine::create(r.id(), GoalId::new(), r.title().clone(), r.weekdays());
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
    Goal::restore(
        GoalId::new(),
        of.id(),
        Title::parse(title).unwrap(),
        date(2027, 6, 30),
        GoalStatus::Active,
        TopicSet::empty(),
        NaiveDate::from_ymd_opt(2027, 1, 4).unwrap(),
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
    let days = Weekdays::from_iso(days.iter().copied()).unwrap();
    let title = Title::parse("Spanish").unwrap();
    Routine::create(RoutineId::new(), GoalId::new(), title, days)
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
    let action = r.plan(ActionId::new(), date(2027, 1, 28)).unwrap();
    assert_eq!(action.title().as_str(), "Spanish");
    assert_eq!(action.do_date(), date(2027, 1, 28));
    assert_eq!(action.priority(), Priority::P2);
    assert_eq!(action.link(), ActionLink::Routine(r.id()));
    assert!(r.plan(ActionId::new(), date(2027, 1, 28)).is_none());
    assert!(r.plan(ActionId::new(), date(2027, 1, 29)).is_none());
    assert!(r.plan(ActionId::new(), date(2027, 2, 4)).is_some());
    assert_eq!(r.planned_through(), Some(date(2027, 2, 4)));
}

#[test]
fn a_routine_without_days_or_on_pause_plans_nothing() {
    assert!(on(&[]).plan(ActionId::new(), date(2027, 1, 28)).is_none());
    let mut paused = on(&[4]);
    paused.pause();
    assert!(paused.plan(ActionId::new(), date(2027, 1, 28)).is_none());
    paused.resume();
    assert!(paused.plan(ActionId::new(), date(2027, 1, 28)).is_some());
}

#[test]
fn an_edit_changes_the_title_and_the_days() {
    let mut r = on(&[4]);
    r.edit(
        Title::parse("Spanish lesson").unwrap(),
        Weekdays::from_iso([5]).unwrap(),
    );
    assert!(r.plan(ActionId::new(), date(2027, 1, 28)).is_none());
    let action = r.plan(ActionId::new(), date(2027, 1, 29)).unwrap();
    assert_eq!(action.title().as_str(), "Spanish lesson");
}
