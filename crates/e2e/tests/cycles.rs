//! The `cycles` scenario: one sequential run through the review rhythm
//! against the real stack. Part `daily` covers today's daily entry in the
//! Focus Zone, part `duo` makes this DuoCycle in the Cycles tab, and part
//! `weekly` reviews this week there and checks it all survives a restart.

use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDate;
use client::{App, FixedClock, WINDOW_SIZE};
use e2e::{FocusApi, Stack, choose, shot, wait_for_label, wait_until};
use egui::accesskit::{Role, Toggled};
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use proto::lifeos::v1::{Priority, ProjectStatus, ReviewStep};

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
/// The Monday a week before TODAY.
const LAST_WEEK: &str = "2027-01-04";
const GOAL: &str = "Run a 10K";
const RUN: &str = "Run a 10K under 60 minutes";
const SHIP: &str = "Ship LifeOS phase 4";
/// A DuoCycle that ended the Sunday before last week, so none holds today.
const PAST_START: &str = "2026-11-09";
/// A Monday whose eight weeks overlap the past DuoCycle.
const OVERLAPPING_START: &str = "2026-12-28";
/// A Tuesday.
const NOT_MONDAY: &str = "2027-01-12";
const OVERLAP: &str = "These eight weeks share days with another DuoCycle.";
const NOT_A_MONDAY: &str = "A DuoCycle starts on a Monday.";
const STEPS: [&str; 5] = [
    "Reflect on your Pillars",
    "Check aspirations with no active Goal",
    "Check Projects with no next Action",
    "Review this DuoCycle's priorities",
    "Plan next week",
];
const NOTES: &str = "Strong Monday. Keep the morning runs.";

#[test]
fn cycles() {
    let mut stack = Stack::start();
    let mut harness = daily(&stack);
    duo(&stack, &mut harness);
    weekly(&mut stack, harness);
}

/// Part `daily`: stars on today's rows fill the "Today a success if…"
/// strip in priority order, up to three, and the reflection is written at
/// the end of the day. Both survive a rebuilt App. A moved Action loses its
/// star, and a save that raced another client's is applied again.
fn daily(stack: &Stack) -> Harness<'static, App> {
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
    harness
}

/// Part `duo`: with no DuoCycle holding today, the Cycles tab offers **New
/// DuoCycle**. The form refuses a Tuesday and eight weeks that overlap
/// another DuoCycle inline, then makes one from this Monday with two
/// priorities, the first toward a Goal seeded after the App opened.
fn duo(stack: &Stack, harness: &mut Harness<'_, App>) {
    let mut alignment = stack.alignment_api();
    let mut cycles = stack.cycle_api();
    let health = alignment.create_aspiration("Health that lasts", "");
    let goal = alignment.create_goal(&health, GOAL, "2027-06-30");
    // Active and with no Action, so the review counts one stalled Project.
    let shoes = alignment.create_project(&goal, "Buy running shoes", "2027-02-01");
    alignment.set_project_status(&shoes, ProjectStatus::Active);
    cycles.create_duo_cycle(PAST_START, &[("Read twelve books", None)]);

    open_tab(harness, "Cycles");
    wait_for_label(harness, "New DuoCycle", WAIT);
    harness.get_by_label("New DuoCycle").click();
    wait_until(harness, "the New DuoCycle form", WAIT, |h| {
        h.query_by_role_and_label(Role::TextInput, "Starts")
            .is_some()
    });
    assert_eq!(
        field(harness, "Starts"),
        TODAY,
        "the start defaults to this Monday"
    );
    type_into(harness, "Priority 1", RUN);
    choose(harness, "Goal of priority 1", GOAL);
    harness.get_by_label("Add priority").click();
    wait_until(harness, "the Priority 2 field", WAIT, |h| {
        h.query_by_role_and_label(Role::TextInput, "Priority 2")
            .is_some()
    });
    type_into(harness, "Priority 2", SHIP);

    replace_text(harness, "Starts", NOT_MONDAY);
    harness.get_by_label("Create").click();
    wait_for_label(harness, NOT_A_MONDAY, WAIT);
    replace_text(harness, "Starts", OVERLAPPING_START);
    harness.get_by_label("Create").click();
    wait_for_label(harness, OVERLAP, WAIT);
    assert!(harness.query_by_label(NOT_A_MONDAY).is_none());

    replace_text(harness, "Starts", TODAY);
    harness.get_by_label("Create").click();
    wait_for_label(harness, "Week 1 of 8", WAIT);
    wait_until(harness, "the two priorities", WAIT, |h| {
        priorities(h) == [(RUN.to_owned(), false), (SHIP.to_owned(), false)]
            && goal_under_first_priority(h)
    });
    harness.get_by_label("11 Jan – 7 Mar 2027");
    shot(harness, SCENARIO, "duo-cycle");

    let current = cycles.current_duo_cycle(TODAY);
    assert_eq!(current.week, 1);
    let cycle = current.duo_cycle.expect("a DuoCycle holds today");
    assert_eq!(cycle.start, TODAY);
    let titles: Vec<&str> = cycle.priorities.iter().map(|p| p.title.as_str()).collect();
    assert_eq!(titles, [RUN, SHIP]);
    assert_eq!(cycle.priorities[0].goal_id.as_deref(), Some(goal.as_str()));
    assert_eq!(cycle.priorities[1].goal_id, None);
}

