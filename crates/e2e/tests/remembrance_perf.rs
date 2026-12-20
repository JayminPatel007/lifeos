//! Remembrance frame time with 100 Notables in one year: 40 Actions, 20
//! Goals, 15 Projects, 15 NeuroBits, and 10 People, marked on days across
//! the year, half with a note. Run it with
//! `cargo test -p e2e --release --test remembrance_perf -- --ignored --nocapture`.
//!
//! A frame is one `harness.step()`: the App's UI pass plus the AccessKit tree
//! update, without GPU rendering. The probe also times last year, which has
//! no Notables, so the printout splits the frame into the fixed cost and the
//! cost of the list.

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{Days, NaiveDate};
use client::{App, FixedClock, WINDOW_SIZE};
use e2e::{Stack, wait_for_label, wait_until};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use proto::lifeos::v1::{NeuroBitKind, NotableKind, Priority};

const TODAY: &str = "2027-12-15";
const ACTIONS: usize = 40;
const GOALS: usize = 20;
const PROJECTS: usize = 15;
const NEUROBITS: usize = 15;
const PEOPLE: usize = 10;
const NOTABLES: usize = ACTIONS + GOALS + PROJECTS + NEUROBITS + PEOPLE;
const NOTE: &str = "The week everything about training finally clicked into place";
const WARMUP: usize = 20;
const FRAMES: usize = 100;
const MEDIAN_BUDGET: Duration = Duration::from_micros(500);
const WAIT: Duration = Duration::from_secs(10);

#[test]
#[ignore = "perf probe; run with --release -- --ignored --nocapture"]
fn remembrance_median_frame_with_100_notables_is_within_budget() {
    let stack = Stack::start();
    let mut focus = stack.focus_api();
    let mut alignment = stack.alignment_api();
    let mut knowledge = stack.knowledge_api();
    let mut items: Vec<(NotableKind, String)> = Vec::with_capacity(NOTABLES);
    for a in 0..ACTIONS {
        let title = format!("Action number {a} with a title long enough to need room");
        items.push((
            NotableKind::Action,
            focus.create_action(&title, TODAY, Priority::P2),
        ));
    }
    let aspiration = alignment.create_aspiration("Health that lasts", "");
    let mut goals = Vec::with_capacity(GOALS);
    for g in 0..GOALS {
        let title = format!("Goal number {g} toward running a strong and steady race");
        let id = alignment.create_goal(&aspiration, &title, "2027-12-31");
        goals.push(id.clone());
        items.push((NotableKind::Goal, id));
    }
    for p in 0..PROJECTS {
        let title = format!("Project number {p}, a block of training");
        let id = alignment.create_project(&goals[p % GOALS], &title, "2027-12-31");
        items.push((NotableKind::Project, id));
    }
    for n in 0..NEUROBITS {
        let title = format!("Media number {n}, a book with a long subtitle");
        let bit = knowledge.create_neurobit(&title, NeuroBitKind::Media, ("", ""), &[]);
        items.push((NotableKind::NeuroBit, bit.id));
    }
    for p in 0..PEOPLE {
        let name = format!("Person number {p}, a running friend");
        items.push((
            NotableKind::Person,
            knowledge.create_person(&name, "", &[]).id,
        ));
    }
    let today = NaiveDate::parse_from_str(TODAY, "%Y-%m-%d").unwrap();
    for (i, (kind, id)) in items.iter().enumerate() {
        let on = today - Days::new((i as u64 * 3) % 340);
        let note = if i % 2 == 0 { NOTE } else { "" };
        knowledge.mark_notable(*kind, id, &on.format("%Y-%m-%d").to_string(), note);
    }
    assert_eq!(knowledge.list_notables(Some(2027)).len(), NOTABLES);

    let (empty, _) = frame_times(&stack, |h| {
        h.get_by_label("Show 2026").click();
        wait_for_label(h, "Nothing marked Notable in 2026.", WAIT);
    });
    let (full, rows) = frame_times(&stack, |h| {
        wait_for_label(
            h,
            "Action number 0 with a title long enough to need room",
            WAIT,
        );
    });
    report("a year with no Notables", &empty);
    report(
        &format!("{NOTABLES} Notables in one year, {rows} rows on screen"),
        &full,
    );
    assert!(rows > 0, "the probe timed a year with rows on screen");
    let median = full[FRAMES / 2];
    assert!(
        median <= MEDIAN_BUDGET,
        "median frame {median:?} is over the {MEDIAN_BUDGET:?} budget"
    );
}

/// Sorted step times of Remembrance once `ready` has brought up what to
/// time, and how many Notables were on screen.
fn frame_times(stack: &Stack, ready: impl FnOnce(&mut Harness<'_, App>)) -> (Vec<Duration>, usize) {
    let server = stack.addr().into();
    let today = NaiveDate::parse_from_str(TODAY, "%Y-%m-%d").unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::Vec2::from(WINDOW_SIZE))
        .build_eframe(|cc| App::new(cc, server, Arc::new(FixedClock(today))));
    wait_for_label(&mut harness, "Connected to server v", WAIT);
    for tab in ["Knowledge", "Remembrance"] {
        wait_until(&mut harness, &format!("the {tab} tab"), WAIT, |h| {
            h.query_by_role_and_label(Role::Tab, tab).is_some()
        });
        harness.get_by_role_and_label(Role::Tab, tab).click();
    }
    wait_for_label(&mut harness, "Marked ", WAIT);
    ready(&mut harness);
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
