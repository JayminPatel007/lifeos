//! The end-to-end rig. A scenario boots the real stack with [`Stack`], drives
//! the client's real `App` in an `egui_kittest` harness, and saves screenshots
//! with [`shot`].

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use sqlx::{AssertSqlSafe, Connection, Executor, PgConnection};
use uuid::Uuid;

const POSTGRES: &str = "postgres://lifeos:lifeos@127.0.0.1:55432";
const POSTGRES_TIMEOUT: Duration = Duration::from_secs(30);
const SERVER_STARTUP_TIMEOUT: Duration = Duration::from_secs(30);
/// Overrides where the rig looks for the `server` binary.
const SERVER_BIN_ENV: &str = "LIFEOS_SERVER_BIN";

/// The `server` binary as its own process, on a fresh database in the compose
/// Postgres. Dropping it, also during a panic, kills the server and then drops
/// the database.
pub struct Stack {
    // Fields drop in order: the server goes before its database.
    server: Option<KillOnDrop>,
    addr: SocketAddr,
    _db: TestDatabase,
}

impl Stack {
    /// Waits for Postgres, creates `lifeos_e2e_<uuid>`, and starts the server
    /// on a free port.
    pub fn start() -> Stack {
        let bin = server_bin();
        let db = TestDatabase::create();
        let (server, addr) = spawn_server(&bin, &db.url());
        Stack {
            server: Some(server),
            addr,
            _db: db,
        }
    }

    /// The address the server bound.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Kills the server and waits for it to exit. The database stays.
    pub fn stop_server(&mut self) {
        self.server = None;
    }
}

/// Saves the harness's current frame as
/// `artifacts/e2e/<scenario>/<nn>-<name>.png` and returns the path. The first
/// shot of a scenario in this process empties the scenario's directory, and
/// `nn` counts up from 01.
pub fn shot<State>(harness: &mut Harness<'_, State>, scenario: &str, name: &str) -> PathBuf {
    static TAKEN: Mutex<Option<HashMap<String, u32>>> = Mutex::new(None);
    let dir = workspace_root().join("artifacts/e2e").join(scenario);
    let number = {
        let mut taken = TAKEN.lock().unwrap_or_else(|e| e.into_inner());
        let count = taken
            .get_or_insert_with(HashMap::new)
            .entry(scenario.to_owned())
            .or_insert(0);
        if *count == 0 {
            match fs::remove_dir_all(&dir) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => panic!("clear {}: {e}", dir.display()),
            }
        }
        *count += 1;
        *count
    };
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("create {}: {e}", dir.display()));
    let path = dir.join(format!("{number:02}-{name}.png"));
    harness
        .render()
        .unwrap_or_else(|e| panic!("render {name}: {e}"))
        .save(&path)
        .unwrap_or_else(|e| panic!("save {}: {e}", path.display()));
    path
}

/// Steps the harness until a widget whose label contains `text` appears.
/// Panics with the accessibility tree if it does not appear within `timeout`.
pub fn wait_for_label<State>(harness: &mut Harness<'_, State>, text: &str, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    loop {
        harness.step();
        if harness.query_by_label_contains(text).is_some() {
            return;
        }
        if Instant::now() >= deadline {
            panic!(
                "no label containing {text:?} within {timeout:?}:\n{:#?}",
                harness.root()
            );
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn server_bin() -> PathBuf {
    let bin = std::env::var_os(SERVER_BIN_ENV)
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace_root().join("target/debug/server"));
    assert!(
        bin.is_file(),
        "server binary not found at {}. Run `cargo build -p server` or \
         `scripts/e2e.sh <scenario>`, or set {SERVER_BIN_ENV}.",
        bin.display()
    );
    bin
}

fn spawn_server(bin: &Path, database_url: &str) -> (KillOnDrop, SocketAddr) {
    let mut child = Command::new(bin)
        .args(["serve", "--addr", "127.0.0.1:0"])
        .env("DATABASE_URL", database_url)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("spawn {}: {e}", bin.display()));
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
        .recv_timeout(SERVER_STARTUP_TIMEOUT)
        .expect("server exited or did not print `listening on` in time")
        .parse()
        .expect("server printed a socket address");
    (child, addr)
}

struct KillOnDrop(Child);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A database of its own for one scenario. Dropping it drops the database.
struct TestDatabase {
    name: String,
}

impl TestDatabase {
    fn create() -> Self {
        let name = format!("lifeos_e2e_{}", Uuid::new_v4().simple());
        let deadline = Instant::now() + POSTGRES_TIMEOUT;
        let create = format!("CREATE DATABASE \"{name}\"");
        // Retry until Postgres accepts connections. CREATE DATABASE either
        // succeeds or fails before it creates anything, so a retry is safe.
        while let Err(e) = admin_execute(create.clone()) {
            assert!(
                Instant::now() < deadline,
                "create database {name}: {e}. Is `docker compose up -d --wait` running?"
            );
            thread::sleep(Duration::from_millis(250));
        }
        TestDatabase { name }
    }

    fn url(&self) -> String {
        format!("{POSTGRES}/{}", self.name)
    }
}

impl Drop for TestDatabase {
    fn drop(&mut self) {
        let sql = format!("DROP DATABASE IF EXISTS \"{}\" WITH (FORCE)", self.name);
        if let Err(e) = admin_execute(sql) {
            eprintln!("could not drop e2e database {}: {e}", self.name);
        }
    }
}

/// Runs one statement on the compose database, on a runtime of its own so
/// the sync scenario code can call it. Database names come from a UUID, so
/// the SQL built from them is safe.
fn admin_execute(sql: String) -> Result<(), sqlx::Error> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let mut admin = PgConnection::connect(&format!("{POSTGRES}/lifeos")).await?;
        admin.execute(AssertSqlSafe(sql)).await?;
        admin.close().await
    })
}
