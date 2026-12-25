//! The `aspiration_dashboard` scenario: one sequential run that builds the
//! aspiration "Health that lasts" with a Goal and two Projects through the UI
//! only, against the real stack. Each part picks up the state the part
//! before it left behind.

use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDate;
use client::{App, FixedClock, WINDOW_SIZE};
use e2e::{Stack, shot, wait_for_label, wait_until};
use egui::accesskit::Role;
use egui::{Key, Modifiers, Rangef};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use proto::lifeos::v1::{GetAspirationDashboardResponse, GoalStatus, ProjectStatus};

const SCENARIO: &str = "aspiration_dashboard";
const TODAY: &str = "2027-01-11";
const WAIT: Duration = Duration::from_secs(10);
const ASPIRATION: &str = "Health that lasts";
const WHY: &str = "Strong, rested and moving well at eighty.";
const GOAL: &str = "Run a 10K";
const PROMPT: &str = "This aspiration has no active goal";
/// Labels that show while a request is in flight.
const PENDING: [&str; 2] = ["Saving…", "Updating…"];

#[test]
fn aspiration_dashboard() {
    let mut stack = Stack::start();
    let mut harness = open_app(&stack);

    create_aspiration(&mut harness);
    add_goal(&mut harness, &stack);
    let tree = add_projects(&mut harness, &stack);
    switch_zones(&mut harness, &tree);
    drop(harness);
    restart(&mut stack, &tree);
}

/// A fresh client `App` against the stack's server, as a reopened client
/// would start: on the Focus Zone.
fn open_app(stack: &Stack) -> Harness<'static, App> {
    let server = stack.addr().into();
    let today = NaiveDate::parse_from_str(TODAY, "%Y-%m-%d").unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::Vec2::from(WINDOW_SIZE))
        .build_eframe(move |cc| App::new(cc, server, Arc::new(FixedClock(today))));
    wait_for_label(&mut harness, "Nothing planned for today.", WAIT);
    wait_for_label(&mut harness, "Connected to server v", WAIT);
    assert_eq!(
        selected_tab(&harness),
        "Focus Zone",
        "the client starts on the Focus Zone"
    );
    harness
}

/// Part `create_aspiration`: the Alignment Zone starts empty, a blank title
/// adds nothing, and a new aspiration opens on a dashboard that asks for an
/// active Goal.
fn create_aspiration(harness: &mut Harness<'_, App>) {
    switch_to(harness, "Alignment Zone");
    wait_for_label(harness, "No Life Aspirations yet", WAIT);
    shot(harness, SCENARIO, "alignment-empty");

    harness.get_by_label("Create").click();
    wait_for_label(harness, "Title is required", WAIT);
    assert!(
        harness.query_by_label("Saving…").is_none(),
        "nothing is sent"
    );

    type_into(harness, "New aspiration", ASPIRATION);
    type_into(harness, "Why it matters", WHY);
    harness.get_by_label("Create").click();
    let open = format!("Open {ASPIRATION}");
    wait_until(harness, "the saved aspiration", WAIT, |h| {
        h.query_by_label(&open).is_some() && settled(h)
    });
    assert!(harness.query_by_label("Title is required").is_none());
    assert!(
        on_row(harness, &open, &["Active"]).is_some(),
        "a new aspiration is Active"
    );
    harness.get_by_label(WHY);

    harness.get_by_label(&open).click();
    wait_for_label(harness, PROMPT, WAIT);
    wait_for_label(harness, "No goals yet.", WAIT);
    harness.get_by_label(WHY);
    assert_eq!(Tree::read(harness), Tree(vec![]));
    shot(harness, SCENARIO, "aspiration-no-goal");
}

