use std::net::TcpListener;
use std::thread;
use std::time::{Duration, Instant};

use uuid::Uuid;

use crate::rig::{LifeOs, TODAY, lifeos};

/// Each command, with arguments that are right. `coverage` checks that none
/// is missing.
pub const COMMANDS: &[&[&str]] = &[
    &["status"],
    &["today"],
    &["projects"],
    &["action", "add", "Buy milk"],
    &["action", "complete", ID],
    &["action", "reopen", ID],
    &["action", "move", ID, "--to", "tomorrow"],
    &["action", "drop", ID],
    &["action", "list", "--from", TODAY],
    &["action", "rename", ID, "Buy oat milk"],
    &["action", "priority", ID, "p1"],
    &["action", "time", ID, "15:30"],
    &["action", "link", ID, "--no-project"],
    &["action", "neurobit", ID, "--no-neurobit"],
    &["routine", "add-today", ID],
    &["day", "show"],
    &["day", "star", ID],
    &["day", "unstar", ID],
    &["day", "reflect", "--reflection", "- Ran before work"],
];
const ID: &str = "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71";

#[test]
fn a_wrong_choice_of_server_exits_2_and_calls_none() {
    let server = TcpListener::bind("127.0.0.1:0").expect("listen");
    server.set_nonblocking(true).expect("do not wait for calls");
    let addr = server.local_addr().unwrap().to_string();

    for flags in [
        &[] as &[&str],
        &["--server", &addr, "--dev"],
        &["--today", TODAY],
    ] {
        for command in COMMANDS {
            let run = lifeos(&[command, flags, &["--json"]].concat());

            assert_eq!(run.exit, 2, "{run:?}");
            assert_eq!(run.error()["code"], "usage");
        }
    }
    let twice = lifeos(&["--server", &addr, "today", "--server", &addr]);
    assert_eq!(twice.exit, 2, "{twice:?}");
    assert!(server.accept().is_err(), "a command called the server");
}

#[test]
fn a_wrong_argument_says_what_to_type() {
    for (args, says) in [
        (&["action", "add", "Buy", "milk"] as &[&str], "quotes"),
        (&["action", "add", " "], "Title is required"),
        (
            &["action", "add", "Buy milk", "--do", "friday"],
            "2027-01-31",
        ),
        (
            &["action", "add", "Buy milk", "--priority", "p5"],
            "reminder",
        ),
        (&["action", "drop", "0198b1c2"], "full id"),
        (&["action", "move", ID], "--to"),
        (&["action", "time", ID], "HH:MM"),
        (&["action", "time", ID, "9:30"], "15:30"),
        (&["action", "time", ID, "09:30", "--no-time"], "--no-time"),
        (&["action", "link", ID], "--project"),
        (&["action", "neurobit", ID], "NEUROBIT"),
        (&["day", "reflect"], "--reflection"),
        (
            &["day", "reflect", "--reflection", "--append"],
            "right after",
        ),
        (
            &["day", "reflect", "--reflection-file", "no/such"],
            "no/such",
        ),
        // The tests give no stdin, as when a program before a pipe fails.
        (
            &["day", "reflect", "--reflection-file", "-"],
            "stdin is empty",
        ),
    ] {
        let run = lifeos(&[args, &["--server", "127.0.0.1:1"]].concat());

        assert_eq!((run.exit, run.stdout.as_str()), (2, ""));
        assert!(run.stderr.contains(says), "{run:?}");
    }
}

/// An add that got no answer may have landed, so its id is what a retry needs.
#[test]
fn an_add_without_an_answer_tells_its_id() {
    let silent = TcpListener::bind("127.0.0.1:0").expect("listen");
    let addr = silent.local_addr().unwrap().to_string();
    let add = ["action", "add", "Buy milk", "--server", &addr];

    let own = lifeos(&[&add as &[&str], &["--id", ID, "--json"]].concat());
    assert_eq!(own.exit, 3);
    assert_eq!(own.error()["action_id"], ID);

    let made = lifeos(&[&add as &[&str], &["--json"]].concat()).error();
    let id = made["action_id"].as_str().unwrap();
    assert!(Uuid::parse_str(id).is_ok(), "{made}");
    let retry = format!("--id {id}");
    assert!(made["message"].as_str().unwrap().contains(&retry), "{made}");

    let text = lifeos(&add);
    assert_eq!(text.exit, 3);
    assert!(text.stderr.contains("--id "), "{text:?}");
}

#[test]
fn wrong_arguments_are_a_json_error_with_json() {
    let run = lifeos(&["--json", "today", "--server", "localhost:5"]);

    assert_eq!(run.exit, 2);
    let error = run.error();
    assert_eq!(error["code"], "usage");
    assert!(
        error["message"]
            .as_str()
            .unwrap()
            .contains("127.0.0.1:50051"),
        "{error}"
    );
}

#[test]
fn no_command_prints_the_help_and_exits_2() {
    let addr = ["--server", "127.0.0.1:1"];
    for (args, listed) in [
        (&[] as &[&str], "today"),
        (&addr, "today"),
        (&["action"], "complete"),
        (&["action", addr[0], addr[1]], "complete"),
    ] {
        let run = lifeos(args);

        assert_eq!(run.exit, 2);
        assert_eq!(run.stdout, "");
        assert!(run.stderr.contains("Commands:"), "{run:?}");
        assert!(run.stderr.contains(listed), "{run:?}");
    }
}

#[test]
fn help_and_version_need_no_server() {
    for args in [&["--help"], &["--version"]] {
        let run = lifeos(args);

        assert_eq!(run.exit, 0);
        assert!(run.stdout.contains("lifeos"), "{run:?}");
        assert_eq!(run.stderr, "");
    }
}

#[tokio::test]
async fn every_command_is_unreachable_with_the_server_stopped() {
    let addr = LifeOs::start().await.stop();

    every_command_is_unreachable(&addr.to_string());
}

#[test]
fn every_command_is_unreachable_when_the_server_never_answers() {
    // The system accepts the connection, and nothing reads from it.
    let silent = TcpListener::bind("127.0.0.1:0").expect("listen");

    every_command_is_unreachable(&silent.local_addr().unwrap().to_string());
}

fn every_command_is_unreachable(addr: &str) {
    thread::scope(|scope| {
        for command in COMMANDS {
            scope.spawn(move || {
                let started = Instant::now();
                let run = lifeos(&[command, &["--json", "--server", addr] as &[&str]].concat());

                assert_eq!(run.exit, 3, "{run:?}");
                assert!(started.elapsed() < Duration::from_secs(3), "{command:?}");
                assert_eq!(run.error()["code"], "unreachable");

                let text = lifeos(&[command, &["--server", addr] as &[&str]].concat());
                assert_eq!((text.exit, text.stdout.as_str()), (3, ""));
                assert!(text.stderr.contains(addr), "{text:?}");
            });
        }
    });
}
