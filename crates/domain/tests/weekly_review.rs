use std::collections::{BTreeSet, HashMap};

use chrono::NaiveDate;
use domain::{
    Action, ActionId, ActionLink, ActionState, Activity, DailyEntry, DuoCycle, DuoCycleId,
    DuoPriority, Goal, GoalId, GoalStatus, LifeAspiration, LifeAspirationId, OpenActionCounts,
    Priority, Project, ProjectId, ProjectStatus, ReviewStep, StarredAction, Title, TopicSet,
    WeekData, WeekRollup, WeekStart, WeeklyReview, WeeklyReviewError,
};

/// Monday 2027-01-11 to Sunday 2027-01-17.
fn week() -> WeekStart {
    WeekStart::parse(date(11)).unwrap()
}

fn date(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, 1, d).unwrap()
}

fn title(raw: &str) -> Title {
    Title::parse(raw).unwrap()
}

fn steps(list: &[ReviewStep]) -> BTreeSet<ReviewStep> {
    list.iter().copied().collect()
}

// --- WeeklyReview -----------------------------------------------------------

#[test]
fn a_week_never_saved_is_an_empty_open_review_at_version_0() {
    let review = WeeklyReview::empty(week());
    assert_eq!(review.week(), week());
    assert!(review.done_steps().is_empty());
    assert_eq!(review.notes(), "");
    assert!(!review.completed());
    assert_eq!(review.version(), 0);
}

#[test]
fn the_checklist_has_five_steps_in_a_fixed_order() {
    assert_eq!(
        ReviewStep::ALL,
        [
            ReviewStep::Pillars,
            ReviewStep::AspirationsWithoutGoal,
            ReviewStep::StalledProjects,
            ReviewStep::DuoCyclePriorities,
            ReviewStep::PlanNextWeek,
        ]
    );
    let mut review = WeeklyReview::empty(week());
    for step in ReviewStep::ALL.into_iter().rev() {
        review.check(step).unwrap();
    }
    assert!(review.done_steps().iter().copied().eq(ReviewStep::ALL));
}

#[test]
fn each_real_change_adds_one_to_the_version_and_a_repeat_adds_none() {
    let mut review = WeeklyReview::empty(week());

    review.check(ReviewStep::Pillars).unwrap();
    review.check(ReviewStep::Pillars).unwrap();
    review.uncheck(ReviewStep::PlanNextWeek).unwrap();
    review.write_notes("  Slow week. ").unwrap();
    review.write_notes("Slow week.").unwrap();
    review.complete();
    review.complete();

    assert_eq!(review.done_steps(), &steps(&[ReviewStep::Pillars]));
    assert_eq!(review.notes(), "Slow week.");
    assert!(review.completed());
    assert_eq!(review.version(), 3);

    review.reopen();
    review.reopen();
    assert!(!review.completed());
    assert_eq!(review.version(), 4);
}

#[test]
fn a_completed_review_refuses_checklist_and_notes_changes_and_reopen_allows_them() {
    let mut review = WeeklyReview::empty(week());
    review.check(ReviewStep::Pillars).unwrap();
    review.complete();
    let locked = review.clone();

    assert_eq!(
        review.check(ReviewStep::StalledProjects),
        Err(WeeklyReviewError::Completed)
    );
    assert_eq!(
        review.uncheck(ReviewStep::Pillars),
        Err(WeeklyReviewError::Completed)
    );
    assert_eq!(
        review.write_notes("Changed"),
        Err(WeeklyReviewError::Completed)
    );
    assert_eq!(review, locked);

    review.reopen();
    review.check(ReviewStep::StalledProjects).unwrap();
    assert_eq!(
        review.done_steps(),
        &steps(&[ReviewStep::Pillars, ReviewStep::StalledProjects])
    );
}

