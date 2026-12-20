//! The `hierarchy` scenario: one sequential run against the real stack that
//! connects daily work to direction. Part `pillars` writes the Purpose and
//! the Pillars through the UI only. Part `projects` activates Projects on
//! the dashboard, links Actions to them in the Focus Zone, and reads each
//! Project's health. Part `routines` adds a Routine, turns it into today's
//! Action, pauses it, and checks that everything survives a restart.

use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDate;
use client::{App, FixedClock, WINDOW_SIZE};
use e2e::{Stack, choose, shot, wait_for_label, wait_until};
use egui::accesskit::Role;
use egui::{Key, Rangef};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use proto::lifeos::v1::{Action, GoalStatus, Priority, ProjectStatus, RoutineStatus};

const SCENARIO: &str = "hierarchy";
const TODAY: &str = "2027-01-11";
const WAIT: Duration = Duration::from_secs(10);
const PURPOSE: &str = "Live well and help others grow";
const PILLARS: [&str; 3] = ["Health", "Craft", "Family"];
const HINT: &str = "PPV Pro suggests two to six Pillars.";
const DUPLICATE: &str = "Already a Pillar";
const STALE: &str = "Someone else changed these. Reload to see them.";
/// The Pillars another client saves during part `pillars`, which stay.
const THEIRS: [&str; 4] = ["Health", "Craft", "Family", "Friends"];
const EDIT: &str = "Edit Pillars and Purpose";
/// Labels that show while a request is in flight.
const PENDING: [&str; 6] = [
    "Saving…",
    "Loading…",
    "Linking…",
    "Completing…",
    "Updating…",
    "Adding…",
];
const ASPIRATION: &str = "Health that lasts";
const GOAL: &str = "Run a 10K";
const SHOES: &str = "Buy running shoes";
const PLAN: &str = "Couch-to-10K plan";
const ORDER: &str = "Order running shoes";
const PRINT: &str = "Print the 10K plan";
const NO_NEXT_ACTION: &str = "No next Action";
const ROUTINE: &str = "Morning run";
const ADDED: &str = "Added for today";

#[test]
fn hierarchy() {
    let mut stack = Stack::start();
    pillars(&stack);
    let aspiration = projects(&stack);
    routines(&mut stack, &aspiration);
}

/// Part `pillars`: a new install shows the hint, a saved set shows as pills
/// in the order written, a repeated Pillar saves nothing, a rebuilt App
/// shows the same set, and a stale save keeps the edits until Reload.
fn pillars(stack: &Stack) {
    let mut api = stack.alignment_api();
    let mut harness = open_alignment_zone(stack);

    wait_until(&mut harness, "the empty Pillars", WAIT, |h| {
        settled(h) && h.query_by_label(HINT).is_some()
    });
    harness.get_by_label("No Purpose yet.");
    harness.get_by_label("No Pillars yet.");
    assert!(pills(&harness).is_empty());
    shot(&mut harness, SCENARIO, "pillars-empty");

    open_form(&mut harness);
    type_into(&mut harness, "Purpose", PURPOSE);
    type_into(&mut harness, "Pillar 1", PILLARS[0]);
    add_pillar(&mut harness, 2, PILLARS[1]);
    add_pillar(&mut harness, 3, PILLARS[2]);
    harness.get_by_label("Save").click();
    wait_for_pills(&mut harness, &PILLARS);
    harness.get_by_label(PURPOSE);
    assert!(
        harness.query_by_label(HINT).is_none(),
        "three Pillars need no hint"
    );
    let stored = api.pillars();
    assert_eq!(stored.purpose, PURPOSE, "the server has the Purpose");
    assert_eq!(
        stored.pillars, PILLARS,
        "the server has the Pillars in order"
    );
    assert_eq!(stored.version, 1);
    assert!(!stored.needs_more_pillars);
    shot(&mut harness, SCENARIO, "pillars-saved");

    open_form(&mut harness);
    add_pillar(&mut harness, 4, "health");
    harness.get_by_label("Save").click();
    wait_for_label(&mut harness, DUPLICATE, WAIT);
    assert!(settled(&harness), "nothing is sent");
    assert_eq!(api.pillars(), stored, "the server is unchanged");
    shot(&mut harness, SCENARIO, "pillar-duplicate");
    harness.get_by_label("Cancel").click();
    wait_for_pills(&mut harness, &PILLARS);

    drop(harness);
    let mut harness = open_alignment_zone(stack);
    wait_for_pills(&mut harness, &PILLARS);
    harness.get_by_label(PURPOSE);
    assert!(harness.query_by_label(HINT).is_none());

    stale_save(&mut harness, stack);
}

