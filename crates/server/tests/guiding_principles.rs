//! Guiding Principles through the real `server` binary and the gRPC client only.

mod common;

use std::net::SocketAddr;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::{
    GetGuidingPrinciplesRequest, GetPillarsRequest, GuidingPrinciples, SetGuidingPrinciplesRequest,
};
use tonic::Code;
use tonic::transport::Channel;

type Client = AlignmentServiceClient<Channel>;

const PAGE: &str = "Tell the truth.\n\n- Early\n- Kindly";

#[tokio::test]
async fn the_page_starts_empty_and_survives_a_restart() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    assert_eq!(get(&mut alignment).await, page("", 0));

    let saved = set(&mut alignment, &format!("\n{PAGE}\n"), 0)
        .await
        .unwrap();
    assert_eq!(saved, page(PAGE, 1));
    assert_eq!(set(&mut alignment, PAGE, 1).await.unwrap(), page(PAGE, 1));
    let pillars = alignment.get_pillars(GetPillarsRequest {}).await.unwrap();
    assert_eq!(
        pillars.into_inner().pillars_and_purpose.unwrap().version,
        0,
        "an open edit of the Pillars is not stale"
    );
    drop(server);

    let server = ServerProcess::start(&db.url());
    assert_eq!(get(&mut connect(server.addr).await).await, page(PAGE, 1));
}

#[tokio::test]
async fn an_old_version_and_a_text_too_long_change_nothing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    set(&mut alignment, PAGE, 0).await.unwrap();

    for expected in [0, 2] {
        let status = set(&mut alignment, "Mine", expected).await.unwrap_err();
        assert_eq!(status.code(), Code::Aborted, "{status:?}");
        assert!(status.message().starts_with("expected_version: "));
    }
    // Bad input is refused as bad even when the version is also stale.
    for expected in [1, 0] {
        let status = set(&mut alignment, &"é".repeat(20_001), expected)
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::InvalidArgument, "{status:?}");
        assert!(status.message().starts_with("text: "), "{status:?}");
    }

    assert_eq!(get(&mut alignment).await, page(PAGE, 1));
}

#[tokio::test]
async fn of_concurrent_saves_at_one_version_exactly_one_lands() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut saves = tokio::task::JoinSet::new();
    for n in 0..16 {
        let mut client = connect(server.addr).await;
        saves.spawn(async move { set(&mut client, &format!("Page {n}"), 0).await });
    }

    let mut landed = Vec::new();
    while let Some(result) = saves.join_next().await {
        match result.unwrap() {
            Ok(page) => landed.push(page),
            Err(status) => assert_eq!(status.code(), Code::Aborted, "{status:?}"),
        }
    }

    assert_eq!(landed.len(), 1, "{landed:?}");
    assert_eq!(get(&mut connect(server.addr).await).await, landed[0]);
}

fn page(text: &str, version: i64) -> GuidingPrinciples {
    GuidingPrinciples {
        text: text.into(),
        version,
    }
}

async fn connect(addr: SocketAddr) -> Client {
    AlignmentServiceClient::connect(format!("http://{addr}"))
        .await
        .expect("connect to the server")
}

async fn get(alignment: &mut Client) -> GuidingPrinciples {
    let reply = alignment
        .get_guiding_principles(GetGuidingPrinciplesRequest {})
        .await;
    (reply.expect("GetGuidingPrinciples").into_inner())
        .guiding_principles
        .expect("GetGuidingPrinciples returns the page")
}

async fn set(
    alignment: &mut Client,
    text: &str,
    expected_version: i64,
) -> Result<GuidingPrinciples, tonic::Status> {
    let request = SetGuidingPrinciplesRequest {
        text: text.into(),
        expected_version,
    };
    let reply = alignment.set_guiding_principles(request).await?;
    Ok((reply.into_inner().guiding_principles).expect("SetGuidingPrinciples returns the page"))
}