/// Part `add_goal`: a date that does not parse adds nothing, the new Goal
/// offers only the changes its status allows, and an Active Goal ends the
/// prompt.
fn add_goal(harness: &mut Harness<'_, App>, stack: &Stack) {
    let mut api = stack.alignment_api();
    let [aspiration] = api.list_aspirations().try_into().expect("one aspiration");

    type_into(harness, "New goal", GOAL);
    type_into(harness, "Target of the new goal", "2027-02-30");
    harness.get_by_label("Add goal").click();
    wait_for_label(harness, "Not a date", WAIT);
    assert!(
        harness.query_by_label("Saving…").is_none(),
        "nothing is sent"
    );
    assert!(
        api.dashboard(&aspiration.id).goals.is_empty(),
        "the server has no Goal"
    );

    replace_text(harness, "Target of the new goal", "2027-06-30");
    harness.key_press(Key::Enter);
    let not_started = Tree::goal(GOAL, "Not started", "Target 30 Jun 2027", &[]);
    wait_for_tree(harness, &not_started);
    harness.get_by_label(PROMPT);
    assert_eq!(goal_buttons(harness), ["Activate", "Drop"]);

    harness.get_by_label(&format!("Activate {GOAL}")).click();
    let active = Tree::goal(GOAL, "Active", "Target 30 Jun 2027", &[]);
    wait_for_tree(harness, &active);
    assert!(
        harness.query_by_label(PROMPT).is_none(),
        "the prompt is gone"
    );
    assert_eq!(goal_buttons(harness), ["Complete", "Drop"]);
    shot(harness, SCENARIO, "goal-active");
}

/// Part `add_projects`: two Projects added under the Goal list by target
/// date, which is the reverse of the order they were added in. Returns the
/// tree the UI shows.
fn add_projects(harness: &mut Harness<'_, App>, stack: &Stack) -> Tree {
    harness
        .get_by_label(&format!("Add project to {GOAL}"))
        .click();
    let title_field = format!("Project title for {GOAL}");
    let target_field = format!("Project target for {GOAL}");
    wait_until(harness, "the Add project form", WAIT, |h| {
        h.query_by_label(&title_field).is_some()
    });
    assert!(
        harness.get_by_label(&title_field).is_focused(),
        "the Project title field takes focus"
    );

    type_into(harness, &title_field, "Couch-to-10K plan");
    type_into(harness, &target_field, "2027-05-01");
    harness
        .get_by_label(&format!("Add the project to {GOAL}"))
        .click();
    wait_for_label(harness, "Couch-to-10K plan", WAIT);
    type_into(harness, &title_field, "Buy running shoes");
    type_into(harness, &target_field, "2027-02-01");
    harness.key_press(Key::Enter);
    wait_for_label(harness, "Buy running shoes", WAIT);
    harness
        .get_by_label(&format!("Close adding a project to {GOAL}"))
        .click();
    wait_until(harness, "the Add project form closed", WAIT, |h| {
        h.query_by_label(&title_field).is_none()
    });

    let expected = Tree::goal(
        GOAL,
        "Active",
        "Target 30 Jun 2027",
        &[
            ("Buy running shoes", "Planned", "Target 1 Feb 2027"),
            ("Couch-to-10K plan", "Planned", "Target 1 May 2027"),
        ],
    );
    wait_for_tree(harness, &expected);

    let mut api = stack.alignment_api();
    let [aspiration] = api.list_aspirations().try_into().expect("one aspiration");
    let server = api.dashboard(&aspiration.id);
    assert_eq!(Tree::from_server(&server), expected, "the server agrees");
    assert!(!server.needs_active_goal);
    shot(harness, SCENARIO, "projects");
    expected
}

/// Part `switch_zones`: the Focus Zone and back keeps the open dashboard
/// as it was, without a round trip.
fn switch_zones(harness: &mut Harness<'_, App>, tree: &Tree) {
    switch_to(harness, "Focus Zone");
    wait_for_label(harness, "Nothing planned for today.", WAIT);
    assert!(
        harness.query_by_label(GOAL).is_none(),
        "the dashboard is hidden"
    );

    switch_to(harness, "Alignment Zone");
    assert_eq!(
        Tree::read(harness),
        *tree,
        "the first frame back shows the tree"
    );
    harness.get_by_label("Back to Alignment Zone");
}

