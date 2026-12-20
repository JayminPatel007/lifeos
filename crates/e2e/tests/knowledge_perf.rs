//! Knowledge tab frame time on a busy Topic page: 20 Goals, 50 Actions (25
//! open and 25 done in the last 30 days), 60 NeuroBits (20 Media across the
//! three stages, 20 Notes, and 20 Documents), and 20 People, half with
//! interactions. Run it with
//! `cargo test -p e2e --release --test knowledge_perf -- --ignored --nocapture`.
//!
//! A frame is one `harness.step()`: the App's UI pass plus the AccessKit tree
//! update, without GPU rendering. The probe also times the page of a Topic
//! with no links, so the printout splits the frame into the fixed cost and
//! the cost of the page's rows. It also prints the NeuroBits section with
//! the same 60 NeuroBits and the People section with the same 20 People,
//! which have no budget.

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{Days, NaiveDate};
use client::{App, FixedClock, WINDOW_SIZE};
use e2e::{Stack, wait_for_label, wait_until};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use proto::lifeos::v1::{GoalStatus, MediaStage, NeuroBitKind, Priority};

const TODAY: &str = "2027-01-11";
const BUSY: &str = "Running";
const QUIET: &str = "Quiet";
const GOALS: usize = 20;
const OPEN_ACTIONS: usize = 25;
const DONE_ACTIONS: usize = 25;
/// Of each kind.
const NEUROBITS: usize = 20;
const PEOPLE: usize = 20;
const WARMUP: usize = 20;
const FRAMES: usize = 100;
const MEDIAN_BUDGET: Duration = Duration::from_micros(500);
const WAIT: Duration = Duration::from_secs(10);

#[test]
#[ignore = "perf probe; run with --release -- --ignored --nocapture"]
fn knowledge_tab_median_frame_on_a_busy_topic_page_is_within_budget() {
    let stack = Stack::start();
    let mut knowledge = stack.knowledge_api();
    let mut alignment = stack.alignment_api();
    let mut focus = stack.focus_api();
    let busy = knowledge.create_topic(BUSY, "Training, races, and running well for decades.");
    knowledge.create_topic(QUIET, "");
    let today = date(TODAY);

    let aspiration = alignment.create_aspiration("Health that lasts", "");
    let statuses = [GoalStatus::Active, GoalStatus::Completed];
    for g in 0..GOALS {
        let title = format!("Goal number {g} toward running a strong and steady race");
        let id = alignment.create_goal(&aspiration, &title, "2027-12-31");
        if let Some(status) = statuses.get(g % 3) {
            if *status == GoalStatus::Completed {
                alignment.set_goal_status(&id, GoalStatus::Active);
            }
            alignment.set_goal_status(&id, *status);
        }
        knowledge.set_goal_topics(&id, &[&busy]);
    }
    for a in 0..OPEN_ACTIONS + DONE_ACTIONS {
        let day = today + Days::new(a as u64 % 14);
        let title = format!("Action number {a} with a title long enough to need room");
        let id = focus.create_action(&title, &text(day), Priority::P2);
        knowledge.set_action_topics(&id, &[&busy]);
        if a >= OPEN_ACTIONS {
            let done = today - Days::new(a as u64 % 30);
            focus.complete_action(&id, &text(done));
        }
    }
    for n in 0..NEUROBITS {
        let title = format!("Media number {n}, a book with a long subtitle");
        knowledge.create_neurobit(
            &title,
            NeuroBitKind::Media,
            ("https://www.example.com/media", ""),
            &[&busy],
        );
        match n % 3 {
            0 => {}
            1 => {
                knowledge.revise_neurobit(&title, |s| s.stage = Some(MediaStage::Viewing.into()));
            }
            _ => {
                knowledge.revise_neurobit(&title, |s| {
                    s.stage = Some(MediaStage::Completed.into());
                    s.rating = Some(1 + n as u32 % 5);
                });
            }
        }
        knowledge.create_neurobit(
            &format!("Note number {n} on cadence and form"),
            NeuroBitKind::Note,
            (
                "",
                "Count steps for 30 seconds, aim for 85 to 90.\nShorter strides.",
            ),
            &[&busy],
        );
        knowledge.create_neurobit(
            &format!("Document number {n}, the race rules"),
            NeuroBitKind::Document,
            ("https://example.org/rules.pdf", ""),
            &[&busy],
        );
    }
    for p in 0..PEOPLE {
        let name = format!("Person number {p}, a running friend");
        let person = knowledge.create_person(&name, "Met at the track.", &[&busy]);
        if p % 2 == 0 {
            let on = today - Days::new(p as u64);
            knowledge.add_interaction(&person.id, &text(on), "Talked about the race.");
        }
    }
    let page = knowledge.topic_page(&busy, TODAY);
    assert_eq!(
        (
            page.goals.len(),
            page.open_actions.len(),
            page.recent_done.len(),
            page.neurobits.len(),
            page.people.len()
        ),
        (GOALS, OPEN_ACTIONS, DONE_ACTIONS, 3 * NEUROBITS, PEOPLE),
        "the busy page holds every seeded item"
    );

    let quiet_ready = format!("Nothing links to {QUIET} yet.");
    let (empty, _) = frame_times(&stack, |h| open_page(h, QUIET, &quiet_ready));
    let (full, rows) = frame_times(&stack, |h| open_page(h, BUSY, "Goals"));
    let (bits, cards) = frame_times(&stack, |h| {
        wait_until(h, "the NeuroBits section tab", WAIT, |h| {
            h.query_by_role_and_label(Role::Tab, "NeuroBits").is_some()
        });
        h.get_by_role_and_label(Role::Tab, "NeuroBits").click();
        wait_for_label(h, "Start Media number 0, a book with a long subtitle", WAIT);
    });
    let (people, _) = frame_times(&stack, |h| {
        wait_until(h, "the People section tab", WAIT, |h| {
            h.query_by_role_and_label(Role::Tab, "People").is_some()
        });
        h.get_by_role_and_label(Role::Tab, "People").click();
        wait_for_label(h, "Open Person number 0, a running friend", WAIT);
    });
    report("a Topic page with nothing linked", &empty);
    report(
        &format!(
            "the busy Topic page, {} items, {rows} rows on screen",
            GOALS + OPEN_ACTIONS + DONE_ACTIONS + 3 * NEUROBITS + PEOPLE
        ),
        &full,
    );
    report(
        &format!(
            "NeuroBits of every kind, {} in all, {cards} items laid out (no budget)",
            3 * NEUROBITS
        ),
        &bits,
    );
    report(&format!("People, {PEOPLE} in all (no budget)"), &people);
    assert!(rows > 0, "the probe timed a page with rows on screen");
    let median = full[FRAMES / 2];
    assert!(
        median <= MEDIAN_BUDGET,
        "median frame {median:?} is over the {MEDIAN_BUDGET:?} budget"
    );
}

