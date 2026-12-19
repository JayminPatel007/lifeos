//! Focus Zone frame time with 200 open Actions. Run it with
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
use egui_kittest::Harness;
use egui::accesskit::Role;
use egui_kittest::kittest::{Queryable, by};
use proto::lifeos::v1::Priority;

const ACTIONS: usize = 200;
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
    let mut api = stack.focus_api();
    for i in 0..ACTIONS {
        api.create_action(
            &format!("Seeded Action {i:03}"),
            TODAY,
            PRIORITIES[i % PRIORITIES.len()],
        );
    }

    let (empty, _) = frame_times(&stack, EMPTY_DAY, "Nothing planned for today.");
    // The first Urgent Action sorts to the top.
    let full = frame_times(&stack, TODAY, "Seeded Action 000");
    report("empty Focus Zone", &empty, 0);
    report(&format!("{ACTIONS} open Actions"), &full.0, full.1);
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
    // Each row's buttons are named after its title too, so count labels only.
    let rows = harness
        .query_all(by().role(Role::Label).label_contains("Seeded Action"))
        .count();
    (times, rows)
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