/// Part `restart`: after a server restart, a new client finds the same tree.
fn restart(stack: &mut Stack, tree: &Tree) {
    stack.restart_server();
    let mut harness = open_app(stack);
    switch_to(&mut harness, "Alignment Zone");
    let open = format!("Open {ASPIRATION}");
    wait_for_label(&mut harness, &open, WAIT);
    harness.get_by_label(&open).click();
    wait_for_tree(&mut harness, tree);
    assert!(harness.query_by_label(PROMPT).is_none());
    harness.get_by_label(WHY);
    shot(&mut harness, SCENARIO, "after-restart");
}

/// What the dashboard shows: each Goal with its status, target and Projects,
/// top to bottom.
#[derive(Debug, Clone, PartialEq)]
struct Tree(Vec<GoalNode>);

#[derive(Debug, Clone, PartialEq)]
struct GoalNode {
    title: String,
    status: String,
    target: String,
    projects: Vec<[String; 3]>,
}

/// Every status word a Goal or Project pill can show.
const STATUSES: [&str; 6] = [
    "Not started",
    "Active",
    "Completed",
    "Dropped",
    "Planned",
    "On hold",
];

impl Tree {
    /// One Goal and its Projects, each as (title, status, target).
    fn goal(title: &str, status: &str, target: &str, projects: &[(&str, &str, &str)]) -> Self {
        Tree(vec![GoalNode {
            title: title.to_owned(),
            status: status.to_owned(),
            target: target.to_owned(),
            projects: projects
                .iter()
                .map(|(t, s, d)| [(*t).to_owned(), (*s).to_owned(), (*d).to_owned()])
                .collect(),
        }])
    }

    /// Reads the tree from the accessibility tree: Goals are headings,
    /// Projects are list items, and each belongs to the nearest Goal above
    /// it. The status and target are the labels on the same row.
    fn read(harness: &Harness<'_, App>) -> Self {
        let rows = |role| {
            let mut rows: Vec<(f32, String, Rangef)> = harness
                .query_all_by_role(role)
                .map(|n| {
                    let label = n.accesskit_node().label().unwrap_or_default();
                    (n.rect().top(), label, n.rect().y_range())
                })
                .collect();
            rows.sort_by(|a, b| a.0.total_cmp(&b.0));
            rows
        };
        let row_labels = |y: Rangef| {
            let status = on_row_range(harness, y, &STATUSES).expect("a status pill on the row");
            let target = harness
                .query_all_by_role(Role::Label)
                .filter_map(|n| {
                    let value = n.value()?;
                    (value.starts_with("Target ") && y.contains(n.rect().center().y))
                        .then_some(value)
                })
                .next()
                .expect("a target on the row");
            (status, target)
        };
        let mut goals: Vec<(f32, GoalNode)> = rows(Role::Heading)
            .into_iter()
            .map(|(top, title, y)| {
                let (status, target) = row_labels(y);
                let goal = GoalNode {
                    title,
                    status,
                    target,
                    projects: Vec::new(),
                };
                (top, goal)
            })
            .collect();
        for (top, title, y) in rows(Role::ListItem) {
            let (status, target) = row_labels(y);
            let (_, goal) = goals
                .iter_mut()
                .rev()
                .find(|(goal_top, _)| *goal_top < top)
                .unwrap_or_else(|| panic!("Project {title:?} sits under no Goal"));
            goal.projects.push([title, status, target]);
        }
        Tree(goals.into_iter().map(|(_, goal)| goal).collect())
    }

