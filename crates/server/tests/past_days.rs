//! What a past day keeps when an Action leaves it, through the real `server`
//! binary and the gRPC client. The migration test alone writes SQL, because
//! it needs rows from before the migration.

mod common;

use std::net::SocketAddr;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::cycle_service_client::CycleServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::{
    Action, CompleteActionRequest, CreateActionRequest, DailyEntry, GetActionRequest,
    GetDailyEntryRequest, GetWeeklyReviewRequest, ListActionsRequest, ListActionsResponse,
    Priority, RescheduleActionRequest, SaveDailyEntryRequest,
};
use sqlx::migrate::Migrate;
use sqlx::{Connection, PgConnection};
use tonic::Status;
use tonic::transport::Channel;
use uuid::Uuid;

const THURSDAY: &str = "2027-01-07";
const FRIDAY: &str = "2027-01-08";
const SATURDAY: &str = "2027-01-09";

type Focus = FocusServiceClient<Channel>;
type Cycles = CycleServiceClient<Channel>;

async fn connect(addr: SocketAddr) -> (Focus, Cycles) {
    let url = format!("http://{addr}");
    (
        FocusServiceClient::connect(url.clone()).await.unwrap(),
        CycleServiceClient::connect(url).await.unwrap(),
    )
}

async fn create(focus: &mut Focus, title: &str, do_date: &str) -> String {
    let id = Uuid::now_v7().to_string();
    let request = CreateActionRequest {
        id: id.clone(),
        title: title.into(),
        do_date: do_date.into(),
        priority: Priority::P1.into(),
        project_id: None,
        ..CreateActionRequest::default()
    };
    focus.create_action(request).await.unwrap();
    id
}

async fn try_move(focus: &mut Focus, id: &str, to: &str, today: &str) -> Result<Action, Status> {
    let request = RescheduleActionRequest {
        id: id.into(),
        to: to.into(),
        today: today.into(),
    };
    let reply = focus.reschedule_action(request).await?;
    Ok(reply.into_inner().action.unwrap())
}

async fn complete(focus: &mut Focus, id: &str, on: &str) -> Action {
    let request = CompleteActionRequest {
        id: id.into(),
        on: on.into(),
    };
    let reply = focus.complete_action(request).await.unwrap();
    reply.into_inner().action.unwrap()
}

async fn list(focus: &mut Focus, day: &str) -> ListActionsResponse {
    let request = ListActionsRequest {
        from: day.into(),
        to: day.into(),
    };
    focus.list_actions(request).await.unwrap().into_inner()
}

async fn entry(cycles: &mut Cycles, date: &str) -> DailyEntry {
    let date = date.into();
    let reply = cycles.get_daily_entry(GetDailyEntryRequest { date }).await;
    reply.unwrap().into_inner().daily_entry.unwrap()
}

async fn try_save(
    cycles: &mut Cycles,
    date: &str,
    success: &[&str],
    reflection: &str,
) -> Result<DailyEntry, Status> {
    let expected_version = entry(cycles, date).await.version;
    let request = SaveDailyEntryRequest {
        date: date.into(),
        success_ids: success.iter().map(|id| id.to_string()).collect(),
        reflection: reflection.into(),
        expected_version,
    };
    let reply = cycles.save_daily_entry(request).await?;
    Ok(reply.into_inner().daily_entry.unwrap())
}

/// The day's success Actions in the week's roll-up, and whether each was done.
async fn score(cycles: &mut Cycles, weekday: usize) -> Vec<(String, bool)> {
    let week = "2027-01-04".into();
    let reply = cycles
        .get_weekly_review(GetWeeklyReviewRequest { week })
        .await;
    let days = reply.unwrap().into_inner().rollup.unwrap().days;
    let success = days[weekday].success.iter();
    success.map(|s| (s.title.clone(), s.done)).collect()
}

fn scored(rows: &[(&str, bool)]) -> Vec<(String, bool)> {
    rows.iter()
        .map(|(t, done)| (t.to_string(), *done))
        .collect()
}