/// Another client saves while the form is open. Save keeps the edits and
/// says why, and Reload fills the form with the other client's set.
fn stale_save(harness: &mut Harness<'_, App>, stack: &Stack) {
    let mut api = stack.alignment_api();
    open_form(harness);
    add_pillar(harness, 4, "Rest");
    add_pillar(harness, 5, "Play");
    add_pillar(harness, 6, "Faith");
    assert!(
        harness.query_by_label("Add pillar").is_none(),
        "Add pillar hides at six"
    );
    harness.get_by_label("Remove Pillar 6").click();
    wait_until(harness, "Pillar 6 removed", WAIT, |h| {
        h.query_by_label("Pillar 6").is_none() && h.query_by_label("Add pillar").is_some()
    });

    let stored = api.set_pillars(PURPOSE, &THEIRS);
    assert_eq!(stored.version, 2);
    harness.get_by_label("Save").click();
    wait_until(harness, "the stale-save message", WAIT, |h| {
        settled(h) && h.query_by_label(STALE).is_some()
    });
    assert_eq!(field(harness, "Pillar 4"), "Rest", "the edits stay");
    assert_eq!(field(harness, "Pillar 5"), "Play", "the edits stay");
    assert_eq!(api.pillars(), stored, "the other client's set stays");
    shot(harness, SCENARIO, "pillars-stale");

    harness.get_by_label("Reload").click();
    wait_until(harness, "the form filled with their set", WAIT, |h| {
        settled(h)
            && h.query_by_label(STALE).is_none()
            && h.query_by_label("Pillar 5").is_none()
            && field(h, "Pillar 4") == "Friends"
    });
    harness.get_by_label("Save").click();
    wait_for_pills(harness, &THEIRS);
    assert_eq!(api.pillars(), stored, "saving their set changes nothing");
}

