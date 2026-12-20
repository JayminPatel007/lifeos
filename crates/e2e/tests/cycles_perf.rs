//! Cycles tab frame time with a full week: each of the seven days has
//! three success Actions, two of them done that day, and a reflection, and
//! the current DuoCycle has three priorities, two toward a Goal. Run it with
//! `cargo test -p e2e --release --test cycles_perf -- --ignored --nocapture`.
//!
//! A frame is one `harness.step()`: the App's UI pass plus the AccessKit tree
//! update, without GPU rendering. The probe also times an empty Cycles tab,
//! a week with no data and no DuoCycle, so the printout splits the frame
//! into the fixed cost and the cost of the week.

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{Days, NaiveDate};
use client::{App, FixedClock, WINDOW_SIZE};
use e2e::{Stack, wait_for_label, wait_until};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use proto::lifeos::v1::Priority;

/// A Monday.
const TODAY: &str = "2027-01-11";
/// A week before every seeded date, with no DuoCycle.
const EMPTY_DAY: &str = "2026-11-02";
const STARS_A_DAY: usize = 3;
const WARMUP: usize = 20;
const FRAMES: usize = 100;
const MEDIAN_BUDGET: Duration = Duration::from_micros(500);
const WAIT: Duration = Duration::from_secs(10);

#[test]
#[ignore = "perf probe; run with --release -- --ignored --nocapture"]
fn cycles_tab_median_frame_with_a_full_week_is_within_budget() {
    let stack = Stack::start();
    let mut focus = stack.focus_api();
    let mut cycles = stack.cycle_api();
    let monday = date(TODAY);
    for offset in 0..7 {
        let day = monday + Days::new(offset);
        let day_text = day.format("%Y-%m-%d").to_string();
        let weekday = day.format("%A");
        let ids: Vec<String> = (1..=STARS_A_DAY)
            .map(|n| {
                let title = format!("{weekday} success Action number {n} with a long title");
                focus.create_action(&title, &day_text, Priority::P2)
            })
            .collect();
        for id in &ids[..2] {
            focus.complete_action(id, &day_text);
        }
        let reflection = format!(
            "{weekday} went well enough: a slow start, a long walk at lunch, and the \
             evening spent on what mattered most."
        );
        cycles.save_daily_entry(&day_text, &ids, &reflection);
    }
    let mut alignment = stack.alignment_api();
    let health = alignment.create_aspiration("Health that lasts", "");
    let goal = alignment.create_goal(&health, "Run a 10K", "2027-06-30");
    cycles.create_duo_cycle(
        TODAY,
        &[
            ("Run a 10K under 60 minutes", Some(&goal)),
            ("Ship LifeOS phase 4", None),
            ("Train for the spring half marathon", Some(&goal)),
        ],
    );

    let (empty, _) = frame_times(&stack, EMPTY_DAY, "New DuoCycle");
    let (full, shown) = frame_times(&stack, TODAY, "Week 1 of 8");
    report("empty Cycles tab", &empty);
    report(
        &format!(
            "full week, {} stars, {} reflections, and {} priorities shown",
            shown.stars, shown.reflections, shown.priorities
        ),
        &full,
    );
    assert_eq!(
        shown,
        Shown {
            stars: 7 * STARS_A_DAY,
            reflections: 7,
            priorities: 3
        },
        "the probe timed the whole week"
    );
    let median = full[FRAMES / 2];
    assert!(
        median <= MEDIAN_BUDGET,
        "median frame {median:?} is over the {MEDIAN_BUDGET:?} budget"
    );
}

/// Sorted step times of the Cycles tab of an App whose clock reads `today`,
/// once `ready` shows and the week has loaded, and what the last frame
/// showed of it.
#[derive(Debug, PartialEq, Eq)]
struct Shown {
    stars: usize,
    reflections: usize,
    priorities: usize,
}

fn frame_times(stack: &Stack, today: &str, ready: &str) -> (Vec<Duration>, Shown) {
    let server = stack.addr().into();
    let today = date(today);
    let mut harness = Harness::builder()
        .with_size(egui::Vec2::from(WINDOW_SIZE))
        .build_eframe(|cc| App::new(cc, server, Arc::new(FixedClock(today))));
    wait_for_label(&mut harness, "Connected to server v", WAIT);
    harness.get_by_role_and_label(Role::Tab, "Cycles").click();
    wait_for_label(&mut harness, ready, WAIT);
    wait_until(&mut harness, "the review steps", WAIT, |h| {
        h.query_by_role_and_label(Role::Button, "Complete")
            .is_some()
    });
    harness.run_steps(WARMUP);
    let mut times: Vec<Duration> = (0..FRAMES)
        .map(|_| {
            let start = Instant::now();
            harness.step();
            start.elapsed()
        })
        .collect();
    times.sort();
    let stars = harness.query_all_by_role(Role::ListItem).count();
    let reflections = harness.query_all_by_label_contains(" reflection: ").count();
    let priorities = harness
        .query_all_by_role(Role::CheckBox)
        .filter(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.ends_with(" achieved"))
        })
        .count();
    let shown = Shown {
        stars,
        reflections,
        priorities,
    };
    (times, shown)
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
