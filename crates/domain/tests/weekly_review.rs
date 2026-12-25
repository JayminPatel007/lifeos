use std::collections::{BTreeSet, HashMap};

use chrono::NaiveDate;
use domain::{
    Action, ActionDetails, ActionId, ActionLink, ActionState, Activity, DailyEntry, Decimal,
    Decimals, DuoCycle, DuoCycleId, DuoPriority, Goal, GoalId, GoalStatus, LifeAspiration,
    LifeAspirationId, OpenActionCounts, Priority, Project, ProjectId, ProjectStatus, ReviewStep,
    ScaleValue, StarredAction, Title, TopicSet, TrackedValue, Tracker, TrackerEntry, TrackerId,
    TrackerKind, TrackerLineup, TrackerName, TrackerSummary, TrackerTally, Unit, WeekData,
    WeekRollup, WeekStart, WeeklyReview, WeeklyReviewError,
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
        None,
        TopicSet::empty(),
        None,
        BTreeSet::new(),
        ActionDetails::default(),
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
            trackers: &TrackerLineup::restore(Vec::new()),
            tracker_entries: &[],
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
fn a_success_action_done_after_its_day_was_not_done_that_day() {
    let early = action("Early", date(13), Some(date(12)));
    let late = action("Late", date(13), Some(date(14)));
    let actions = [early.clone(), late.clone()];
    let entries = [entry(date(13), &[&early, &late], "")];

    let days = rollup(&actions, &entries).days;

    let done: Vec<_> = days[2].success.iter().map(|s| s.done).collect();
    assert_eq!(done, [true, false]);
    assert_eq!(days[3].completed, 1);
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
        NaiveDate::from_ymd_opt(2027, 1, 4).unwrap(),
        None,
        None,
        None,
    )
}

fn project(of: &Goal, status: ProjectStatus) -> Project {
    Project::restore(ProjectId::new(), of.id(), title("Train"), date(31), status)
}

#[test]
fn a_review_asks_for_fixes_until_its_week_is_over_or_the_next_one_while_it_is_open() {
    let mut review = WeeklyReview::empty(week());
    let days = [10, 17, 18, 24, 25].map(date);
    assert_eq!(
        days.map(|today| review.asks_for_fixes(today)),
        [true, true, true, true, false]
    );
    review.complete();
    assert_eq!(
        days.map(|today| review.asks_for_fixes(today)),
        [true, true, false, false, false]
    );
}

#[test]
fn names_active_aspirations_with_no_active_goal_and_active_projects_with_no_open_action() {
    let lonely = aspiration(Activity::Active);
    let only_done_goal = aspiration(Activity::Active);
    let healthy = aspiration(Activity::Active);
    let resting = aspiration(Activity::Inactive);
    let goals = [
        goal(&only_done_goal, GoalStatus::Completed),
        goal(&healthy, GoalStatus::Active),
        goal(&healthy, GoalStatus::NotStarted),
        goal(&resting, GoalStatus::Active),
    ];
    let stalled = project(&goals[1], ProjectStatus::Active);
    let moving = project(&goals[1], ProjectStatus::Active);
    let paused = project(&goals[1], ProjectStatus::OnHold);
    let asks_nothing = project(&goals[3], ProjectStatus::Active);
    let without_goal = [&lonely, &only_done_goal].map(|a| (a.id(), a.title().clone()));
    let without_action = [(stalled.id(), stalled.title().clone())];
    let open_actions: OpenActionCounts = [(moving.id(), 2), (paused.id(), 0)].into();

    let rollup = WeekRollup::build(
        week(),
        WeekData {
            actions: &[],
            entries: &[],
            aspirations: &[lonely, only_done_goal, healthy, resting],
            goals: &goals,
            projects: &[stalled, moving, paused, asks_nothing],
            open_actions: &open_actions,
            duo_cycle: None,
            trackers: &TrackerLineup::restore(Vec::new()),
            tracker_entries: &[],
        },
    );

    assert_eq!(rollup.aspirations_without_goal, without_goal);
    assert_eq!(rollup.stalled_projects, without_action);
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
                trackers: &TrackerLineup::restore(Vec::new()),
                tracker_entries: &[],
            },
        );
        assert_eq!(rollup.duo_cycle, expected);
    }
}

// --- Tracker summaries ------------------------------------------------------

/// A Tracker at `position`, or archived when `None`.
fn tracker(name: &str, kind: TrackerKind, position: Option<u8>) -> Tracker {
    Tracker::restore(
        TrackerId::new(),
        TrackerName::parse(name).unwrap(),
        kind,
        position,
        1,
    )
}

fn hours() -> TrackerKind {
    TrackerKind::Number {
        unit: Unit::parse("h").unwrap(),
        decimals: Decimals::new(1).unwrap(),
    }
}

fn number(raw: &str) -> TrackedValue {
    TrackedValue::Number(Decimal::parse(raw).unwrap())
}

fn scale(point: u32) -> TrackedValue {
    TrackedValue::Scale(ScaleValue::new(point).unwrap())
}

fn average(raw: &str) -> TrackerTally {
    TrackerTally::Average(Some(Decimal::parse(raw).unwrap()))
}

