//! Trackers and their daily values through the real `server` binary and the
//! gRPC client only.

mod common;

use std::net::SocketAddr;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::cycle_service_client::CycleServiceClient;
use proto::lifeos::v1::tracked_value::Value;
use proto::lifeos::v1::tracker_kind::Kind;
use proto::lifeos::v1::{
    ClearValueRequest, DefineTrackerRequest, ListTrackersRequest, ListValuesRequest, NumberKind,
    RecordValueRequest, SaveTrackerRequest, ScaleKind, TrackedValue, Tracker, TrackerEntry,
    TrackerKind, YesNoKind,
};
use tonic::transport::Channel;
use tonic::{Code, Status};
use uuid::Uuid;

const TODAY: &str = "2027-03-10";
const YESTERDAY: &str = "2027-03-09";
const TOMORROW: &str = "2027-03-11";

type Client = CycleServiceClient<Channel>;

async fn connect(addr: SocketAddr) -> Client {
    CycleServiceClient::connect(format!("http://{addr}"))
        .await
        .expect("connect to server")
}

fn number_kind(unit: &str, decimals: u32) -> TrackerKind {
    TrackerKind {
        kind: Some(Kind::Number(NumberKind {
            unit: unit.into(),
            decimals,
        })),
    }
}

fn scale_kind() -> TrackerKind {
    TrackerKind {
        kind: Some(Kind::Scale(ScaleKind {})),
    }
}

fn yes_no_kind() -> TrackerKind {
    TrackerKind {
        kind: Some(Kind::YesNo(YesNoKind {})),
    }
}

fn new_tracker(name: &str, kind: TrackerKind) -> DefineTrackerRequest {
    DefineTrackerRequest {
        id: Uuid::now_v7().to_string(),
        name: name.into(),
        kind: Some(kind),
    }
}

async fn try_define(c: &mut Client, req: DefineTrackerRequest) -> Result<Tracker, Status> {
    c.define_tracker(req)
        .await
        .map(|r| r.into_inner().tracker.unwrap())
}

async fn define(c: &mut Client, req: DefineTrackerRequest) -> Tracker {
    try_define(c, req).await.expect("DefineTracker succeeds")
}

/// A save that keeps everything `tracker` has, at its version.
fn same(tracker: &Tracker) -> SaveTrackerRequest {
    SaveTrackerRequest {
        id: tracker.id.clone(),
        name: tracker.name.clone(),
        archived: tracker.archived,
        position: tracker.position,
        expected_version: tracker.version,
    }
}

async fn try_save(c: &mut Client, req: SaveTrackerRequest) -> Result<Tracker, Status> {
    c.save_tracker(req)
        .await
        .map(|r| r.into_inner().tracker.unwrap())
}

async fn save(c: &mut Client, req: SaveTrackerRequest) -> Tracker {
    try_save(c, req).await.expect("SaveTracker succeeds")
}

async fn list(c: &mut Client) -> Vec<Tracker> {
    c.list_trackers(ListTrackersRequest {})
        .await
        .expect("ListTrackers succeeds")
        .into_inner()
        .trackers
}

fn number(text: &str) -> Value {
    Value::Number(text.into())
}

fn recording(tracker: &Tracker, on: &str, value: Value) -> RecordValueRequest {
    RecordValueRequest {
        tracker_id: tracker.id.clone(),
        on: on.into(),
        value: Some(TrackedValue { value: Some(value) }),
        today: TODAY.into(),
    }
}

async fn try_record(
    c: &mut Client,
    tracker: &Tracker,
    on: &str,
    value: Value,
) -> Result<TrackerEntry, Status> {
    c.record_value(recording(tracker, on, value))
        .await
        .map(|r| r.into_inner().entry.unwrap())
}

/// Records `value`, and returns the one that it replaced.
async fn replace(c: &mut Client, tracker: &Tracker, on: &str, value: Value) -> Option<Value> {
    c.record_value(recording(tracker, on, value))
        .await
        .expect("RecordValue succeeds")
        .into_inner()
        .replaced_value
        .and_then(|replaced| replaced.value)
}

