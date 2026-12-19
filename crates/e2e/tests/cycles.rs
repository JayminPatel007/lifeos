//! The `cycles` scenario: one sequential run through the review rhythm
//! against the real stack. Part `daily` covers today's daily entry in the
//! Focus Zone.

use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDate;
use client::{App, FixedClock, WINDOW_SIZE};
use e2e::{FocusApi, Stack, choose, shot, wait_for_label, wait_until};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use proto::lifeos::v1::Priority;

const SCENARIO: &str = "cycles";
/// A Monday.
const TODAY: &str = "2027-01-11";
const YESTERDAY: &str = "2027-01-10";
const TOMORROW: &str = "2027-01-12";
const WAIT: Duration = Duration::from_secs(10);
const LIMIT: &str = "Three is the most for one day.";
const BANK: &str = "Call bank";
const PLAN: &str = "Draft LifeOS plan";
const COFFEE: &str = "Buy coffee";
const PLANTS: &str = "Water plants";
const PASSPORT: &str = "Renew passport";
const REFLECTION: &str = "Good run, slow start.";
const THEIR_REFLECTION: &str = "Good run, slow start. Coffee tomorrow.";

#[test]
fn cycles() {
    let stack = Stack::start();
    daily(&stack);
}

/// Part `daily`: stars on today's rows fill the "Today a success if…"
/// strip in priority order, up to three, and the reflection is written at
/// the end of the day. Both survive a rebuilt App. A moved Action loses its
/// star, and a save that raced another client's is applied again.
fn daily(stack: &Stack) {
    let mut focus = stack.focus_api();
    let mut cycles = stack.cycle_api();
    focus.create_action(PASSPORT, YESTERDAY, Priority::P2);
    let mut harness = open_app(stack);
    wait_for_label(&mut harness, "Star up to three of today's Actions.", WAIT);
    add(&mut harness, BANK, "Urgent");
    add(&mut harness, PLAN, "P1");
    add(&mut harness, COFFEE, "Quick");
    add(&mut harness, PLANTS, "P3");
    assert!(
        harness
            .query_by_label(&format!("Star {PASSPORT}"))
            .is_none(),
        "a Backlog row has no star"
    );
    let ids = |focus: &mut FocusApi, titles: &[&str]| -> Vec<String> {
        titles.iter().map(|t| id_of(focus, t)).collect()
    };

    star(&mut harness, COFFEE);
    star(&mut harness, BANK);
    wait_for_strip(&mut harness, &[BANK, COFFEE]);
    assert_eq!(
        cycles.daily_entry(TODAY).success_ids,
        ids(&mut focus, &[COFFEE, BANK]),
        "the server keeps the star order"
    );
    harness.get_by_label(&format!("Unstar {BANK}"));
    shot(&mut harness, SCENARIO, "success-strip");

    star(&mut harness, PLAN);
    wait_for_strip(&mut harness, &[BANK, PLAN, COFFEE]);
    let three = cycles.daily_entry(TODAY);
    assert_eq!(three.success_ids, ids(&mut focus, &[COFFEE, BANK, PLAN]));

    star(&mut harness, PLANTS);
    wait_for_label(&mut harness, LIMIT, WAIT);
    harness.get_by_label(&format!("Star {PLANTS}"));
    assert_eq!(
        strip(&harness),
        [BANK, PLAN, COFFEE],
        "the strip keeps three"
    );
    assert_eq!(
        cycles.daily_entry(TODAY),
        three,
        "the server stores nothing"
    );

    harness.get_by_label(&format!("Complete {PLAN}")).click();
    let plan_done = format!("{PLAN}, done");
    wait_for_strip(&mut harness, &[BANK, &plan_done, COFFEE]);
    harness.get_by_label(&format!("Unstar {PLAN}"));

    write_reflection(&mut harness, REFLECTION);
    assert_eq!(cycles.daily_entry(TODAY).reflection, REFLECTION);
    drop(harness);
    let mut harness = open_app(stack);
    wait_for_strip(&mut harness, &[BANK, &plan_done, COFFEE]);
    wait_for_reflection(&mut harness, REFLECTION);
    shot(&mut harness, SCENARIO, "reflection");

    harness
        .get_by_label(&format!("Move {COFFEE} to tomorrow"))
        .click();
    wait_until(&mut harness, "Buy coffee moved", WAIT, |h| {
        h.query_by_label(&format!("Complete {COFFEE}")).is_none()
    });
    wait_for_strip(&mut harness, &[BANK, &plan_done]);
    assert!(focus.open_titles(TOMORROW).iter().any(|t| t == COFFEE));
    assert_eq!(
        cycles.daily_entry(TODAY).success_ids,
        ids(&mut focus, &[BANK, PLAN]),
        "the move took the star away"
    );

    // Another client saves first, so the App's next save is stale. It reads
    // the entry again and stars once more on top of the other client's.
    let theirs = cycles.daily_entry(TODAY).success_ids;
    cycles.save_daily_entry(TODAY, &theirs, THEIR_REFLECTION);
    star(&mut harness, PLANTS);
    wait_for_strip(&mut harness, &[BANK, &plan_done, PLANTS]);
    wait_for_reflection(&mut harness, THEIR_REFLECTION);
    let entry = cycles.daily_entry(TODAY);
    assert_eq!(entry.success_ids, ids(&mut focus, &[BANK, PLAN, PLANTS]));
    assert_eq!(entry.reflection, THEIR_REFLECTION);
    assert!(
        harness.query_by_label_contains("Someone else").is_none(),
        "the retried save shows no message"
    );
}

