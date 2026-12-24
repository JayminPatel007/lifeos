//! Daily entries through the real `server` binary and the gRPC client only.

mod common;

use std::net::SocketAddr;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::cycle_service_client::CycleServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::{
    CompleteActionRequest, CreateActionRequest, DailyEntry, GetDailyEntryRequest, Priority,
    RescheduleActionRequest, SaveDailyEntryRequest,
};
use tonic::Code;
use tonic::transport::Channel;
use uuid::Uuid;

const TODAY: &str = "2027-01-11";
const TOMORROW: &str = "2027-01-12";

type Cycles = CycleServiceClient<Channel>;
type Focus = FocusServiceClient<Channel>;

#[tokio::test]
async fn an_empty_day_reads_at_version_0_and_a_first_save_returns_version_1() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut cycles, mut focus) = connect(server.addr).await;
    assert_eq!(get(&mut cycles, TODAY).await, empty(TODAY));
    let plan = create(&mut focus, "Plan the week", TODAY).await;
    let run = create(&mut focus, "Run 5K", TODAY).await;

    let saved = save(
        &mut cycles,
        entry(TODAY, &[&run, &plan], "  Good run, slow start. ", 0),
    )
    .await;

    let expected = DailyEntry {
        date: TODAY.into(),
        success_ids: vec![run, plan],
        reflection: "Good run, slow start.".into(),
        version: 1,
    };
    assert_eq!(saved, expected);
    assert_eq!(get(&mut cycles, TODAY).await, expected);
    assert_eq!(get(&mut cycles, TOMORROW).await, empty(TOMORROW));
}

#[tokio::test]
async fn a_stale_save_is_aborted_and_changes_nothing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut cycles, mut focus) = connect(server.addr).await;
    let plan = create(&mut focus, "Plan the week", TODAY).await;
    let first = save(&mut cycles, entry(TODAY, &[&plan], "Calm", 0)).await;

    for expected_version in [0, 2] {
        let status = cycles
            .save_daily_entry(entry(TODAY, &[], "Busy", expected_version))
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::Aborted, "{status:?}");
        assert!(
            status.message().starts_with("expected_version: "),
            "{status:?}"
        );
    }

    assert_eq!(get(&mut cycles, TODAY).await, first);
}

#[tokio::test]
async fn of_concurrent_first_saves_exactly_one_lands() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut cycles, mut focus) = connect(server.addr).await;
    let plan = create(&mut focus, "Plan the week", TODAY).await;

    let landed = race_saves(server.addr, &plan, 0).await;

    assert_eq!(landed.version, 1);
    assert_eq!(get(&mut cycles, TODAY).await, landed);
}

#[tokio::test]
async fn of_concurrent_later_saves_exactly_one_lands() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut cycles, mut focus) = connect(server.addr).await;
    let plan = create(&mut focus, "Plan the week", TODAY).await;
    save(&mut cycles, entry(TODAY, &[], "First", 0)).await;

    let landed = race_saves(server.addr, &plan, 1).await;

    assert_eq!(landed.version, 2);
    assert_eq!(get(&mut cycles, TODAY).await, landed);
}

#[tokio::test]
async fn a_star_on_an_unknown_action_is_not_found_and_stores_nothing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut cycles, mut focus) = connect(server.addr).await;
    let plan = create(&mut focus, "Plan the week", TODAY).await;
    let unknown = Uuid::now_v7().to_string();

    let status = cycles
        .save_daily_entry(entry(TODAY, &[&plan, &unknown], "Calm", 0))
        .await
        .unwrap_err();

    assert_eq!(status.code(), Code::NotFound, "{status:?}");
    assert!(status.message().starts_with("success_ids: "), "{status:?}");
    assert!(status.message().contains(&unknown), "{status:?}");
    assert_eq!(get(&mut cycles, TODAY).await, empty(TODAY));
}

#[tokio::test]
async fn rescheduling_a_starred_action_to_tomorrow_removes_its_star() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut cycles, mut focus) = connect(server.addr).await;
    let plan = create(&mut focus, "Plan the week", TODAY).await;
    let run = create(&mut focus, "Run 5K", TODAY).await;
    save(&mut cycles, entry(TODAY, &[&plan, &run], "Calm", 0)).await;

    reschedule(&mut focus, &plan, TOMORROW).await;

    let today = get(&mut cycles, TODAY).await;
    assert_eq!(today.success_ids, [run]);
    assert_eq!(today.reflection, "Calm");
    assert_eq!(today.version, 2);
    assert_eq!(get(&mut cycles, TOMORROW).await, empty(TOMORROW));
    // The moved Action can be starred on its new day.
    let tomorrow = save(&mut cycles, entry(TOMORROW, &[&plan], "", 0)).await;
    assert_eq!(tomorrow.success_ids, [plan]);
}

