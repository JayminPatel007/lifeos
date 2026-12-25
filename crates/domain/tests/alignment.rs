use std::num::NonZeroU32;

use chrono::NaiveDate;
use domain::{
    Activity, AspirationDashboard, Goal, GoalId, GoalStatus, LifeAspiration, LifeAspirationId,
    OpenActionCounts, Project, ProjectHealth, ProjectId, ProjectStatus, Title, TopicSet,
};

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn aspiration(activity: Activity) -> LifeAspiration {
    LifeAspiration::restore(
        LifeAspirationId::new(),
        Title::parse("Health that lasts").unwrap(),
        "",
        activity,
    )
}

fn goal(of: &LifeAspiration, title: &str, target: NaiveDate, status: GoalStatus) -> Goal {
    Goal::restore(
        GoalId::new(),
        of.id(),
        Title::parse(title).unwrap(),
        target,
        status,
        TopicSet::empty(),
        NaiveDate::from_ymd_opt(2027, 1, 4).unwrap(),
        None,
        None,
        None,
    )
}

fn project(of: &Goal, title: &str, target: NaiveDate) -> Project {
    Project::create(
        ProjectId::new(),
        of.id(),
        Title::parse(title).unwrap(),
        target,
    )
}

/// Each Goal title with the titles of its Projects, in dashboard order.
fn tree(view: &AspirationDashboard) -> Vec<(&str, Vec<&str>)> {
    view.goals
        .iter()
        .map(|section| {
            (
                section.goal.title().as_str(),
                section
                    .projects
                    .iter()
                    .map(|(p, _)| p.title().as_str())
                    .collect(),
            )
        })
        .collect()
}

fn goal_titles(view: &AspirationDashboard) -> Vec<&str> {
    tree(view).into_iter().map(|(g, _)| g).collect()
}

#[test]
fn an_active_aspiration_with_only_not_started_goals_needs_an_active_goal() {
    let a = aspiration(Activity::Active);
    let goals = [
        goal(&a, "Run a 10K", date(2027, 6, 30), GoalStatus::NotStarted),
        goal(
            &a,
            "Sleep 8 hours",
            date(2027, 3, 1),
            GoalStatus::NotStarted,
        ),
    ];
    assert!(
        AspirationDashboard::build(a, goals, [], [], &OpenActionCounts::new()).needs_active_goal
    );
}

#[test]
fn an_active_aspiration_with_no_goals_needs_an_active_goal() {
    let view = AspirationDashboard::build(
        aspiration(Activity::Active),
        [],
        [],
        [],
        &OpenActionCounts::new(),
    );
    assert!(view.needs_active_goal);
    assert_eq!(tree(&view), []);
}

#[test]
fn an_active_aspiration_with_only_completed_and_dropped_goals_needs_an_active_goal() {
    let a = aspiration(Activity::Active);
    let goals = [
        goal(&a, "Run a 5K", date(2026, 6, 30), GoalStatus::Completed),
        goal(&a, "Swim a mile", date(2026, 9, 1), GoalStatus::Dropped),
    ];
    assert!(
        AspirationDashboard::build(a, goals, [], [], &OpenActionCounts::new()).needs_active_goal
    );
}

#[test]
fn an_active_aspiration_with_an_active_goal_does_not_need_one() {
    let a = aspiration(Activity::Active);
    let goals = [
        goal(&a, "Run a 10K", date(2027, 6, 30), GoalStatus::Active),
        goal(
            &a,
            "Sleep 8 hours",
            date(2027, 3, 1),
            GoalStatus::NotStarted,
        ),
    ];
    assert!(
        !AspirationDashboard::build(a, goals, [], [], &OpenActionCounts::new()).needs_active_goal
    );
}