/// Part `projects`: the dashboard activates Planned Projects, an Action
/// made with a Project shows the project name, **Link** sets and clears it,
/// and the dashboard counts each Active Project's open Actions until the
/// last one is done. Returns the aspiration's id.
fn projects(stack: &Stack) -> String {
    let mut api = stack.alignment_api();
    let aspiration = api.create_aspiration(ASPIRATION, "To keep up with my kids");
    let run = api.create_goal(&aspiration, GOAL, "2027-06-30");
    api.set_goal_status(&run, GoalStatus::Active);
    for (title, target) in [(PLAN, "2027-05-01"), (SHOES, "2027-02-01")] {
        api.create_project(&run, title, target);
    }
    let mut harness = open_app(stack);
    open_dashboard(&mut harness);
    for project in [SHOES, PLAN] {
        wait_for_buttons(
            &mut harness,
            project,
            &[
                &format!("Activate {project}"),
                &format!("Hold {project}"),
                &format!("Mark {project} notable…"),
            ],
        );
    }
    for project in [SHOES, PLAN] {
        harness.get_by_label(&format!("Activate {project}")).click();
        harness.step();
    }
    wait_for_health(
        &mut harness,
        &[(SHOES, NO_NEXT_ACTION), (PLAN, NO_NEXT_ACTION)],
    );
    for project in [SHOES, PLAN] {
        wait_for_buttons(
            &mut harness,
            project,
            &[
                &format!("Hold {project}"),
                &format!("Complete {project}"),
                &format!("Mark {project} notable…"),
            ],
        );
        assert!(row_labels(&harness, project).contains(&"Active".to_owned()));
    }
    let statuses: Vec<ProjectStatus> = api.dashboard(&aspiration).goals[0]
        .projects
        .iter()
        .map(|p| p.status())
        .collect();
    assert_eq!(statuses, [ProjectStatus::Active, ProjectStatus::Active]);

    // Switching zones asks for the Active Projects again, before the list
    // that the first Add answers, so they are in the menus by then.
    switch_to(&mut harness, "Focus Zone");
    wait_for_label(&mut harness, "Nothing planned for today.", WAIT);

    add_action(&mut harness, PRINT, "No project");
    wait_for_row(&mut harness, PRINT);
    link(&mut harness, PRINT, PLAN);
    wait_for_row(&mut harness, &format!("{PRINT}, {PLAN}"));
    link(&mut harness, PRINT, "No project");
    wait_for_row(&mut harness, PRINT);
    add_action(&mut harness, ORDER, SHOES);
    wait_for_row(&mut harness, &format!("{ORDER}, {SHOES}"));
    let listed = stack.focus_api().list_focus(TODAY);
    let titles: Vec<&String> = listed.project_titles.values().collect();
    assert_eq!(titles, [SHOES], "the server links only {ORDER:?}");
    shot(&mut harness, SCENARIO, "action-with-project");

    // The dashboard stays open in the Alignment Zone and reloads on return.
    switch_to(&mut harness, "Alignment Zone");
    wait_for_health(
        &mut harness,
        &[(SHOES, "1 open Action"), (PLAN, NO_NEXT_ACTION)],
    );
    let dashboard = api.dashboard(&aspiration);
    let counts: Vec<(String, u32)> = dashboard.goals[0]
        .projects
        .iter()
        .zip(&dashboard.goals[0].project_health)
        .map(|(p, h)| {
            assert_eq!(p.id, h.project_id, "health in project order");
            (p.title.clone(), h.open_actions)
        })
        .collect();
    assert_eq!(counts, [(SHOES.to_owned(), 1), (PLAN.to_owned(), 0)]);
    shot(&mut harness, SCENARIO, "project-health");

    switch_to(&mut harness, "Focus Zone");
    harness.get_by_label(&format!("Complete {ORDER}")).click();
    wait_until(&mut harness, "the Action done", WAIT, |h| {
        settled(h) && h.query_by_label("Completed today").is_some()
    });
    harness.get_by_role_and_label(Role::Label, &format!("{ORDER}, {SHOES}"));
    switch_to(&mut harness, "Alignment Zone");
    wait_for_health(
        &mut harness,
        &[(SHOES, NO_NEXT_ACTION), (PLAN, NO_NEXT_ACTION)],
    );
    aspiration
}

