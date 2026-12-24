//! The `year` scenario: one sequential run through the year's reflection
//! against the real stack. Part `notables` marks an Action, a Goal, a
//! NeuroBit, and a Person Notable through the controls each lives under,
//! checks their markers and this year's Remembrance, unmarks one from
//! Remembrance, and checks that a rebuilt App shows the same. Part `annual`
//! completes the Action and the Goal and achieves a DuoCycle priority where
//! each lives, then reviews the year in the Cycles tab's Year view and
//! checks it all survives a restart.

use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDate;
use client::{App, FixedClock, WINDOW_SIZE};
use e2e::{Stack, shot, wait_for_label, wait_until};
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use proto::lifeos::v1::{GoalStatus, NeuroBitKind, NotableCount, NotableKind, Priority};

const SCENARIO: &str = "year";
const TODAY: &str = "2027-01-11";
const WAIT: Duration = Duration::from_secs(10);
const SHOES: &str = "Order running shoes";
const SHOES_NOTE: &str = "First real running shoes";
const ASPIRATION: &str = "Health that lasts";
const GOAL: &str = "Run a 10K";
const GOAL_NOTE: &str = "The first race I trained for";
const BOOK: &str = "Born to Run";
const BOOK_URL: &str = "https://www.goodreads.com/book/show/6289283-born-to-run";
const MAYA: &str = "Coach Maya";
/// The DuoCycle that starts this week: the first priority gets achieved.
const RUN: &str = "Run a 10K under 60 minutes";
const SHIP: &str = "Ship LifeOS phase 6";
/// The three fields of the annual review, top to bottom, and what part
/// `annual` writes in each.
const PROMPTS: [(&str, &str); 3] = [
    ("Highlights", "Ran my first 10K in under an hour."),
    ("Lessons", "Rest days count as training."),
    ("Next year's focus", "A half marathon, and more sleep."),
];
/// Two Actions another client marked last year, the later one first, as
/// Remembrance lists them.
const LAST_YEAR: [(&str, &str); 2] = [
    ("First 5K without stopping", "2026-09-12"),
    ("Joined the running club", "2026-03-02"),
];
/// This year's Remembrance, top to bottom: each title under its kind.
const REMEMBRANCE: [(&str, &str); 4] = [
    ("Actions", SHOES),
    ("Goals", GOAL),
    ("NeuroBits", BOOK),
    ("People", MAYA),
];

#[test]
fn year() {
    let mut stack = Stack::start();
    seed(&stack);
    notables(&stack);
    annual(&mut stack);
}

/// The items part `notables` marks, stored before the App starts so its
/// zones list them, and last year's two Notables, whose Actions are done.
fn seed(stack: &Stack) {
    let mut focus = stack.focus_api();
    focus.create_action(SHOES, TODAY, Priority::P2);
    let mut alignment = stack.alignment_api();
    let aspiration = alignment.create_aspiration(ASPIRATION, "To keep up with my kids");
    let goal = alignment.create_goal(&aspiration, GOAL, "2027-06-30");
    alignment.set_goal_status(&goal, GoalStatus::Active);
    stack
        .cycle_api()
        .create_duo_cycle(TODAY, &[(RUN, Some(&goal)), (SHIP, None)]);
    let mut knowledge = stack.knowledge_api();
    knowledge.create_neurobit(BOOK, NeuroBitKind::Media, (BOOK_URL, ""), &[]);
    knowledge.create_person(MAYA, "", &[]);
    for (title, on) in LAST_YEAR {
        let id = focus.create_action(title, on, Priority::P2);
        focus.complete_action(&id, on);
        knowledge.mark_notable(NotableKind::Action, &id, on, "");
    }
}

/// Part `notables`.
fn notables(stack: &Stack) {
    let mut harness = open_app(stack);
    mark_each(&mut harness);
    remembrance(&mut harness);
    unmark_from_remembrance(&mut harness);
    drop(harness);
    rebuilt(stack);
}