#[test]
fn an_inactive_aspiration_never_needs_an_active_goal() {
    let a = aspiration(Activity::Inactive);
    let goals = [goal(
        &a,
        "Run a 10K",
        date(2027, 6, 30),
        GoalStatus::NotStarted,
    )];
    assert!(
        !AspirationDashboard::build(a, goals, [], [], &OpenActionCounts::new()).needs_active_goal
    );
    assert!(
        !AspirationDashboard::build(
            aspiration(Activity::Inactive),
            [],
            [],
            [],
            &OpenActionCounts::new()
        )
        .needs_active_goal
    );
}

#[test]
fn an_active_goal_of_another_aspiration_does_not_count() {
    let a = aspiration(Activity::Active);
    let other = aspiration(Activity::Active);
    let goals = [goal(
        &other,
        "Learn Rust",
        date(2027, 1, 1),
        GoalStatus::Active,
    )];
    assert!(
        AspirationDashboard::build(a, goals, [], [], &OpenActionCounts::new()).needs_active_goal
    );
}

#[test]
fn goals_are_ordered_by_target_date() {
    // Created latest-target first, so creation order alone would be backwards.
    let a = aspiration(Activity::Active);
    let goals = [
        goal(&a, "December", date(2027, 12, 1), GoalStatus::NotStarted),
        goal(&a, "June", date(2027, 6, 30), GoalStatus::Active),
        goal(&a, "March", date(2027, 3, 1), GoalStatus::NotStarted),
    ];
    let view = AspirationDashboard::build(a, goals, [], [], &OpenActionCounts::new());
    assert_eq!(goal_titles(&view), ["March", "June", "December"]);
}

#[test]
fn creation_order_breaks_a_tie_on_goal_target_date() {
    let a = aspiration(Activity::Active);
    let first = goal(&a, "First", date(2027, 6, 30), GoalStatus::NotStarted);
    let second = goal(&a, "Second", date(2027, 6, 30), GoalStatus::NotStarted);
    let third = goal(&a, "Third", date(2027, 6, 30), GoalStatus::NotStarted);
    let view =
        AspirationDashboard::build(a, [third, first, second], [], [], &OpenActionCounts::new());
    assert_eq!(goal_titles(&view), ["First", "Second", "Third"]);
}

#[test]
fn projects_are_grouped_under_their_goal() {
    let a = aspiration(Activity::Active);
    let run = goal(&a, "Run a 10K", date(2027, 6, 30), GoalStatus::Active);
    let sleep = goal(
        &a,
        "Sleep 8 hours",
        date(2027, 3, 1),
        GoalStatus::NotStarted,
    );
    let projects = [
        project(&run, "Couch-to-10K plan", date(2027, 5, 1)),
        project(&sleep, "Blackout curtains", date(2027, 1, 15)),
        project(&run, "Buy running shoes", date(2027, 2, 1)),
    ];
    let view = AspirationDashboard::build(a, [run, sleep], projects, [], &OpenActionCounts::new());
    assert_eq!(
        tree(&view),
        [
            ("Sleep 8 hours", vec!["Blackout curtains"]),
            ("Run a 10K", vec!["Buy running shoes", "Couch-to-10K plan"]),
        ]
    );
}

#[test]
fn a_goal_without_projects_has_an_empty_list() {
    let a = aspiration(Activity::Active);
    let run = goal(&a, "Run a 10K", date(2027, 6, 30), GoalStatus::Active);
    let view = AspirationDashboard::build(a, [run], [], [], &OpenActionCounts::new());
    assert_eq!(tree(&view), [("Run a 10K", vec![])]);
}

#[test]
fn creation_order_breaks_a_tie_on_project_target_date() {
    let a = aspiration(Activity::Active);
    let run = goal(&a, "Run a 10K", date(2027, 6, 30), GoalStatus::Active);
    let first = project(&run, "First", date(2027, 2, 1));
    let second = project(&run, "Second", date(2027, 2, 1));
    let third = project(&run, "Third", date(2027, 2, 1));
    let view = AspirationDashboard::build(
        a,
        [run],
        [third, first, second],
        [],
        &OpenActionCounts::new(),
    );
    assert_eq!(
        tree(&view),
        [("Run a 10K", vec!["First", "Second", "Third"])]
    );
}