async fn record(c: &mut Client, tracker: &Tracker, on: &str, value: Value) -> TrackerEntry {
    try_record(c, tracker, on, value)
        .await
        .expect("RecordValue succeeds")
}

async fn try_clear(c: &mut Client, tracker: &Tracker, on: &str) -> Result<(), Status> {
    c.clear_value(ClearValueRequest {
        tracker_id: tracker.id.clone(),
        on: on.into(),
    })
    .await
    .map(|_| ())
}

async fn try_values(c: &mut Client, from: &str, to: &str) -> Result<Vec<TrackerEntry>, Status> {
    c.list_values(ListValuesRequest {
        from: from.into(),
        to: to.into(),
    })
    .await
    .map(|r| r.into_inner().entries)
}

async fn values(c: &mut Client, from: &str, to: &str) -> Vec<TrackerEntry> {
    try_values(c, from, to).await.expect("ListValues succeeds")
}

/// Each listed entry as (Tracker name, day, value), for readable asserts.
fn readable<'a>(
    trackers: &'a [Tracker],
    entries: &[TrackerEntry],
) -> Vec<(&'a str, String, Value)> {
    entries
        .iter()
        .map(|e| {
            let tracker = trackers.iter().find(|t| t.id == e.tracker_id).unwrap();
            let value = e.value.clone().unwrap().value.unwrap();
            (tracker.name.as_str(), e.on.clone(), value)
        })
        .collect()
}

fn names(trackers: &[Tracker]) -> Vec<&str> {
    trackers.iter().map(|t| t.name.as_str()).collect()
}

fn assert_status(result: Result<impl std::fmt::Debug, Status>, code: Code, field: &str) {
    let status = result.unwrap_err();
    assert_eq!(status.code(), code, "{status:?}");
    assert!(
        status.message().starts_with(&format!("{field}: ")),
        "{status:?}"
    );
}

/// "Sleep" (Number, h, 1 decimal), "Energy" (Scale), and "Ran" (Yes/No).
async fn define_three(c: &mut Client) -> [Tracker; 3] {
    [
        define(c, new_tracker("Sleep", number_kind("h", 1))).await,
        define(c, new_tracker("Energy", scale_kind())).await,
        define(c, new_tracker("Ran", yes_no_kind())).await,
    ]
}

#[tokio::test]
async fn one_tracker_of_each_kind_records_two_days_and_lists_exactly_those() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let [sleep, energy, ran] = define_three(&mut c).await;
    assert_eq!([sleep.position, energy.position, ran.position], [0, 1, 2]);
    assert_eq!(
        list(&mut c).await,
        [sleep.clone(), energy.clone(), ran.clone()]
    );

    let recorded = record(&mut c, &sleep, YESTERDAY, number("6.50")).await;
    assert_eq!(recorded.value.unwrap().value, Some(number("6.5")));
    record(&mut c, &energy, YESTERDAY, Value::Scale(3)).await;
    record(&mut c, &ran, YESTERDAY, Value::YesNo(false)).await;
    record(&mut c, &sleep, TODAY, number("7.5")).await;
    record(&mut c, &energy, TODAY, Value::Scale(4)).await;
    record(&mut c, &ran, TODAY, Value::YesNo(true)).await;

    let trackers = list(&mut c).await;
    let mut expected = vec![
        ("Sleep", YESTERDAY.to_owned(), number("6.5")),
        ("Energy", YESTERDAY.to_owned(), Value::Scale(3)),
        ("Ran", YESTERDAY.to_owned(), Value::YesNo(false)),
        ("Sleep", TODAY.to_owned(), number("7.5")),
        ("Energy", TODAY.to_owned(), Value::Scale(4)),
        ("Ran", TODAY.to_owned(), Value::YesNo(true)),
    ];
    assert_eq!(
        readable(&trackers, &values(&mut c, "2027-03-01", "2027-03-31").await),
        expected
    );
    expected.truncate(3);
    assert_eq!(
        readable(&trackers, &values(&mut c, YESTERDAY, YESTERDAY).await),
        expected
    );
    assert!(values(&mut c, "2027-03-11", "2027-03-31").await.is_empty());
}

