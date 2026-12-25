//! ListNotables latency over 500 Notables across 3 years, 100 of each kind.
//! Run it with
//! `cargo test -p server --release --test notables_perf -- --ignored --nocapture`.
//!
//! Latency is client-observed over loopback, so it upper-bounds the server's
//! own time. Each round also times Ping and a year with no Notables,
//! interleaved with the busy year and the whole list, so the printout splits
//! the number into the RPC floor, the query floor, and the cost of the rows.
//! The plan of the year query prints too, to show which index it reads.

mod common;

use std::time::{Duration, Instant};

use chrono::{Days, NaiveDate};
use common::{ServerProcess, TestDatabase};
use prost::Message;
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::knowledge_service_client::KnowledgeServiceClient;
use proto::lifeos::v1::system_service_client::SystemServiceClient;
use proto::lifeos::v1::{
    CreateActionRequest, CreateAspirationRequest, CreateGoalRequest, CreateNeuroBitRequest,
    CreatePersonRequest, CreateProjectRequest, ListNotablesRequest, MarkNotableRequest,
    NeuroBitKind, NotableItem, NotableKind, PingRequest, Priority,
};
use sqlx::{Connection, PgConnection};
use uuid::Uuid;

const PER_KIND: usize = 100;
const YEARS: [i32; 3] = [2025, 2026, 2027];
const BUSY_YEAR: i32 = 2026;
const QUIET_YEAR: i32 = 2030;
const CALLS: usize = 200;
const WARMUP: usize = 20;
const P95_BUDGET: Duration = Duration::from_millis(5);

fn new_id() -> String {
    Uuid::now_v7().to_string()
}