#[test]
fn a_save_replaces_steps_notes_and_completion_with_one_version() {
    let mut review = WeeklyReview::empty(week());

    review
        .replace(
            steps(&[ReviewStep::Pillars, ReviewStep::PlanNextWeek]),
            " Good week ",
            true,
        )
        .unwrap();

    assert_eq!(
        review.done_steps(),
        &steps(&[ReviewStep::Pillars, ReviewStep::PlanNextWeek])
    );
    assert_eq!(review.notes(), "Good week");
    assert!(review.completed());
    assert_eq!(review.version(), 1);

    let same = review.clone();
    review
        .replace(
            steps(&[ReviewStep::PlanNextWeek, ReviewStep::Pillars]),
            "Good week",
            true,
        )
        .unwrap();
    assert_eq!(review, same);
}

#[test]
fn a_save_that_changes_a_completed_review_without_reopening_fails_and_changes_nothing() {
    let mut review = WeeklyReview::empty(week());
    review
        .replace(steps(&[ReviewStep::Pillars]), "Done", true)
        .unwrap();
    let locked = review.clone();

    for (done, notes) in [
        (
            steps(&[ReviewStep::Pillars, ReviewStep::StalledProjects]),
            "Done",
        ),
        (steps(&[]), "Done"),
        (steps(&[ReviewStep::Pillars]), "Edited"),
    ] {
        assert_eq!(
            review.replace(done, notes, true),
            Err(WeeklyReviewError::Completed)
        );
        assert_eq!(review, locked);
    }
}

#[test]
fn a_save_can_reopen_and_change_at_once() {
    let mut review = WeeklyReview::empty(week());
    review
        .replace(steps(&[ReviewStep::Pillars]), "Done", true)
        .unwrap();

    review.replace(steps(&[]), "Edited", false).unwrap();

    assert!(review.done_steps().is_empty());
    assert_eq!(review.notes(), "Edited");
    assert!(!review.completed());
    assert_eq!(review.version(), 2);
}

// --- WeekRollup -------------------------------------------------------------

fn action(name: &str, do_date: NaiveDate, completed_on: Option<NaiveDate>) -> Action {
    let state = match completed_on {
        Some(on) => ActionState::Done { completed_on: on },
        None => ActionState::Open,
    };
    Action::restore(
        ActionId::new(),
        title(name),
        do_date,
        Priority::P1,
        state,
        ActionLink::None,
        TopicSet::empty(),
    )
}

fn entry(day: NaiveDate, success: &[&Action], reflection: &str) -> DailyEntry {
    DailyEntry::restore(day, success.iter().map(|a| a.id()).collect(), reflection, 1).unwrap()
}

fn rollup(actions: &[Action], entries: &[DailyEntry]) -> WeekRollup {
    WeekRollup::build(
        week(),
        WeekData {
            actions,
            entries,
            aspirations: &[],
            goals: &[],
            projects: &[],
            open_actions: &HashMap::new(),
            duo_cycle: None,
        },
    )
}

#[test]
fn each_completed_action_counts_on_the_day_it_was_completed_not_its_do_date() {
    let actions = [
        // Due Monday, done Wednesday.
        action("Late", date(11), Some(date(13))),
        // Due Friday, done early on Monday.
        action("Early", date(15), Some(date(11))),
        action("On time", date(13), Some(date(13))),
        // Due in the week, still open.
        action("Open", date(12), None),
        // Due in the week, done the week after.
        action("Next week", date(16), Some(date(18))),
        // Done the Sunday before the week.
        action("Last week", date(10), Some(date(10))),
    ];

    let counts = rollup(&actions, &[]).days.map(|d| (d.date, d.completed));

    assert_eq!(
        counts,
        [
            (date(11), 1),
            (date(12), 0),
            (date(13), 2),
            (date(14), 0),
            (date(15), 0),
            (date(16), 0),
            (date(17), 0),
        ]
    );
}