/// Issue 86, as the daily user ran into it.
#[tokio::test]
async fn a_success_action_moved_and_done_the_next_day_stays_missed_on_the_day_it_left() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut focus, mut cycles) = connect(server.addr).await;
    let run = create(&mut focus, "Run 5K", THURSDAY).await;
    let draft = create(&mut focus, "Write the draft", THURSDAY).await;
    try_save(&mut cycles, THURSDAY, &[&run, &draft], "Tired")
        .await
        .unwrap();
    complete(&mut focus, &run, THURSDAY).await;
    let thursday = scored(&[("Run 5K", true), ("Write the draft", false)]);
    assert_eq!(score(&mut cycles, 3).await, thursday);

    let moved = try_move(&mut focus, &draft, FRIDAY, FRIDAY).await.unwrap();
    assert_eq!(moved.passed_days, [THURSDAY]);
    assert_eq!(moved.do_date, FRIDAY);
    assert_eq!(score(&mut cycles, 3).await, thursday);

    try_save(&mut cycles, FRIDAY, &[&draft], "").await.unwrap();
    complete(&mut focus, &draft, FRIDAY).await;
    assert_eq!(score(&mut cycles, 3).await, thursday);
    let friday = scored(&[("Write the draft", true)]);
    assert_eq!(score(&mut cycles, 4).await, friday);

    // A week later, Thursday alone still lists it, though it was due and done after.
    let listed = list(&mut focus, THURSDAY).await.actions;
    let kept = listed.iter().find(|a| a.id == draft).unwrap();
    assert_eq!(kept.completed_on.as_deref(), Some(FRIDAY));
    assert_eq!(kept.passed_days, [THURSDAY]);

    // The reflection of that day can still be corrected.
    let saved = try_save(&mut cycles, THURSDAY, &[&run, &draft], "Slept badly").await;
    assert_eq!(saved.unwrap().success_ids, [run, draft]);
    assert_eq!(score(&mut cycles, 3).await, thursday);
}

#[tokio::test]
async fn moving_back_gives_the_day_its_action_and_star_as_they_were() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut focus, mut cycles) = connect(server.addr).await;
    let draft = create(&mut focus, "Write the draft", THURSDAY).await;
    let before = try_save(&mut cycles, THURSDAY, &[&draft], "Tired").await;
    let before = before.unwrap();

    try_move(&mut focus, &draft, SATURDAY, FRIDAY)
        .await
        .unwrap();
    assert_eq!(entry(&mut cycles, THURSDAY).await, before);
    let back = try_move(&mut focus, &draft, THURSDAY, FRIDAY).await;

    assert!(back.unwrap().passed_days.is_empty());
    assert_eq!(entry(&mut cycles, THURSDAY).await, before);
    // The star is on the live day again, so a move that day takes it.
    let change_of_plan = try_move(&mut focus, &draft, FRIDAY, THURSDAY).await;
    assert!(change_of_plan.unwrap().passed_days.is_empty());
    assert!(entry(&mut cycles, THURSDAY).await.success_ids.is_empty());
}

#[tokio::test]
async fn an_action_completed_late_counts_that_day_until_it_gets_the_day_it_was_done() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut focus, mut cycles) = connect(server.addr).await;
    let dentist = create(&mut focus, "Dentist", THURSDAY).await;
    try_save(&mut cycles, THURSDAY, &[&dentist], "")
        .await
        .unwrap();

    let late = complete(&mut focus, &dentist, SATURDAY).await;
    assert_eq!(late.completed_on.as_deref(), Some(SATURDAY));
    assert_eq!(score(&mut cycles, 3).await, scored(&[("Dentist", false)]));
    let listed = list(&mut focus, THURSDAY).await.actions;
    assert_eq!(listed, [late], "Thursday still lists what was due on it");

    let corrected = complete(&mut focus, &dentist, THURSDAY).await;
    assert_eq!(corrected.completed_on.as_deref(), Some(THURSDAY));
    assert_eq!(score(&mut cycles, 3).await, scored(&[("Dentist", true)]));
}

#[tokio::test]
async fn the_success_actions_are_those_starred_on_their_do_date() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut focus, mut cycles) = connect(server.addr).await;
    let left = create(&mut focus, "Left over", THURSDAY).await;
    let moved = create(&mut focus, "Moved", THURSDAY).await;
    let done = create(&mut focus, "Done", THURSDAY).await;
    create(&mut focus, "No star", THURSDAY).await;
    try_save(&mut cycles, THURSDAY, &[&left, &moved, &done], "")
        .await
        .unwrap();

    try_move(&mut focus, &moved, FRIDAY, FRIDAY).await.unwrap();
    complete(&mut focus, &done, THURSDAY).await;

    // Friday lists the open one, and Thursday the done one too.
    assert_eq!(
        list(&mut focus, FRIDAY).await.success_ids,
        std::slice::from_ref(&left)
    );
    let mut success = list(&mut focus, THURSDAY).await.success_ids;
    success.sort();
    let mut expected = [left, done.clone()];
    expected.sort();
    assert_eq!(success, expected);
    for (id, is_success) in [(done, true), (moved, false)] {
        let request = GetActionRequest { id };
        let got = focus.get_action(request).await.unwrap().into_inner();
        assert_eq!(got.is_success, is_success);
    }
}