#[tokio::test]
#[ignore = "perf probe; run with --release --ignored --nocapture"]
async fn list_notables_p95_over_500_notables_is_within_budget() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let url = format!("http://{}", server.addr);
    let mut alignment = AlignmentServiceClient::connect(url.clone()).await.unwrap();
    let mut focus = FocusServiceClient::connect(url.clone()).await.unwrap();
    let mut knowledge = KnowledgeServiceClient::connect(url.clone()).await.unwrap();
    let mut system = SystemServiceClient::connect(url).await.unwrap();

    let aspiration = new_id();
    alignment
        .create_aspiration(CreateAspirationRequest {
            id: aspiration.clone(),
            title: "Seeded aspiration".into(),
            why: String::new(),
        })
        .await
        .expect("seed CreateAspiration");
    let mut items = Vec::with_capacity(PER_KIND * 5);
    for n in 0..PER_KIND {
        let goal = new_id();
        alignment
            .create_goal(CreateGoalRequest {
                id: goal.clone(),
                aspiration_id: aspiration.clone(),
                title: format!("Seeded Goal {n}"),
                target: "2027-12-31".into(),
                created_on: "2027-01-04".into(),
                starts_on: None,
            })
            .await
            .expect("seed CreateGoal");
        let project = new_id();
        alignment
            .create_project(CreateProjectRequest {
                id: project.clone(),
                goal_id: goal.clone(),
                title: format!("Seeded Project {n}"),
                target: "2027-06-30".into(),
            })
            .await
            .expect("seed CreateProject");
        let action = new_id();
        focus
            .create_action(CreateActionRequest {
                id: action.clone(),
                title: format!("Seeded Action {n}"),
                do_date: "2026-06-01".into(),
                priority: Priority::P2.into(),
                project_id: Some(project.clone()),
                ..CreateActionRequest::default()
            })
            .await
            .expect("seed CreateAction");
        let neurobit = new_id();
        knowledge
            .create_neuro_bit(CreateNeuroBitRequest {
                id: neurobit.clone(),
                title: format!("Seeded NeuroBit {n}"),
                kind: NeuroBitKind::Note.into(),
                url: String::new(),
                body: "A few lines of notes on what this taught and why it matters.".into(),
                topic_ids: vec![],
                stage: None,
                rating: None,
            })
            .await
            .expect("seed CreateNeuroBit");
        let person = new_id();
        knowledge
            .create_person(CreatePersonRequest {
                id: person.clone(),
                name: format!("Seeded Person {n}"),
                note: String::new(),
                topic_ids: vec![],
            })
            .await
            .expect("seed CreatePerson");
        items.extend([
            (NotableKind::Action, action),
            (NotableKind::Goal, goal),
            (NotableKind::Project, project),
            (NotableKind::NeuroBit, neurobit),
            (NotableKind::Person, person),
        ]);
    }

    // Item `i` goes to year `i % 3` on a day that walks the year, so each
    // year holds every kind and the days interleave.
    let mut per_year = [0; YEARS.len()];
    for (i, (kind, id)) in items.into_iter().enumerate() {
        let year = i % YEARS.len();
        per_year[year] += 1;
        let first = NaiveDate::from_ymd_opt(YEARS[year], 1, 1).unwrap();
        let on = first + Days::new((i as u64 * 7) % 365);
        knowledge
            .mark_notable(MarkNotableRequest {
                id: new_id(),
                item: Some(NotableItem {
                    kind: kind.into(),
                    id,
                }),
                today: on.to_string(),
                note: format!("Seeded note {i}, one line on why it mattered."),
            })
            .await
            .expect("seed MarkNotable");
    }
    let busy_count = per_year[YEARS.iter().position(|y| *y == BUSY_YEAR).unwrap()];

    let mut sql = PgConnection::connect(&db.url()).await.unwrap();
    sqlx::query("ANALYZE").execute(&mut sql).await.unwrap();
    // The year query of `db/notables.rs`, so its plan and its time inside
    // Postgres print beside the client-observed time.
    let plan: Vec<(String,)> = sqlx::query_as(
        "EXPLAIN ANALYZE SELECT n.id, n.action_id, n.goal_id, n.project_id, n.neurobit_id, \
         n.person_id, n.marked_on, n.note, COALESCE(a.title, g.title, p.title, b.title, pe.name) \
         FROM notables n \
         LEFT JOIN actions a ON a.id = n.action_id \
         LEFT JOIN goals g ON g.id = n.goal_id \
         LEFT JOIN projects p ON p.id = n.project_id \
         LEFT JOIN neurobits b ON b.id = n.neurobit_id \
         LEFT JOIN people pe ON pe.id = n.person_id \
         WHERE n.marked_on BETWEEN '2026-01-01' AND '2026-12-31' \
         ORDER BY n.marked_on DESC, n.id DESC",
    )
    .fetch_all(&mut sql)
    .await
    .unwrap();
    sql.close().await.unwrap();

    let list = |year: Option<i32>| ListNotablesRequest { year };
    let mut ping = Vec::with_capacity(CALLS);
    let mut quiet = Vec::with_capacity(CALLS);
    let mut busy = Vec::with_capacity(CALLS);
    let mut all = Vec::with_capacity(CALLS);
    let (mut busy_bytes, mut all_bytes) = (0, 0);
    for round in 0..WARMUP + CALLS {
        let started = Instant::now();
        system.ping(PingRequest {}).await.expect("Ping");
        let ping_took = started.elapsed();

        let started = Instant::now();
        let none = knowledge
            .list_notables(list(Some(QUIET_YEAR)))
            .await
            .expect("ListNotables");
        let quiet_took = started.elapsed();
        assert!(none.into_inner().notables.is_empty());

        let started = Instant::now();
        let year = knowledge
            .list_notables(list(Some(BUSY_YEAR)))
            .await
            .expect("ListNotables");
        let busy_took = started.elapsed();
        let year = year.into_inner();
        assert_eq!(year.notables.len(), busy_count);
        assert!(
            year.notables
                .iter()
                .all(|n| n.marked_on.starts_with("2026-"))
        );
        for kind in [
            NotableKind::Action,
            NotableKind::Goal,
            NotableKind::Project,
            NotableKind::NeuroBit,
            NotableKind::Person,
        ] {
            assert!(
                year.notables
                    .iter()
                    .any(|n| n.item.as_ref().unwrap().kind() == kind)
            );
        }
        assert!(
            year.notables
                .iter()
                .all(|n| n.item_title.starts_with("Seeded "))
        );
        assert!(
            year.notables
                .windows(2)
                .all(|w| (&w[0].marked_on, &w[0].id) > (&w[1].marked_on, &w[1].id))
        );
        busy_bytes = year.encoded_len();

        let started = Instant::now();
        let every = knowledge
            .list_notables(list(None))
            .await
            .expect("ListNotables");
        let all_took = started.elapsed();
        let every = every.into_inner();
        assert_eq!(every.notables.len(), PER_KIND * 5);
        all_bytes = every.encoded_len();

        if round >= WARMUP {
            ping.push(ping_took);
            quiet.push(quiet_took);
            busy.push(busy_took);
            all.push(all_took);
        }
    }

    println!(
        "Notables over loopback, client-observed: {} Notables, {PER_KIND} of each kind, across \
         {YEARS:?}; {BUSY_YEAR} lists {busy_count} in {busy_bytes} bytes and all list in \
         {all_bytes} bytes; {CALLS} calls after {WARMUP} warmup",
        PER_KIND * 5
    );
    let busy = Summary::of(busy);
    let all = Summary::of(all);
    println!("  ListNotables({BUSY_YEAR}):        {busy}");
    println!("  ListNotables(all):         {all}");
    println!(
        "  ListNotables({QUIET_YEAR}), empty: {}",
        Summary::of(quiet)
    );
    println!("  Ping (SELECT 1):           {}", Summary::of(ping));
    println!("  plan of the year query:");
    for (line,) in plan {
        println!("    {line}");
    }
    assert!(
        busy.p95 <= P95_BUDGET,
        "ListNotables({BUSY_YEAR}) p95 {:?} is over the {P95_BUDGET:?} budget",
        busy.p95
    );
    assert!(
        all.p95 <= P95_BUDGET,
        "ListNotables(all) p95 {:?} is over the {P95_BUDGET:?} budget",
        all.p95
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