/// The Action from its Link… menu with a note, the Goal from its Topics…
/// menu, the book from its card, and Coach Maya from her page. Each shows
/// its marker once the server has it. The Focus Zone row shows its marker.
fn mark_each(harness: &mut Harness<'_, App>) {
    wait_for_label(harness, SHOES, WAIT);
    assert_eq!(marker(harness, SHOES), None, "nothing is Notable yet");
    open_menu(harness, &format!("Link {SHOES} to a project"));
    mark_with_note(harness, SHOES, SHOES_NOTE);
    wait_for_marker(harness, SHOES, Some(SHOES_NOTE));

    open_tab(harness, "Alignment Zone");
    let open = format!("Open {ASPIRATION}");
    wait_for_label(harness, &open, WAIT);
    harness.get_by_label(&open).click();
    wait_for_label(harness, &format!("Choose Topics for {GOAL}"), WAIT);
    open_menu(harness, &format!("Choose Topics for {GOAL}"));
    mark_with_note(harness, GOAL, "");
    wait_for_marker(harness, GOAL, None);

    open_tab(harness, "Knowledge");
    select_tab(harness, "NeuroBits");
    wait_for_label(harness, &format!("Mark {BOOK} notable…"), WAIT);
    harness
        .get_by_label(&format!("Mark {BOOK} notable…"))
        .click();
    mark_with_note(harness, BOOK, "");
    wait_for_marker(harness, BOOK, None);
    harness.get_by_label(&format!("Unmark {BOOK}"));

    select_tab(harness, "People");
    let open = format!("Open {MAYA}");
    wait_for_label(harness, &open, WAIT);
    harness.get_by_label(&open).click();
    wait_for_label(harness, &format!("Mark {MAYA} notable…"), WAIT);
    harness
        .get_by_label(&format!("Mark {MAYA} notable…"))
        .click();
    mark_with_note(harness, MAYA, "");
    wait_for_marker(harness, MAYA, None);
    harness.get_by_label("Back to People").click();

    open_tab(harness, "Focus Zone");
    wait_for_marker(harness, SHOES, Some(SHOES_NOTE));
    shot(harness, SCENARIO, "notable-marks");
}

/// This year's Remembrance lists the four under their kinds, the Action
/// with its note and every one marked today. A note added in its row
/// saves. Last year lists its two Actions, the later one first.
fn remembrance(harness: &mut Harness<'_, App>) {
    open_remembrance(harness);
    wait_for_remembrance(harness, &REMEMBRANCE);
    harness.get_by_role_and_label(Role::Heading, "2027");
    harness.get_by_label(SHOES_NOTE);
    assert_eq!(
        harness.query_all_by_label("Marked 11 Jan").count(),
        REMEMBRANCE.len(),
        "each says the day it was marked"
    );

    harness
        .get_by_label(&format!("Add a note to {GOAL}"))
        .click();
    wait_until(harness, "the Goal's note field", WAIT, |h| {
        h.query_by_role_and_label(Role::TextInput, &format!("Note on {GOAL}"))
            .is_some()
    });
    type_into(harness, &format!("Note on {GOAL}"), GOAL_NOTE);
    harness
        .get_by_label(&format!("Save the note on {GOAL}"))
        .click();
    wait_until(harness, "the Goal's saved note", WAIT, |h| {
        settled(h) && h.query_by_label(GOAL_NOTE).is_some()
    });
    shot(harness, SCENARIO, "remembrance");

    harness.get_by_label("Show 2026").click();
    wait_for_remembrance(
        harness,
        &[("Actions", LAST_YEAR[0].0), ("Actions", LAST_YEAR[1].0)],
    );
    assert!(
        harness.query_by_label("Show 2028").is_none(),
        "this year is the last one"
    );
    harness.get_by_label("Show 2027").click();
    wait_for_remembrance(harness, &REMEMBRANCE);
}

