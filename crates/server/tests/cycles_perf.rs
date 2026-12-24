//! GetWeeklyReview and GetAnnualReview latency over a seeded year: 365
//! daily entries with stars and reflections, 3,000 Actions, 6 DuoCycles,
//! 10 aspirations with 20 Goals and 60 Projects, and 8 Trackers, 4 Number,
//! 2 Scale, and 2 Yes/No, each with a value every day. The annual probe adds
//! 100 Notables, 52 complete weekly reviews, and 5 Completed Goals. Run it
//! with `cargo test -p server --release --test cycles_perf -- --ignored --nocapture`.
//!
//! Latency is client-observed over loopback, so it upper-bounds the server's
//! own time. Each round also times Ping and the review of a period with no
//! rows, interleaved with a full one, so the printout splits the number
//! into the RPC floor, the query floor, and the cost of the period's rows.

mod common;

use std::time::{Duration, Instant};

use chrono::{Datelike, Days, NaiveDate};
use common::{ServerProcess, TestDatabase, define_tracker, record_value};
use prost::Message;
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::cycle_service_client::CycleServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::knowledge_service_client::KnowledgeServiceClient;
use proto::lifeos::v1::system_service_client::SystemServiceClient;
use proto::lifeos::v1::tracked_value::Value;
use proto::lifeos::v1::tracker_kind::Kind;
use proto::lifeos::v1::{
    CompleteActionRequest, CreateActionRequest, CreateAspirationRequest, CreateDuoCycleRequest,
    CreateGoalRequest, CreateProjectRequest, DuoPriority, GetAnnualReviewRequest,
    GetWeeklyReviewRequest, GoalStatus, MarkNotableRequest, NotableItem, NotableKind, NumberKind,
    PingRequest, Priority, ProjectStatus, SaveDailyEntryRequest, SaveWeeklyReviewRequest,
    ScaleKind, SetGoalStatusRequest, SetProjectStatusRequest, YesNoKind,
};
use tonic::transport::Channel;
use uuid::Uuid;

const DAYS: u64 = 365;
const ACTIONS: usize = 3000;
const DUO_CYCLES: u64 = 6;
const ASPIRATIONS: usize = 10;
const GOALS_PER_ASPIRATION: usize = 2;
const PROJECTS_PER_GOAL: usize = 3;
const NOTABLES: usize = 100;
const TRACKERS: usize = 8;
const CALLS: usize = 200;
const WARMUP: usize = 20;
const P95_BUDGET: Duration = Duration::from_millis(10);

/// The seeded year's first Monday.
fn first_day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, 1, 4).unwrap()
}

fn day(n: u64) -> String {
    (first_day() + Days::new(n)).to_string()
}

#[tokio::test]
#[ignore = "perf probe; run with --release --ignored --nocapture"]
async fn weekly_review_p95_over_a_seeded_year_is_within_budget() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let Seeded {
        mut cycles,
        mut system,
        projects,
        ..
    } = seed_year(&format!("http://{}", server.addr)).await;

    // Each round reviews the next of the 48 weeks inside a DuoCycle.
    let week = |round: usize| GetWeeklyReviewRequest {
        week: day(7 * (round % 48) as u64),
    };
    let outside = GetWeeklyReviewRequest {
        week: "2029-01-01".into(),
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
        let none = cycles
            .get_weekly_review(outside.clone())
            .await
            .expect("GetWeeklyReview");
        let empty_took = started.elapsed();
        let none = none.into_inner().rollup.unwrap();
        assert!(none.days.iter().all(|d| d.completed == 0));
        assert_eq!(none.duo_cycle_week, 0);

        let started = Instant::now();
        let response = cycles
            .get_weekly_review(week(round))
            .await
            .expect("GetWeeklyReview");
        let full_took = started.elapsed();
        let response = response.into_inner();
        let rollup = response.rollup.as_ref().unwrap();
        assert_eq!(rollup.days.len(), 7);
        assert!(rollup.days.iter().all(|d| d.success.len() == 3));
        assert!(rollup.days.iter().all(|d| !d.reflection.is_empty()));
        assert!(rollup.days.iter().map(|d| d.completed).sum::<u32>() > 0);
        assert!(rollup.duo_cycle_week >= 1);
        assert_eq!(rollup.aspirations_without_goal, 5);
        assert!(rollup.days.iter().all(|d| d.values.len() == TRACKERS));
        assert_eq!(rollup.trackers.len(), TRACKERS);
        assert!(rollup.trackers.iter().all(|t| t.days_recorded == 7));
        full_bytes = response.encoded_len();

        if round >= WARMUP {
            ping.push(ping_took);
            empty.push(empty_took);
            full.push(full_took);
        }
    }

    println!(
        "GetWeeklyReview over loopback, client-observed: {DAYS} daily entries, {ACTIONS} \
         Actions, {DUO_CYCLES} DuoCycles, {} Projects, {TRACKERS} Trackers with a value \
         every day; a full week is {full_bytes} bytes; \
         {CALLS} calls after {WARMUP} warmup",
        projects.len()
    );
    let full = Summary::of(full);
    println!("  Weekly review, a seeded week:     {full}");
    println!("  Weekly review, a week of no rows: {}", Summary::of(empty));
    println!("  Ping (SELECT 1):                  {}", Summary::of(ping));
    assert!(
        full.p95 <= P95_BUDGET,
        "GetWeeklyReview p95 {:?} is over the {P95_BUDGET:?} budget",
        full.p95
    );
}

