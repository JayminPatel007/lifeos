//! Focus Zone frame time with 200 open Actions: half linked to one of four
//! Active Projects, a quarter made by **Add today** from a Routine of their
//! own, and a quarter with no link. Each linked row shows its Project's or
//! Routine's name, and every row has a Link menu. Half the
//! rows link to one or two of four Topics and show them as chips, and the
//! other half show **Topics…**. Half the rows are Notable, with a note, and
//! show the marker after their title. The three rows at the top are success
//! Actions, so they show in the "Today a success if…" strip, and every row
//! has a star. Three active Trackers, a Number, a Scale, and a Yes/No, each
//! with today's value, show their controls in the End of day section. Run
//! it with
//! `cargo test -p e2e --release --test focus_zone_perf -- --ignored --nocapture`.
//!
//! A frame is one `harness.step()`: the App's UI pass plus the AccessKit tree
//! update, without GPU rendering. The probe also times an empty Focus Zone,
//! the same App with no rows, so the printout splits the frame into the fixed
//! cost and the cost of the list.

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::NaiveDate;
use client::{App, FixedClock, WINDOW_SIZE};
use e2e::{Stack, wait_for_label};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};
use proto::lifeos::v1::tracked_value::Value;
use proto::lifeos::v1::tracker_kind::Kind;
use proto::lifeos::v1::{NotableKind, NumberKind, Priority, ProjectStatus, ScaleKind, YesNoKind};

const ACTIONS: usize = 200;
const STARS: usize = 3;
const PROJECTS: [&str; 4] = [
    "Buy running shoes",
    "Couch-to-10K plan",
    "Find a running club",
    "Sign up for a race",
];
const PRIORITIES: [Priority; 8] = [
    Priority::Urgent,
    Priority::Scheduled,
    Priority::P1,
    Priority::P2,
    Priority::P3,
    Priority::P4,
    Priority::Quick,
    Priority::Reminder,
];
const TOPICS: [&str; 4] = ["Running", "Strength", "Nutrition", "Sleep"];
const TODAY: &str = "2027-01-11";
/// Before every seeded Do Date, so this Focus Zone is empty.
const EMPTY_DAY: &str = "2027-01-01";
const WARMUP: usize = 20;
const FRAMES: usize = 100;
const MEDIAN_BUDGET: Duration = Duration::from_millis(8);
const WAIT: Duration = Duration::from_secs(10);

#[test]
#[ignore = "perf probe; run with --release -- --ignored --nocapture"]
fn focus_zone_median_frame_with_200_actions_is_within_budget() {
    let stack = Stack::start();
    let mut alignment = stack.alignment_api();
    let aspiration = alignment.create_aspiration("Health that lasts", "");
    let goal = alignment.create_goal(&aspiration, "Run a 10K", "2027-06-30");
    let projects: Vec<String> = PROJECTS
        .iter()
        .map(|title| {
            let id = alignment.create_project(&goal, title, "2027-05-01");
            alignment.set_project_status(&id, ProjectStatus::Active);
            id
        })
        .collect();
    let mut knowledge = stack.knowledge_api();
    let topics: Vec<String> = TOPICS
        .iter()
        .map(|title| knowledge.create_topic(title, ""))
        .collect();
    let mut api = stack.focus_api();
    for i in 0..ACTIONS {
        // Every priority has rows of each kind, in the same shares as the
        // whole list, so the rows on screen have them too.
        let title = format!("Seeded Action {i:03}");
        let priority = PRIORITIES[i % PRIORITIES.len()];
        let round = i / PRIORITIES.len();
        let id = match round % 4 {
            0 | 1 => {
                let project = &projects[i % projects.len()];
                api.create_linked_action(&title, TODAY, priority, Some(project))
            }
            2 => {
                // The Action takes the Routine's title.
                let routine = alignment.create_routine(&goal, &title);
                api.add_routine_today(&routine, TODAY, priority).id
            }
            _ => api.create_action(&title, TODAY, priority),
        };
        // Four rounds in a row with chips, of every kind, then four without.
        if (round / 4).is_multiple_of(2) {
            let first = round % topics.len();
            let count = 1 + round % 2;
            let linked: Vec<&str> = (first..first + count)
                .map(|t| topics[t % topics.len()].as_str())
                .collect();
            knowledge.set_action_topics(&id, &linked);
        }
        // Every other row, so the rows on screen have both.
        if i.is_multiple_of(2) {
            knowledge.mark_notable(
                NotableKind::Action,
                &id,
                TODAY,
                "Mattered more than it looked",
            );
        }
    }

    let top: Vec<String> = api
        .list_focus(TODAY)
        .open
        .into_iter()
        .take(STARS)
        .map(|row| row.action.expect("an open row has an Action").id)
        .collect();
    let mut cycles = stack.cycle_api();
    cycles.save_daily_entry(TODAY, &top, "");
    let trackers = [
        (
            "Sleep",
            Kind::Number(NumberKind {
                unit: "h".to_owned(),
                decimals: 1,
            }),
            Value::Number("7.5".to_owned()),
        ),
        ("Energy", Kind::Scale(ScaleKind {}), Value::Scale(4)),
        ("Ran", Kind::YesNo(YesNoKind {}), Value::YesNo(true)),
    ];
    for (name, kind, value) in trackers {
        let id = cycles.define_tracker(name, kind);
        cycles.record_value(&id, TODAY, value);
    }

    let (empty, _) = frame_times(&stack, EMPTY_DAY, "Nothing planned for today.");
    // The first Urgent Action sorts to the top.
    let full = frame_times(&stack, TODAY, "Seeded Action 000");
    report("empty Focus Zone", &empty, 0);
    report(
        &format!("{ACTIONS} open Actions, {STARS} starred"),
        &full.0,
        full.1,
    );
    let full = full.0;
    let median = full[FRAMES / 2];
    assert!(
        median <= MEDIAN_BUDGET,
        "median frame {median:?} is over the {MEDIAN_BUDGET:?} budget"
    );
}

