//! ListFocus latency with 1,000 Actions, unlinked and with half linked to
//! Projects. Run it with `cargo test -p server --release --test focus_perf --
//! --ignored --nocapture --test-threads=1`, so the two probes do not overlap.
//!
//! Latency is client-observed over loopback, so it upper-bounds the server's
//! own time. Each round also times Ping and a ListFocus whose `today` matches
//! no Action, interleaved with the full ListFocus, so the printout splits the
//! number into the RPC floor, the query floor, and the per-row cost.

mod common;

use std::time::{Duration, Instant};

use common::{ServerProcess, TestDatabase, create_projects};
use prost::Message;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::system_service_client::SystemServiceClient;
use proto::lifeos::v1::{CreateActionRequest, ListFocusRequest, PingRequest, Priority};
use uuid::Uuid;

const ACTIONS: i64 = 1_000;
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
const CALLS: usize = 200;
const WARMUP: usize = 20;
const P95_BUDGET: Duration = Duration::from_millis(50);
/// 20% over the top of the 1.2 to 3.2 ms band that phases 1 and 2 measured.
const LINKED_P95_BUDGET: Duration = Duration::from_micros(3_840);
const PROJECTS: usize = 10;
const TODAY: &str = "2027-01-11";
/// Before every seeded Do Date, so ListFocus returns nothing.
const EMPTY_DAY: &str = "2000-01-01";

#[tokio::test]
#[ignore = "perf probe; run with --release --ignored --nocapture"]
async fn list_focus_p95_with_1000_actions_is_within_budget() {
    let full = probe(false).await;
    assert!(
        full.p95 <= P95_BUDGET,
        "ListFocus p95 {:?} is over the {P95_BUDGET:?} budget",
        full.p95
    );
}

#[tokio::test]
#[ignore = "perf probe; run with --release --ignored --nocapture"]
async fn list_focus_p95_with_half_of_1000_actions_linked_is_within_budget() {
    let full = probe(true).await;
    assert!(
        full.p95 <= LINKED_P95_BUDGET,
        "ListFocus p95 {:?} is over the {LINKED_P95_BUDGET:?} budget",
        full.p95
    );
}

/// Seeds 1,000 Actions, every other one linked to one of 10 Projects when
/// `linked`, then times ListFocus. Returns the full ListFocus summary.
async fn probe(linked: bool) -> Summary {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let url = format!("http://{}", server.addr);
    let mut focus = FocusServiceClient::connect(url.clone()).await.unwrap();
    let mut system = SystemServiceClient::connect(url).await.unwrap();
    let titles: Vec<String> = (0..PROJECTS)
        .map(|i| format!("Seeded Project {i}"))
        .collect();
    let titles: Vec<&str> = titles.iter().map(String::as_str).collect();
    let projects = create_projects(server.addr, &titles).await;

    let today = chrono::NaiveDate::parse_from_str(TODAY, "%Y-%m-%d").unwrap();
    let mut expected_open = 0;
    let mut expected_linked = 0;
    for i in 0..ACTIONS {
        let offset = i % 61 - 30;
        let project_id = (linked && i % 2 == 0).then(|| projects[i as usize % PROJECTS].clone());
        if offset <= 0 {
            expected_open += 1;
            expected_linked += usize::from(project_id.is_some());
        }
        focus
            .create_action(CreateActionRequest {
                id: Uuid::now_v7().to_string(),
                title: format!("Seeded Action {i}"),
                do_date: (today + chrono::TimeDelta::days(offset))
                    .format("%Y-%m-%d")
                    .to_string(),
                priority: PRIORITIES[i as usize % PRIORITIES.len()].into(),
                project_id,
                ..CreateActionRequest::default()
            })
            .await
            .expect("seed CreateAction");
    }

    let list = |today: &'static str| ListFocusRequest {
        today: today.into(),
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
        let none = focus.list_focus(list(EMPTY_DAY)).await.expect("ListFocus");
        let empty_took = started.elapsed();
        assert!(none.get_ref().open.is_empty());

        let started = Instant::now();
        let view = focus.list_focus(list(TODAY)).await.expect("ListFocus");
        let full_took = started.elapsed();
        assert_eq!(view.get_ref().open.len(), expected_open);
        let linked_rows = view
            .get_ref()
            .open
            .iter()
            .filter_map(|row| row.action.as_ref()?.project_id.as_ref())
            .filter(|id| view.get_ref().project_titles.contains_key(*id))
            .count();
        assert_eq!(linked_rows, expected_linked);
        full_bytes = view.get_ref().encoded_len();

        if round >= WARMUP {
            ping.push(ping_took);
            empty.push(empty_took);
            full.push(full_took);
        }
    }

    println!(
        "ListFocus over loopback, client-observed: {ACTIONS} Actions stored, \
         {expected_open} returned with {expected_linked} linked ({full_bytes} bytes), \
         {CALLS} calls after {WARMUP} warmup"
    );
    let full = Summary::of(full);
    println!("  ListFocus, {expected_open} rows: {full}");
    println!("  ListFocus, 0 rows:   {}", Summary::of(empty));
    println!("  Ping (SELECT 1):     {}", Summary::of(ping));
    full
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
