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
    &["undo"],
    &["action", "add", "Buy milk"],
    &["action", "complete", ID],
    &["action", "reopen", ID],
    &["action", "move", ID, "--to", "tomorrow"],
    &["action", "move", "--backlog", "--to", "today"],
    &["action", "drop", ID],
    &["action", "list", "--from", TODAY],
    &["action", "show", ID],
    &["action", "rename", ID, "Buy oat milk"],
    &["action", "priority", ID, "p1"],
    &["action", "time", ID, "15:30"],
    &["action", "note", ID, "- Ask about pricing"],
    &["action", "link", ID, "--no-project"],
    &["action", "neurobit", ID, "--no-neurobit"],
    &["action", "person", ID, "--no-person"],
    &["action", "deadline", ID, "--no-deadline"],
    &["action", "wait", ID],
    &["action", "resume", ID],
    &["aspiration", "list"],
    &["aspiration", "show", ID],
    &["aspiration", "create", "Health that lasts"],
    &["aspiration", "status", ID, "inactive"],
    &["goal", "list", "--status", "active"],
    &["goal", "show", ID],
    &[
        "goal",
        "create",
        "Run a 10K",
        "--aspiration",
        ID,
        "--target",
        TODAY,
    ],
    &["goal", "edit", ID, "--title", "Run a half marathon"],
    &["goal", "status", ID, "not-started"],
    &["goal", "tracker", ID, "--no-tracker"],
    &["project", "list", "--goal", ID],
    &["project", "show", ID],
    &[
        "project",
        "create",
        "Build a base",
        "--goal",
        ID,
        "--target",
        TODAY,
    ],
    &["project", "edit", ID, "--target", TODAY],
    &["project", "status", ID, "on-hold"],
    &["routine", "list"],
    &["routine", "show", ID],
    &[
        "routine",
        "create",
        "Morning run",
        "--goal",
        ID,
        "--no-days",
    ],
    &["routine", "edit", ID, "--days", "mon,wed"],
    &["routine", "pause", ID],
    &["routine", "resume", ID],
    &["routine", "drop", ID],
    &["routine", "add-today", ID],
    &["pillars", "show"],
    &["pillars", "edit", "--pillar", "Health"],
    &["principles", "show"],
    &["principles", "edit", "--text", "- Tell the truth"],
    &["day", "show"],
    &["day", "star", ID],
    &["day", "unstar", ID],
    &["day", "reflect", "--reflection", "- Ran before work"],
    &["duo-cycle", "list"],
    &["duo-cycle", "show"],
    &["duo-cycle", "create", "--start", TODAY, "--priority", "Run"],
    &["duo-cycle", "move", "--on", "+60d", "--to", "2027-03-15"],
    &["duo-cycle", "remove", "--on", "+60d"],
    &["duo-cycle", "priority", "add", "Run"],
    &["duo-cycle", "priority", "edit", "1", "--title", "Run"],
    &["duo-cycle", "priority", "remove", "1"],
    &["duo-cycle", "priority", "achieve", "1"],
    &["duo-cycle", "priority", "unachieve", "1"],
    &["duo-cycle", "review", "show"],
    &["duo-cycle", "review", "edit", "--notes", "- Rest more"],
    &["duo-cycle", "review", "complete"],
    &["duo-cycle", "review", "reopen"],
    &["weekly-review", "show"],
    &["weekly-review", "check", "pillars"],
    &["weekly-review", "uncheck", "pillars"],
    &["weekly-review", "edit", "--notes", "- Rest more"],
    &["weekly-review", "complete"],
    &["weekly-review", "reopen"],
    &["annual-review", "show"],
    &["annual-review", "edit", "2026", "--lessons", "- Rest more"],
    &["annual-review", "complete"],
    &["annual-review", "reopen"],
    &["tracker", "list"],
    &["tracker", "create", "Ran", "--kind", "yes-no"],
    &["tracker", "rename", ID, "Rest"],
    &["tracker", "move", ID, "1"],
    &["tracker", "archive", ID],
    &["tracker", "restore", ID],
    &["tracker", "record", ID, "-2"],
    &["tracker", "clear", ID],
    &["tracker", "values", "--from", TODAY, "--to", TODAY],
    &["tracker", "summary", "--from", TODAY, "--to", TODAY],
    // Knowledge
    &["search", "Sleep"],
    &["topic", "list"],
    &["topic", "show", ID],
    &["topic", "create", "Running"],
    &["topic", "edit", ID, "--description", "- Races"],
    &["action", "topics", ID, "--topic", ID],
    &["goal", "topics", ID, "--add-topic", ID],
    &["neurobit", "list", "--kind", "media"],
    &["neurobit", "show", ID],
    &["neurobit", "create", "Why We Sleep", "--kind", "media"],
    &["neurobit", "edit", ID, "--no-url"],
    &["neurobit", "stage", ID, "completed"],
    &["neurobit", "rate", ID, "4"],
    &["person", "list"],
    &["person", "show", ID],
    &["person", "create", "Ana Silva"],
    &["person", "edit", ID, "--add-topic", ID],
    &["interaction", "list"],
    &["interaction", "add", ID, "--note", "Called"],
    &["interaction", "edit", ID, "--on", "today"],
    &["notable", "list"],
    &["notable", "mark", "action", ID],
    &["notable", "edit", ID, "--note", "It helped"],
    &["notable", "unmark", ID],
    &["backup", "list"],
    &["backup", "create"],
    &["backup", "restore", "20261226-0912"],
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