/// A fresh client `App` against the stack's server, with its clock on TODAY.
fn open_app(stack: &Stack) -> Harness<'static, App> {
    let server = stack.addr().into();
    let today = NaiveDate::parse_from_str(TODAY, "%Y-%m-%d").unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::Vec2::from(WINDOW_SIZE))
        .build_eframe(move |cc| App::new(cc, server, Arc::new(FixedClock(today))));
    wait_for_label(&mut harness, "Connected to server v", WAIT);
    harness
}

/// Adds an Action for today through the form and waits for its saved row.
fn add(harness: &mut Harness<'_, App>, title: &str, priority: &str) {
    choose(harness, "Priority", priority);
    harness.get_by_label("New Action").focus();
    harness.step();
    harness.get_by_label("New Action").type_text(title);
    harness.step();
    harness.get_by_label("Add").click();
    let star = format!("Star {title}");
    wait_until(harness, &format!("the saved row {title:?}"), WAIT, |h| {
        h.query_by_label("Saving…").is_none() && h.query_by_label(&star).is_some()
    });
}

fn star(harness: &mut Harness<'_, App>, title: &str) {
    harness.get_by_label(&format!("Star {title}")).click();
    harness.step();
}

/// The strip's success Actions, left to right. A done one reads
/// "<title>, done".
fn strip(harness: &Harness<'_, App>) -> Vec<String> {
    let mut items: Vec<(f32, String)> = harness
        .query_all_by_role(Role::ListItem)
        .filter_map(|n| Some((n.rect().left(), n.accesskit_node().label()?)))
        .collect();
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
    items.into_iter().map(|(_, label)| label).collect()
}

/// Waits until nothing is saving and the strip shows `expected`.
fn wait_for_strip(harness: &mut Harness<'_, App>, expected: &[&str]) {
    wait_until(harness, &format!("the strip {expected:?}"), WAIT, |h| {
        settled(h) && strip(h) == expected
    });
}

fn settled(harness: &Harness<'_, App>) -> bool {
    ["Saving…", "Moving…", "Completing…"]
        .iter()
        .all(|pending| harness.query_by_label(pending).is_none())
}

/// Opens **End of day**, types `text`, and leaves the field, which saves it.
fn write_reflection(harness: &mut Harness<'_, App>, text: &str) {
    harness.get_by_label("End of day").click();
    wait_until(harness, "the Reflection field", WAIT, |h| {
        h.query_by_label("Reflection").is_some()
    });
    let field = harness.get_by_label("Reflection");
    assert!(field.is_focused(), "the Reflection field takes focus");
    field.type_text(text);
    harness.step();
    // Clicking anywhere else takes the focus from the field.
    harness.get_by_label("Today a success if…").click();
    wait_for_reflection(harness, text);
}

/// Waits until nothing is saving and the closed End of day line shows `text`.
fn wait_for_reflection(harness: &mut Harness<'_, App>, text: &str) {
    wait_until(harness, &format!("the reflection {text:?}"), WAIT, |h| {
        settled(h)
            && h.query_by_label("Reflection").is_none()
            && h.query_by_role_and_label(Role::Label, text).is_some()
    });
}

fn id_of(focus: &mut FocusApi, title: &str) -> String {
    let view = focus.list_focus(TODAY);
    let open = view.open.into_iter().filter_map(|row| row.action);
    open.chain(view.completed_today)
        .find(|a| a.title == title)
        .unwrap_or_else(|| panic!("{title:?} is listed today"))
        .id
}
