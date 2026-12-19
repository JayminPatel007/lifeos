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

const SCENARIO: &str = "focus_zone";
const TODAY: &str = "2027-01-11";
const WAIT: Duration = Duration::from_secs(10);

#[test]
fn focus_zone() {
    let stack = Stack::start();
    let server = stack.addr().into();
    let today = NaiveDate::parse_from_str(TODAY, "%Y-%m-%d").unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::Vec2::from(WINDOW_SIZE))
        .build_eframe(|cc| App::new(cc, server, Arc::new(FixedClock(today))));

    create(&mut harness, &stack);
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
    wait_until(harness, "three saved rows", WAIT, |h| {
        expected.iter().all(|t| h.query_by_label(t).is_some())
            && h.query_by_label("Saving…").is_none()
    });
    let tops: Vec<f32> = expected
        .iter()
        .map(|t| harness.get_by_label(t).rect().top())
        .collect();
    assert!(
        tops.is_sorted_by(|a, b| a < b),
        "rows top to bottom should be {expected:?}, but their tops are {tops:?}"
    );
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