/// Unmarking the book in Remembrance takes it out of the list and its
/// marker off its card.
fn unmark_from_remembrance(harness: &mut Harness<'_, App>) {
    harness.get_by_label(&format!("Unmark {BOOK}")).click();
    wait_for_remembrance(harness, &without_book());
    select_tab(harness, "NeuroBits");
    wait_until(harness, "the book's card without its marker", WAIT, |h| {
        h.query_by_label(&format!("Mark {BOOK} notable…")).is_some()
    });
    assert_eq!(marker(harness, BOOK), None, "the card lost its marker");
}

/// A fresh App shows the same Remembrance and markers, and the server
/// agrees.
fn rebuilt(stack: &Stack) {
    let mut harness = open_app(stack);
    wait_for_marker(&mut harness, SHOES, Some(SHOES_NOTE));
    open_tab(&mut harness, "Alignment Zone");
    harness.get_by_label(&format!("Open {ASPIRATION}")).click();
    wait_for_marker(&mut harness, GOAL, Some(GOAL_NOTE));
    open_tab(&mut harness, "Knowledge");
    select_tab(&mut harness, "NeuroBits");
    wait_for_label(&mut harness, &format!("Mark {BOOK} notable…"), WAIT);
    assert_eq!(marker(&harness, BOOK), None);
    open_remembrance(&mut harness);
    wait_for_remembrance(&mut harness, &without_book());
    harness.get_by_label(SHOES_NOTE);
    harness.get_by_label(GOAL_NOTE);
    select_tab(&mut harness, "People");
    harness.get_by_label(&format!("Open {MAYA}")).click();
    wait_for_marker(&mut harness, MAYA, None);

    let mut knowledge = stack.knowledge_api();
    let listed: Vec<(i32, String, String, String)> = knowledge
        .list_notables(Some(2027))
        .into_iter()
        .map(|n| {
            let kind = n.item.as_ref().map_or(0, |i| i.kind);
            (kind, n.item_title, n.marked_on, n.note)
        })
        .collect();
    let want = |kind: NotableKind, title: &str, note: &str| {
        (
            kind.into(),
            title.to_owned(),
            TODAY.to_owned(),
            note.to_owned(),
        )
    };
    // Marked in this order on the same day, so the last one marked lists first.
    assert_eq!(
        listed,
        [
            want(NotableKind::Person, MAYA, ""),
            want(NotableKind::Goal, GOAL, GOAL_NOTE),
            want(NotableKind::Action, SHOES, SHOES_NOTE),
        ]
    );
    assert_eq!(knowledge.list_notables(None).len(), 3 + LAST_YEAR.len());
}

