//! A server on a database of its own for one test, and `lifeos` run on it.

use std::io::{BufRead, BufReader, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::{
    CreateAspirationRequest, CreateGoalRequest, CreateProjectRequest, GoalStatus, ProjectStatus,
    SetGoalStatusRequest, SetProjectStatusRequest,
};
use serde_json::Value;
use sqlx::{AssertSqlSafe, Connection, Executor, PgConnection};
use tonic::transport::Channel;
use uuid::Uuid;

const POSTGRES: &str = "postgres://lifeos:lifeos@127.0.0.1:55432";
const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);

/// A Monday. Every command of a `LifeOs` takes it as today.
pub const TODAY: &str = "2027-01-11";
pub const YESTERDAY: &str = "2027-01-10";

/// One LifeOS for one test.
pub struct LifeOs {
    server: ServerProcess,
    database: TestDatabase,
}

impl LifeOs {
    pub async fn start() -> Self {
        let database = TestDatabase::create().await;
        LifeOs {
            server: ServerProcess::start(&database.url()),
            database,
        }
    }

    pub fn addr(&self) -> SocketAddr {
        self.server.addr
    }

    /// Runs `lifeos <args>` on this server and on `TODAY`.
    pub fn run(&self, args: &[&str]) -> Run {
        let addr = self.addr().to_string();
        lifeos(&[args, &["--server", &addr, "--today", TODAY]].concat())
    }

    /// As `run`, with `stdin` for the command to read.
    pub fn run_with_stdin(&self, args: &[&str], stdin: &str) -> Run {
        let addr = self.addr().to_string();
        let mut child = lifeos_command(&[args, &["--server", &addr, "--today", TODAY]].concat())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run lifeos");
        let mut pipe = child.stdin.take().expect("stdin is piped");
        pipe.write_all(stdin.as_bytes())
            .expect("lifeos reads stdin");
        drop(pipe);
        Run::of(child.wait_with_output().expect("lifeos exits"))
    }

    /// Runs `lifeos <args> --json`, which must succeed.
    pub fn json(&self, args: &[&str]) -> Value {
        let run = self.run(&[args, &["--json"]].concat());
        assert_eq!(run.exit, 0, "{run:?}");
        assert_eq!(run.stderr, "");
        serde_json::from_str(&run.stdout).expect("stdout is one JSON document")
    }

    /// Stops the server. Nothing listens on its address after that.
    pub fn stop(self) -> SocketAddr {
        self.addr()
    }

    pub fn lose_database(self) -> ServerProcess {
        drop(self.database);
        self.server
    }