#[tokio::test]
async fn recording_again_replaces_the_value_and_clear_removes_it() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let [sleep, energy, _] = define_three(&mut c).await;
    record(&mut c, &sleep, TODAY, number("7.5")).await;
    assert_eq!(
        replace(&mut c, &sleep, TODAY, number("8")).await,
        Some(number("7.5"))
    );
    record(&mut c, &energy, TODAY, Value::Scale(2)).await;

    let trackers = list(&mut c).await;
    assert_eq!(
        readable(&trackers, &values(&mut c, TODAY, TODAY).await),
        [
            ("Sleep", TODAY.to_owned(), number("8")),
            ("Energy", TODAY.to_owned(), Value::Scale(2)),
        ]
    );
    try_clear(&mut c, &sleep, TODAY).await.unwrap();
    try_clear(&mut c, &sleep, TODAY).await.unwrap();
    assert_eq!(
        readable(&trackers, &values(&mut c, TODAY, TODAY).await),
        [("Energy", TODAY.to_owned(), Value::Scale(2))]
    );
}

#[tokio::test]
async fn of_concurrent_records_each_replaces_the_one_before_it() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let [sleep, _, _] = define_three(&mut c).await;

    let typed: Vec<Value> = (1..=12).map(|n| number(&n.to_string())).collect();
    let mut records = tokio::task::JoinSet::new();
    for value in typed.clone() {
        let (mut client, sleep) = (connect(server.addr).await, sleep.clone());
        records.spawn(async move { replace(&mut client, &sleep, TODAY, value).await });
    }
    let replaced = records.join_all().await;

    // Every value but the last was replaced once, and one record found none.
    let last = values(&mut c, TODAY, TODAY).await[0].value.clone().unwrap();
    let mut seen: Vec<_> = (replaced.into_iter())
        .flatten()
        .chain(last.value)
        .map(|value| format!("{value:?}"))
        .collect();
    let mut typed: Vec<_> = typed.iter().map(|value| format!("{value:?}")).collect();
    seen.sort();
    typed.sort();
    assert_eq!(seen, typed);
}

#[tokio::test]
async fn an_archived_tracker_refuses_values_and_keeps_its_old_ones() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let [_, _, ran] = define_three(&mut c).await;
    record(&mut c, &ran, YESTERDAY, Value::YesNo(true)).await;
    let archived = save(
        &mut c,
        SaveTrackerRequest {
            archived: true,
            ..same(&ran)
        },
    )
    .await;
    assert!(archived.archived);

    assert_status(
        try_record(&mut c, &archived, TODAY, Value::YesNo(true)).await,
        Code::FailedPrecondition,
        "tracker_id",
    );
    assert_status(
        try_clear(&mut c, &archived, YESTERDAY).await,
        Code::FailedPrecondition,
        "tracker_id",
    );
    let trackers = list(&mut c).await;
    assert_eq!(names(&trackers), ["Sleep", "Energy", "Ran"]);
    assert_eq!(
        readable(&trackers, &values(&mut c, YESTERDAY, TODAY).await),
        [("Ran", YESTERDAY.to_owned(), Value::YesNo(true))]
    );

    let restored = save(
        &mut c,
        SaveTrackerRequest {
            archived: false,
            position: 0,
            ..same(&archived)
        },
    )
    .await;
    assert_eq!((restored.archived, restored.position), (false, 0));
    assert_eq!(names(&list(&mut c).await), ["Ran", "Sleep", "Energy"]);
    record(&mut c, &restored, TODAY, Value::YesNo(false)).await;
}

