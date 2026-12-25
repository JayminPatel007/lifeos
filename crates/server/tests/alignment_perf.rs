//! GetAspirationDashboard latency for an aspiration with 20 Goals, 100
//! Active Projects and 20 Routines, and 1,000 Actions of which half link to
//! those Projects. Run it with
//! `cargo test -p server --release --test alignment_perf -- --ignored --nocapture`.
//!
//! Latency is client-observed over loopback, so it upper-bounds the server's
//! own time. Each round also times Ping and the dashboard of an aspiration
//! with no Goals, interleaved with the full dashboard, so the printout splits
//! the number into the RPC floor, the four-query floor, and the per-row cost.

mod common;

use std::time::{Duration, Instant};

use common::{ServerProcess, TestDatabase};
use prost::Message;
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::system_service_client::SystemServiceClient;
use proto::lifeos::v1::{
    CompleteActionRequest, CreateActionRequest, CreateAspirationRequest, CreateGoalRequest,
    CreateProjectRequest, CreateRoutineRequest, GetAspirationDashboardRequest, PingRequest,
    Priority, ProjectStatus, SetProjectStatusRequest,
};
use uuid::Uuid;

const GOALS: usize = 20;
const PROJECTS_PER_GOAL: usize = 5;
const ROUTINES_PER_GOAL: usize = 1;
/// Every other one links to a Project, and every third one is done, so the
/// open-Action counts have rows to group and rows to leave out.
const ACTIONS: usize = 1000;
const CALLS: usize = 200;
const WARMUP: usize = 20;
/// 20% over the 2.1 ms p95 that P2.2 measured with no Routines.
const P95_BUDGET: Duration = Duration::from_micros(2_520);

