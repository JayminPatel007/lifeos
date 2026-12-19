//! The `focus_zone` scenario: one sequential run through the Focus Zone
//! against the real stack. Each part picks up the state the part before it
//! left behind.

use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDate;
use client::{App, FixedClock, WINDOW_SIZE};
use e2e::{Stack, choose, shot, wait_for_label, wait_until};
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use proto::lifeos::v1::Priority;

const SCENARIO: &str = "focus_zone";
const YESTERDAY: &str = "2027-01-10";
const TODAY: &str = "2027-01-11";
const TOMORROW: &str = "2027-01-12";
const WAIT: Duration = Duration::from_secs(10);

#[test]
fn focus_zone() {
    let mut stack = Stack::start();
    let mut harness = open_app(&stack, TODAY);

    create(&mut harness, &stack);
    drop(harness);
    schedule(&stack);
    complete(&mut stack);
}

/// A fresh client `App` against the stack's server, with its clock fixed on
/// `today`. It lists the Focus Zone on start, as a reopened client would.
fn open_app(stack: &Stack, today: &str) -> Harness<'static, App> {
    let server = stack.addr().into();
    let today = NaiveDate::parse_from_str(today, "%Y-%m-%d").unwrap();
    Harness::builder()
        .with_size(egui::Vec2::from(WINDOW_SIZE))
        .build_eframe(move |cc| App::new(cc, server, Arc::new(FixedClock(today))))
}

/// Part `create`: Actions added through the form list in Focus Zone order,
/// and a blank title adds nothing.
fn create(harness: &mut Harness<'_, App>, stack: &Stack) {
    wait_for_label(harness, "Nothing planned for today.", WAIT);
    wait_for_label(harness, "Connected to server v", WAIT);
    harness.get_by_label("Monday, 11 January 2027");
    shot(harness, SCENARIO, "empty");

    add(harness, "Draft LifeOS plan", "P1", Submit::AddButton);
    add(harness, "Buy coffee", "Quick", Submit::EnterKey);
    add(harness, "Call bank", "Urgent", Submit::AddButton);
    let expected = ["Call bank", "Draft LifeOS plan", "Buy coffee"];
    wait_for_rows(harness, &expected);
    assert_eq!(
        field_value(harness),
        "",
        "the New Action field clears after Add"
    );
    shot(harness, SCENARIO, "three-actions");

    type_title(harness, "   ");
    harness.get_by_label("Add").click();
    wait_for_label(harness, "Title is required", WAIT);
    assert!(
        harness.query_by_label("Saving…").is_none(),
        "a blank title adds no row"
    );
    assert_eq!(field_value(harness), "   ", "the typed text stays");
    assert_eq!(
        stack.focus_api().open_titles(TODAY),
        expected,
        "the server holds only the three Actions"
    );
    shot(harness, SCENARIO, "title-error");
}