const LONG_TITLE: &str = "A Topic title of more than sixty characters, which is too long for one";

#[test]
fn a_wrong_argument_says_what_to_type() {
    for (args, says) in [
        (&["add", "Buy milk"] as &[&str], "use lifeos action add\n"),
        (&["done", ID], "use lifeos action complete\n"),
        (&["star", ID], "tip: use lifeos day star\n"),
        (&["action", "star", ID], "use lifeos day star\n"),
        (&["pause", ID], "use lifeos routine pause\n"),
        (&["tody"], "'today'"),
        (&["action", "add", "Buy", "milk"], "quotes"),
        (&["action", "move", ID, "2027-02-01"], "such as --to"),
        (
            &["action", "complete", ID, "monday"],
            "such as --to or --on",
        ),
        (
            &["action", "add", "Buy milk", "--date", "today"],
            "lists its flags",
        ),
        (
            &["action", "add", "Buy milk", "--priorty", "p1"],
            "'--priority'",
        ),
        (&["action", "add", " "], "Title is required"),
        (
            &["action", "add", "Buy milk", "--do", "soon"],
            "'next monday', 'in 3 weeks', +2d, or a date such as 2027-01-31",
        ),
        (
            &["action", "add", "Buy milk", "--do", "yesterday"],
            "use today, tomorrow",
        ),
        (
            &["action", "move", ID, "--to", "2027-02-31"],
            "February has no 31st",
        ),
        (
            &["action", "move", ID, "--to", "in 2 months"],
            "'in 3 weeks', +2d, or a date such as 2027-01-31",
        ),
        (
            &["action", "complete", ID, "--on", "in 1 day"],
            "use today, yesterday, or a date",
        ),
        (
            &["action", "complete", ID, "--on", "monday"],
            "use today, yesterday, or a date",
        ),
        (
            &["tracker", "record", ID, "7", "--on", "tomorrow"],
            "use today, yesterday, or a date",
        ),
        (
            &["interaction", "add", ID, "--on", "+1d"],
            "use today, yesterday, or a date",
        ),
        (
            &["day", "reflect", "--reflection", "Fine.", "--on", "monday"],
            "use today, yesterday, tomorrow, +2d, or a date",
        ),
        (
            &["action", "add", "Buy milk", "--priority", "p5"],
            "reminder",
        ),
        (
            &["action", "drop", "Order running socks"],
            "at least its first 4 characters",
        ),
        (
            &["action", "add", "Buy milk", "--project", "019"],
            "at least its first 4 characters",
        ),
        (
            &["action", "add", "Buy milk", "--id", "0198b1c2"],
            "leave it out to get a new one",
        ),
        (&["action", "move", ID], "--to"),
        (&["action", "move", "--to", "today"], "<ID>"),
        (
            &["action", "move", ID, "--backlog", "--to", "today"],
            "cannot be used with",
        ),
        (&["action", "complete"], "<ID>"),
        (&["action", "time", ID], "TIME"),
        (&["action", "time", ID, "9"], "15:30, 3pm"),
        (&["action", "time", ID, "09:30", "--no-time"], "--no-time"),
        (&["action", "link", ID], "--project"),
        (&["action", "neurobit", ID], "NEUROBIT"),
        (&["aspiration", "create", " "], "Title is required"),
        (
            &["aspiration", "create", "Health", "--why-file", "no/such"],
            "no/such",
        ),
        (
            &["aspiration", "create", "Health", "--why", "--why-file"],
            "right after",
        ),
        (&["aspiration", "status", ID, "dropped"], "inactive"),
        (
            &["goal", "create", "Run a 10K", "--target", TODAY],
            "--aspiration",
        ),
        (
            &["goal", "create", "Run a 10K", "--aspiration", ID],
            "--target",
        ),
        (&["goal", "edit", ID], "--aspiration"),
        (&["goal", "edit", ID, "--target", "june"], "2027-01-31"),
        (&["goal", "status", ID], "STATUS"),
        (&["goal", "status", ID, "done"], "not-started, active"),
        (&["goal", "list", "--status", "planned"], "dropped"),
        (&["goal", "tracker", ID], "TRACKER"),
        (&["goal", "tracker", ID, ID, "--no-tracker"], "--no-tracker"),
        (&["goal", "tracker", ID, ID, "--reach", "many"], "--reach"),
        (
            &[
                "neurobit", "create", "Tea", "--kind", "media", "--rating", "4",
            ],
            "--stage",
        ),
        (&["search"], "WORDS"),
        (&["search", " "], "a word to look for"),
        (&["search", "heart", "rate"], "quotes"),
        (&["project", "create", "Base", "--target", TODAY], "--goal"),
        (&["project", "edit", ID], "--target"),
        (&["project", "status", ID, "done"], "on-hold"),
        (&["routine", "create", "--days", "tue"], "TITLE"),
        (&["routine", "edit", ID], "--no-days"),
        (
            &["routine", "edit", ID, "--days", "mon", "--no-days"],
            "--no-days",
        ),
        (&["routine", "edit", ID, "--days", "monday"], "mon,wed,fri"),
        (
            &["routine", "edit", ID, "--month-day", "32"],
            "from 1 to 31",
        ),
        (
            &["routine", "edit", ID, "--days", "mon", "--month-day", "1"],
            "cannot be used with",
        ),
        (&["pillars", "edit"], "--pillar"),
        (&["pillars", "edit", "--if-version", "3"], "--purpose"),
        (
            &["pillars", "edit", "--pillar", "Health", "--append"],
            "--purpose",
        ),
        (
            &["pillars", "edit", "--pillar", "Health", "--no-pillars"],
            "--no-pillars",
        ),
        (&["pillars", "edit", "--pillar", ""], "a Pillar is required"),
        (
            &["pillars", "edit", "--purpose", "a", "--purpose-file", "b"],
            "--purpose-file",
        ),
        (
            &["pillars", "edit", "--purpose-file", "-"],
            "stdin is empty",
        ),
        (&["principles", "edit"], "--text"),
        (
            &["principles", "edit", "--text", "a", "--text-file", "b"],
            "--text-file",
        ),
        (
            &["principles", "edit", "--text-file", "-"],
            "stdin is empty",
        ),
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
        (&["duo-cycle", "create", "--start", TODAY], "--priority"),
        (&["duo-cycle", "move", "--to", TODAY], "--on"),
        (&["duo-cycle", "remove"], "--on"),
        (&["duo-cycle", "priority", "edit", "1"], "--no-goal"),
        (
            &[
                "duo-cycle",
                "priority",
                "edit",
                "1",
                "--goal",
                ID,
                "--no-goal",
            ],
            "--no-goal",
        ),
        (&["duo-cycle", "priority", "achieve", "0"], "1.."),
        (&["weekly-review", "check", "plan"], "plan-next-week"),
        (&["weekly-review", "edit", "--append"], "--notes"),
        (&["annual-review", "edit", "2026", "--append"], "--lessons"),
        (
            &["annual-review", "edit", "--lessons-file", "no/such"],
            "no/such",
        ),
        (
            &[
                "annual-review",
                "edit",
                "--highlights-file",
                "-",
                "--next-focus-file",
                "-",
            ],
            "only one text can be from stdin",
        ),
        (&["tracker", "create", "Sleep"], "--kind"),
        (&["tracker", "create", "Sleep", "--kind", "text"], "yes-no"),
        (
            &["tracker", "create", " ", "--kind", "scale"],
            "name is required",
        ),
        (
            &[
                "tracker", "create", "Energy", "--kind", "scale", "--unit", "h",
            ],
            "--kind number",
        ),
        (
            &[
                "tracker",
                "create",
                "Ran",
                "--kind",
                "yes-no",
                "--decimals",
                "0",
            ],
            "--kind number",
        ),
        (
            &[
                "tracker",
                "create",
                "Sleep",
                "--kind",
                "number",
                "--decimals",
                "3",
            ],
            "0..=2",
        ),
        (&["tracker", "rename", ID], "NAME"),
        (&["tracker", "move", ID, "0"], "1.."),
        (&["tracker", "record", ID], "VALUE"),
        (&["tracker", "record", ID, "-x"], "-x"),
        (&["tracker", "values", "--from", TODAY], "--to"),
        (&["tracker", "summary", "--to", TODAY], "--from"),
        // Knowledge
        (&["topic", "edit", ID], "--title"),
        (&["topic", "edit", ID, "--append"], "--description"),
        (&["topic", "create", LONG_TITLE], "60 characters"),
        (&["action", "topics", ID], "--no-topics"),
        (&["goal", "topics", ID], "--no-topics"),
        (
            &["action", "topics", ID, "--topic", ID, "--add-topic", ID],
            "cannot be used",
        ),
        (
            &["goal", "topics", ID, "--no-topics", "--remove-topic", ID],
            "cannot be used",
        ),
        (
            &["person", "edit", ID, "--topic", ID, "--no-topics"],
            "cannot be used",
        ),
        (&["neurobit", "create", "Why We Sleep"], "--kind"),
        (
            &["neurobit", "create", "Song", "--kind", "song"],
            "media, note, document",
        ),
        (&["neurobit", "edit", ID], "--title"),
        (&["neurobit", "edit", ID, "--if-version", "3"], "--title"),
        (&["neurobit", "edit", ID, "--url", "example.com"], "http"),
        (
            &["neurobit", "edit", ID, "--url", "http://a.io", "--no-url"],
            "cannot be used",
        ),
        (&["neurobit", "stage", ID, "seen"], "viewing"),
        (&["neurobit", "rate", ID], "1-5"),
        (&["neurobit", "rate", ID, "6"], "1 to 5"),
        (&["person", "edit", ID], "--name"),
        (
            &["person", "edit", ID, "--note", "a", "--note-file", "b"],
            "cannot be used",
        ),
        (&["person", "edit", ID, "--note-file", "no/such"], "no/such"),
        (&["interaction", "edit", ID], "--on"),
        (&["notable", "mark", "topic", ID], "neurobit"),
        (&["notable", "edit", ID], "--note"),
        (&["notable", "edit", ID, "--note", "a\nb"], "one line"),
        (&["backup", "restore"], "--file"),
        (&["backup", "restore", "Desktop/a.dump"], "--file"),
        (&["backup", "restore", "--file", "no/such"], "no/such"),
        (&["backup", "restore", "--file", "/tmp"], "is not a file"),
        (
            &["backup", "restore", "20261226", "--file", "a"],
            "cannot be used",
        ),
        // Only the user can say yes, on the screen.
        (&["backup", "restore", "20261226", "--yes"], "'--yes'"),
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
        // An undo first looks for what it can take back. `undo` tests it.
        for command in COMMANDS.iter().filter(|command| **command != ["undo"]) {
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

#[test]
fn the_words_people_try_first_name_the_same_command() {
    for thing in [
        "action",
        "routine",
        "aspiration",
        "goal",
        "project",
        "duo-cycle",
        "tracker",
        "topic",
        "neurobit",
        "person",
        "interaction",
    ] {
        assert_eq!(
            lifeos(&[thing, "add", "--help"]).stdout,
            lifeos(&[thing, "create", "--help"]).stdout,
            "{thing}"
        );
    }
    assert_eq!(
        lifeos(&["action", "done", "--help"]).stdout,
        lifeos(&["action", "complete", "--help"]).stdout
    );
}