#[tokio::test]
async fn bad_values_and_days_are_invalid_argument_and_store_nothing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let [sleep, energy, ran] = define_three(&mut c).await;

    assert_status(
        try_record(&mut c, &sleep, TOMORROW, number("7")).await,
        Code::InvalidArgument,
        "on",
    );
    for bad in [
        number("7.55"),
        number("7.123"),
        number("seven"),
        Value::YesNo(true),
    ] {
        assert_status(
            try_record(&mut c, &sleep, TODAY, bad).await,
            Code::InvalidArgument,
            "value",
        );
    }
    for bad in [Value::Scale(0), Value::Scale(6), number("3")] {
        assert_status(
            try_record(&mut c, &energy, TODAY, bad).await,
            Code::InvalidArgument,
            "value",
        );
    }
    assert_status(
        try_record(&mut c, &ran, TODAY, Value::Scale(1)).await,
        Code::InvalidArgument,
        "value",
    );
    let unknown = Tracker {
        id: Uuid::now_v7().to_string(),
        ..ran.clone()
    };
    assert_status(
        try_record(&mut c, &unknown, TODAY, Value::YesNo(true)).await,
        Code::NotFound,
        "tracker_id",
    );
    assert_status(
        try_values(&mut c, TODAY, YESTERDAY).await,
        Code::InvalidArgument,
        "to",
    );
    assert_status(
        try_values(&mut c, "2027-01-01", "2028-01-02").await,
        Code::InvalidArgument,
        "to",
    );
    assert!(values(&mut c, "2026-03-11", TOMORROW).await.is_empty());
}

#[tokio::test]
async fn a_stale_save_is_aborted_and_changes_nothing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let [sleep, _, _] = define_three(&mut c).await;
    let renamed = save(
        &mut c,
        SaveTrackerRequest {
            name: "Slept".into(),
            ..same(&sleep)
        },
    )
    .await;
    assert_eq!((renamed.name.as_str(), renamed.version), ("Slept", 2));

    let before = list(&mut c).await;
    let stale = SaveTrackerRequest {
        name: "Bedtime".into(),
        ..same(&sleep)
    };
    assert_status(
        try_save(&mut c, stale).await,
        Code::Aborted,
        "expected_version",
    );
    assert_eq!(list(&mut c).await, before);
    assert_eq!(save(&mut c, same(&renamed)).await, renamed);
}

#[tokio::test]
async fn moving_a_tracker_shifts_the_others_and_a_kind_cannot_change() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let [sleep, _, _] = define_three(&mut c).await;
    let moved = save(
        &mut c,
        SaveTrackerRequest {
            position: 2,
            ..same(&sleep)
        },
    )
    .await;
    let trackers = list(&mut c).await;
    assert_eq!(names(&trackers), ["Energy", "Ran", "Sleep"]);
    assert_eq!(
        trackers.iter().map(|t| t.version).collect::<Vec<_>>(),
        [2, 2, 2]
    );
    assert_eq!(moved, trackers[2]);
    assert_status(
        try_save(
            &mut c,
            SaveTrackerRequest {
                position: 3,
                ..same(&moved)
            },
        )
        .await,
        Code::FailedPrecondition,
        "position",
    );

    let as_scale = DefineTrackerRequest {
        id: sleep.id.clone(),
        name: sleep.name.clone(),
        kind: Some(scale_kind()),
    };
    assert_status(
        try_define(&mut c, as_scale).await,
        Code::AlreadyExists,
        "id",
    );
    let other_decimals = DefineTrackerRequest {
        kind: Some(number_kind("h", 2)),
        ..first_define(&sleep)
    };
    assert_status(
        try_define(&mut c, other_decimals).await,
        Code::AlreadyExists,
        "id",
    );
    assert_eq!(define(&mut c, first_define(&sleep)).await, moved);
    assert_status(
        try_define(&mut c, new_tracker("energy", yes_no_kind())).await,
        Code::AlreadyExists,
        "name",
    );
    assert_eq!(list(&mut c).await, trackers);
}

/// The DefineTracker that stored `sleep` in `define_three`, sent again.
fn first_define(sleep: &Tracker) -> DefineTrackerRequest {
    DefineTrackerRequest {
        id: sleep.id.clone(),
        name: sleep.name.clone(),
        kind: Some(number_kind("h", 1)),
    }
}

