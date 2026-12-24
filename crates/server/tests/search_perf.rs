//! Search latency over ten months and over ten years of a crowded life. Run
//! it with
//! `cargo test -p server --release --test search_perf -- --ignored --nocapture`.
//!
//! Latency is client-observed over loopback, so it upper-bounds the server's
//! own time. A query of one letter finds nearly everything, which is what
//! the app asks for after the first key, and one of a rare word finds little.
//! Both read every text, so what they share is the cost of reading.

mod common;

use std::time::{Duration, Instant};

use common::{ServerProcess, TestDatabase};
use prost::Message;
use proto::lifeos::v1::SearchRequest;
use proto::lifeos::v1::search_service_client::SearchServiceClient;
use sqlx::{AssertSqlSafe, Connection, Executor, PgConnection};

const ACTIONS_PER_DAY: usize = 10;
const CALLS: usize = 100;
const WARMUP: usize = 10;
/// Most people see no delay below 100 ms.
const P95_BUDGET: Duration = Duration::from_millis(100);

/// Rows go in with SQL, because a hundred thousand calls would take minutes.
async fn seed(db: &TestDatabase, days: usize) {
    let line = "She said the plan for the kitchen can wait until the boiler is fixed. ";
    let actions = days * ACTIONS_PER_DAY;
    let sql = format!(
        "INSERT INTO topics (id, title, title_key, description)
             SELECT gen_random_uuid(), 'Topic ' || n, 'topic ' || n, repeat('{line}', 2)
             FROM generate_series(1, 60) n;
         INSERT INTO neurobits (id, title, kind, url, body, version)
             SELECT gen_random_uuid(), 'Note ' || n, 'note', '', repeat('{line}', 25), 1
             FROM generate_series(1, {bits}) n;
         INSERT INTO people (id, name, note, version)
             SELECT gen_random_uuid(), 'Person ' || n, repeat('{line}', 4), 1
             FROM generate_series(1, 200) n;
         INSERT INTO interactions (id, person_id, on_date, note)
             SELECT gen_random_uuid(), p.id, date '2027-01-01' + n, repeat('{line}', 2)
             FROM generate_series(1, {days}) n
             JOIN (SELECT id, row_number() OVER () AS at FROM people) p ON p.at = 1 + n % 200;
         INSERT INTO actions (id, title, do_date, priority, completed_on, note)
             SELECT gen_random_uuid(), 'Fix the shelf in room ' || n,
                    date '2027-01-01' + n / {ACTIONS_PER_DAY}, 'p2',
                    CASE WHEN n % 20 > 0 THEN date '2027-01-01' + n / {ACTIONS_PER_DAY} END,
                    CASE WHEN n % 5 = 0 THEN repeat('{line}', 3) ELSE '' END
             FROM generate_series(1, {actions}) n;
         INSERT INTO daily_entries (date, reflection, version)
             SELECT date '2027-01-01' + n, repeat('{line}', 4), 1 FROM generate_series(1, {days}) n;
         INSERT INTO weekly_reviews (week, done_steps, notes, completed, version)
             SELECT date '2027-01-04' + 7 * n, '{{}}', repeat('{line}', 15), true, 1
             FROM generate_series(1, {weeks}) n;
         INSERT INTO annual_reviews (year, highlights, lessons, next_focus, completed, version)
             SELECT 2026 + n, repeat('{line}', 30), repeat('{line}', 30), repeat('{line}', 30), true, 1
             FROM generate_series(1, {years}) n;
         UPDATE topics SET description = 'Zürich' WHERE title = 'Topic 7';",
        bits = days / 4,
        weeks = days / 7,
        years = days / 300,
    );
    let mut writer = PgConnection::connect(&db.url()).await.unwrap();
    writer.execute(AssertSqlSafe(sql)).await.expect("seed");
}

#[tokio::test]
#[ignore = "perf probe; run with --release --ignored --nocapture"]
async fn a_search_of_ten_years_is_within_budget() {
    for (life, days) in [("ten months", 300), ("ten years", 3650)] {
        let db = TestDatabase::create().await;
        let server = ServerProcess::start(&db.url());
        seed(&db, days).await;
        let url = format!("http://{}", server.addr);
        let mut client = SearchServiceClient::connect(url).await.unwrap();

        for (query, least) in [("e", days * ACTIONS_PER_DAY), ("zurich", 1), ("no such", 0)] {
            let mut took = Vec::with_capacity(CALLS);
            let (mut total, mut bytes) = (0, 0);
            for round in 0..WARMUP + CALLS {
                let started = Instant::now();
                let request = SearchRequest {
                    query: query.into(),
                    ..Default::default()
                };
                let found = client.search(request).await.expect("Search").into_inner();
                if round >= WARMUP {
                    took.push(started.elapsed());
                }
                (total, bytes) = (found.total as usize, found.encoded_len());
                assert!(total >= least, "{query:?} found {total}");
            }
            took.sort();
            let at = |pct: usize| took[(took.len() * pct).div_ceil(100) - 1];
            println!(
                "{life}, {query:?}: found {total}, {bytes} bytes, p50 {:.1?}, p95 {:.1?}, max {:.1?}",
                at(50),
                at(95),
                at(100)
            );
            assert!(at(95) <= P95_BUDGET, "{:?} is over budget", at(95));
        }
    }
}