/// A reflection saved for the day before, while its success Action moves.
#[tokio::test]
async fn a_star_on_a_past_day_survives_a_save_that_races_a_move() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut focus, mut cycles) = connect(server.addr).await;
    let first = chrono::NaiveDate::from_ymd_opt(2027, 2, 1).unwrap();
    for round in 0..20 {
        let day = (first + chrono::Days::new(2 * round)).to_string();
        let next = (first + chrono::Days::new(2 * round + 1)).to_string();
        let plan = create(&mut focus, "Plan the week", &day).await;
        try_save(&mut cycles, &day, &[&plan], "").await.unwrap();
        // Half of the rounds move it back instead.
        let (from, to) = if round % 4 < 2 {
            (&day, &next)
        } else {
            try_move(&mut focus, &plan, &next, &next).await.unwrap();
            (&next, &day)
        };
        assert_ne!(from, to);
        let (_, mut racing) = connect(server.addr).await;

        let success = [plan.as_str()];
        let (saved, moved) = tokio::join!(try_save(&mut racing, &day, &success, "Calm"), async {
            tokio::time::sleep(std::time::Duration::from_millis(round % 2)).await;
            try_move(&mut focus, &plan, to, &next).await
        });

        saved.expect("the save lands");
        moved.expect("the move lands");
        let kept = entry(&mut cycles, &day).await;
        assert_eq!(kept.success_ids, success, "round {round}");
        assert_eq!(kept.reflection, "Calm", "round {round}");
    }
}

/// Rows from migration 19 keep their meaning: the same Actions on the same
/// days, in the same state, with the same stars.
#[tokio::test]
async fn the_passed_days_migration_keeps_what_was_stored_before_it() {
    static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!();
    let db = TestDatabase::create().await;
    let mut sql = PgConnection::connect(&db.url()).await.unwrap();
    let table = &MIGRATOR.table_name;
    sql.ensure_migrations_table(table).await.unwrap();
    for migration in MIGRATOR.iter().filter(|m| m.version < 20) {
        sql.apply(table, migration).await.unwrap();
    }
    let date = |day: &str| day.parse::<chrono::NaiveDate>().unwrap();
    let mut ids = vec![];
    for (title, due, done, dropped) in [
        ("Open", THURSDAY, None, None),
        ("Done late", THURSDAY, Some(FRIDAY), None),
        ("Dropped later", THURSDAY, None, Some(FRIDAY)),
        ("Dropped that day", THURSDAY, None, Some(THURSDAY)),
        ("Open on Friday", FRIDAY, None, None),
    ] {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO actions (id, title, do_date, priority, completed_on, dropped_on) \
             VALUES ($1, $2, $3, 'p1', $4, $5)",
        )
        .bind(id)
        .bind(title)
        .bind(date(due))
        .bind(done.map(date))
        .bind(dropped.map(date))
        .execute(&mut sql)
        .await
        .unwrap();
        ids.push(id);
    }
    sqlx::query("INSERT INTO daily_entries VALUES ($1, 'Calm', 4)")
        .bind(date(THURSDAY))
        .execute(&mut sql)
        .await
        .unwrap();
    for (position, id) in [(1_i16, ids[2]), (2, ids[0]), (3, ids[1])] {
        sqlx::query("INSERT INTO daily_entry_stars VALUES ($1, $2, $3)")
            .bind(date(THURSDAY))
            .bind(id)
            .bind(position)
            .execute(&mut sql)
            .await
            .unwrap();
    }
    sql.close().await.unwrap();

    let server = ServerProcess::start(&db.url());
    let (mut focus, mut cycles) = connect(server.addr).await;

    let listed = list(&mut focus, THURSDAY).await;
    let states: Vec<_> = listed
        .actions
        .iter()
        .map(|a| {
            let (done, dropped) = (a.completed_on.as_deref(), a.dropped_on.as_deref());
            (&*a.title, &*a.do_date, done, dropped, a.passed_days.len())
        })
        .collect();
    assert_eq!(
        states,
        [
            ("Open", THURSDAY, None, None, 0),
            ("Done late", THURSDAY, Some(FRIDAY), None, 0),
            ("Dropped later", THURSDAY, None, Some(FRIDAY), 0),
            ("Dropped that day", THURSDAY, None, Some(THURSDAY), 0),
            ("Open on Friday", FRIDAY, None, None, 0),
        ]
    );
    let stars = [ids[2], ids[0], ids[1]].map(|id| id.to_string());
    let stored = entry(&mut cycles, THURSDAY).await;
    assert_eq!(
        (&*stored.success_ids, &*stored.reflection, stored.version),
        (&stars[..], "Calm", 4)
    );
    let mut success = listed.success_ids;
    success.sort();
    let mut starred = stars.clone();
    starred.sort();
    assert_eq!(success, starred);

    // An old star is kept by a move after its day, like a new one.
    try_move(&mut focus, &stars[1], SATURDAY, SATURDAY)
        .await
        .unwrap();
    assert_eq!(entry(&mut cycles, THURSDAY).await, stored);
}
