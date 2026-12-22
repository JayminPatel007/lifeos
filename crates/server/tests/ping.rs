//! Starts the real `server` binary against a fresh database in the compose
//! Postgres and talks to it over gRPC only.

mod common;

use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::PingRequest;
use proto::lifeos::v1::system_service_client::SystemServiceClient;

#[tokio::test]
async fn ping_reports_version_and_reachable_database() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());

    let reply = ping(server.addr).await;

    assert!(reply.db_ok);
    assert_eq!(reply.server_version, "dev");
}

#[tokio::test]
async fn ping_reports_db_not_ok_when_the_database_is_gone() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    drop(db);

    let reply = ping(server.addr).await;

    assert!(!reply.db_ok);
}

/// A server whose parent goes away must not keep the port.
#[tokio::test]
async fn the_server_stops_when_its_stdin_closes() {
    let db = TestDatabase::create().await;
    let mut server = Command::new(env!("CARGO_BIN_EXE_server"))
        .args(["serve", "--addr", "127.0.0.1:0", "--until-stdin-closes"])
        .env("DATABASE_URL", db.url())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn server binary");
    let mut line = String::new();
    BufReader::new(server.stdout.take().expect("stdout is piped"))
        .read_line(&mut line)
        .expect("read stdout");
    assert!(line.starts_with("listening on "), "{line}");
    assert!(server.try_wait().expect("ask for its state").is_none());

    drop(server.stdin.take());

    let deadline = Instant::now() + Duration::from_secs(5);
    while server.try_wait().expect("ask for its state").is_none() {
        if Instant::now() > deadline {
            server.kill().expect("kill the server");
            panic!("the server outlived its stdin");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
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