    /// Runs `lifeos <args> --json`, and commits `change` after it read and
    /// before it saves, as another writer would. `change` must raise the
    /// version of the record. It holds the row that the save waits for.
    pub async fn run_while(&self, change: &'static str, args: &[&str]) -> Run {
        let connect = async || PgConnection::connect(&self.database.url()).await.unwrap();
        let (mut writer, mut watcher) = (connect().await, connect().await);
        writer.execute("BEGIN").await.unwrap();
        writer.execute(change).await.expect("the change is valid");

        let addr = self.addr().to_string();
        let args = [args, &["--json", "--server", &addr, "--today", TODAY]].concat();
        let args: Vec<_> = args.into_iter().map(str::to_owned).collect();
        let running =
            thread::spawn(move || lifeos(&args.iter().map(String::as_str).collect::<Vec<_>>()));
        let waits = "SELECT 1 FROM pg_stat_activity \
                     WHERE datname = current_database() AND wait_event_type = 'Lock'";
        while watcher.fetch_optional(waits).await.unwrap().is_none() {
            assert!(!running.is_finished(), "{:?}", running.join());
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        writer.execute("COMMIT").await.unwrap();
        running.join().expect("lifeos runs")
    }

    pub async fn channel(&self) -> Channel {
        Channel::from_shared(format!("http://{}", self.addr()))
            .expect("a socket address forms a valid URI")
            .connect()
            .await
            .expect("connect to server")
    }

    /// Stores an Active Goal, and returns its id.
    pub async fn create_goal(&self) -> String {
        let mut alignment = AlignmentServiceClient::new(self.channel().await);
        let aspiration_id = Uuid::new_v4().to_string();
        alignment
            .create_aspiration(CreateAspirationRequest {
                id: aspiration_id.clone(),
                title: "Health that lasts".into(),
                why: String::new(),
            })
            .await
            .expect("CreateAspiration succeeds");
        let id = Uuid::new_v4().to_string();
        alignment
            .create_goal(CreateGoalRequest {
                id: id.clone(),
                aspiration_id,
                title: "Run a 10K".into(),
                target: "2027-06-30".into(),
                created_on: "2027-01-04".into(),
                starts_on: None,
            })
            .await
            .expect("CreateGoal succeeds");
        alignment
            .set_goal_status(SetGoalStatusRequest {
                goal_id: id.clone(),
                status: GoalStatus::Active.into(),
            })
            .await
            .expect("SetGoalStatus succeeds");
        id
    }

    /// Stores an Active Project, and returns its id.
    pub async fn create_project(&self, goal_id: &str, title: &str) -> String {
        let mut alignment = AlignmentServiceClient::new(self.channel().await);
        let id = Uuid::new_v4().to_string();
        alignment
            .create_project(CreateProjectRequest {
                id: id.clone(),
                goal_id: goal_id.into(),
                title: title.into(),
                target: "2027-03-31".into(),
            })
            .await
            .expect("CreateProject succeeds");
        alignment
            .set_project_status(SetProjectStatusRequest {
                project_id: id.clone(),
                status: ProjectStatus::Active.into(),
            })
            .await
            .expect("SetProjectStatus succeeds");
        id
    }
}

/// What a person who ran `lifeos` got.
#[derive(Debug)]
pub struct Run {
    pub exit: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Run {
    pub fn of(output: Output) -> Self {
        Run {
            exit: output.status.code().expect("lifeos exits by itself"),
            stdout: String::from_utf8(output.stdout).expect("stdout is UTF-8"),
            stderr: String::from_utf8(output.stderr).expect("stderr is UTF-8"),
        }
    }

    /// The error of a failed run with `--json`, which leaves stdout empty.
    pub fn error(&self) -> Value {
        assert_eq!(self.stdout, "", "{self:?}");
        let mut document: Value =
            serde_json::from_str(&self.stderr).expect("stderr is one JSON document");
        document["error"].take()
    }
}

pub fn lifeos(args: &[&str]) -> Run {
    Run::of(lifeos_command(args).output().expect("run lifeos"))
}

/// Away from the folder of the user's own `lifeos`.
pub fn undo_folder() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("undo")
}

/// Runs the `lifeos` that `LIFEOS_BIN` names, such as an older release, or else this build's.
pub fn lifeos_command(args: &[&str]) -> Command {
    let binary =
        std::env::var_os("LIFEOS_BIN").unwrap_or_else(|| env!("CARGO_BIN_EXE_lifeos").into());
    let mut command = Command::new(binary);
    command
        .args(args)
        .env("LIFEOS_UNDO_DIR", undo_folder())
        // No test finds the socket files of an installed LifeOS.
        .env("HOME", "/nonexistent")
        .stdin(Stdio::null());
    command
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

/// The `server` binary as a child process. Dropping it stops the server.
pub struct ServerProcess {
    child: Child,
    pub addr: SocketAddr,
}

impl ServerProcess {
    fn start(database_url: &str) -> Self {
        let mut child = Command::new(server_binary())
            .args(["serve", "--addr", "127.0.0.1:0"])
            .env("DATABASE_URL", database_url)
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn server binary");
        let stdout = child.stdout.take().expect("server stdout is piped");
        let mut server = ServerProcess {
            child,
            addr: ([127, 0, 0, 1], 0).into(),
        };
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(addr) = line.strip_prefix("listening on ") {
                    let _ = tx.send(addr.to_owned());
                }
            }
        });
        server.addr = rx
            .recv_timeout(STARTUP_TIMEOUT)
            .expect("server exited or did not print `listening on` in time")
            .parse()
            .expect("server printed a socket address");
        server
    }
}

impl Drop for ServerProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// `LIFEOS_SERVER_BIN`, or else the `server` beside the `lifeos` under test.
fn server_binary() -> PathBuf {
    let path = std::env::var_os("LIFEOS_SERVER_BIN").map_or_else(
        || Path::new(env!("CARGO_BIN_EXE_lifeos")).with_file_name("server"),
        PathBuf::from,
    );
    assert!(
        path.is_file(),
        "there is no server at {}. Run `cargo build -p server` first, or set LIFEOS_SERVER_BIN",
        path.display()
    );
    path
}
