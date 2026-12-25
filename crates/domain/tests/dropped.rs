use chrono::NaiveDate;
use domain::{
    Action, ActionId, ActionLink, ActionState, Branch, DailyEntry, DropError, Dropped, Goal,
    GoalError, GoalId, GoalStatus, LifeAspirationId, Priority, Project, ProjectError, ProjectId,
    ProjectStatus, Routine, RoutineDays, RoutineId, RoutineStatus, Title, TopicSet,
};

fn day(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, 1, day).unwrap()
}

/// The day of each drop here.
fn today() -> NaiveDate {
    day(28)
}

fn title() -> Title {
    Title::parse("Easy run").unwrap()
}

fn project(status: ProjectStatus) -> Project {
    Project::restore(ProjectId::new(), GoalId::new(), title(), day(31), status)
}

fn action(due: NaiveDate) -> Action {
    let (id, link) = (ActionId::new(), ActionLink::None);
    Action::create(id, title(), due, Priority::P1, link)
}

fn entry(date: NaiveDate, success: &[&Action]) -> DailyEntry {
    let ids = success.iter().map(|action| action.id()).collect();
    DailyEntry::restore(date, ids, "A good day", 4).unwrap()
}

fn branch(status: ProjectStatus, actions: Vec<Action>, entries: Vec<DailyEntry>) -> Branch {
    Branch {
        goal: None,
        projects: vec![project(status)],
        routine: None,
        actions,
        entries,
    }
}

fn is_dropped(action: &Action) -> bool {
    action.state()
        == ActionState::Dropped {
            dropped_on: today(),
        }
}

#[test]
fn a_project_takes_its_open_actions_along_and_all_come_back() {
    for before in [
        ProjectStatus::Planned,
        ProjectStatus::Active,
        ProjectStatus::OnHold,
    ] {
        let mut b = branch(before, vec![action(today()), action(day(30))], vec![]);

        let dropped = b.drop_on(today()).unwrap();

        assert_eq!(b.projects[0].status(), ProjectStatus::Dropped);
        assert!(b.actions.iter().all(is_dropped));
        assert_eq!(dropped.projects, [(b.projects[0].id(), before)]);
        assert_eq!(dropped.actions.len(), 2);
        // The second is a retry.
        for _ in 0..2 {
            b.take_back(&dropped).unwrap();
            assert_eq!(b.projects[0].status(), before);
            assert!(b.actions.iter().all(|a| a.state() == ActionState::Open));
        }
    }
}

#[test]
fn a_routine_takes_its_open_actions_along_and_all_come_back() {
    for before in [RoutineStatus::Active, RoutineStatus::Paused] {
        let (id, days) = (RoutineId::new(), RoutineDays::NONE);
        let mut done = action(day(27));
        done.complete(day(27));
        let mut b = Branch {
            routine: Some(Routine::restore(
                id,
                Some(GoalId::new()),
                title(),
                before,
                days,
                None,
                day(4),
                None,
            )),
            actions: vec![action(today()), done.clone()],
            ..Branch::default()
        };
        let status = |b: &Branch| b.routine.as_ref().unwrap().status();

        let dropped = b.drop_on(today()).unwrap();

        assert_eq!(status(&b), RoutineStatus::Dropped);
        assert_eq!(dropped.routine, Some((id, before)));
        assert_eq!(dropped.actions.len(), 1);
        assert!(is_dropped(&b.actions[0]));
        assert_eq!(b.actions[1].state(), done.state());
        assert_eq!(b.drop_on(today()), Ok(Dropped::default()), "a second drop");

        b.take_back(&dropped).unwrap();
        assert_eq!(status(&b), before);
        assert_eq!(b.actions[0].state(), ActionState::Open);
    }
}

#[test]
fn what_was_done_or_dropped_before_stays_so() {
    let (mut done, mut gone) = (action(day(27)), action(today()));
    done.complete(day(27));
    gone.drop_on(day(20)).unwrap();
    let states = [done.state(), gone.state()];
    let mut b = branch(ProjectStatus::Active, vec![done, gone], vec![]);

    let dropped = b.drop_on(today()).unwrap();

    assert_eq!(dropped.actions, []);
    b.take_back(&dropped).unwrap();
    assert_eq!([b.actions[0].state(), b.actions[1].state()], states);
}

#[test]
fn a_second_drop_lets_go_of_nothing() {
    let mut b = branch(ProjectStatus::Dropped, vec![action(today())], vec![]);

    assert_eq!(b.drop_on(today()), Ok(Dropped::default()));

    assert_eq!(b.actions[0].state(), ActionState::Open);
}