/// Part `weekly`: this week's review rolls up the `daily` part's Monday.
/// Checking all five steps, writing notes, and **Complete** lock the
/// checklist and notes. Last week is empty. The review, the DuoCycle with
/// its achieved priority, and today's strip survive a restart.
fn weekly(stack: &mut Stack, mut harness: Harness<'static, App>) {
    let plan_done = format!("{PLAN}, done");
    wait_until(&mut harness, "Monday's roll-up", WAIT, |h| {
        h.query_by_label("Monday: 1 done").is_some()
            && day_chips(h, "Monday") == [BANK, plan_done.as_str(), PLANTS]
    });
    harness.get_by_label(&format!("Monday reflection: {THEIR_REFLECTION}"));
    harness.get_by_label("1 aspiration without an active Goal");
    harness.get_by_label("1 Project with no next Action");
    shot(&mut harness, SCENARIO, "weekly-rollup");

    for step in STEPS {
        harness.get_by_label(step).click();
        harness.step();
    }
    wait_until(&mut harness, "five steps checked", WAIT, |h| {
        settled(h) && STEPS.iter().all(|s| checked(h, s))
    });
    let notes = harness.get_by_role_and_label(Role::MultilineTextInput, "Notes");
    notes.focus();
    harness.step();
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Notes")
        .type_text(NOTES);
    harness.step();
    harness
        .get_by_role_and_label(Role::Button, "Complete")
        .click();
    wait_until(&mut harness, "the complete review", WAIT, |h| {
        settled(h) && h.query_by_label("Reopen").is_some()
    });
    assert_locked(&harness);
    shot(&mut harness, SCENARIO, "review-complete");

    let mut cycles = stack.cycle_api();
    let review = cycles.weekly_review(TODAY).weekly_review.unwrap();
    assert!(review.completed);
    assert_eq!(review.notes, NOTES);
    assert_eq!(
        review.done_steps,
        [
            ReviewStep::Pillars,
            ReviewStep::AspirationsWithoutGoal,
            ReviewStep::StalledProjects,
            ReviewStep::DuoCyclePriorities,
            ReviewStep::PlanNextWeek,
        ]
        .map(i32::from)
    );

    harness
        .get_by_label(&format!("Mark {RUN} achieved"))
        .click();
    // The click lands on this step, and the save shows on the next.
    harness.step();
    wait_until(&mut harness, "the first priority achieved", WAIT, |h| {
        settled(h) && priorities(h)[0].1
    });
    assert!(
        cycles
            .current_duo_cycle(TODAY)
            .duo_cycle
            .unwrap()
            .priorities[0]
            .achieved,
        "the server keeps the first priority achieved"
    );

    harness.get_by_label("Previous week").click();
    wait_until(&mut harness, "last week's empty review", WAIT, |h| {
        h.query_by_label("Week of 4–10 Jan 2027").is_some()
            && h.query_by_role_and_label(Role::Button, "Complete")
                .is_some()
            && STEPS.iter().all(|s| !checked(h, s))
    });
    assert_eq!(field_text(&harness, "Notes"), "");
    assert!(harness.query_by_label_contains("done").is_none());
    assert_eq!(
        cycles
            .weekly_review(LAST_WEEK)
            .weekly_review
            .unwrap()
            .version,
        0
    );
    harness.get_by_label("Next week").click();
    wait_until(&mut harness, "this week again", WAIT, |h| {
        h.query_by_label("Week of 11–17 Jan 2027").is_some() && h.query_by_label("Reopen").is_some()
    });

    stack.restart_server();
    drop(harness);
    let mut harness = open_app(stack);
    wait_for_strip(&mut harness, &[BANK, &plan_done, PLANTS]);
    open_tab(&mut harness, "Cycles");
    wait_until(
        &mut harness,
        "the review and DuoCycle after a restart",
        WAIT,
        |h| {
            h.query_by_label("Reopen").is_some()
                && h.query_by_label(NOTES).is_some()
                && priorities(h) == [(RUN.to_owned(), true), (SHIP.to_owned(), false)]
                && goal_under_first_priority(h)
                && day_chips(h, "Monday") == [BANK, plan_done.as_str(), PLANTS]
        },
    );
    assert_locked(&harness);
    shot(&mut harness, SCENARIO, "after-restart");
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

/// Clicks the tab of `zone` and waits until it shows.
fn open_tab(harness: &mut Harness<'_, App>, zone: &str) {
    harness.get_by_role_and_label(Role::Tab, zone).click();
    wait_until(harness, &format!("{zone} selected"), WAIT, |h| {
        h.get_by_role_and_label(Role::Tab, zone)
            .accesskit_node()
            .is_selected()
            == Some(true)
    });
}

/// The DuoCycle's priorities in order, each with whether it is achieved.
fn priorities(harness: &Harness<'_, App>) -> Vec<(String, bool)> {
    let mut rows: Vec<(f32, String, bool)> = harness
        .query_all_by_role(Role::CheckBox)
        .filter_map(|n| {
            let label = n.accesskit_node().label()?;
            let title = label.strip_prefix("Mark ")?.strip_suffix(" achieved")?;
            let achieved = n.accesskit_node().toggled() == Some(Toggled::True);
            Some((n.rect().top(), title.to_owned(), achieved))
        })
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter()
        .map(|(_, title, done)| (title, done))
        .collect()
}

/// Whether the Goal line shows under the first priority and above the second.
fn goal_under_first_priority(harness: &Harness<'_, App>) -> bool {
    let top = |label: &str| harness.query_by_label(label).map(|n| n.rect().top());
    match (
        top(&format!("Mark {RUN} achieved")),
        top(&format!("Goal: {GOAL}")),
        top(&format!("Mark {SHIP} achieved")),
    ) {
        (Some(run), Some(goal), Some(ship)) => run < goal && goal < ship,
        _ => false,
    }
}

/// The success Actions on `weekday`'s row of the roll-up, left to right.
fn day_chips(harness: &Harness<'_, App>, weekday: &str) -> Vec<String> {
    let prefix = format!("{weekday}: ");
    let mut chips: Vec<(f32, String)> = harness
        .query_all_by_role(Role::ListItem)
        .filter_map(|n| {
            let label = n.accesskit_node().label()?;
            Some((n.rect().left(), label.strip_prefix(&prefix)?.to_owned()))
        })
        .collect();
    chips.sort_by(|a, b| a.0.total_cmp(&b.0));
    chips.into_iter().map(|(_, label)| label).collect()
}

fn checked(harness: &Harness<'_, App>, step: &str) -> bool {
    harness
        .get_by_role_and_label(Role::CheckBox, step)
        .accesskit_node()
        .toggled()
        == Some(Toggled::True)
}

/// A complete review shows its steps checked and disabled, and its notes
/// as text with no field.
fn assert_locked(harness: &Harness<'_, App>) {
    for step in STEPS {
        let node = harness.get_by_role_and_label(Role::CheckBox, step);
        assert!(node.accesskit_node().is_disabled(), "{step:?} is locked");
        assert!(checked(harness, step), "{step:?} stays checked");
    }
    assert!(
        harness
            .query_by_role_and_label(Role::MultilineTextInput, "Notes")
            .is_none(),
        "the notes are read-only"
    );
    harness.get_by_label(NOTES);
}

/// The text in the field labelled `name`.
fn field(harness: &Harness<'_, App>, name: &str) -> String {
    harness
        .get_by_role_and_label(Role::TextInput, name)
        .value()
        .unwrap_or_default()
}

fn field_text(harness: &Harness<'_, App>, name: &str) -> String {
    harness
        .get_by_role_and_label(Role::MultilineTextInput, name)
        .value()
        .unwrap_or_default()
}

fn type_into(harness: &mut Harness<'_, App>, name: &str, text: &str) {
    harness.get_by_role_and_label(Role::TextInput, name).focus();
    harness.step();
    harness
        .get_by_role_and_label(Role::TextInput, name)
        .type_text(text);
    harness.step();
}

/// Selects everything in the field labelled `name` and types `text` over it.
fn replace_text(harness: &mut Harness<'_, App>, name: &str, text: &str) {
    harness.get_by_role_and_label(Role::TextInput, name).focus();
    harness.step();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.step();
    type_into(harness, name, text);
}

fn id_of(focus: &mut FocusApi, title: &str) -> String {
    let view = focus.list_focus(TODAY);
    let open = view.open.into_iter().filter_map(|row| row.action);
    open.chain(view.completed_today)
        .find(|a| a.title == title)
        .unwrap_or_else(|| panic!("{title:?} is listed today"))
        .id
}