    /// The same tree from `GetAspirationDashboard`, in the UI's words.
    fn from_server(response: &GetAspirationDashboardResponse) -> Self {
        let target = |date: &str| {
            let date = NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap();
            format!("Target {}", date.format("%-d %b %Y"))
        };
        Tree(
            response
                .goals
                .iter()
                .map(|row| {
                    let goal = row.goal.as_ref().expect("a row has a Goal");
                    let status = match goal.status() {
                        GoalStatus::NotStarted => "Not started",
                        GoalStatus::Active => "Active",
                        GoalStatus::Completed => "Completed",
                        GoalStatus::Dropped => "Dropped",
                        GoalStatus::Unspecified => panic!("a Goal without a status"),
                    };
                    let projects = row
                        .projects
                        .iter()
                        .map(|p| {
                            let status = match p.status() {
                                ProjectStatus::Planned => "Planned",
                                ProjectStatus::Active => "Active",
                                ProjectStatus::OnHold => "On hold",
                                ProjectStatus::Completed => "Completed",
                                ProjectStatus::Dropped => "Dropped",
                                ProjectStatus::Unspecified => {
                                    panic!("a Project without a status")
                                }
                            };
                            [p.title.clone(), status.to_owned(), target(&p.target)]
                        })
                        .collect();
                    GoalNode {
                        title: goal.title.clone(),
                        status: status.to_owned(),
                        target: target(&goal.target),
                        projects,
                    }
                })
                .collect(),
        )
    }
}

/// Waits until nothing is pending and the dashboard shows `tree`.
fn wait_for_tree(harness: &mut Harness<'_, App>, tree: &Tree) {
    wait_until(harness, &format!("{tree:?}"), WAIT, |h| {
        settled(h) && Tree::read(h) == *tree
    });
}

fn settled(harness: &Harness<'_, App>) -> bool {
    PENDING
        .iter()
        .all(|pending| harness.query_by_label(pending).is_none())
}

/// The one of `words` that a label on the same row as the widget `name` shows.
fn on_row(harness: &Harness<'_, App>, name: &str, words: &[&str]) -> Option<String> {
    on_row_range(harness, harness.get_by_label(name).rect().y_range(), words)
}

fn on_row_range(harness: &Harness<'_, App>, row: Rangef, words: &[&str]) -> Option<String> {
    harness
        .query_all_by_role(Role::Label)
        .filter_map(|n| {
            let value = n.value()?;
            (words.contains(&value.as_str()) && row.contains(n.rect().center().y)).then_some(value)
        })
        .next()
}

/// The status buttons on the Goal's row, left to right, without the title.
fn goal_buttons(harness: &Harness<'_, App>) -> Vec<String> {
    let suffix = format!(" {GOAL}");
    let mut buttons: Vec<(f32, String)> = harness
        .query_all_by_role(Role::Button)
        .filter_map(|b| {
            let label = b.accesskit_node().label()?;
            let verb = label.strip_suffix(&suffix)?;
            let status = ["Add", "Close", "Choose Topics"]
                .iter()
                .all(|other| !verb.starts_with(other));
            status.then(|| (b.rect().left(), verb.to_owned()))
        })
        .collect();
    buttons.sort_by(|a, b| a.0.total_cmp(&b.0));
    buttons.into_iter().map(|b| b.1).collect()
}

fn selected_tab(harness: &Harness<'_, App>) -> String {
    let selected: Vec<String> = harness
        .query_all_by_role(Role::Tab)
        .filter(|t| t.accesskit_node().is_selected() == Some(true))
        .filter_map(|t| t.accesskit_node().label())
        .collect();
    let [tab] = selected.try_into().expect("exactly one selected tab");
    tab
}

/// Clicks the zone's tab and waits until it is the selected one. That takes
/// two frames, because the click lands after the tabs have painted.
fn switch_to(harness: &mut Harness<'_, App>, zone: &str) {
    harness.get_by_role_and_label(Role::Tab, zone).click();
    wait_until(harness, &format!("{zone} selected"), WAIT, |h| {
        selected_tab(h) == zone
    });
}

fn type_into(harness: &mut Harness<'_, App>, field: &str, text: &str) {
    harness.get_by_label(field).focus();
    harness.step();
    harness.get_by_label(field).type_text(text);
    harness.step();
}

/// Selects everything in `field` and types `text` over it.
fn replace_text(harness: &mut Harness<'_, App>, field: &str, text: &str) {
    harness.get_by_label(field).focus();
    harness.step();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.step();
    harness.get_by_label(field).type_text(text);
    harness.step();
}