#[test]
fn a_completed_project_cannot_be_dropped() {
    let mut b = branch(ProjectStatus::Completed, vec![], vec![]);
    let refused = DropError::Project(ProjectError::InvalidTransition {
        from: ProjectStatus::Completed,
        to: ProjectStatus::Dropped,
    });
    assert_eq!(b.drop_on(today()), Err(refused));
}

#[test]
fn each_star_comes_back_in_its_place() {
    let (first, last, other) = (action(today()), action(today()), action(today()));
    let entries = vec![entry(today(), &[&first, &other, &last])];
    let mut b = branch(
        ProjectStatus::Active,
        vec![last.clone(), first.clone()],
        entries,
    );

    let dropped = b.drop_on(today()).unwrap();
    assert_eq!(b.entries[0].success(), [other.id()]);

    b.take_back(&dropped).unwrap();
    assert_eq!(b.entries[0].success(), [first.id(), other.id(), last.id()]);
}

#[test]
fn a_star_stays_away_when_its_day_has_no_room_left() {
    let mine = action(today());
    let others = [action(today()), action(today()), action(today())];
    let entries = vec![entry(today(), &[&mine])];
    let mut b = branch(ProjectStatus::Active, vec![mine], entries);
    let dropped = b.drop_on(today()).unwrap();
    for other in &others {
        b.entries[0].star(other).unwrap();
    }

    b.take_back(&dropped).unwrap();

    assert_eq!(b.actions[0].state(), ActionState::Open);
    assert_eq!(b.entries[0].success(), others.map(|other| other.id()));
}

#[test]
fn a_day_that_has_passed_keeps_its_star() {
    let missed = action(day(27));
    let id = missed.id();
    let entries = vec![entry(day(27), &[&missed])];
    let mut b = branch(ProjectStatus::Active, vec![missed], entries.clone());

    let dropped = b.drop_on(today()).unwrap();

    assert_eq!(b.entries, entries);
    assert_eq!(dropped.actions[0].id, id);
    assert_eq!(dropped.actions[0].star, None);
}

#[test]
fn an_action_that_was_done_after_the_drop_stays_done() {
    let mut b = branch(ProjectStatus::Active, vec![action(today())], vec![]);
    let dropped = b.drop_on(today()).unwrap();
    b.actions[0].complete(today());
    let done = b.actions[0].state();

    b.take_back(&dropped).unwrap();

    assert_eq!(b.actions[0].state(), done);
    assert_eq!(b.projects[0].status(), ProjectStatus::Active);
}

fn goal(status: GoalStatus) -> Goal {
    let (id, aspiration) = (GoalId::new(), LifeAspirationId::new());
    let topics = TopicSet::empty();
    Goal::restore(
        id,
        aspiration,
        title(),
        day(31),
        status,
        topics,
        day(4),
        None,
        None,
        None,
    )
}

#[test]
fn a_goal_takes_along_what_is_not_over_and_only_that_comes_back() {
    for before in [GoalStatus::NotStarted, GoalStatus::Active] {
        let statuses = ProjectStatus::ALL;
        let mut b = Branch {
            goal: Some(goal(before)),
            projects: statuses.map(project).to_vec(),
            routine: None,
            actions: vec![action(today()), action(day(30))],
            entries: vec![],
        };
        b.actions[1].complete(today());

        let dropped = b.drop_on(today()).unwrap();

        let now = |b: &Branch| Vec::from_iter(b.projects.iter().map(Project::status));
        let mut expected = [ProjectStatus::Dropped; 5];
        expected[3] = ProjectStatus::Completed;
        assert_eq!(now(&b), expected);
        assert_eq!(dropped.projects.len(), 3);
        assert_eq!(dropped.actions.len(), 1);
        let status = |b: &Branch| b.goal.as_ref().unwrap().status();
        assert_eq!(status(&b), GoalStatus::Dropped);

        b.take_back(&dropped).unwrap();

        assert_eq!(now(&b), statuses);
        assert_eq!(status(&b), before);
        assert_eq!(b.actions[0].state(), ActionState::Open);
    }
}

#[test]
fn a_goal_that_is_over_takes_nothing_along() {
    let with = |status| Branch {
        goal: Some(goal(status)),
        ..branch(ProjectStatus::Active, vec![action(today())], vec![])
    };
    let mut gone = with(GoalStatus::Dropped);
    assert_eq!(gone.drop_on(today()), Ok(Dropped::default()));
    let mut done = with(GoalStatus::Completed);
    let refused = DropError::Goal(GoalError::InvalidTransition {
        from: GoalStatus::Completed,
        to: GoalStatus::Dropped,
    });
    assert_eq!(done.drop_on(today()), Err(refused));
    for b in [gone, done] {
        assert_eq!(b.projects[0].status(), ProjectStatus::Active);
        assert_eq!(b.actions[0].state(), ActionState::Open);
    }
}
