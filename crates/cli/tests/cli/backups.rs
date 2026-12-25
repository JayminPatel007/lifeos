//! `lifeos backup` against a made-up menu bar program, on a socket file in a
//! home folder of its own. The real one asks a person before it restores.

use std::fs;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use proto::lifeos::v1 as pb;
use proto::lifeos::v1::backup_service_server::{BackupService, BackupServiceServer};
use proto::lifeos::v1::restore_backup_request::Source;
use serde_json::{Value, json};
use tokio_stream::wrappers::UnixListenerStream;
use tonic::{Request, Response, Status};
use uuid::Uuid;

use crate::rig::{Run, lifeos, lifeos_command};

const ADDR: &str = "127.0.0.1:6000";
const BUSY: &str = "LifeOS is restoring a backup. Try again when it is done";

/// A home folder that is removed at the end. Its path is short, because the
/// path of a socket has at most 103 bytes.
struct Home(PathBuf);

impl Home {
    fn new() -> Self {
        let name = Uuid::new_v4().simple().to_string();
        let home = Home(Path::new("/tmp").join(format!("lifeos-{}", &name[..8])));
        fs::create_dir_all(home.socket(ADDR).parent().unwrap()).unwrap();
        home
    }

    fn socket(&self, addr: &str) -> PathBuf {
        let name = addr.replace(':', "-");
        (self.0).join(format!(
            "Library/Application Support/LifeOS/sockets/{name}.sock"
        ))
    }

    fn run(&self, args: &[&str]) -> Run {
        Run::of(self.command(args).output().unwrap())
    }

    fn command(&self, args: &[&str]) -> std::process::Command {
        let mut command = lifeos_command(args);
        command.env("HOME", &self.0);
        command.env("LIFEOS_UNDO_DIR", self.0.join("undo"));
        command
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// What the made-up program has, and what it says to a new backup or a restore.
#[derive(Clone)]
struct Menu {
    backups: Vec<pb::Backup>,
    created: Result<pb::Backup, Status>,
    restored: Result<pb::RestoreBackupResponse, Status>,
    asked: Arc<Mutex<Vec<Source>>>,
}

#[tonic::async_trait]
impl BackupService for Menu {
    async fn list_backups(
        &self,
        _: Request<pb::ListBackupsRequest>,
    ) -> Result<Response<pb::ListBackupsResponse>, Status> {
        let backups = self.backups.clone();
        Ok(Response::new(pb::ListBackupsResponse { backups }))
    }

    async fn create_backup(
        &self,
        _: Request<pb::CreateBackupRequest>,
    ) -> Result<Response<pb::CreateBackupResponse>, Status> {
        let backup = Some(self.created.clone()?);
        Ok(Response::new(pb::CreateBackupResponse { backup }))
    }

    async fn restore_backup(
        &self,
        request: Request<pb::RestoreBackupRequest>,
    ) -> Result<Response<pb::RestoreBackupResponse>, Status> {
        let source = request.into_inner().source.expect("a source");
        self.asked.lock().unwrap().push(source);
        let reply = self.restored.clone()?;
        // As long as a quick person takes
        tokio::time::sleep(Duration::from_millis(500)).await;
        Ok(Response::new(reply))
    }
}

impl Menu {
    fn new() -> Self {
        Menu {
            backups: vec![
                backup("20261226-091200-daily", "2026-12-26T09:12:00+01:00", 60_075),
                backup(
                    "20261225-200700-before-1.7.0",
                    "2026-12-25T20:07:00+01:00",
                    5_400_000,
                ),
                backup("20261225-091100-daily", "2026-12-25T09:11:00+01:00", 57_000),
            ],
            created: Ok(backup(
                "20261226-154500-manual",
                "2026-12-26T15:45:00+01:00",
                60_100,
            )),
            restored: Ok(pb::RestoreBackupResponse {
                cancelled: false,
                before_restore: Some(backup(
                    "20261226-154500-before-restore",
                    "2026-12-26T15:45:00+01:00",
                    60_100,
                )),
            }),
            asked: Arc::default(),
        }
    }

    /// Answers for the LifeOS at `ADDR`.
    fn listen(&self) -> Home {
        let home = Home::new();
        self.listen_at(&home, ADDR);
        home
    }

    fn listen_at(&self, home: &Home, addr: &str) {
        let socket = tokio::net::UnixListener::bind(home.socket(addr)).unwrap();
        let server = tonic::transport::Server::builder()
            .add_service(BackupServiceServer::new(self.clone()))
            .serve_with_incoming(UnixListenerStream::new(socket));
        tokio::spawn(server);
    }

    fn asked(&self) -> Vec<Source> {
        self.asked.lock().unwrap().clone()
    }
}

/// The reason is the end of the id, after the day and the time.
fn backup(id: &str, made_at: &str, bytes: i64) -> pb::Backup {
    pb::Backup {
        id: id.to_owned(),
        made_at: made_at.to_owned(),
        reason: id[16..].to_owned(),
        bytes,
    }
}

fn at<'a>(args: &[&'a str]) -> Vec<&'a str> {
    [args, &["--server", ADDR]].concat()
}

