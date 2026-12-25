//! The real `server` binary and a fresh database for one test, shared by
//! every integration test in this crate.

use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::cycle_service_client::CycleServiceClient;
use proto::lifeos::v1::tracked_value::Value;
use proto::lifeos::v1::tracker_kind::Kind;
use proto::lifeos::v1::{
    CreateAspirationRequest, CreateGoalRequest, CreateProjectRequest, DefineTrackerRequest,
    RecordValueRequest, SaveTrackerRequest, TrackedValue, Tracker, TrackerEntry, TrackerKind,
};
use sqlx::{AssertSqlSafe, Connection, Executor, PgConnection};
use tonic::transport::Channel;
use uuid::Uuid;

const POSTGRES: &str = "postgres://lifeos:lifeos@127.0.0.1:55432";
const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);

/// A database of its own for one test. Dropping it drops the database.
pub struct TestDatabase {
    name: String,
}

impl TestDatabase {
    pub async fn create() -> Self {
        let name = format!("lifeos_test_{}", Uuid::new_v4().simple());
        admin_execute(format!("CREATE DATABASE \"{name}\""))
            .await
            .expect("create a test database; is `docker compose up -d --wait` running?");
        TestDatabase { name }
    }

    pub fn url(&self) -> String {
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

/// The `server` binary as a child process, listening on `addr`. It is the one
/// that `LIFEOS_SERVER_BIN` names, such as an older release, or else this build's.
pub struct ServerProcess {
    _child: KillOnDrop,
    pub addr: SocketAddr,
}

impl ServerProcess {
    pub fn start(database_url: &str) -> Self {
        let binary = std::env::var_os("LIFEOS_SERVER_BIN")
            .unwrap_or_else(|| env!("CARGO_BIN_EXE_server").into());
        let mut child = Command::new(binary)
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

/// Stores one Life Aspiration and Goal, and a Project under it for each title,
/// through the gRPC client. Returns the project ids in title order.
#[allow(dead_code, reason = "only the tests that link Actions call it")]
pub async fn create_projects(addr: SocketAddr, titles: &[&str]) -> Vec<String> {
    let mut alignment = AlignmentServiceClient::connect(format!("http://{addr}"))
        .await
        .expect("connect to server");
    let aspiration_id = Uuid::now_v7().to_string();
    alignment
        .create_aspiration(CreateAspirationRequest {
            id: aspiration_id.clone(),
            title: "Health that lasts".into(),
            why: String::new(),
        })
        .await
        .expect("CreateAspiration succeeds");
    let goal_id = Uuid::now_v7().to_string();
    alignment
        .create_goal(CreateGoalRequest {
            id: goal_id.clone(),
            aspiration_id,
            title: "Run a 10K".into(),
            target: "2027-06-30".into(),
            created_on: "2027-01-04".into(),
            starts_on: None,
        })
        .await
        .expect("CreateGoal succeeds");
    let mut ids = Vec::with_capacity(titles.len());
    for title in titles {
        let id = Uuid::now_v7().to_string();
        alignment
            .create_project(CreateProjectRequest {
                id: id.clone(),
                goal_id: goal_id.clone(),
                title: (*title).into(),
                target: "2027-03-31".into(),
            })
            .await
            .expect("CreateProject succeeds");
        ids.push(id);
    }
    ids
}

/// Defines a Tracker named `name` through the gRPC client.
#[allow(dead_code, reason = "only the roll-up tests define Trackers")]
pub async fn define_tracker(
    cycles: &mut CycleServiceClient<Channel>,
    name: &str,
    kind: Kind,
) -> Tracker {
    cycles
        .define_tracker(DefineTrackerRequest {
            id: Uuid::now_v7().to_string(),
            name: name.into(),
            kind: Some(TrackerKind { kind: Some(kind) }),
        })
        .await
        .expect("DefineTracker succeeds")
        .into_inner()
        .tracker
        .unwrap()
}

/// Records `value` for `tracker` on `on`, that day being today, so it is
/// never a future day. Returns the entry as the server stored it.
#[allow(dead_code, reason = "only the roll-up tests record values")]
pub async fn record_value(
    cycles: &mut CycleServiceClient<Channel>,
    tracker: &Tracker,
    on: &str,
    value: Value,
) -> TrackerEntry {
    cycles
        .record_value(RecordValueRequest {
            tracker_id: tracker.id.clone(),
            on: on.into(),
            value: Some(TrackedValue { value: Some(value) }),
            today: on.into(),
        })
        .await
        .expect("RecordValue succeeds")
        .into_inner()
        .entry
        .unwrap()
}

/// Archives `tracker`, read at its current version.
#[allow(dead_code, reason = "only the roll-up tests archive Trackers")]
pub async fn archive_tracker(cycles: &mut CycleServiceClient<Channel>, tracker: &Tracker) {
    cycles
        .save_tracker(SaveTrackerRequest {
            id: tracker.id.clone(),
            name: tracker.name.clone(),
            archived: true,
            position: 0,
            expected_version: tracker.version,
        })
        .await
        .expect("SaveTracker archives");
}