#[tokio::test]
#[ignore = "perf probe; run with --release --ignored --nocapture"]
async fn annual_review_p95_over_a_seeded_year_is_within_budget() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let Seeded {
        mut alignment,
        mut cycles,
        mut knowledge,
        mut system,
        actions,
        resting_goals,
        ..
    } = seed_year(&format!("http://{}", server.addr)).await;

    for goal in &resting_goals {
        for status in [GoalStatus::Active, GoalStatus::Completed] {
            alignment
                .set_goal_status(SetGoalStatusRequest {
                    goal_id: goal.clone(),
                    status: status.into(),
                })
                .await
                .expect("seed SetGoalStatus");
        }
    }
    for w in 0..52 {
        cycles
            .save_weekly_review(SaveWeeklyReviewRequest {
                week: day(7 * w),
                done_steps: vec![],
                notes: format!("Seeded notes for week {w}."),
                completed: true,
                expected_version: 0,
            })
            .await
            .expect("seed SaveWeeklyReview");
    }
    for (i, action) in actions.iter().step_by(ACTIONS / NOTABLES).enumerate() {
        knowledge
            .mark_notable(MarkNotableRequest {
                id: Uuid::now_v7().to_string(),
                item: Some(NotableItem {
                    kind: NotableKind::Action.into(),
                    id: action.clone(),
                }),
                today: day(3 * i as u64),
                note: format!("Seeded note {i}"),
            })
            .await
            .expect("seed MarkNotable");
    }
    // The seed's completions that land in 2027; the rest land in 2028.
    let completed_in_2027 = (0..ACTIONS)
        .filter(|i| !i.is_multiple_of(3))
        .filter(|i| {
            let on = first_day()
                + Days::new((i % DAYS as usize + usize::from(i.is_multiple_of(2))) as u64);
            on.year() == 2027
        })
        .count() as u32;
    let days_in_2027 = (0..DAYS).filter(|n| day(*n).starts_with("2027")).count() as u32;

    let mut ping = Vec::with_capacity(CALLS);
    let mut empty = Vec::with_capacity(CALLS);
    let mut full = Vec::with_capacity(CALLS);
    let mut full_bytes = 0;
    for round in 0..WARMUP + CALLS {
        let started = Instant::now();
        system.ping(PingRequest {}).await.expect("Ping");
        let ping_took = started.elapsed();

        let started = Instant::now();
        let none = cycles
            .get_annual_review(GetAnnualReviewRequest { year: 2030 })
            .await
            .expect("GetAnnualReview");
        let empty_took = started.elapsed();
        let none = none.into_inner().rollup.unwrap();
        assert_eq!(none.actions_completed, 0);
        assert!(none.duo_cycles.is_empty());

        let started = Instant::now();
        let response = cycles
            .get_annual_review(GetAnnualReviewRequest { year: 2027 })
            .await
            .expect("GetAnnualReview");
        let full_took = started.elapsed();
        let response = response.into_inner();
        let rollup = response.rollup.as_ref().unwrap();
        assert_eq!(rollup.actions_completed, completed_in_2027);
        assert_eq!(rollup.goals_completed.len(), resting_goals.len());
        assert_eq!(rollup.duo_cycles.len(), DUO_CYCLES as usize);
        assert_eq!((rollup.weekly_reviews_completed, rollup.weeks), (52, 52));
        assert_eq!(rollup.notables_by_kind[0].count, NOTABLES as u32);
        assert_eq!(rollup.trackers.len(), TRACKERS);
        for tracker in &rollup.trackers {
            assert_eq!(
                tracker.summary.as_ref().unwrap().days_recorded,
                days_in_2027
            );
            assert!(tracker.months.iter().all(|m| m.average.is_some()));
        }
        full_bytes = response.encoded_len();

        if round >= WARMUP {
            ping.push(ping_took);
            empty.push(empty_took);
            full.push(full_took);
        }
    }

    println!(
        "GetAnnualReview over loopback, client-observed: {completed_in_2027} Actions completed \
         in the year of {ACTIONS}, {NOTABLES} Notables, 52 weekly reviews, {DUO_CYCLES} \
         DuoCycles, {TRACKERS} Trackers with {days_in_2027} values each; a full year is {full_bytes} bytes; {CALLS} calls after {WARMUP} warmup"
    );
    let full = Summary::of(full);
    println!("  Annual review, the seeded year:   {full}");
    println!("  Annual review, a year of no rows: {}", Summary::of(empty));
    println!("  Ping (SELECT 1):                  {}", Summary::of(ping));
    assert!(
        full.p95 <= P95_BUDGET,
        "GetAnnualReview p95 {:?} is over the {P95_BUDGET:?} budget",
        full.p95
    );
}