/// Part `schedule`: Tomorrow and Move to change an Action's day, a date that
/// does not parse changes nothing, and a moved Action is back on its day.
/// The screenshots run in their numbered order, so the steps run Move to,
/// then Tomorrow, then the next day, then the bad date.
fn schedule(stack: &Stack) {
    let mut api = stack.focus_api();
    api.create_action("Renew passport", YESTERDAY, Priority::P2);
    let mut harness = open_app(stack, TODAY);
    wait_for_rows(
        &mut harness,
        &[
            "Call bank",
            "Draft LifeOS plan",
            "Renew passport",
            "Buy coffee",
        ],
    );
    assert!(has_backlog_pill(&harness, "Renew passport"));
    assert!(!has_backlog_pill(&harness, "Buy coffee"));
    shot(&mut harness, SCENARIO, "backlog");

    open_move_to(&mut harness, "Renew passport");
    let field = harness.get_by_label("Move Renew passport to");
    assert!(field.is_focused(), "the Move to field takes focus");
    field.type_text(TODAY);
    harness.step();
    harness.key_press(egui::Key::Enter);
    wait_until(&mut harness, "Renew passport without Backlog", WAIT, |h| {
        h.query_by_label("Moving…").is_none()
            && h.query_by_label("Move Renew passport to").is_none()
            && !has_backlog_pill(h, "Renew passport")
    });

    harness.get_by_label("Move Buy coffee to tomorrow").click();
    let today_rows = ["Call bank", "Draft LifeOS plan", "Renew passport"];
    wait_until(&mut harness, "Buy coffee gone", WAIT, |h| {
        h.query_by_label("Buy coffee").is_none()
    });
    wait_for_rows(&mut harness, &today_rows);
    assert_eq!(api.open_titles(TODAY), today_rows, "the server agrees");
    shot(&mut harness, SCENARIO, "moved-tomorrow");

    drop(harness);
    let mut harness = open_app(stack, TOMORROW);
    let next_day_rows = [
        "Call bank",
        "Draft LifeOS plan",
        "Renew passport",
        "Buy coffee",
    ];
    wait_for_rows(&mut harness, &next_day_rows);
    harness.get_by_label("Tuesday, 12 January 2027");
    assert!(
        !has_backlog_pill(&harness, "Buy coffee"),
        "Buy coffee is back as Today"
    );
    for title in today_rows {
        assert!(has_backlog_pill(&harness, title), "{title} is Backlog now");
    }
    shot(&mut harness, SCENARIO, "next-day");

    open_move_to(&mut harness, "Buy coffee");
    harness
        .get_by_label("Move Buy coffee to")
        .type_text("2027-13-40");
    harness.step();
    harness.get_by_label("Move Buy coffee").click();
    wait_for_label(&mut harness, "Not a date", WAIT);
    assert!(
        harness.query_by_label("Moving…").is_none(),
        "nothing is sent"
    );
    assert_eq!(
        harness
            .get_by_role_and_label(Role::TextInput, "Move Buy coffee to")
            .value()
            .as_deref(),
        Some("2027-13-40"),
        "the typed text stays"
    );
    assert_eq!(api.open_titles(TOMORROW), next_day_rows, "nothing moved");
    assert_eq!(api.open_titles(TODAY), today_rows, "nothing moved");
    shot(&mut harness, SCENARIO, "date-error");
}

/// Part `complete`: checking a row completes its Action, a repeated
/// completion keeps the first date, both lists survive a server restart, and
/// unchecking reopens. It runs on the day `schedule` ended on.
fn complete(stack: &mut Stack) {
    let mut api = stack.focus_api();
    let mut harness = open_app(stack, TOMORROW);
    let all = [
        "Call bank",
        "Draft LifeOS plan",
        "Renew passport",
        "Buy coffee",
    ];
    wait_for_lists(&mut harness, &Lists::settled(&all, &[]));
    assert!(
        harness.query_by_label("Completed today").is_none(),
        "Completed today hides while it is empty"
    );

    harness.get_by_label("Complete Call bank").click();
    let open = ["Draft LifeOS plan", "Renew passport", "Buy coffee"];
    wait_for_lists(&mut harness, &Lists::settled(&open, &["Call bank"]));
    let view = api.list_focus(TOMORROW);
    assert_eq!(api.open_titles(TOMORROW), open, "the server agrees");
    let [bank] = view.completed_today.as_slice() else {
        panic!("the server has one completion: {view:?}");
    };
    assert_eq!(bank.title, "Call bank");
    assert_eq!(bank.completed_on.as_deref(), Some(TOMORROW));
    shot(&mut harness, SCENARIO, "completed");

    let again = api.complete_action(&bank.id, TOMORROW);
    let a_day_later = api.complete_action(&bank.id, "2027-01-13");
    assert_eq!(again, *bank, "a repeated completion changes nothing");
    assert_eq!(a_day_later, *bank, "the first completion date stays");
    assert_eq!(
        api.list_focus(TOMORROW).completed_today,
        std::slice::from_ref(bank),
        "the server stores one completion"
    );

    let before = Lists::read(&harness);
    drop(harness);
    stack.restart_server();
    let mut harness = open_app(stack, TOMORROW);
    wait_for_lists(&mut harness, &before);
    shot(&mut harness, SCENARIO, "after-restart");

    harness.get_by_label("Complete Call bank").click();
    wait_for_lists(&mut harness, &Lists::settled(&all, &[]));
    assert!(
        harness.query_by_label("Completed today").is_none(),
        "Completed today hides once it is empty again"
    );
    assert_eq!(
        stack.focus_api().open_titles(TOMORROW),
        all,
        "the server agrees"
    );
    shot(&mut harness, SCENARIO, "reopened");
}

/// The rows the Focus Zone shows, read from their checkboxes.
#[derive(Debug, PartialEq)]
struct Lists {
    /// Top to bottom, each title with whether its checkbox is checked.
    open: Vec<(String, bool)>,
    /// The rows under **Completed today**, the same way.
    done: Vec<(String, bool)>,
}