/// Sorted step times of an App whose clock reads `today`, once `ready` shows,
/// and how many seeded rows the last frame laid out.
fn frame_times(stack: &Stack, today: &str, ready: &str) -> (Vec<Duration>, usize) {
    let server = stack.addr().into();
    let today = NaiveDate::parse_from_str(today, "%Y-%m-%d").unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::Vec2::from(WINDOW_SIZE))
        .build_eframe(|cc| App::new(cc, server, Arc::new(FixedClock(today))));
    wait_for_label(&mut harness, ready, WAIT);
    wait_for_label(&mut harness, "Connected to server v", WAIT);
    harness.run_steps(WARMUP);
    let mut times: Vec<Duration> = (0..FRAMES)
        .map(|_| {
            let start = Instant::now();
            harness.step();
            start.elapsed()
        })
        .collect();
    times.sort();
    // Each row's buttons are named after its title too, so count labels
    // only. A linked row reads "<title>, <Project or Routine>", and a
    // Routine's Action has the Routine's title.
    let labels: Vec<String> = harness
        .query_all(by().role(Role::Label).label_contains("Seeded Action"))
        .filter_map(|n| n.accesskit_node().label().or_else(|| n.value()))
        .collect();
    let routine = labels
        .iter()
        .filter(|l| l.matches("Seeded Action").count() == 2)
        .count();
    let project = labels
        .iter()
        .filter(|l| l.contains(", ") && l.matches("Seeded Action").count() == 1)
        .count();
    let starred = harness.query_all_by_label_contains("Unstar ").count();
    let cleared = harness.query_all_by_label_contains("Clear ").count();
    let strip = harness.query_all_by_role(Role::ListItem).count();
    let chips = harness
        .query_all_by_label_contains("Choose Topics for Seeded Action")
        .filter(|n| n.value().is_some())
        .count();
    let notable = harness
        .query_all(by().role(Role::Label).label_contains("Seeded Action"))
        .filter(|n| n.accesskit_node().description().is_some())
        .count();
    println!(
        "of the {} rows laid out, {project} show a project name, {routine} a routine name, \
         {chips} Topic chips, {notable} a Notable marker, and {starred} a filled star. \
         The strip shows {strip} Actions. End of day shows {cleared} recorded Tracker values.",
        labels.len()
    );
    (times, labels.len())
}

fn report(what: &str, sorted: &[Duration], rows_laid_out: usize) {
    let at = |q: f64| sorted[((sorted.len() - 1) as f64 * q).round() as usize];
    println!(
        "{what}: median {:?}, p95 {:?}, min {:?}, max {:?} over {} frames, \
         {rows_laid_out} rows laid out",
        at(0.5),
        at(0.95),
        sorted[0],
        sorted[sorted.len() - 1],
        sorted.len()
    );
}