/// Part `routines`: **Add routine** adds an Active Routine, **Add today**
/// makes today's Action once however often it is asked, the Focus Zone
/// names the Routine on that Action's row, "Added for today" outlives the
/// App, and **Pause** hides the Routine's today controls. A restarted
/// server and a rebuilt App show the same Pillars, tree, and list.
fn routines(stack: &mut Stack, aspiration: &str) {
    let mut api = stack.alignment_api();
    let mut focus = stack.focus_api();
    let mut harness = open_app(stack);
    open_dashboard(&mut harness);
    harness
        .get_by_label(&format!("Add routine to {GOAL}"))
        .click();
    let field = format!("Routine title for {GOAL}");
    wait_until(&mut harness, "the Add routine form", WAIT, |h| {
        h.query_by_role_and_label(Role::TextInput, &field).is_some()
    });
    assert!(
        text_input(&harness, &field).is_focused(),
        "the Routine title field takes focus"
    );
    text_input(&harness, &field).type_text(ROUTINE);
    harness.step();
    harness
        .get_by_label(&format!("Add the routine to {GOAL}"))
        .click();
    let add_today = format!("Add {ROUTINE} today");
    let pause = format!("Pause {ROUTINE}");
    wait_for_buttons(&mut harness, ROUTINE, &[&add_today, &pause]);
    harness
        .get_by_label(&format!("Close adding a routine to {GOAL}"))
        .click();
    wait_until(&mut harness, "the Add routine form closed", WAIT, |h| {
        h.query_by_label(&field).is_none()
    });
    assert_eq!(row_labels(&harness, ROUTINE), ["Active", "Routine"]);
    let dashboard = api.dashboard(aspiration);
    let [routine] = &dashboard.goals[0].routines[..] else {
        panic!(
            "one Routine under {GOAL}: {:?}",
            dashboard.goals[0].routines
        );
    };
    assert_eq!(routine.title, ROUTINE);
    assert_eq!(routine.status(), RoutineStatus::Active);
    let routine_id = routine.id.clone();
    shot(&mut harness, SCENARIO, "routine");

    harness.get_by_label(&add_today).click();
    wait_until(&mut harness, "the Routine added for today", WAIT, |h| {
        settled(h) && row_labels(h, ROUTINE).iter().any(|l| l == ADDED)
    });
    assert!(harness.query_by_label(&add_today).is_none());
    let [today_action] = &routine_actions(&mut focus, &routine_id)[..] else {
        panic!("one Action for {ROUTINE}");
    };
    assert_eq!(today_action.title, ROUTINE);
    assert_eq!(today_action.do_date, TODAY);
    let listed = focus.list_focus(TODAY);
    assert_eq!(
        listed.routine_titles.get(&routine_id).map(String::as_str),
        Some(ROUTINE)
    );
    switch_to(&mut harness, "Focus Zone");
    let routine_row = format!("{ROUTINE}, Routine");
    wait_for_row(&mut harness, &routine_row);
    // Link… offers only marking the Action Notable: a Routine's Action
    // stays its Routine's.
    harness
        .get_by_label(&format!("Link {ROUTINE} to a project"))
        .click();
    wait_until(
        &mut harness,
        "the Routine Action's Link… menu",
        WAIT,
        |h| {
            h.query_by_role_and_label(Role::Button, "Mark notable…")
                .is_some()
        },
    );
    assert_eq!(
        harness.query_all_by_label("No project").count(),
        0,
        "a Routine's Action stays its Routine's"
    );
    harness.key_press(Key::Escape);
    wait_until(&mut harness, "the menu closed", WAIT, |h| {
        h.query_by_label("Mark notable…").is_none()
    });
    shot(&mut harness, SCENARIO, "routine-action");

    let again = focus.add_routine_today(&routine_id, TODAY, Priority::P1);
    assert_eq!(again.id, today_action.id, "the same Action comes back");
    assert_eq!(
        routine_actions(&mut focus, &routine_id),
        std::slice::from_ref(today_action),
        "no second Action is stored"
    );

    drop(harness);
    let mut harness = open_app(stack);
    wait_for_row(&mut harness, &routine_row);
    open_dashboard(&mut harness);
    wait_until(
        &mut harness,
        "\"Added for today\" in a new App",
        WAIT,
        |h| settled(h) && row_labels(h, ROUTINE).iter().any(|l| l == ADDED),
    );
    assert!(harness.query_by_label(&add_today).is_none());
    shot(&mut harness, SCENARIO, "routine-added");

    harness.get_by_label(&pause).click();
    let resume = format!("Resume {ROUTINE}");
    wait_for_buttons(&mut harness, ROUTINE, &[&resume]);
    assert_eq!(row_labels(&harness, ROUTINE), ["Paused", "Routine"]);
    let paused = api.dashboard(aspiration).goals[0].routines[0].status();
    assert_eq!(paused, RoutineStatus::Paused);

    let tree_before = tree(&harness);
    let stored = (
        api.pillars(),
        api.dashboard(aspiration),
        focus.list_focus(TODAY),
    );
    drop(harness);
    stack.restart_server();
    let mut api = stack.alignment_api();
    let mut focus = stack.focus_api();
    assert_eq!(
        (
            api.pillars(),
            api.dashboard(aspiration),
            focus.list_focus(TODAY)
        ),
        stored,
        "the server holds the same Pillars, tree and list"
    );
    let mut harness = open_app(stack);
    wait_for_row(&mut harness, &routine_row);
    wait_for_row(&mut harness, PRINT);
    harness.get_by_role_and_label(Role::Label, &format!("{ORDER}, {SHOES}"));
    switch_to(&mut harness, "Alignment Zone");
    wait_for_pills(&mut harness, &THEIRS);
    harness.get_by_label(PURPOSE);
    harness.get_by_label(&format!("Open {ASPIRATION}")).click();
    wait_until(&mut harness, "the same tree after a restart", WAIT, |h| {
        settled(h) && tree(h) == tree_before
    });
    shot(&mut harness, SCENARIO, "after-restart");
}

/// Every Action of the Routine in today's Focus Zone, open or done.
fn routine_actions(focus: &mut e2e::FocusApi, routine_id: &str) -> Vec<Action> {
    let listed = focus.list_focus(TODAY);
    let open = listed.open.into_iter().filter_map(|row| row.action);
    open.chain(listed.completed_today)
        .filter(|a| a.routine_id.as_deref() == Some(routine_id))
        .collect()
}

