//! How long a person or Raycast waits for `lifeos today --json`, from starting
//! the process to its exit. Run it with `cargo build --release -p server` and
//! `cargo test -p cli --release -- --ignored --nocapture today_perf`.
//!
//! Each round also times `--version`, which starts the process and calls
//! nothing, and `status`, which makes one call. So the printout splits the
//! number into the process, the connection, and the three calls of `today`.

use std::time::{Duration, Instant};

use perf::{Part, assert_within, record};
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::{CompleteActionRequest, Priority};

use crate::rig::{LifeOs, TODAY, YESTERDAY, lifeos};
use crate::today::{create_action, create_monday_routine};

const RUNS: usize = 20;
/// Over this, Raycast gets a gRPC client of its own. See issue #157.
const MEDIAN_BUDGET: Duration = Duration::from_millis(200);

const GOALS: usize = 20;
const PROJECTS_PER_GOAL: usize = 5;
/// How many Actions have each Do Date, and whether they are done.
const ACTIONS: [(&str, usize, bool); 5] = [
    (TODAY, 20, false),
    (TODAY, 10, true),
    (YESTERDAY, 20, false),
    (YESTERDAY, 120, true),
    ("2027-01-20", 30, false),
];
const ROUTINES: usize = 5;
const OPEN: usize = 20 + 20 + ROUTINES;
const DONE_TODAY: usize = 10;

#[tokio::test]
#[ignore = "perf probe; run with --release --ignored --nocapture"]
async fn today_is_within_budget() {
    let life = LifeOs::start().await;
    seed(&life).await;
    life.json(&["today"]);

    let mut version = Vec::with_capacity(RUNS);
    let mut status = Vec::with_capacity(RUNS);
    let mut today = Vec::with_capacity(RUNS);
    for _ in 0..RUNS {
        let started = Instant::now();
        let run = lifeos(&["--version"]);
        version.push(started.elapsed());
        assert_eq!(run.exit, 0);

        let started = Instant::now();
        let run = life.run(&["status", "--json"]);
        status.push(started.elapsed());
        assert_eq!(run.exit, 0);

        let started = Instant::now();
        let run = life.run(&["today", "--json"]);
        today.push(started.elapsed());
        assert_eq!(run.exit, 0, "{run:?}");
        let view: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
        assert_eq!(view["open"].as_array().unwrap().len(), OPEN);
        assert_eq!(
            view["completed_today"].as_array().unwrap().len(),
            DONE_TODAY
        );
    }

    println!("{RUNS} runs of each, process start to exit");
    println!("  lifeos --version:     {}", summary(&mut version));
    println!("  lifeos status --json: {}", summary(&mut status));
    println!("  lifeos today --json:  {}", summary(&mut today));
    record(Part::Cli, "lifeos --version", &version);
    record(Part::Cli, "lifeos status", &status);
    record(Part::Cli, "lifeos today", &today);
    assert_within(MEDIAN_BUDGET, median(&today), "lifeos today, median");
}

async fn seed(life: &LifeOs) {
    let mut projects = Vec::new();
    for goal in 0..GOALS {
        let goal_id = life.create_goal().await;
        for project in 0..PROJECTS_PER_GOAL {
            let title = format!("Seeded Project {goal}.{project}");
            projects.push(life.create_project(&goal_id, &title).await);
        }
        if goal < ROUTINES {
            create_monday_routine(life, &goal_id, &format!("Seeded Routine {goal}")).await;
        }
    }
    let mut focus = FocusServiceClient::new(life.channel().await);
    let mut projects = projects.iter().cycle();
    for (day, count, done) in ACTIONS {
        for i in 0..count {
            let title = format!("Seeded Action {i} of {day}");
            let project = projects.next().map(String::as_str);
            let id = create_action(life, &title, day, Priority::P2, project).await;
            if done {
                focus
                    .complete_action(CompleteActionRequest { id, on: day.into() })
                    .await
                    .expect("CompleteAction succeeds");
            }
        }
    }
}

/// `runs` is sorted.
fn median(runs: &[Duration]) -> Duration {
    (runs[(runs.len() - 1) / 2] + runs[runs.len() / 2]) / 2
}

fn summary(runs: &mut [Duration]) -> String {
    runs.sort();
    format!(
        "median {:.1?}, min {:.1?}, max {:.1?}",
        median(runs),
        runs[0],
        runs[runs.len() - 1]
    )
}
