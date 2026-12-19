//! Starts the real `server` binary against a fresh database in the compose
//! Postgres and talks to it over gRPC only.

mod common;

use std::net::SocketAddr;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::PingRequest;
use proto::lifeos::v1::system_service_client::SystemServiceClient;

#[tokio::test]
async fn ping_reports_version_and_reachable_database() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());

    let reply = ping(server.addr).await;

    assert!(reply.db_ok);
    assert_eq!(reply.server_version, env!("CARGO_PKG_VERSION"));
}

#[tokio::test]
async fn ping_reports_db_not_ok_when_the_database_is_gone() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    drop(db);

    let reply = ping(server.addr).await;

    assert!(!reply.db_ok);
}

async fn ping(addr: SocketAddr) -> proto::lifeos::v1::PingResponse {
    let mut client = SystemServiceClient::connect(format!("http://{addr}"))
        .await
        .expect("connect to server");
    client
        .ping(PingRequest {})
        .await
        .expect("Ping succeeds")
        .into_inner()
}
