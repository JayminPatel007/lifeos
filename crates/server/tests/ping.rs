//! Starts the real `server` binary against a fresh database in the compose
//! Postgres and talks to it over gRPC only.

use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use proto::lifeos::v1::PingRequest;
use proto::lifeos::v1::system_service_client::SystemServiceClient;
use sqlx::{AssertSqlSafe, Connection, Executor, PgConnection};
use uuid::Uuid;

const POSTGRES: &str = "postgres://lifeos:lifeos@127.0.0.1:55432";
const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);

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

/// A database of its own for one test. Dropping it drops the database.
struct TestDatabase {
    name: String,
}

impl TestDatabase {
    async fn create() -> Self {
        let name = format!("lifeos_test_{}", Uuid::new_v4().simple());
        admin_execute(format!("CREATE DATABASE \"{name}\""))
            .await
            .expect("create a test database; is `docker compose up -d --wait` running?");
        TestDatabase { name }
    }

    fn url(&self) -> String {
        format!("{POSTGRES}/{}", self.name)
    }
}

impl Drop for TestDatabase {
    fn drop(&mut self) {
        let sql = format!("DROP DATABASE IF EXISTS \"{}\" WITH (FORCE)", self.name);
        // Drop cannot await, and blocking inside the test's runtime panics,
        // so run the statement on a fresh runtime in its own thread.
        let result = thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(admin_execute(sql))
        })
        .join();
        if !matches!(result, Ok(Ok(()))) {
            eprintln!("could not drop test database {}", self.name);
        }
    }
}

/// Runs one statement on the compose database. Test database names come
/// from a UUID, so the SQL built from them is safe.
async fn admin_execute(sql: String) -> Result<(), sqlx::Error> {
    let mut admin = PgConnection::connect(&format!("{POSTGRES}/lifeos")).await?;
    admin.execute(AssertSqlSafe(sql)).await?;
    admin.close().await
}

/// The `server` binary as a child process, listening on `addr`.
struct ServerProcess {
    _child: KillOnDrop,
    addr: SocketAddr,
}

impl ServerProcess {
    fn start(database_url: &str) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_server"))
            .args(["serve", "--addr", "127.0.0.1:0"])
            .env("DATABASE_URL", database_url)
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn server binary");
        let stdout = child.stdout.take().expect("server stdout is piped");
        let child = KillOnDrop(child);
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(addr) = line.strip_prefix("listening on ") {
                    let _ = tx.send(addr.to_owned());
                }
            }
        });
        let addr = rx
            .recv_timeout(STARTUP_TIMEOUT)
            .expect("server exited or did not print `listening on` in time")
            .parse()
            .expect("server printed a socket address");
        ServerProcess {
            _child: child,
            addr,
        }
    }
}

struct KillOnDrop(Child);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