fn json(run: &Run) -> Value {
    assert_eq!((run.exit, run.stderr.as_str()), (0, ""), "{run:?}");
    serde_json::from_str(&run.stdout).expect("stdout is one JSON document")
}

fn error_of(run: &Run, exit: i32, code: &str) -> String {
    assert_eq!(run.exit, exit, "{run:?}");
    let error = run.error();
    assert_eq!(error["code"], code, "{error}");
    error["message"].as_str().unwrap().to_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn list_has_every_backup() {
    let home = Menu::new().listen();

    let text = home.run(&at(&["backup", "list"]));
    assert_eq!((text.exit, text.stderr.as_str()), (0, ""));
    assert_eq!(
        text.stdout,
        "20261226-091200-daily         2026-12-26 09:12  61 KB\n\
         20261225-200700-before-1.7.0  2026-12-25 20:07  5.4 MB\n\
         20261225-091100-daily         2026-12-25 09:11  57 KB\n"
    );

    let listed = json(&home.run(&at(&["backup", "list", "--json"])));
    assert_eq!(listed["schema_version"], 1);
    assert_eq!(listed["backups"].as_array().unwrap().len(), 3);
    assert_eq!(
        listed["backups"][0],
        json!({
            "id": "20261226-091200-daily",
            "made_at": "2026-12-26T09:12:00+01:00",
            "reason": "daily",
            "bytes": 60_075,
        })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_list_without_backups_says_how_to_make_one() {
    let mut menu = Menu::new();
    menu.backups.clear();
    let home = menu.listen();

    let text = home.run(&at(&["backup", "list"])).stdout;
    assert!(text.contains("lifeos backup create"), "{text}");
    let listed = json(&home.run(&at(&["backup", "list", "--json"])));
    assert_eq!(listed, json!({ "schema_version": 1, "backups": [] }));
}

#[tokio::test(flavor = "multi_thread")]
async fn create_says_what_it_made() {
    let home = Menu::new().listen();

    let text = home.run(&at(&["backup", "create"]));
    assert_eq!(
        text.stdout,
        "Backed up LifeOS as 20261226-154500-manual, 61 KB.\n"
    );
    assert_eq!(
        json(&home.run(&at(&["backup", "create", "--json"]))),
        json!({
            "schema_version": 1,
            "backup": {
                "id": "20261226-154500-manual",
                "made_at": "2026-12-26T15:45:00+01:00",
                "reason": "manual",
                "bytes": 60_100,
            }
        })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn restore_takes_the_start_of_an_id() {
    let menu = Menu::new();
    let home = menu.listen();

    let text = home.run(&at(&["backup", "restore", "20261226-0912"]));
    assert_eq!(text.exit, 0, "{text:?}");
    assert_eq!(text.stderr, "Answer the question on your screen.\n");
    assert_eq!(
        text.stdout,
        "LifeOS is back to 2026-12-26 09:12. How it was before is \
         20261226-154500-before-restore.\n"
    );

    let restored = json(&home.run(&at(&["backup", "restore", "20261226", "--json"])));
    assert_eq!(
        restored,
        json!({
            "schema_version": 1,
            "backup": {
                "id": "20261226-091200-daily",
                "made_at": "2026-12-26T09:12:00+01:00",
                "reason": "daily",
                "bytes": 60_075,
            },
            "file": null,
            "before_restore": {
                "id": "20261226-154500-before-restore",
                "made_at": "2026-12-26T15:45:00+01:00",
                "reason": "before-restore",
                "bytes": 60_100,
            },
        })
    );
    assert_eq!(
        menu.asked(),
        vec![Source::Id("20261226-091200-daily".to_owned()); 2]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn restore_takes_a_file_by_its_whole_path() {
    let menu = Menu::new();
    let home = menu.listen();
    let file = home.0.canonicalize().unwrap().join("from my old mac.dump");
    fs::write(&file, "a dump").unwrap();
    let path = file.to_str().unwrap();

    let args = at(&["backup", "restore", "--file", "from my old mac.dump"]);
    let run = Run::of(home.command(&args).current_dir(&home.0).output().unwrap());

    assert!(
        (run.stdout).starts_with(&format!("LifeOS is back to {path}. ")),
        "{run:?}"
    );
    assert_eq!(menu.asked(), [Source::Path(path.to_owned())]);
    let restored = json(&home.run(&at(&["backup", "restore", "--file", path, "--json"])));
    assert_eq!(
        (&restored["backup"], &restored["file"]),
        (&json!(null), &json!(path))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn cancel_changes_nothing_and_is_no_success() {
    let mut menu = Menu::new();
    menu.restored = Ok(pb::RestoreBackupResponse {
        cancelled: true,
        before_restore: None,
    });
    let home = menu.listen();

    let run = home.run(&at(&["backup", "restore", "20261226", "--json"]));

    let message = error_of(&run, 4, "cancelled");
    assert!(message.contains("Nothing changed"), "{message}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_id_never_asks_on_the_screen() {
    let menu = Menu::new();
    let home = menu.listen();

    let none = home.run(&at(&["backup", "restore", "20270101", "--json"]));
    let message = error_of(&none, 4, "not_found");
    assert!(message.contains("lifeos backup list"), "{message}");

    let several = home.run(&at(&["backup", "restore", "20261225", "--json"]));
    assert_eq!(several.exit, 4);
    let error = several.error();
    assert_eq!(error["code"], "ambiguous");
    assert_eq!(
        error["matches"],
        json!([
            { "id": "20261225-200700-before-1.7.0", "title": "2026-12-25 20:07, before-1.7.0" },
            { "id": "20261225-091100-daily", "title": "2026-12-25 09:11, daily" },
        ])
    );
    assert_eq!(menu.asked(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refusal_has_the_words_of_the_menu() {
    let mut menu = Menu::new();
    menu.created = Err(Status::failed_precondition(BUSY));
    menu.restored = Err(Status::failed_precondition(BUSY));
    let home = menu.listen();

    for args in [
        &["backup", "create"] as &[&str],
        &["backup", "restore", "20261226"],
    ] {
        let run = home.run(&at(&[args, &["--json"]].concat()));
        assert_eq!(error_of(&run, 4, "refused"), BUSY);
    }
    let text = home.run(&at(&["backup", "restore", "20261226"]));
    assert_eq!(text.stderr, format!("error: {BUSY}\n"));
}

#[tokio::test(flavor = "multi_thread")]
async fn no_backup_command_replaces_the_last_change() {
    let home = Menu::new().listen();
    let kept = home.0.join("undo/127.0.0.1-6000.json");
    fs::create_dir(home.0.join("undo")).unwrap();
    fs::write(&kept, "the last change").unwrap();
    let run = |args: &[&str]| assert_eq!(home.run(&at(args)).exit, 0, "{args:?}");

    run(&["backup", "list"]);
    run(&["backup", "create"]);
    assert_eq!(fs::read_to_string(&kept).unwrap(), "the last change");

    // The menu bar program deletes it during a restore.
    fs::remove_file(&kept).unwrap();
    run(&["backup", "restore", "20261226"]);
    assert!(!kept.exists());
    let undo = home.run(&at(&["undo", "--json"]));
    let message = error_of(&undo, 4, "refused");
    assert!(message.contains("since a backup was restored"), "{message}");
}

#[tokio::test(flavor = "multi_thread")]
async fn each_lifeos_has_its_own_program() {
    let home = Home::new();
    for (addr, id) in [
        ("127.0.0.1:50151", "20261226-000000-daily"),
        ("127.0.0.1:50152", "20261226-111111-daily"),
    ] {
        let mut menu = Menu::new();
        menu.backups = vec![backup(id, "2026-12-26T09:12:00+01:00", 1)];
        menu.listen_at(&home, addr);
    }
    let first = |flags: &[&str]| {
        let listed = json(&home.run(&[&["backup", "list", "--json"], flags].concat()));
        listed["backups"][0]["id"].as_str().unwrap().to_owned()
    };

    assert_eq!(first(&["--prod"]), "20261226-000000-daily");
    assert_eq!(
        first(&["--server", "127.0.0.1:50151"]),
        "20261226-000000-daily"
    );
    assert_eq!(
        first(&["--server", "127.0.0.1:50152"]),
        "20261226-111111-daily"
    );
}

#[test]
fn development_has_no_backups() {
    for args in crate::failures::COMMANDS
        .iter()
        .filter(|args| args[0] == "backup")
    {
        let run = lifeos(&[args, &["--dev", "--json"] as &[&str]].concat());

        let message = error_of(&run, 4, "refused");
        assert!(message.contains("development has no backups"), "{message}");
    }
}

/// As with an older LifeOS, which makes no socket file, and after the program
/// behind the icon stopped, which leaves one.
#[test]
fn nobody_there_is_unreachable_at_once() {
    let older = Home::new();
    let stopped = Home::new();
    drop(UnixListener::bind(stopped.socket(ADDR)).unwrap());
    assert!(stopped.socket(ADDR).exists());
    // macOS checks a new program when it runs first, which can take a second.
    lifeos(&["--version"]);

    for home in [&older, &stopped] {
        for command in [&["list"] as &[&str], &["create"], &["restore", "20261226"]] {
            let started = Instant::now();
            let run = home.run(&at(&[&["backup"], command, &["--json"]].concat()));

            let message = error_of(&run, 3, "unreachable");
            assert!(
                message.contains(ADDR) && message.contains("menu bar"),
                "{message}"
            );
            assert!(started.elapsed() < Duration::from_secs(1));
            let text = home.run(&at(&[&["backup"], command].concat()));
            assert!(!text.stderr.contains("on your screen"), "{text:?}");
        }
    }
}

/// The program can be stopped while it is at it.
#[tokio::test(flavor = "multi_thread")]
async fn what_got_no_answer_may_have_landed() {
    let mut menu = Menu::new();
    menu.created = Err(Status::unavailable("gone"));
    menu.restored = Err(Status::unavailable("gone"));
    let home = menu.listen();

    for (args, says) in [
        (
            &["backup", "create"] as &[&str],
            "whether it made the backup",
        ),
        (&["backup", "restore", "20261226"], "how the restore ended"),
    ] {
        let run = home.run(&at(&[args, &["--json"]].concat()));
        let message = error_of(&run, 3, "unreachable");
        assert!(message.contains(says), "{message}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_that_hangs_is_unreachable() {
    let home = Home::new();
    let _silent = UnixListener::bind(home.socket(ADDR)).unwrap();

    let run = (home.command(&at(&["backup", "list", "--json"])))
        .stdin(Stdio::null())
        .output()
        .unwrap();

    let message = error_of(&Run::of(run), 3, "unreachable");
    assert!(message.contains("within 2 seconds"), "{message}");
}
