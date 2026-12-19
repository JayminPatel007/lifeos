//! Aspiration dashboard frame time with 20 Goals, 100 Active Projects, half
//! with an open Action and half with "No next Action", and a Routine under
//! each Goal: half added for today, a quarter Paused, and a quarter showing
//! **Add today**. Run it
//! with `cargo test -p e2e --release --test aspiration_dashboard_perf -- --ignored --nocapture`.
//!
//! A frame is one `harness.step()`: the App's UI pass plus the AccessKit tree
//! update, without GPU rendering. The probe also times the dashboard of an
//! aspiration with no Goals, so the printout splits the frame into the fixed
//! cost and the cost of the tree.

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{Days, NaiveDate};
use client::{App, FixedClock, WINDOW_SIZE};
use e2e::{Stack, wait_for_label, wait_until};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use proto::lifeos::v1::{Priority, ProjectStatus, RoutineStatus};

const GOALS: usize = 20;
const PROJECTS_PER_GOAL: usize = 5;
const TODAY: &str = "2027-01-11";
const WARMUP: usize = 20;
const FRAMES: usize = 100;
const MEDIAN_BUDGET: Duration = Duration::from_millis(8);
const WAIT: Duration = Duration::from_secs(10);

#[test]
#[ignore = "perf probe; run with --release -- --ignored --nocapture"]
fn dashboard_median_frame_with_20_goals_and_100_projects_is_within_budget() {
    let stack = Stack::start();
    let mut api = stack.alignment_api();
    api.create_aspiration("Empty aspiration", "");
    let full = api.create_aspiration("Seeded aspiration", "A tree to time.");
    let start = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
    let date = |days: usize| {
        (start + Days::new(days as u64))
            .format("%Y-%m-%d")
            .to_string()
    };
    let mut focus = stack.focus_api();
    for g in 0..GOALS {
        let goal = api.create_goal(&full, &format!("Seeded Goal {g:02}"), &date(10 * g + 9));
        for p in 0..PROJECTS_PER_GOAL {
            let project = api.create_project(
                &goal,
                &format!("Seeded Project {g:02}.{p}"),
                &date(10 * g + p),
            );
            api.set_project_status(&project, ProjectStatus::Active);
            if (g * PROJECTS_PER_GOAL + p).is_multiple_of(2) {
                focus.create_linked_action(
                    &format!("Seeded Action {g:02}.{p}"),
                    TODAY,
                    Priority::P2,
                    Some(&project),
                );
            }
        }
        let routine = api.create_routine(&goal, &format!("Seeded Routine {g:02}"));
        match g % 4 {
            0 | 2 => {
                focus.add_routine_today(&routine, TODAY, Priority::P2);
            }
            3 => api.set_routine_status(&routine, RoutineStatus::Paused),
            _ => {}
        }
    }

    let (empty, _) = frame_times(
        &stack,
        "Empty aspiration",
        "No goals yet. Add the first one above.",
    );
    let (full, rows) = frame_times(&stack, "Seeded aspiration", "Seeded Goal 00");
    report("dashboard with no Goals", &empty, 0);
    report(
        &format!(
            "dashboard with {GOALS} Goals, {} Projects and {GOALS} Routines",
            GOALS * PROJECTS_PER_GOAL
        ),
        &full,
        rows,
    );
    let median = full[FRAMES / 2];
    assert!(
        median <= MEDIAN_BUDGET,
        "median frame {median:?} is over the {MEDIAN_BUDGET:?} budget"
    );
}

/// Sorted step times of the dashboard of `aspiration` once `ready` shows,
/// and how many Goal, Project and Routine rows the last frame laid out.
fn frame_times(stack: &Stack, aspiration: &str, ready: &str) -> (Vec<Duration>, usize) {
    let server = stack.addr().into();
    let today = NaiveDate::parse_from_str(TODAY, "%Y-%m-%d").unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::Vec2::from(WINDOW_SIZE))
        .build_eframe(|cc| App::new(cc, server, Arc::new(FixedClock(today))));
    wait_for_label(&mut harness, "Connected to server v", WAIT);
    harness
        .get_by_role_and_label(Role::Tab, "Alignment Zone")
        .click();
    let open = format!("Open {aspiration}");
    wait_for_label(&mut harness, &open, WAIT);
    harness.get_by_label(&open).click();
    wait_until(&mut harness, &format!("{ready:?}"), WAIT, |h| {
        h.query_by_label(ready).is_some() && h.query_by_label("Back to Alignment Zone").is_some()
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
    let rows = harness.query_all_by_role(Role::Heading).count()
        + harness.query_all_by_role(Role::ListItem).count();
    let [open, stalled, added, paused] = [
        "1 open Action",
        "No next Action",
        "Added for today",
        "Paused",
    ]
    .map(|text| harness.query_all_by_label(text).count());
    println!(
        "{open} rows show \"1 open Action\", {stalled} \"No next Action\", \
         {added} \"Added for today\", and {paused} \"Paused\""
    );
    (times, rows)
}

fn report(what: &str, sorted: &[Duration], rows_laid_out: usize) {
    let at = |q: f64| sorted[((sorted.len() - 1) as f64 * q).round() as usize];
    println!(
        "{what}: median {:?}, p95 {:?}, min {:?}, max {:?} over {} frames, \
         {rows_laid_out} Goal, Project and Routine rows laid out",
        at(0.5),
        at(0.95),
        sorted[0],
        sorted[sorted.len() - 1],
        sorted.len()
    );
}