#[test]
fn goals_of_other_aspirations_are_left_out_with_their_projects() {
    let a = aspiration(Activity::Active);
    let other = aspiration(Activity::Active);
    let run = goal(&a, "Run a 10K", date(2027, 6, 30), GoalStatus::Active);
    let rust = goal(&other, "Learn Rust", date(2027, 1, 1), GoalStatus::Active);
    let projects = [
        project(&rust, "Read the book", date(2027, 1, 1)),
        project(&run, "Buy running shoes", date(2027, 2, 1)),
    ];
    let view = AspirationDashboard::build(a, [rust, run], projects, [], &OpenActionCounts::new());
    assert_eq!(tree(&view), [("Run a 10K", vec!["Buy running shoes"])]);
}

#[test]
fn projects_of_goals_not_given_are_left_out() {
    let a = aspiration(Activity::Active);
    let run = goal(&a, "Run a 10K", date(2027, 6, 30), GoalStatus::Active);
    let missing = goal(&a, "Not loaded", date(2027, 1, 1), GoalStatus::Active);
    let projects = [project(&missing, "Orphan", date(2027, 1, 1))];
    let view = AspirationDashboard::build(a, [run], projects, [], &OpenActionCounts::new());
    assert_eq!(tree(&view), [("Run a 10K", vec![])]);
}

#[test]
fn the_dashboard_carries_the_aspiration() {
    let a = aspiration(Activity::Active);
    let id = a.id();
    let view = AspirationDashboard::build(a, [], [], [], &OpenActionCounts::new());
    assert_eq!(view.aspiration.id(), id);
    assert_eq!(view.aspiration.title().as_str(), "Health that lasts");
}

fn with_status(project: Project, status: ProjectStatus) -> Project {
    Project::restore(
        project.id(),
        project.goal(),
        project.title().clone(),
        project.target(),
        status,
    )
}

/// Each Project title with its health, in dashboard order.
fn health(view: &AspirationDashboard) -> Vec<(&str, ProjectHealth)> {
    view.goals
        .iter()
        .flat_map(|section| &section.projects)
        .map(|(p, h)| (p.title().as_str(), *h))
        .collect()
}

#[test]
fn an_active_project_shows_its_open_actions_or_that_it_has_no_next_action() {
    let a = aspiration(Activity::Active);
    let run = goal(&a, "Run a 10K", date(2027, 6, 30), GoalStatus::Active);
    let shoes = with_status(
        project(&run, "Buy running shoes", date(2027, 2, 1)),
        ProjectStatus::Active,
    );
    let plan = with_status(
        project(&run, "Couch-to-10K plan", date(2027, 5, 1)),
        ProjectStatus::Active,
    );
    let open_actions = OpenActionCounts::from([(shoes.id(), 2), (plan.id(), 0)]);
    let view = AspirationDashboard::build(a, [run], [plan, shoes], [], &open_actions);
    assert_eq!(
        health(&view),
        [
            (
                "Buy running shoes",
                ProjectHealth::OpenActions(NonZeroU32::new(2).unwrap())
            ),
            ("Couch-to-10K plan", ProjectHealth::NoNextAction),
        ]
    );
}

#[test]
fn a_project_that_is_not_active_has_no_health_whatever_its_actions() {
    let a = aspiration(Activity::Active);
    let run = goal(&a, "Run a 10K", date(2027, 6, 30), GoalStatus::Active);
    let projects = [
        (ProjectStatus::Planned, date(2027, 2, 1)),
        (ProjectStatus::OnHold, date(2027, 3, 1)),
        (ProjectStatus::Completed, date(2027, 4, 1)),
    ]
    .map(|(status, target)| with_status(project(&run, "Some project", target), status));
    let open_actions: OpenActionCounts = projects.iter().map(|p| (p.id(), 3)).collect();
    let view = AspirationDashboard::build(a, [run], projects, [], &open_actions);
    assert_eq!(
        health(&view),
        [("Some project", ProjectHealth::NotActive); 3]
    );
}