/// The clients that seeded the year, and the ids the annual probe builds on.
struct Seeded {
    alignment: AlignmentServiceClient<Channel>,
    cycles: CycleServiceClient<Channel>,
    knowledge: KnowledgeServiceClient<Channel>,
    system: SystemServiceClient<Channel>,
    projects: Vec<String>,
    actions: Vec<String>,
    /// The first Goal of every other aspiration, left NotStarted.
    resting_goals: Vec<String>,
}

/// Seeds the year that both probes read, as P4.4 does.
async fn seed_year(url: &str) -> Seeded {
    let mut alignment = AlignmentServiceClient::connect(url.to_owned())
        .await
        .unwrap();
    let mut focus = FocusServiceClient::connect(url.to_owned()).await.unwrap();
    let mut cycles = CycleServiceClient::connect(url.to_owned()).await.unwrap();
    let knowledge = KnowledgeServiceClient::connect(url.to_owned())
        .await
        .unwrap();
    let system = SystemServiceClient::connect(url.to_owned()).await.unwrap();

    // Every other aspiration has an Active Goal, and every other Project is
    // Active, so both checklist counts have rows to count and rows to skip.
    let mut projects = Vec::new();
    let mut resting_goals = Vec::new();
    for a in 0..ASPIRATIONS {
        let aspiration = Uuid::now_v7().to_string();
        alignment
            .create_aspiration(CreateAspirationRequest {
                id: aspiration.clone(),
                title: format!("Seeded aspiration {a}"),
                why: String::new(),
            })
            .await
            .expect("seed CreateAspiration");
        for g in 0..GOALS_PER_ASPIRATION {
            let goal = Uuid::now_v7().to_string();
            alignment
                .create_goal(CreateGoalRequest {
                    id: goal.clone(),
                    aspiration_id: aspiration.clone(),
                    title: format!("Seeded Goal {a}.{g}"),
                    target: "2027-12-31".into(),
                    created_on: "2027-01-04".into(),
                    starts_on: None,
                })
                .await
                .expect("seed CreateGoal");
            if a % 2 == 0 && g == 0 {
                alignment
                    .set_goal_status(SetGoalStatusRequest {
                        goal_id: goal.clone(),
                        status: GoalStatus::Active.into(),
                    })
                    .await
                    .expect("seed SetGoalStatus");
            } else if g == 0 {
                resting_goals.push(goal.clone());
            }
            for p in 0..PROJECTS_PER_GOAL {
                let project = Uuid::now_v7().to_string();
                alignment
                    .create_project(CreateProjectRequest {
                        id: project.clone(),
                        goal_id: goal.clone(),
                        title: format!("Seeded Project {a}.{g}.{p}"),
                        target: "2027-12-31".into(),
                    })
                    .await
                    .expect("seed CreateProject");
                if p % 2 == 0 {
                    alignment
                        .set_project_status(SetProjectStatusRequest {
                            project_id: project.clone(),
                            status: ProjectStatus::Active.into(),
                        })
                        .await
                        .expect("seed SetProjectStatus");
                }
                projects.push(project);
            }
        }
    }

    // Actions spread evenly over the year. Two in three are done, half of
    // those the day after their Do Date, and every fourth links to a Project.
    let mut by_day: Vec<Vec<String>> = vec![Vec::new(); DAYS as usize];
    let mut actions = Vec::with_capacity(ACTIONS);
    for i in 0..ACTIONS {
        let n = i as u64 % DAYS;
        let id = Uuid::now_v7().to_string();
        focus
            .create_action(CreateActionRequest {
                id: id.clone(),
                title: format!("Seeded Action {i}"),
                do_date: day(n),
                priority: Priority::P2.into(),
                project_id: i
                    .is_multiple_of(4)
                    .then(|| projects[i / 4 % projects.len()].clone()),
                ..CreateActionRequest::default()
            })
            .await
            .expect("seed CreateAction");
        if !i.is_multiple_of(3) {
            focus
                .complete_action(CompleteActionRequest {
                    id: id.clone(),
                    on: day(n + u64::from(i.is_multiple_of(2))),
                })
                .await
                .expect("seed CompleteAction");
        }
        by_day[n as usize].push(id.clone());
        actions.push(id);
    }
    for (n, ids) in by_day.iter().enumerate() {
        cycles
            .save_daily_entry(SaveDailyEntryRequest {
                date: day(n as u64),
                success_ids: ids.iter().take(3).cloned().collect(),
                reflection: format!("Seeded reflection for day {n}, a sentence or two long."),
                expected_version: 0,
            })
            .await
            .expect("seed SaveDailyEntry");
    }
    for c in 0..DUO_CYCLES {
        cycles
            .create_duo_cycle(CreateDuoCycleRequest {
                id: Uuid::now_v7().to_string(),
                start: day(c * 56),
                priorities: (0..3)
                    .map(|p| DuoPriority {
                        title: format!("Seeded priority {c}.{p}"),
                        goal_id: None,
                        achieved: false,
                    })
                    .collect(),
            })
            .await
            .expect("seed CreateDuoCycle");
    }

    // 8 Trackers, the most that can be active, each with a value every day.
    let kinds = [
        Kind::Number(NumberKind {
            unit: "h".into(),
            decimals: 1,
        }),
        Kind::Number(NumberKind {
            unit: "km".into(),
            decimals: 2,
        }),
        Kind::Number(NumberKind {
            unit: "kg".into(),
            decimals: 1,
        }),
        Kind::Number(NumberKind {
            unit: String::new(),
            decimals: 0,
        }),
        Kind::Scale(ScaleKind {}),
        Kind::Scale(ScaleKind {}),
        Kind::YesNo(YesNoKind {}),
        Kind::YesNo(YesNoKind {}),
    ];
    for (t, kind) in kinds.into_iter().enumerate() {
        let tracker = define_tracker(&mut cycles, &format!("Seeded tracker {t}"), kind).await;
        for n in 0..DAYS {
            let value = match tracker.kind.as_ref().and_then(|k| k.kind.as_ref()) {
                Some(Kind::Number(_)) => Value::Number(format!("{}", 5 + n % 7)),
                Some(Kind::Scale(_)) => Value::Scale(1 + (n % 5) as u32),
                _ => Value::YesNo(n % 3 != 0),
            };
            record_value(&mut cycles, &tracker, &day(n), value).await;
        }
    }

    Seeded {
        alignment,
        cycles,
        knowledge,
        system,
        projects,
        actions,
        resting_goals,
    }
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