/// Each Goal, Project and Routine row of the dashboard, top to bottom, with
/// the labels and buttons on it, left to right.
fn tree(harness: &Harness<'_, App>) -> Vec<Vec<String>> {
    let mut titles: Vec<(f32, Rangef)> = harness
        .query_all_by_role(Role::Heading)
        .chain(harness.query_all_by_role(Role::ListItem))
        .map(|n| (n.rect().top(), n.rect().y_range()))
        .collect();
    titles.sort_by(|a, b| a.0.total_cmp(&b.0));
    titles
        .into_iter()
        .map(|(_, row)| {
            let mut on_row: Vec<(f32, String)> = [Role::Heading, Role::ListItem]
                .into_iter()
                .chain([Role::Label, Role::Button])
                .flat_map(|role| harness.query_all_by_role(role))
                .filter(|n| row.contains(n.rect().center().y))
                .filter_map(|n| {
                    let label = n.accesskit_node().label().or_else(|| n.value())?;
                    Some((n.rect().left(), label))
                })
                .collect();
            on_row.sort_by(|a, b| a.0.total_cmp(&b.0));
            on_row.into_iter().map(|(_, label)| label).collect()
        })
        .collect()
}

/// Waits until nothing is pending and the buttons on the row of `title`
/// are `expected`, left to right.
fn wait_for_buttons(harness: &mut Harness<'_, App>, title: &str, expected: &[&str]) {
    wait_until(
        harness,
        &format!("the buttons {expected:?} on {title:?}"),
        WAIT,
        |h| settled(h) && row_buttons(h, title) == expected,
    );
}

/// The buttons on the same row as the Project or Routine titled `title`,
/// left to right.
fn row_buttons(harness: &Harness<'_, App>, title: &str) -> Vec<String> {
    let Some(node) = harness.query_by_role_and_label(Role::ListItem, title) else {
        return Vec::new();
    };
    let row: Rangef = node.rect().y_range();
    let mut buttons: Vec<(f32, String)> = harness
        .query_all_by_role(Role::Button)
        .filter(|n| row.contains(n.rect().center().y))
        .filter_map(|n| Some((n.rect().left(), n.accesskit_node().label()?)))
        .collect();
    buttons.sort_by(|a, b| a.0.total_cmp(&b.0));
    buttons.into_iter().map(|(_, label)| label).collect()
}

/// Types `title` into the New Action form, chooses `project` in its
/// Project menu, and adds it.
fn add_action(harness: &mut Harness<'_, App>, title: &str, project: &str) {
    choose(harness, "Project", project);
    type_into(harness, "New Action", title);
    harness.get_by_label("Add").click();
    harness.step();
}

/// Waits for a settled row whose title, with its project name if it has
/// one, reads `label`.
fn wait_for_row(harness: &mut Harness<'_, App>, label: &str) {
    wait_until(harness, &format!("the row {label:?}"), WAIT, |h| {
        settled(h) && h.query_by_role_and_label(Role::Label, label).is_some()
    });
}

/// Opens the row's **Link…** menu and chooses `option`.
fn link(harness: &mut Harness<'_, App>, title: &str, option: &str) {
    harness
        .get_by_label(&format!("Link {title} to a project"))
        .click();
    wait_until(harness, &format!("the Link menu of {title:?}"), WAIT, |h| {
        h.query_by_role_and_label(Role::Button, option).is_some()
    });
    harness.get_by_role_and_label(Role::Button, option).click();
    harness.step();
}

fn switch_to(harness: &mut Harness<'_, App>, zone: &str) {
    harness.get_by_role_and_label(Role::Tab, zone).click();
    harness.step();
}

/// Goes to the Alignment Zone and opens the aspiration's dashboard.
fn open_dashboard(harness: &mut Harness<'_, App>) {
    switch_to(harness, "Alignment Zone");
    let open = format!("Open {ASPIRATION}");
    wait_for_label(harness, &open, WAIT);
    harness.get_by_label(&open).click();
    wait_for_label(harness, "Back to Alignment Zone", WAIT);
}

