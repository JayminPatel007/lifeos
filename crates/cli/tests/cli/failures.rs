use std::net::TcpListener;
use std::thread;
use std::time::{Duration, Instant};

use crate::rig::{LifeOs, TODAY, lifeos};

/// Each command, with arguments that are right.
const COMMANDS: &[&[&str]] = &[&["status"], &["today"]];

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
    for args in [&[] as &[&str], &["--server", "127.0.0.1:1"]] {
        let run = lifeos(args);

        assert_eq!(run.exit, 2);
        assert_eq!(run.stdout, "");
        assert!(run.stderr.contains("Commands:"), "{run:?}");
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