fn value(tracker: &Tracker, day: u32, value: TrackedValue) -> TrackerEntry {
    TrackerEntry::restore(tracker.id(), date(day), value)
}

fn tracked(trackers: &[Tracker], values: &[TrackerEntry]) -> WeekRollup {
    WeekRollup::build(
        week(),
        WeekData {
            actions: &[],
            entries: &[],
            aspirations: &[],
            goals: &[],
            projects: &[],
            open_actions: &HashMap::new(),
            duo_cycle: None,
            trackers: &TrackerLineup::restore(trackers.to_vec()),
            tracker_entries: values,
        },
    )
}

fn summary(tracker: &Tracker, days_recorded: u32, tally: TrackerTally) -> TrackerSummary {
    TrackerSummary {
        tracker: tracker.id(),
        days_recorded,
        tally,
    }
}

#[test]
fn sleep_of_7_5_6_and_8_hours_averages_7_2_at_one_decimal_place() {
    let sleep = tracker("Sleep", hours(), Some(0));
    let values = [
        value(&sleep, 11, number("7.5")),
        value(&sleep, 12, number("6.0")),
        value(&sleep, 14, number("8")),
    ];

    let rollup = tracked(std::slice::from_ref(&sleep), &values);

    assert_eq!(rollup.trackers, [summary(&sleep, 3, average("7.2"))]);
}

#[test]
fn an_average_rounds_half_away_from_zero_to_the_places_it_shows() {
    let sleep = tracker("Sleep", hours(), Some(0));
    let energy = tracker("Energy", TrackerKind::Scale, Some(1));
    let mood = tracker("Mood", TrackerKind::Scale, Some(2));
    let values = [
        // 7.25 exactly, half way: 7.3.
        value(&sleep, 11, number("7.5")),
        value(&sleep, 12, number("7")),
        // 4.333: 4.3, at one place though every value is whole.
        value(&energy, 11, scale(4)),
        value(&energy, 12, scale(4)),
        value(&energy, 13, scale(5)),
        // 4.667: 4.7.
        value(&mood, 11, scale(4)),
        value(&mood, 12, scale(5)),
        value(&mood, 13, scale(5)),
    ];

    let rollup = tracked(&[sleep.clone(), energy.clone(), mood.clone()], &values);

    assert_eq!(
        rollup.trackers,
        [
            summary(&sleep, 2, average("7.3")),
            summary(&energy, 3, average("4.3")),
            summary(&mood, 3, average("4.7")),
        ]
    );
}

#[test]
fn a_yes_no_tracker_counts_only_its_yes_days() {
    let ran = tracker("Ran", TrackerKind::YesNo, Some(0));
    let values = [
        value(&ran, 11, TrackedValue::YesNo(true)),
        value(&ran, 12, TrackedValue::YesNo(false)),
        value(&ran, 13, TrackedValue::YesNo(true)),
    ];

    let rollup = tracked(std::slice::from_ref(&ran), &values);

    assert_eq!(
        rollup.trackers,
        [summary(&ran, 3, TrackerTally::YesDays(2))]
    );
}

#[test]
fn every_active_tracker_shows_and_an_archived_one_shows_when_it_has_a_value_in_the_week() {
    let sleep = tracker("Sleep", hours(), Some(1));
    let ran = tracker("Ran", TrackerKind::YesNo, Some(0));
    let read = tracker("Read", TrackerKind::YesNo, None);
    let energy = tracker("Energy", TrackerKind::Scale, None);
    let swam = tracker("Swam", TrackerKind::YesNo, None);
    let values = [
        // The Sunday before and the Monday after the week.
        value(&sleep, 10, number("9")),
        value(&swam, 18, TrackedValue::YesNo(true)),
        value(&read, 13, TrackedValue::YesNo(false)),
        value(&energy, 17, scale(2)),
    ];

    let rollup = tracked(
        &[
            sleep.clone(),
            ran.clone(),
            read.clone(),
            energy.clone(),
            swam,
        ],
        &values,
    );

    // Active by position, then archived by name; Swam has no value in the week.
    assert_eq!(
        rollup.trackers,
        [
            summary(&ran, 0, TrackerTally::YesDays(0)),
            summary(&sleep, 0, TrackerTally::Average(None)),
            summary(&energy, 1, average("2")),
            summary(&read, 1, TrackerTally::YesDays(0)),
        ]
    );
}

#[test]
fn each_day_lists_its_values_in_the_order_of_the_summaries() {
    let sleep = tracker("Sleep", hours(), Some(1));
    let ran = tracker("Ran", TrackerKind::YesNo, Some(0));
    let read = tracker("Read", TrackerKind::YesNo, None);
    let values = [
        value(&sleep, 13, number("7.5")),
        value(&read, 13, TrackedValue::YesNo(true)),
        value(&ran, 13, TrackedValue::YesNo(false)),
        value(&sleep, 15, number("6")),
    ];

    let rollup = tracked(&[sleep.clone(), ran.clone(), read.clone()], &values);

    let days: Vec<Vec<TrackerEntry>> = rollup.days.iter().map(|d| d.values.clone()).collect();
    assert_eq!(
        days,
        [
            vec![],
            vec![],
            vec![values[2], values[0], values[1]],
            vec![],
            vec![values[3]],
            vec![],
            vec![],
        ]
    );
}
