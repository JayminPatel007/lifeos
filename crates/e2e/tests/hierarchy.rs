//! The `hierarchy` scenario: one sequential run against the real stack that
//! connects daily work to direction. Part `pillars` writes the Purpose and
//! the Pillars through the UI only. Part `projects` links Actions to
//! Projects in the Focus Zone and reads each Project's health on the
//! dashboard.

use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDate;
use client::{App, FixedClock, WINDOW_SIZE};
use e2e::{Stack, choose, shot, wait_for_label, wait_until};
use egui::Rangef;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use proto::lifeos::v1::{GoalStatus, ProjectStatus};

const SCENARIO: &str = "hierarchy";
const TODAY: &str = "2027-01-11";
const WAIT: Duration = Duration::from_secs(10);
const PURPOSE: &str = "Live well and help others grow";
const PILLARS: [&str; 3] = ["Health", "Craft", "Family"];
const HINT: &str = "PPV Pro suggests two to six Pillars.";
const DUPLICATE: &str = "Already a Pillar";
const STALE: &str = "Someone else changed these. Reload to see them.";
const EDIT: &str = "Edit Pillars and Purpose";
/// Labels that show while a request is in flight.
const PENDING: [&str; 5] = [
    "Saving…",
    "Loading…",
    "Linking…",
    "Completing…",
    "Updating…",
];
const ASPIRATION: &str = "Health that lasts";
const SHOES: &str = "Buy running shoes";
const PLAN: &str = "Couch-to-10K plan";
const ORDER: &str = "Order running shoes";
const PRINT: &str = "Print the 10K plan";
const NO_NEXT_ACTION: &str = "No next Action";

#[test]
fn hierarchy() {
    let stack = Stack::start();
    pillars(&stack);
    projects(&stack);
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

    let theirs = ["Health", "Craft", "Family", "Friends"];
    let stored = api.set_pillars(PURPOSE, &theirs);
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
    wait_for_pills(harness, &theirs);
    assert_eq!(api.pillars(), stored, "saving their set changes nothing");
}

/// Part `projects`: an Action made with a Project shows the project name,
/// **Link** sets and clears it, and the dashboard counts each Active
/// Project's open Actions until the last one is done.
fn projects(stack: &Stack) {
    let mut api = stack.alignment_api();
    let aspiration = api.create_aspiration(ASPIRATION, "To keep up with my kids");
    let run = api.create_goal(&aspiration, "Run a 10K", "2027-06-30");
    api.set_goal_status(&run, GoalStatus::Active);
    for (title, target) in [(PLAN, "2027-05-01"), (SHOES, "2027-02-01")] {
        let id = api.create_project(&run, title, target);
        api.set_project_status(&id, ProjectStatus::Active);
    }
    // The App asks for the Active Projects before its first Ping, so they
    // are in the menus once it shows the server's version.
    let mut harness = open_app(stack);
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

    open_dashboard(&mut harness);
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

/// The labels on the same row as the Project titled `project`.
fn row_labels(harness: &Harness<'_, App>, project: &str) -> Vec<String> {
    let Some(title) = harness.query_by_role_and_label(Role::ListItem, project) else {
        return Vec::new();
    };
    let row: Rangef = title.rect().y_range();
    harness
        .query_all_by_role(Role::Label)
        .filter(|n| row.contains(n.rect().center().y))
        .filter_map(|n| n.accesskit_node().label().or_else(|| n.value()))
        .collect()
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
        .all(|pending| harness.query_by_label(pending).is_none())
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