#[tokio::test]
async fn a_coming_day_can_be_starred_ahead_and_a_change_of_plan_removes_the_star() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut cycles, mut focus) = connect(server.addr).await;
    let (coming, later) = ("2027-01-18", "2027-01-19");
    let plan = create(&mut focus, "Plan the week", coming).await;
    let run = create(&mut focus, "Run 5K", coming).await;
    let saved = save(&mut cycles, entry(coming, &[&plan, &run], "", 0)).await;
    assert_eq!(saved.success_ids, [plan.clone(), run.clone()]);

    complete(&mut focus, &run).await;
    reschedule(&mut focus, &plan, later).await;

    assert_eq!(get(&mut cycles, coming).await.success_ids, [run]);
    assert_eq!(get(&mut cycles, later).await, empty(later));
}

#[tokio::test]
async fn a_save_that_races_a_reschedule_never_leaves_a_star_on_the_day_it_left() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut cycles, mut focus) = connect(server.addr).await;
    let day = chrono::NaiveDate::from_ymd_opt(2027, 2, 1).unwrap();
    for round in 0..20 {
        let today = (day + chrono::Days::new(2 * round)).to_string();
        let tomorrow = (day + chrono::Days::new(2 * round + 1)).to_string();
        let plan = create(&mut focus, "Plan the week", &today).await;
        let (mut racing_cycles, mut racing_focus) = connect(server.addr).await;
        let star = entry(&today, &[&plan], "", 0);
        let id = plan.clone();
        let to = tomorrow.clone();

        let (saved, moved) = tokio::join!(racing_cycles.save_daily_entry(star), async move {
            // Starting together, the reschedule tends to win. One
            // millisecond later, the save tends to win.
            if round % 2 == 1 {
                tokio::time::sleep(std::time::Duration::from_millis(1)).await;
            }
            reschedule(&mut racing_focus, &id, &to).await
        });

        if let Err(status) = saved {
            assert_eq!(status.code(), Code::FailedPrecondition, "{status:?}");
        }
        let () = moved;
        let left = get(&mut cycles, &today).await;
        assert!(left.success_ids.is_empty(), "round {round}: {left:?}");
    }
}

#[tokio::test]
async fn rescheduling_keeps_the_entry_when_the_action_is_not_starred_or_stays_on_the_day() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut cycles, mut focus) = connect(server.addr).await;
    let plan = create(&mut focus, "Plan the week", TODAY).await;
    let run = create(&mut focus, "Run 5K", TODAY).await;
    let saved = save(&mut cycles, entry(TODAY, &[&plan], "Calm", 0)).await;

    reschedule(&mut focus, &plan, TODAY).await;
    reschedule(&mut focus, &run, TOMORROW).await;

    assert_eq!(get(&mut cycles, TODAY).await, saved);
}

#[tokio::test]
async fn a_done_action_on_the_day_can_be_starred_and_completing_keeps_a_star() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut cycles, mut focus) = connect(server.addr).await;
    let plan = create(&mut focus, "Plan the week", TODAY).await;
    let run = create(&mut focus, "Run 5K", TODAY).await;
    complete(&mut focus, &run).await;
    let saved = save(&mut cycles, entry(TODAY, &[&plan, &run], "", 0)).await;

    complete(&mut focus, &plan).await;

    assert_eq!(saved.success_ids, [plan, run]);
    assert_eq!(get(&mut cycles, TODAY).await, saved);
}

#[tokio::test]
async fn a_star_on_an_action_of_another_day_is_failed_precondition() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut cycles, mut focus) = connect(server.addr).await;
    let book = create(&mut focus, "Book flights", TOMORROW).await;

    let status = cycles
        .save_daily_entry(entry(TODAY, &[&book], "", 0))
        .await
        .unwrap_err();

    assert_eq!(status.code(), Code::FailedPrecondition, "{status:?}");
    assert!(status.message().starts_with("success_ids: "), "{status:?}");
    assert_eq!(get(&mut cycles, TODAY).await, empty(TODAY));
}

#[tokio::test]
async fn a_fourth_star_and_bad_fields_are_invalid_argument_naming_the_field() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut cycles, mut focus) = connect(server.addr).await;
    let mut four = Vec::new();
    for title in ["A", "B", "C", "D"] {
        four.push(create(&mut focus, title, TODAY).await);
    }
    let four: Vec<&String> = four.iter().collect();
    let not_a_uuid = "not-a-uuid".to_string();

    for (request, field) in [
        (entry(TODAY, &four, "", 0), "success_ids: "),
        (entry(TODAY, &[&not_a_uuid], "", 0), "success_ids: "),
        (entry("2027-1-11", &[], "Calm", 0), "date: "),
    ] {
        let status = cycles.save_daily_entry(request).await.unwrap_err();
        assert_eq!(status.code(), Code::InvalidArgument, "{status:?}");
        assert!(status.message().starts_with(field), "{status:?}");
    }
    let status = cycles
        .get_daily_entry(GetDailyEntryRequest {
            date: "today".into(),
        })
        .await
        .unwrap_err();
    assert_eq!(status.code(), Code::InvalidArgument, "{status:?}");
    assert!(status.message().starts_with("date: "), "{status:?}");

    assert_eq!(get(&mut cycles, TODAY).await, empty(TODAY));
}