/// Part `annual`. The Action, the Goal, and the DuoCycle priority are done
/// in the zones they live in, and the review of this week is completed.
/// The Year view's roll-up shows them all with this year's three
/// Notables. Writing the three fields and **Complete** lock the review.
/// Last year's review is empty, and its Notables open Remembrance at last
/// year. The review, the roll-up, and Remembrance survive a restart.
fn annual(stack: &mut Stack) {
    let mut harness = open_app(stack);
    wait_for_label(&mut harness, SHOES, WAIT);
    let complete = format!("Complete {SHOES}");
    harness.get_by_label(&complete).click();
    wait_until(&mut harness, "the Action completed", WAIT, |h| {
        settled(h) && checked(h, &complete)
    });

    open_tab(&mut harness, "Alignment Zone");
    harness.get_by_label(&format!("Open {ASPIRATION}")).click();
    wait_for_label(&mut harness, &format!("Complete {GOAL}"), WAIT);
    harness.get_by_label(&format!("Complete {GOAL}")).click();
    wait_until(&mut harness, "the Goal completed", WAIT, |h| {
        settled(h) && h.query_by_label(&format!("Complete {GOAL}")).is_none()
    });

    open_tab(&mut harness, "Cycles");
    let achieve = format!("Mark {RUN} achieved");
    wait_for_label(&mut harness, &achieve, WAIT);
    harness.get_by_label(&achieve).click();
    // The click lands on this step, and the save shows on the next.
    harness.step();
    wait_until(&mut harness, "the priority achieved", WAIT, |h| {
        settled(h) && checked(h, &achieve)
    });
    harness
        .get_by_role_and_label(Role::Button, "Complete")
        .click();
    wait_until(&mut harness, "this week's review complete", WAIT, |h| {
        settled(h) && h.query_by_label("Reopen").is_some()
    });

    select_tab(&mut harness, "Year");
    wait_for_rollup(&mut harness, &this_year_rollup());
    for (prompt, _) in PROMPTS {
        assert_eq!(field_text(&harness, prompt), "", "{prompt} starts empty");
    }
    shot(&mut harness, SCENARIO, "year-rollup");

    for (prompt, text) in PROMPTS {
        type_into_field(&mut harness, prompt, text);
    }
    harness
        .get_by_role_and_label(Role::Button, "Complete")
        .click();
    wait_until(&mut harness, "the complete annual review", WAIT, |h| {
        settled(h) && h.query_by_label("Reopen").is_some()
    });
    assert_locked(&harness);
    shot(&mut harness, SCENARIO, "annual-review-complete");
    cross_check(stack);

    assert!(
        harness
            .get_by_label("Next year")
            .accesskit_node()
            .is_disabled(),
        "no year after this one has a review"
    );
    harness.get_by_label("Previous year").click();
    wait_until(&mut harness, "last year's empty review", WAIT, |h| {
        h.query_by_label("2026").is_some()
            && h.query_by_role_and_label(Role::Button, "Complete")
                .is_some()
            && PROMPTS.iter().all(|(p, _)| field_text(h, p).is_empty())
    });
    wait_for_rollup(&mut harness, &last_year_rollup());
    assert_eq!(
        stack
            .cycle_api()
            .annual_review(2026)
            .annual_review
            .unwrap()
            .version,
        0,
        "last year was never saved"
    );
    harness.get_by_label("Notable Actions: 2").click();
    wait_until(&mut harness, "Remembrance at last year", WAIT, |h| {
        h.query_by_role_and_label(Role::Tab, "Remembrance")
            .is_some_and(|n| n.accesskit_node().is_selected() == Some(true))
            && h.query_by_role_and_label(Role::Heading, "2026").is_some()
    });
    wait_for_remembrance(
        &mut harness,
        &[("Actions", LAST_YEAR[0].0), ("Actions", LAST_YEAR[1].0)],
    );
    open_tab(&mut harness, "Cycles");
    wait_for_label(&mut harness, "2026", WAIT);
    harness.get_by_label("Next year").click();
    wait_until(&mut harness, "this year's review again", WAIT, |h| {
        h.query_by_label("2027").is_some() && h.query_by_label("Reopen").is_some()
    });
    wait_for_rollup(&mut harness, &this_year_rollup());

    stack.restart_server();
    drop(harness);
    let mut harness = open_app(stack);
    open_tab(&mut harness, "Cycles");
    select_tab(&mut harness, "Year");
    wait_until(&mut harness, "the review after a restart", WAIT, |h| {
        h.query_by_label("Reopen").is_some()
            && PROMPTS
                .iter()
                .all(|(_, text)| h.query_by_label(text).is_some())
    });
    wait_for_rollup(&mut harness, &this_year_rollup());
    assert_locked(&harness);
    shot(&mut harness, SCENARIO, "after-restart");
    open_remembrance(&mut harness);
    wait_for_remembrance(&mut harness, &without_book());
}

/// What this year's roll-up says once part `annual` has done its work:
/// the Action, the Goal, the DuoCycle with its achieved priority, this
/// week's review, and the three Notables left after the unmark.
fn this_year_rollup() -> Vec<String> {
    vec![
        "Actions completed: 1".to_owned(),
        "Weekly reviews done: 1 of 52".to_owned(),
        format!("{GOAL}, target 30 Jun"),
        "DuoCycle 11 Jan – 7 Mar: 1 of 2 achieved".to_owned(),
        format!("Achieved: {RUN}"),
        "Notable Actions: 1".to_owned(),
        "Notable Goals: 1".to_owned(),
        "Notable People: 1".to_owned(),
    ]
}