#[test]
fn each_day_shows_its_success_actions_in_star_order_with_titles_done_flags_and_reflection() {
    let plan = action("Plan the week", date(13), Some(date(13)));
    let run = action("Run 5K", date(13), None);
    let actions = [run.clone(), plan.clone()];
    let entries = [
        entry(date(13), &[&run, &plan], ""),
        entry(date(15), &[], "Good run, slow start."),
    ];

    let days = rollup(&actions, &entries).days;

    assert_eq!(
        days[2].success,
        [
            StarredAction {
                id: run.id(),
                title: title("Run 5K"),
                done: false,
            },
            StarredAction {
                id: plan.id(),
                title: title("Plan the week"),
                done: true,
            },
        ]
    );
    assert_eq!(days[2].reflection, "");
    assert_eq!(days[4].reflection, "Good run, slow start.");
    assert!(days[4].success.is_empty());
    for day in [0, 1, 3, 5, 6] {
        assert!(days[day].success.is_empty(), "day {day}");
        assert_eq!(days[day].reflection, "", "day {day}");
    }
}

#[test]
fn a_star_whose_action_was_not_read_is_left_out() {
    let plan = action("Plan the week", date(13), None);
    let moved = action("Moved away", date(13), None);
    let entries = [entry(date(13), &[&moved, &plan], "")];

    let days = rollup(std::slice::from_ref(&plan), &entries).days;

    assert_eq!(
        days[2].success.iter().map(|s| s.id).collect::<Vec<_>>(),
        [plan.id()]
    );
}

fn aspiration(activity: Activity) -> LifeAspiration {
    LifeAspiration::restore(LifeAspirationId::new(), title("Health"), "", activity)
}

fn goal(of: &LifeAspiration, status: GoalStatus) -> Goal {
    Goal::restore(
        GoalId::new(),
        of.id(),
        title("Run a 10K"),
        date(31),
        status,
        TopicSet::empty(),
    )
}

fn project(of: &Goal, status: ProjectStatus) -> Project {
    Project::restore(ProjectId::new(), of.id(), title("Train"), date(31), status)
}

#[test]
fn counts_active_aspirations_with_no_active_goal_and_active_projects_with_no_open_action() {
    let lonely = aspiration(Activity::Active);
    let only_done_goal = aspiration(Activity::Active);
    let healthy = aspiration(Activity::Active);
    let resting = aspiration(Activity::Inactive);
    let goals = [
        goal(&only_done_goal, GoalStatus::Completed),
        goal(&healthy, GoalStatus::Active),
        goal(&healthy, GoalStatus::NotStarted),
    ];
    let stalled = project(&goals[1], ProjectStatus::Active);
    let moving = project(&goals[1], ProjectStatus::Active);
    let paused = project(&goals[1], ProjectStatus::OnHold);
    let open_actions: OpenActionCounts = [(moving.id(), 2), (paused.id(), 0)].into();

    let rollup = WeekRollup::build(
        week(),
        WeekData {
            actions: &[],
            entries: &[],
            aspirations: &[lonely, only_done_goal, healthy, resting],
            goals: &goals,
            projects: &[stalled, moving, paused],
            open_actions: &open_actions,
            duo_cycle: None,
        },
    );

    assert_eq!(rollup.aspirations_without_goal, 2);
    assert_eq!(rollup.stalled_projects, 1);
    assert_eq!(rollup.duo_cycle, None);
}

#[test]
fn names_the_duo_cycle_that_holds_the_week_and_its_week_number() {
    let id = DuoCycleId::new();
    let priority = DuoPriority {
        title: title("Ship phase 4"),
        goal: None,
        achieved: false,
    };
    // Starts three weeks before the reviewed week, so it is week 4.
    let start = WeekStart::parse(date(11) - chrono::Days::new(21)).unwrap();
    let cycle = DuoCycle::create(id, start, vec![priority]).unwrap();

    for (cycle_start, expected) in [(start, Some((id, 4))), (week().plus_weeks(1), None)] {
        let cycle = DuoCycle::restore(id, cycle_start, cycle.priorities().to_vec(), 1).unwrap();
        let rollup = WeekRollup::build(
            week(),
            WeekData {
                actions: &[],
                entries: &[],
                aspirations: &[],
                goals: &[],
                projects: &[],
                open_actions: &HashMap::new(),
                duo_cycle: Some(&cycle),
            },
        );
        assert_eq!(rollup.duo_cycle, expected);
    }
}