#[tokio::test]
#[ignore = "perf probe; run with --release --ignored --nocapture"]
async fn dashboard_p95_with_20_goals_100_projects_and_20_routines_is_within_budget() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let url = format!("http://{}", server.addr);
    let mut alignment = AlignmentServiceClient::connect(url.clone()).await.unwrap();
    let mut system = SystemServiceClient::connect(url.clone()).await.unwrap();
    let mut focus = FocusServiceClient::connect(url).await.unwrap();

    let full_id = Uuid::now_v7().to_string();
    let empty_id = Uuid::now_v7().to_string();
    for (id, title) in [
        (&full_id, "Seeded aspiration"),
        (&empty_id, "Empty aspiration"),
    ] {
        alignment
            .create_aspiration(CreateAspirationRequest {
                id: id.clone(),
                title: title.into(),
                why: "Seeded".into(),
            })
            .await
            .expect("seed CreateAspiration");
    }
    let mut project_ids = Vec::with_capacity(GOALS * PROJECTS_PER_GOAL);
    for g in 0..GOALS {
        let goal_id = Uuid::now_v7().to_string();
        alignment
            .create_goal(CreateGoalRequest {
                id: goal_id.clone(),
                aspiration_id: full_id.clone(),
                title: format!("Seeded Goal {g}"),
                target: format!("2027-{:02}-{:02}", g % 12 + 1, g % 28 + 1),
                created_on: "2027-01-04".into(),
                starts_on: None,
            })
            .await
            .expect("seed CreateGoal");
        for p in 0..PROJECTS_PER_GOAL {
            let project_id = Uuid::now_v7().to_string();
            alignment
                .create_project(CreateProjectRequest {
                    id: project_id.clone(),
                    goal_id: goal_id.clone(),
                    title: format!("Seeded Project {g}.{p}"),
                    target: format!("2027-{:02}-{:02}", p % 12 + 1, (g + p) % 28 + 1),
                })
                .await
                .expect("seed CreateProject");
            alignment
                .set_project_status(SetProjectStatusRequest {
                    project_id: project_id.clone(),
                    status: ProjectStatus::Active.into(),
                })
                .await
                .expect("seed SetProjectStatus");
            project_ids.push(project_id);
        }
        for r in 0..ROUTINES_PER_GOAL {
            alignment
                .create_routine(CreateRoutineRequest {
                    id: Uuid::now_v7().to_string(),
                    goal_id: goal_id.clone(),
                    title: format!("Seeded Routine {g}.{r}"),
                    weekdays: vec![],
                    month_day: None,
                    created_on: "2027-01-04".into(),
                    starts_on: None,
                })
                .await
                .expect("seed CreateRoutine");
        }
    }
    for i in 0..ACTIONS {
        let id = Uuid::now_v7().to_string();
        focus
            .create_action(CreateActionRequest {
                id: id.clone(),
                title: format!("Seeded Action {i}"),
                do_date: "2027-01-11".into(),
                priority: Priority::P2.into(),
                project_id: i
                    .is_multiple_of(2)
                    .then(|| project_ids[i / 2 % project_ids.len()].clone()),
                ..CreateActionRequest::default()
            })
            .await
            .expect("seed CreateAction");
        if i.is_multiple_of(3) {
            focus
                .complete_action(CompleteActionRequest {
                    id,
                    on: "2027-01-11".into(),
                })
                .await
                .expect("seed CompleteAction");
        }
    }

    let get = |id: &str| GetAspirationDashboardRequest {
        aspiration_id: id.into(),
    };
    let mut ping = Vec::with_capacity(CALLS);
    let mut empty = Vec::with_capacity(CALLS);
    let mut full = Vec::with_capacity(CALLS);
    let mut full_bytes = 0;
    for round in 0..WARMUP + CALLS {
        let started = Instant::now();
        system.ping(PingRequest {}).await.expect("Ping");
        let ping_took = started.elapsed();

        let started = Instant::now();
        let none = alignment
            .get_aspiration_dashboard(get(&empty_id))
            .await
            .expect("GetAspirationDashboard");
        let empty_took = started.elapsed();
        assert!(none.get_ref().goals.is_empty());

        let started = Instant::now();
        let view = alignment
            .get_aspiration_dashboard(get(&full_id))
            .await
            .expect("GetAspirationDashboard");
        let full_took = started.elapsed();
        let goals = &view.get_ref().goals;
        assert_eq!(goals.len(), GOALS);
        assert!(goals.iter().all(|g| g.projects.len() == PROJECTS_PER_GOAL));
        assert!(goals.iter().all(|g| g.routines.len() == ROUTINES_PER_GOAL));
        assert!(
            goals
                .iter()
                .all(|g| g.project_health.len() == PROJECTS_PER_GOAL),
            "every Active Project has its health"
        );
        full_bytes = view.get_ref().encoded_len();

        if round >= WARMUP {
            ping.push(ping_took);
            empty.push(empty_took);
            full.push(full_took);
        }
    }

    println!(
        "GetAspirationDashboard over loopback, client-observed: {GOALS} Goals, {} \
         Projects and {} Routines returned ({full_bytes} bytes) beside {ACTIONS} Actions, \
         {CALLS} calls after {WARMUP} warmup",
        GOALS * PROJECTS_PER_GOAL,
        GOALS * ROUTINES_PER_GOAL
    );
    let full = Summary::of(full);
    println!("  Dashboard, 20 Goals + 100 Projects + 20 Routines: {full}");
    println!(
        "  Dashboard, 0 Goals:                                {}",
        Summary::of(empty)
    );
    println!(
        "  Ping (SELECT 1):                                   {}",
        Summary::of(ping)
    );
    assert!(
        full.p95 <= P95_BUDGET,
        "GetAspirationDashboard p95 {:?} is over the {P95_BUDGET:?} budget",
        full.p95
    );
}

struct Summary {
    p50: Duration,
    p95: Duration,
    max: Duration,
}

impl Summary {
    fn of(mut samples: Vec<Duration>) -> Self {
        samples.sort();
        let at = |pct: usize| samples[(samples.len() * pct).div_ceil(100) - 1];
        Summary {
            p50: at(50),
            p95: at(95),
            max: at(100),
        }
    }
}

impl std::fmt::Display for Summary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ms = |d: Duration| d.as_secs_f64() * 1e3;
        write!(
            f,
            "p50 {:.2} ms, p95 {:.2} ms, max {:.2} ms",
            ms(self.p50),
            ms(self.p95),
            ms(self.max)
        )
    }
}