impl Lists {
    /// Open rows unchecked and completed rows checked, as a settled Focus
    /// Zone shows them.
    fn settled(open: &[&str], done: &[&str]) -> Self {
        let rows =
            |titles: &[&str], checked| titles.iter().map(|t| ((*t).to_owned(), checked)).collect();
        Lists {
            open: rows(open, false),
            done: rows(done, true),
        }
    }

    fn read(harness: &Harness<'_, App>) -> Self {
        let heading = harness
            .query_by_label("Completed today")
            .map_or(f32::INFINITY, |h| h.rect().bottom());
        let mut boxes: Vec<_> = harness
            .query_all_by_role(Role::CheckBox)
            .map(|b| {
                let node = b.accesskit_node();
                let label = node.label().unwrap_or_default();
                let title = label
                    .strip_prefix("Complete ")
                    .unwrap_or_else(|| panic!("checkbox {label:?} is named Complete <title>"))
                    .to_owned();
                let checked = node.toggled() == Some(Toggled::True);
                (b.rect().top(), (title, checked))
            })
            .collect();
        boxes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (done, open): (Vec<_>, Vec<_>) = boxes.into_iter().partition(|b| b.0 >= heading);
        let rows = |boxes: Vec<(f32, (String, bool))>| boxes.into_iter().map(|b| b.1).collect();
        Lists {
            open: rows(open),
            done: rows(done),
        }
    }
}

/// Waits until no row is pending and the Focus Zone shows `lists`.
fn wait_for_lists(harness: &mut Harness<'_, App>, lists: &Lists) {
    wait_until(harness, &format!("{lists:?}"), WAIT, |h| {
        let settled = ["Saving…", "Moving…", "Completing…", "Reopening…"]
            .iter()
            .all(|pending| h.query_by_label(pending).is_none());
        settled && Lists::read(h) == *lists
    });
}

/// Clicks **Move to** on the row `title` and waits for its date field.
fn open_move_to(harness: &mut Harness<'_, App>, title: &str) {
    harness
        .get_by_label(&format!("Move {title} to a date"))
        .click();
    let field = format!("Move {title} to");
    wait_until(harness, &format!("the {field:?} field"), WAIT, |h| {
        h.query_by_label(&field).is_some()
    });
}

/// Waits until the list shows exactly `titles` as saved rows, top to bottom.
fn wait_for_rows(harness: &mut Harness<'_, App>, titles: &[&str]) {
    wait_until(harness, &format!("saved rows {titles:?}"), WAIT, |h| {
        titles.iter().all(|t| h.query_by_label(t).is_some())
            && h.query_by_label("Saving…").is_none()
            && h.query_by_label("Moving…").is_none()
            && h.query_all_by_label_contains("to tomorrow").count() == titles.len()
    });
    let tops: Vec<f32> = titles
        .iter()
        .map(|t| harness.get_by_label(t).rect().top())
        .collect();
    assert!(
        tops.is_sorted_by(|a, b| a < b),
        "rows top to bottom should be {titles:?}, but their tops are {tops:?}"
    );
}

/// Whether a Backlog pill sits on the same row as the title `title`.
fn has_backlog_pill(harness: &Harness<'_, App>, title: &str) -> bool {
    let row = harness.get_by_label(title).rect().y_range();
    harness
        .query_all_by_label("Backlog")
        .any(|pill| row.contains(pill.rect().center().y))
}

enum Submit {
    AddButton,
    EnterKey,
}

fn add(harness: &mut Harness<'_, App>, title: &str, priority: &str, submit: Submit) {
    choose(harness, "Priority", priority);
    type_title(harness, title);
    match submit {
        Submit::AddButton => harness.get_by_label("Add").click(),
        Submit::EnterKey => harness.key_press(egui::Key::Enter),
    }
    wait_for_label(harness, title, WAIT);
}

fn type_title(harness: &mut Harness<'_, App>, text: &str) {
    harness.get_by_label("New Action").focus();
    harness.step();
    harness.get_by_label("New Action").type_text(text);
    harness.step();
}

fn field_value(harness: &Harness<'_, App>) -> String {
    harness
        .get_by_role_and_label(Role::TextInput, "New Action")
        .value()
        .unwrap_or_default()
}