#[tokio::test]
async fn bad_definitions_are_invalid_argument() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    assert_status(
        try_define(&mut c, new_tracker("  ", yes_no_kind())).await,
        Code::InvalidArgument,
        "name",
    );
    assert_status(
        try_define(&mut c, new_tracker(&"x".repeat(41), yes_no_kind())).await,
        Code::InvalidArgument,
        "name",
    );
    for kind in [
        number_kind("h", 3),
        number_kind("kilometres-ish", 0),
        TrackerKind { kind: None },
    ] {
        assert_status(
            try_define(&mut c, new_tracker("Sleep", kind)).await,
            Code::InvalidArgument,
            "kind",
        );
    }
    let no_kind = DefineTrackerRequest {
        kind: None,
        ..new_tracker("Sleep", yes_no_kind())
    };
    assert_status(
        try_define(&mut c, no_kind).await,
        Code::InvalidArgument,
        "kind",
    );
    assert!(list(&mut c).await.is_empty());
}

#[tokio::test]
async fn of_concurrent_defines_at_the_limit_exactly_enough_land() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    define_three(&mut c).await;

    let mut defines = tokio::task::JoinSet::new();
    for i in 0..12 {
        let mut client = connect(server.addr).await;
        let req = new_tracker(&format!("Habit {i}"), yes_no_kind());
        defines.spawn(async move { try_define(&mut client, req).await });
    }
    let mut landed = 0;
    while let Some(result) = defines.join_next().await {
        match result.unwrap() {
            Ok(_) => landed += 1,
            Err(status) => assert_eq!(status.code(), Code::FailedPrecondition, "{status:?}"),
        }
    }
    assert_eq!(landed, 5);
    let trackers = list(&mut c).await;
    assert_eq!(trackers.len(), 8);
    assert_eq!(
        trackers.iter().map(|t| t.position).collect::<Vec<_>>(),
        (0..8).collect::<Vec<u32>>()
    );
    let ninth = try_define(&mut c, new_tracker("Ninth", scale_kind())).await;
    assert_eq!(ninth.unwrap_err().code(), Code::FailedPrecondition);
}

#[tokio::test]
async fn of_concurrent_restores_into_the_last_place_exactly_one_lands() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let mut archived = Vec::new();
    for i in 0..10 {
        let tracker = define(&mut c, new_tracker(&format!("Habit {i}"), yes_no_kind())).await;
        if i < 3 {
            archived.push(
                save(
                    &mut c,
                    SaveTrackerRequest {
                        archived: true,
                        ..same(&tracker)
                    },
                )
                .await,
            );
        }
    }
    assert_eq!(list(&mut c).await.iter().filter(|t| !t.archived).count(), 7);

    let mut restores = tokio::task::JoinSet::new();
    for tracker in archived {
        let mut client = connect(server.addr).await;
        let req = SaveTrackerRequest {
            archived: false,
            position: 7,
            ..same(&tracker)
        };
        restores.spawn(async move { try_save(&mut client, req).await });
    }
    let mut landed = 0;
    while let Some(result) = restores.join_next().await {
        match result.unwrap() {
            Ok(_) => landed += 1,
            Err(status) => assert_eq!(status.code(), Code::FailedPrecondition, "{status:?}"),
        }
    }
    assert_eq!(landed, 1);
    assert_eq!(list(&mut c).await.iter().filter(|t| !t.archived).count(), 8);
}

#[tokio::test]
async fn trackers_and_values_survive_a_server_restart() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let [sleep, energy, ran] = define_three(&mut c).await;
    record(&mut c, &sleep, TODAY, number("7.5")).await;
    record(&mut c, &energy, TODAY, Value::Scale(5)).await;
    record(&mut c, &ran, YESTERDAY, Value::YesNo(true)).await;
    save(
        &mut c,
        SaveTrackerRequest {
            archived: true,
            ..same(&ran)
        },
    )
    .await;
    let trackers = list(&mut c).await;
    let entries = values(&mut c, YESTERDAY, TODAY).await;
    drop(server);

    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    assert_eq!(list(&mut c).await, trackers);
    assert_eq!(values(&mut c, YESTERDAY, TODAY).await, entries);
    assert_eq!(
        readable(&trackers, &entries),
        [
            ("Ran", YESTERDAY.to_owned(), Value::YesNo(true)),
            ("Sleep", TODAY.to_owned(), number("7.5")),
            ("Energy", TODAY.to_owned(), Value::Scale(5)),
        ]
    );
}