/// Last year's two Actions, each done and Notable. The weeks count from the
/// one of the first.
fn last_year_rollup() -> Vec<String> {
    [
        "Actions completed: 2",
        "Weekly reviews done: 0 of 44",
        "Notable Actions: 2",
    ]
    .map(str::to_owned)
    .to_vec()
}

/// Waits until the roll-up says exactly `lines`: each is shown, and it
/// shows no other Goal, DuoCycle, achieved priority, or Notable kind.
fn wait_for_rollup(harness: &mut Harness<'_, App>, lines: &[String]) {
    wait_until(harness, &format!("the roll-up {lines:?}"), WAIT, |h| {
        let counted = |part: &str| {
            let shown = h.query_all_by_label_contains(part).count();
            shown == lines.iter().filter(|l| l.contains(part)).count()
        };
        lines.iter().all(|line| h.query_by_label(line).is_some())
            && counted(", target ")
            && counted("DuoCycle ")
            && counted("Achieved: ")
            && counted("Notable ")
    });
}

/// The server holds what the Year view shows.
fn cross_check(stack: &Stack) {
    let response = stack.cycle_api().annual_review(2027);
    let review = response.annual_review.unwrap();
    assert!(review.completed);
    assert_eq!(
        [review.highlights, review.lessons, review.next_focus],
        PROMPTS.map(|(_, text)| text.to_owned())
    );
    let rollup = response.rollup.unwrap();
    assert_eq!(rollup.actions_completed, 1);
    let goals: Vec<&str> = rollup
        .goals_completed
        .iter()
        .map(|g| g.title.as_str())
        .collect();
    assert_eq!(goals, [GOAL]);
    let cycles: Vec<(usize, u32)> = rollup
        .duo_cycles
        .iter()
        .map(|c| (c.duo_cycle.as_ref().unwrap().priorities.len(), c.achieved))
        .collect();
    assert_eq!(cycles, [(2, 1)]);
    assert_eq!((rollup.weekly_reviews_completed, rollup.weeks), (1, 52));
    let count = |kind: NotableKind, count: u32| NotableCount {
        kind: kind.into(),
        count,
    };
    assert_eq!(
        rollup.notables_by_kind,
        [
            count(NotableKind::Action, 1),
            count(NotableKind::Goal, 1),
            count(NotableKind::Project, 0),
            count(NotableKind::NeuroBit, 0),
            count(NotableKind::Person, 1),
        ]
    );
}

/// A complete review shows its three fields as text, with no field to
/// type in.
fn assert_locked(harness: &Harness<'_, App>) {
    for (prompt, text) in PROMPTS {
        assert!(
            harness
                .query_by_role_and_label(Role::MultilineTextInput, prompt)
                .is_none(),
            "{prompt} is read-only"
        );
        harness.get_by_label(text);
    }
}

fn checked(harness: &Harness<'_, App>, name: &str) -> bool {
    harness
        .get_by_role_and_label(Role::CheckBox, name)
        .accesskit_node()
        .toggled()
        == Some(Toggled::True)
}

/// The text in the multi-line field labelled `name`.
fn field_text(harness: &Harness<'_, App>, name: &str) -> String {
    harness
        .get_by_role_and_label(Role::MultilineTextInput, name)
        .value()
        .unwrap_or_default()
}

fn type_into_field(harness: &mut Harness<'_, App>, name: &str, text: &str) {
    harness
        .get_by_role_and_label(Role::MultilineTextInput, name)
        .focus();
    harness.step();
    harness
        .get_by_role_and_label(Role::MultilineTextInput, name)
        .type_text(text);
    harness.step();
}

fn without_book() -> Vec<(&'static str, &'static str)> {
    REMEMBRANCE
        .into_iter()
        .filter(|(_, title)| *title != BOOK)
        .collect()
}

/// Opens the menu behind the button `name` and clicks "Mark notable…" in it.
fn open_menu(harness: &mut Harness<'_, App>, name: &str) {
    harness.get_by_label(name).click();
    wait_until(harness, &format!("the menu of {name:?}"), WAIT, |h| {
        h.query_by_role_and_label(Role::Button, "Mark notable…")
            .is_some()
    });
    harness
        .get_by_role_and_label(Role::Button, "Mark notable…")
        .click();
}