#[tokio::test]
async fn repeating_a_save_changes_nothing_and_a_repeated_star_keeps_one() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut cycles, mut focus) = connect(server.addr).await;
    let plan = create(&mut focus, "Plan the week", TODAY).await;
    let run = create(&mut focus, "Run 5K", TODAY).await;
    let first = save(&mut cycles, entry(TODAY, &[&plan, &run, &plan], "Calm", 0)).await;
    assert_eq!(first.success_ids, [plan.clone(), run.clone()]);

    let repeated = save(&mut cycles, entry(TODAY, &[&plan, &run], " Calm ", 1)).await;

    assert_eq!(repeated, first);
    assert_eq!(get(&mut cycles, TODAY).await, first);
    let changed = save(&mut cycles, entry(TODAY, &[&run], "Calm", 1)).await;
    assert_eq!(changed.version, 2);
    assert_eq!(changed.success_ids, [run]);
}

#[tokio::test]
async fn the_entry_survives_a_server_restart() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut cycles, mut focus) = connect(server.addr).await;
    let plan = create(&mut focus, "Plan the week", TODAY).await;
    let run = create(&mut focus, "Run 5K", TODAY).await;
    let saved = save(&mut cycles, entry(TODAY, &[&run, &plan], "Calm", 0)).await;
    drop(server);

    let server = ServerProcess::start(&db.url());
    let (mut cycles, _) = connect(server.addr).await;

    assert_eq!(get(&mut cycles, TODAY).await, saved);
}

/// Sends 16 different saves at `version` at once. Exactly one may land, and
/// the rest must be ABORTED. Returns the one that landed.
async fn race_saves(addr: SocketAddr, star: &String, version: i64) -> DailyEntry {
    let mut saves = tokio::task::JoinSet::new();
    for n in 0..16 {
        let (mut client, _) = connect(addr).await;
        let request = entry(TODAY, &[star], &format!("Reflection {n}"), version);
        saves.spawn(async move {
            client
                .save_daily_entry(request)
                .await
                .map(|r| r.into_inner().daily_entry.unwrap())
        });
    }
    let mut landed = Vec::new();
    while let Some(result) = saves.join_next().await {
        match result.unwrap() {
            Ok(entry) => landed.push(entry),
            Err(status) => assert_eq!(status.code(), Code::Aborted, "{status:?}"),
        }
    }
    assert_eq!(landed.len(), 1, "{landed:?}");
    landed.remove(0)
}

fn empty(date: &str) -> DailyEntry {
    DailyEntry {
        date: date.into(),
        success_ids: vec![],
        reflection: "".into(),
        version: 0,
    }
}

fn entry(
    date: &str,
    success: &[&String],
    reflection: &str,
    expected_version: i64,
) -> SaveDailyEntryRequest {
    SaveDailyEntryRequest {
        date: date.into(),
        success_ids: success.iter().map(|id| id.to_string()).collect(),
        reflection: reflection.into(),
        expected_version,
    }
}

async fn connect(addr: SocketAddr) -> (Cycles, Focus) {
    let url = format!("http://{addr}");
    let cycles = CycleServiceClient::connect(url.clone())
        .await
        .expect("connect to the server");
    let focus = FocusServiceClient::connect(url)
        .await
        .expect("connect to the server");
    (cycles, focus)
}

async fn get(cycles: &mut Cycles, date: &str) -> DailyEntry {
    cycles
        .get_daily_entry(GetDailyEntryRequest { date: date.into() })
        .await
        .expect("GetDailyEntry")
        .into_inner()
        .daily_entry
        .expect("GetDailyEntry returns the entry")
}

async fn save(cycles: &mut Cycles, request: SaveDailyEntryRequest) -> DailyEntry {
    cycles
        .save_daily_entry(request)
        .await
        .expect("SaveDailyEntry")
        .into_inner()
        .daily_entry
        .expect("SaveDailyEntry returns the entry")
}

/// Stores an open P1 Action and returns its id.
async fn create(focus: &mut Focus, title: &str, do_date: &str) -> String {
    let id = Uuid::now_v7().to_string();
    focus
        .create_action(CreateActionRequest {
            id: id.clone(),
            title: title.into(),
            do_date: do_date.into(),
            priority: Priority::P1.into(),
            project_id: None,
            ..CreateActionRequest::default()
        })
        .await
        .expect("CreateAction");
    id
}

async fn reschedule(focus: &mut Focus, id: &str, to: &str) {
    focus
        .reschedule_action(RescheduleActionRequest {
            id: id.into(),
            to: to.into(),
            today: TODAY.into(),
        })
        .await
        .expect("RescheduleAction");
}

async fn complete(focus: &mut Focus, id: &str) {
    focus
        .complete_action(CompleteActionRequest {
            id: id.into(),
            on: TODAY.into(),
        })
        .await
        .expect("CompleteAction");
}
