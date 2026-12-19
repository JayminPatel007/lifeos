//! The `focus_zone` scenario: one sequential run through the Focus Zone
//! against the real stack. Each part picks up the state the part before it
//! left behind.

use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDate;
use client::{App, FixedClock, WINDOW_SIZE};
use e2e::{Stack, choose, shot, wait_for_label, wait_until};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use proto::lifeos::v1::Priority;

const SCENARIO: &str = "focus_zone";
const YESTERDAY: &str = "2027-01-10";
const TODAY: &str = "2027-01-11";
const TOMORROW: &str = "2027-01-12";
const WAIT: Duration = Duration::from_secs(10);

#[test]
fn focus_zone() {
    let stack = Stack::start();
    let mut harness = open_app(&stack, TODAY);

    create(&mut harness, &stack);
    drop(harness);
    schedule(&stack);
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