/// Fills the note popup for the item titled `title` with `note`, which may
/// be empty, and marks it.
fn mark_with_note(harness: &mut Harness<'_, App>, title: &str, note: &str) {
    let field = format!("Why {title} mattered");
    wait_until(harness, "the note popup", WAIT, |h| {
        h.query_by_role_and_label(Role::TextInput, &field).is_some()
    });
    if !note.is_empty() {
        type_into(harness, &field, note);
    }
    harness
        .get_by_label(&format!("Mark {title} notable"))
        .click();
    harness.step();
}

/// What the marker after the title `title` says, if it shows one: the
/// description a screen reader hears with the title.
fn marker(harness: &Harness<'_, App>, title: &str) -> Option<String> {
    harness
        .query_all_by_label(title)
        .find_map(|n| n.accesskit_node().description())
}

/// Waits until the title `title` shows its marker, marked today, with
/// `note` if any.
fn wait_for_marker(harness: &mut Harness<'_, App>, title: &str, note: Option<&str>) {
    let want = match note {
        None => "Notable since 11 Jan 2027".to_owned(),
        Some(note) => format!("Notable since 11 Jan 2027: {note}"),
    };
    wait_until(harness, &format!("{title}'s marker {want:?}"), WAIT, |h| {
        marker(h, title).as_deref() == Some(want.as_str())
    });
}

fn open_remembrance(harness: &mut Harness<'_, App>) {
    open_tab(harness, "Knowledge");
    select_tab(harness, "Remembrance");
}

/// Waits until Remembrance lists exactly the titles of `rows`, top to
/// bottom, each under its kind's heading.
fn wait_for_remembrance(harness: &mut Harness<'_, App>, rows: &[(&str, &str)]) {
    wait_until(harness, &format!("Remembrance with {rows:?}"), WAIT, |h| {
        let by_top = |role: Role| {
            let mut nodes: Vec<(f32, String)> = h
                .query_all_by_role(role)
                .filter_map(|n| Some((n.rect().top(), n.accesskit_node().label()?)))
                .collect();
            nodes.sort_by(|a, b| a.0.total_cmp(&b.0));
            nodes
        };
        let listed = by_top(Role::ListItem);
        let headings = by_top(Role::Heading);
        settled(h)
            && listed.len() == rows.len()
            && listed
                .iter()
                .zip(rows)
                .all(|((top, title), (heading, want))| {
                    let above = headings.iter().rfind(|(at, _)| at < top);
                    title == want && above.is_some_and(|(_, h)| h == heading)
                })
    });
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

/// Clicks the zone tab or Knowledge section `name` and waits until it shows.
fn select_tab(harness: &mut Harness<'_, App>, name: &str) {
    wait_until(harness, &format!("the {name} tab"), WAIT, |h| {
        h.query_by_role_and_label(Role::Tab, name).is_some()
    });
    harness.get_by_role_and_label(Role::Tab, name).click();
    wait_until(harness, &format!("{name} selected"), WAIT, |h| {
        h.query_by_role_and_label(Role::Tab, name)
            .is_some_and(|n| n.accesskit_node().is_selected() == Some(true))
    });
}

fn open_tab(harness: &mut Harness<'_, App>, zone: &str) {
    select_tab(harness, zone);
}

/// Nothing is saving, marking, or unmarking.
fn settled(harness: &Harness<'_, App>) -> bool {
    ["Saving…", "Marking…", "Unmarking…"]
        .iter()
        .all(|text| harness.query_by_label(text).is_none())
}

fn type_into(harness: &mut Harness<'_, App>, name: &str, text: &str) {
    harness.get_by_role_and_label(Role::TextInput, name).focus();
    harness.step();
    harness
        .get_by_role_and_label(Role::TextInput, name)
        .type_text(text);
    harness.step();
}