/// Opens the page of the Topic titled `topic` and waits until `ready` shows.
fn open_page(harness: &mut Harness<'_, App>, topic: &str, ready: &str) {
    let open = format!("Open {topic}");
    wait_for_label(harness, &open, WAIT);
    harness.get_by_label(&open).click();
    wait_until(harness, "the Topic page", WAIT, |h| {
        h.query_by_label(ready).is_some()
    });
}

/// Sorted step times of the Knowledge tab once `open` has brought up what
/// to time, and how many list items were on screen.
fn frame_times(stack: &Stack, open: impl FnOnce(&mut Harness<'_, App>)) -> (Vec<Duration>, usize) {
    let server = stack.addr().into();
    let today = date(TODAY);
    let mut harness = Harness::builder()
        .with_size(egui::Vec2::from(WINDOW_SIZE))
        .build_eframe(|cc| App::new(cc, server, Arc::new(FixedClock(today))));
    wait_for_label(&mut harness, "Connected to server v", WAIT);
    harness
        .get_by_role_and_label(Role::Tab, "Knowledge")
        .click();
    open(&mut harness);
    harness.run_steps(WARMUP);
    let mut times: Vec<Duration> = (0..FRAMES)
        .map(|_| {
            let start = Instant::now();
            harness.step();
            start.elapsed()
        })
        .collect();
    times.sort();
    let rows = harness.query_all_by_role(Role::ListItem).count();
    (times, rows)
}

fn report(what: &str, sorted: &[Duration]) {
    let at = |q: f64| sorted[((sorted.len() - 1) as f64 * q).round() as usize];
    println!(
        "{what}: median {:?}, p95 {:?}, min {:?}, max {:?} over {} frames",
        at(0.5),
        at(0.95),
        sorted[0],
        sorted[sorted.len() - 1],
        sorted.len()
    );
}

fn date(raw: &str) -> NaiveDate {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d").unwrap()
}

fn text(day: NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}
