//! Pillars and Purpose through the real `server` binary and the gRPC client only.

mod common;

use std::net::SocketAddr;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::{GetPillarsRequest, PillarsAndPurpose, SetPillarsRequest};
use tonic::Code;
use tonic::transport::Channel;

type Client = AlignmentServiceClient<Channel>;

#[tokio::test]
async fn a_new_database_has_an_empty_set_at_version_0() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;

    assert_eq!(
        get(&mut alignment).await,
        PillarsAndPurpose {
            purpose: "".into(),
            pillars: vec![],
            version: 0,
            needs_more_pillars: true,
        }
    );
}

#[tokio::test]
async fn a_save_at_version_0_stores_the_set_in_order_at_version_1() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;

    let saved = set(
        &mut alignment,
        save(
            " Live well and help others grow ",
            &[" Health", "Craft ", "Family"],
            0,
        ),
    )
    .await;

    let expected = PillarsAndPurpose {
        purpose: "Live well and help others grow".into(),
        pillars: vec!["Health".into(), "Craft".into(), "Family".into()],
        version: 1,
        needs_more_pillars: false,
    };
    assert_eq!(saved, expected);
    assert_eq!(get(&mut alignment).await, expected);
}

#[tokio::test]
async fn a_save_at_a_stale_version_is_aborted_and_changes_nothing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    let first = set(&mut alignment, save("Live well", &["Health", "Craft"], 0)).await;

    for expected_version in [0, 2] {
        let status = alignment
            .set_pillars(save("Work hard", &["Wealth"], expected_version))
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::Aborted, "{status:?}");
        assert!(
            status.message().starts_with("expected_version: "),
            "{status:?}"
        );
    }

    assert_eq!(get(&mut alignment).await, first);
}

#[tokio::test]
async fn of_concurrent_saves_at_one_version_exactly_one_lands() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    let mut saves = tokio::task::JoinSet::new();
    for n in 0..16 {
        let mut client = connect(server.addr).await;
        saves.spawn(async move {
            client
                .set_pillars(save(&format!("Purpose {n}"), &["Health"], 0))
                .await
                .map(|r| r.into_inner().pillars_and_purpose.unwrap())
        });
    }

    let mut landed = Vec::new();
    while let Some(result) = saves.join_next().await {
        match result.unwrap() {
            Ok(set) => landed.push(set),
            Err(status) => assert_eq!(status.code(), Code::Aborted, "{status:?}"),
        }
    }

    assert_eq!(landed.len(), 1, "{landed:?}");
    assert_eq!(landed[0].version, 1);
    assert_eq!(get(&mut alignment).await, landed[0]);
}

#[tokio::test]
async fn repeating_the_same_save_at_the_current_version_changes_nothing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    let first = set(&mut alignment, save("Live well", &["Health", "Craft"], 0)).await;
    assert_eq!(first.version, 1);

    let repeated = set(&mut alignment, save("Live well", &["Health", "Craft"], 1)).await;

    assert_eq!(repeated, first);
    assert_eq!(get(&mut alignment).await, first);
    // Version 1 is still the current one, so a real change at 1 lands.
    let changed = set(&mut alignment, save("Live well", &["Health"], 1)).await;
    assert_eq!(changed.version, 2);
    assert_eq!(changed.pillars, ["Health"]);
    assert!(changed.needs_more_pillars);
}

#[tokio::test]
async fn the_set_survives_a_server_restart() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    let saved = set(
        &mut alignment,
        save("Live well", &["Health", "Craft", "Family"], 0),
    )
    .await;
    drop(server);

    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;

    assert_eq!(saved.version, 1);
    assert_eq!(get(&mut alignment).await, saved);
}

#[tokio::test]
async fn bad_pillars_are_invalid_argument_naming_the_field() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    let first = set(&mut alignment, save("Live well", &["Health", "Craft"], 0)).await;
    let too_long = "a".repeat(61);

    for (pillars, version) in [
        (vec!["A", "B", "C", "D", "E", "F", "G"], 1),
        (vec!["Health", "Craft", " health "], 1),
        (vec![too_long.as_str()], 1),
        (vec!["Health", "  "], 1),
        // Bad input is refused as bad even when the version is also stale.
        (vec!["Health", "HEALTH"], 0),
    ] {
        let status = alignment
            .set_pillars(save("Work hard", &pillars, version))
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::InvalidArgument, "{pillars:?}");
        assert!(status.message().starts_with("pillars: "), "{status:?}");
    }

    assert_eq!(get(&mut alignment).await, first);
}

fn save(purpose: &str, pillars: &[&str], expected_version: i64) -> SetPillarsRequest {
    SetPillarsRequest {
        purpose: purpose.into(),
        pillars: pillars.iter().map(|p| p.to_string()).collect(),
        expected_version,
    }
}

async fn connect(addr: SocketAddr) -> Client {
    AlignmentServiceClient::connect(format!("http://{addr}"))
        .await
        .expect("connect to the server")
}

async fn get(alignment: &mut Client) -> PillarsAndPurpose {
    alignment
        .get_pillars(GetPillarsRequest {})
        .await
        .expect("GetPillars")
        .into_inner()
        .pillars_and_purpose
        .expect("GetPillars returns the set")
}

async fn set(alignment: &mut Client, request: SetPillarsRequest) -> PillarsAndPurpose {
    alignment
        .set_pillars(request)
        .await
        .expect("SetPillars")
        .into_inner()
        .pillars_and_purpose
        .expect("SetPillars returns the set")
}