/// Waits until each Project row shows its health text.
fn wait_for_health(harness: &mut Harness<'_, App>, expected: &[(&str, &str)]) {
    wait_until(
        harness,
        &format!("Project health {expected:?}"),
        WAIT,
        |h| {
            settled(h)
                && expected
                    .iter()
                    .all(|(project, health)| row_labels(h, project).iter().any(|l| l == health))
        },
    );
}

/// The labels on the same row as the Project or Routine titled `title`,
/// in alphabetical order.
fn row_labels(harness: &Harness<'_, App>, title: &str) -> Vec<String> {
    let Some(node) = harness.query_by_role_and_label(Role::ListItem, title) else {
        return Vec::new();
    };
    let row: Rangef = node.rect().y_range();
    let mut labels: Vec<String> = harness
        .query_all_by_role(Role::Label)
        .filter(|n| row.contains(n.rect().center().y))
        .filter_map(|n| n.accesskit_node().label().or_else(|| n.value()))
        .collect();
    labels.sort();
    labels
}

/// A fresh client `App` against the stack's server, on the Focus Zone.
fn open_app(stack: &Stack) -> Harness<'static, App> {
    let server = stack.addr().into();
    let today = NaiveDate::parse_from_str(TODAY, "%Y-%m-%d").unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::Vec2::from(WINDOW_SIZE))
        .build_eframe(move |cc| App::new(cc, server, Arc::new(FixedClock(today))));
    wait_for_label(&mut harness, "Connected to server v", WAIT);
    harness
}

/// A fresh client `App` against the stack's server, on the Alignment Zone.
fn open_alignment_zone(stack: &Stack) -> Harness<'static, App> {
    let mut harness = open_app(stack);
    switch_to(&mut harness, "Alignment Zone");
    wait_for_label(&mut harness, EDIT, WAIT);
    harness
}

/// Clicks Edit and waits for the form, with the Purpose field focused.
fn open_form(harness: &mut Harness<'_, App>) {
    harness.get_by_label(EDIT).click();
    wait_until(harness, "the Pillars form", WAIT, |h| {
        h.query_by_role_and_label(Role::TextInput, "Purpose")
            .is_some()
    });
    assert!(
        text_input(harness, "Purpose").is_focused(),
        "the Purpose field takes focus"
    );
}

/// Clicks Add pillar and types `text` into the new field, Pillar `number`.
fn add_pillar(harness: &mut Harness<'_, App>, number: usize, text: &str) {
    let name = format!("Pillar {number}");
    harness.get_by_label("Add pillar").click();
    wait_until(harness, &name, WAIT, |h| h.query_by_label(&name).is_some());
    assert!(
        text_input(harness, &name).is_focused(),
        "the new field takes focus"
    );
    text_input(harness, &name).type_text(text);
    harness.step();
}

/// The Pillars the summary shows as pills, in reading order.
fn pills(harness: &Harness<'_, App>) -> Vec<String> {
    let mut pills: Vec<(f32, f32, String)> = harness
        .query_all_by_role(Role::ListItem)
        .map(|n| {
            let label = n.accesskit_node().label().unwrap_or_default();
            (n.rect().top(), n.rect().left(), label)
        })
        .collect();
    pills.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    pills.into_iter().map(|p| p.2).collect()
}

/// Waits until nothing is pending, the form is closed, and the pills are `expected`.
fn wait_for_pills(harness: &mut Harness<'_, App>, expected: &[&str]) {
    wait_until(harness, &format!("the pills {expected:?}"), WAIT, |h| {
        settled(h) && h.query_by_label(EDIT).is_some() && pills(h) == expected
    });
}

fn settled(harness: &Harness<'_, App>) -> bool {
    PENDING
        .iter()
        .all(|pending| harness.query_all_by_label(pending).next().is_none())
}

/// The text field labelled `name`. The form's "Purpose" label shares its
/// field's name, so a field is found by its role too.
fn text_input<'h>(harness: &'h Harness<'_, App>, name: &'h str) -> egui_kittest::Node<'h> {
    harness.get_by_role_and_label(Role::TextInput, name)
}

/// The text in the field labelled `name`.
fn field(harness: &Harness<'_, App>, name: &str) -> String {
    text_input(harness, name).value().unwrap_or_default()
}

fn type_into(harness: &mut Harness<'_, App>, field: &str, text: &str) {
    text_input(harness, field).focus();
    harness.step();
    text_input(harness, field).type_text(text);
    harness.step();
}
