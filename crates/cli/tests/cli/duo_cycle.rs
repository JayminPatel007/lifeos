use serde_json::{Value, json};
use uuid::Uuid;

use crate::rig::{LifeOs, TODAY, YESTERDAY};

const LAST_MONDAY: &str = "2027-01-04";

/// Starts a DuoCycle with the priorities "Run" and "Write".
fn start(life: &LifeOs, monday: &str) -> Value {
    let create = ["duo-cycle", "create", "--start", monday];
    let priorities = ["--priority", "Run", "--priority", "Write"];
    life.json(&[&create as &[&str], &priorities].concat())["duo_cycle"].take()
}

fn cycle(life: &LifeOs) -> Value {
    life.json(&["duo-cycle", "show"])["duo_cycle"].take()
}

/// Runs `lifeos duo-cycle priority <args>`.
fn priority(life: &LifeOs, args: &[&str]) -> Value {
    life.json(&[&["duo-cycle", "priority"], args].concat())["duo_cycle"].take()
}

fn refused(life: &LifeOs, args: &[&str]) -> (String, String) {
    let run = life.run(&[&["duo-cycle"], args, &["--json"]].concat());
    assert_eq!(run.exit, 4, "{run:?}");
    let error = run.error();
    let part = |name: &str| error[name].as_str().unwrap().to_owned();
    (part("code"), part("message"))
}

#[tokio::test]
async fn a_create_run_twice_leaves_one_duo_cycle() {
    let life = LifeOs::start().await;
    let id = Uuid::new_v4().to_string();
    let create = [
        "duo-cycle",
        "create",
        "--start",
        TODAY,
        "--priority",
        "Run",
        "--priority",
        "Write",
        "--id",
        &id,
    ];

    let created = life.json(&create);

    let mut expected = json!({
        "schema_version": 1,
        "duo_cycle": {
            "id": id,
            "start": TODAY,
            "end": "2027-03-07",
            "week": null,
            "priorities": [
                { "number": 1, "title": "Run", "goal": null, "achieved": false },
                { "number": 2, "title": "Write", "goal": null, "achieved": false },
            ],
            "version": 1,
        },
    });
    assert_eq!(created, expected);
    assert_eq!(life.json(&create), expected);

    expected["duo_cycle"]["week"] = json!(8);
    let last_day = life.json(&["duo-cycle", "show", "--on", "2027-03-07"]);
    assert_eq!(last_day, expected);

    // A repeat after a change answers with the DuoCycle as it is now.
    let goal = life.create_goal().await;
    let mut changed = priority(&life, &["edit", "1", "--goal", &goal]);
    changed["week"] = Value::Null;
    assert_eq!(life.json(&create)["duo_cycle"], changed);

    priority(&life, &["achieve", "1"]);
    assert_eq!(
        life.run(&["duo-cycle", "show"]).stdout,
        format!(
            "DuoCycle from {TODAY} to 2027-03-07, week 1 of 8\nId: {id}\n\nPriorities (2)\n  \
             1  Run  [achieved]  [Goal: Run a 10K]\n  2  Write\n"
        )
    );
}

#[tokio::test]
async fn a_list_has_every_duo_cycle_by_start() {
    let life = LifeOs::start().await;
    let list = || life.json(&["duo-cycle", "list"])["duo_cycles"].take();
    assert_eq!(list(), json!([]));
    assert_eq!(life.run(&["duo-cycle", "list"]).stdout, "No DuoCycles.\n");

    let (later, first) = (start(&life, "2027-05-03"), start(&life, TODAY));

    assert_eq!(list(), json!([first, later]));
    priority(&life, &["achieve", "1"]);
    assert_eq!(
        life.run(&["duo-cycle", "list"]).stdout,
        format!(
            "{TODAY} to 2027-03-07\n  1  Run  [achieved]\n  2  Write\n\
             2027-05-03 to 2027-06-27\n  1  Run\n  2  Write\n"
        )
    );
}

#[tokio::test]
async fn a_planned_duo_cycle_moves_and_is_removed() {
    const MARCH: &str = "2027-03-08";
    const NEXT_WEEK: &str = "2027-01-18";
    let life = LifeOs::start().await;
    let mut planned = start(&life, NEXT_WEEK);

    let go = ["duo-cycle", "move", "--on", "2027-02-01", "--to", MARCH];
    let moved = life.json(&[&go as &[&str], &["--if-version", "1"]].concat());
    planned["start"] = json!(MARCH);
    planned["end"] = json!("2027-05-02");
    planned["version"] = json!(2);
    assert_eq!(moved["duo_cycle"], planned);

    let current = start(&life, TODAY);
    for (args, code, says) in [
        (
            &["move", "--on", "today", "--to", "2027-05-03"] as &[&str],
            "refused",
            "has begun",
        ),
        (&["remove", "--on", "today"], "refused", "has begun"),
        (
            &["move", "--on", MARCH, "--to", "2027-03-01"],
            "refused",
            "shares days with another",
        ),
        (
            &["move", "--on", MARCH, "--to", "2027-03-16"],
            "invalid",
            "starts on a Monday",
        ),
        (
            &["remove", "--on", MARCH, "--if-version", "1"],
            "stale",
            "changed",
        ),
        (
            &["remove", "--on", "2027-06-01"],
            "not_found",
            "no DuoCycle holds",
        ),
    ] {
        let (got, message) = refused(&life, args);
        assert_eq!(got, code, "{args:?}");
        assert!(message.contains(says), "{message}");
    }

    let removed = life.run(&["duo-cycle", "remove", "--on", MARCH]).stdout;
    assert_eq!(
        removed,
        "Removed the DuoCycle\n2027-03-08 to 2027-05-02\n  1  Run\n  2  Write\n"
    );
    let left = life.json(&["duo-cycle", "list"])["duo_cycles"].take();
    assert_eq!(left, json!([current]));
}

#[tokio::test]
async fn each_field_of_a_priority_changes_alone() {
    let life = LifeOs::start().await;
    let goal = life.create_goal().await;
    start(&life, TODAY);
    priority(&life, &["edit", "2", "--goal", &goal]);
    let mut cycle = priority(&life, &["achieve", "2"]);
    let link = json!({ "id": goal, "title": "Run a 10K" });
    assert_eq!(
        cycle["priorities"],
        json!([
            { "number": 1, "title": "Run", "goal": null, "achieved": false },
            { "number": 2, "title": "Write", "goal": link, "achieved": true },
        ])
    );

    for (args, number, field, value) in [
        (
            &["edit", "2", "--title", "Write a book"] as &[&str],
            2,
            "title",
            json!("Write a book"),
        ),
        (&["edit", "2", "--no-goal"], 2, "goal", Value::Null),
        (&["edit", "2", "--goal", &goal], 2, "goal", link.clone()),
        (&["edit", "1", "--goal", &goal], 1, "goal", link.clone()),
        (&["achieve", "1"], 1, "achieved", json!(true)),
        (&["unachieve", "2"], 2, "achieved", json!(false)),
    ] {
        cycle["priorities"][number - 1][field] = value;
        cycle["version"] = json!(cycle["version"].as_i64().unwrap() + 1);

        assert_eq!(priority(&life, args), cycle, "{args:?}");
        assert_eq!(self::cycle(&life), cycle, "{args:?}");
    }

    let kept = cycle["priorities"].clone();
    let added = priority(&life, &["add", "Rest", "--goal", &goal]);
    let rest = json!({ "number": 3, "title": "Rest", "goal": link, "achieved": false });
    assert_eq!(added["priorities"], json!([kept[0], kept[1], rest]));

    let removed = priority(&life, &["remove", "1"]);
    let moved_up = |mut priority: Value, number: u8| {
        priority["number"] = json!(number);
        priority
    };
    assert_eq!(
        removed["priorities"],
        json!([moved_up(kept[1].clone(), 1), moved_up(rest, 2)])
    );
    assert_eq!(self::cycle(&life), removed);
}

/// The lock follows the real today, and not the day that `--on` names.
#[tokio::test]
async fn the_priorities_lock_by_today() {
    let life = LifeOs::start().await;
    let locked = start(&life, LAST_MONDAY);
    start(&life, "2027-03-01");

    for change in [
        &["edit", "1", "--title", "Swim"] as &[&str],
        &["add", "Swim"],
        &["remove", "1"],
    ] {
        let args = [&["priority"], change, &["--on", YESTERDAY]].concat();
        let (code, message) = refused(&life, &args);
        assert_eq!(code, "refused", "{change:?}");
        assert!(message.contains("locked once"), "{message}");
    }
    let achieved = priority(&life, &["achieve", "1", "--on", YESTERDAY]);
    assert_eq!(achieved["priorities"][0]["achieved"], true);
    assert_eq!(achieved["priorities"][1], locked["priorities"][1]);

    let swim = ["edit", "1", "--title", "Swim", "--on", "2027-03-30"];
    let later = priority(&life, &swim);
    assert_eq!(later["priorities"][0]["title"], "Swim");
    assert_eq!(later["week"], 5);
}

#[tokio::test]
async fn a_refusal_says_why() {
    let life = LifeOs::start().await;
    for args in [
        &["show"] as &[&str],
        &["priority", "add", "Swim"],
        &["priority", "edit", "1", "--no-goal"],
        &["priority", "remove", "1"],
        &["priority", "achieve", "1"],
        &["priority", "unachieve", "1"],
    ] {
        let (code, message) = refused(&life, args);
        assert_eq!(code, "not_found", "{args:?}");
        assert!(
            message.contains("no DuoCycle holds 2027-01-11"),
            "{message}"
        );
    }
    let created = start(&life, TODAY);

    let goal = Uuid::new_v4().to_string();
    for (args, code, says) in [
        (
            &["create", "--start", TODAY, "--priority", "Swim"] as &[&str],
            "refused",
            "shares days with another",
        ),
        (
            &["create", "--start", "2027-05-04", "--priority", "Swim"],
            "invalid",
            "starts on a Monday",
        ),
        (
            &["priority", "edit", "1", "--goal", &goal],
            "not_found",
            "names a Goal that is not stored",
        ),
        (&["priority", "edit", "3", "--no-goal"], "invalid", "has 2"),
        (&["priority", "remove", "3"], "invalid", "has 2"),
        (&["priority", "achieve", "3"], "invalid", "has 2"),
    ] {
        let (got, message) = refused(&life, args);
        assert_eq!(got, code, "{args:?}");
        assert!(message.contains(says), "{message}");
    }
    let mut unchanged = cycle(&life);
    unchanged["week"] = Value::Null;
    assert_eq!(unchanged, created);

    priority(&life, &["add", "Swim"]);
    let (code, message) = refused(&life, &["priority", "add", "Rest"]);
    assert_eq!(code, "invalid");
    assert!(message.contains("at most 3"), "{message}");
    priority(&life, &["remove", "1"]);
    priority(&life, &["remove", "1"]);
    let (code, message) = refused(&life, &["priority", "remove", "1"]);
    assert_eq!(code, "invalid");
    assert!(message.contains("at least one"), "{message}");
}

#[tokio::test]
async fn an_old_version_is_stale_and_changes_nothing() {
    let life = LifeOs::start().await;
    let read = start(&life, TODAY)["version"].to_string();
    let newer = priority(&life, &["add", "Rest"]);

    for change in [
        &["edit", "1", "--title", "Swim"] as &[&str],
        &["remove", "1"],
        // The number is gone from what it says now, but the reader saw it.
        &["remove", "9"],
    ] {
        let args = [&["priority"], change, &["--if-version", &read]].concat();
        assert_eq!(refused(&life, &args).0, "stale", "{change:?}");
        assert_eq!(cycle(&life), newer);
    }

    let version = newer["version"].to_string();
    let removed = priority(&life, &["remove", "1", "--if-version", &version]);
    assert_eq!(removed["priorities"][0]["title"], "Write");
}

const RENAME_2: &str = "UPDATE duo_cycles SET version = version + 1; \
                        UPDATE duo_priorities SET title = 'Write a book' WHERE position = 1";

#[tokio::test]
async fn a_flag_and_a_new_priority_are_saved_beside_another_change() {
    for (args, titles, achieved) in [
        (
            &["achieve", "1"] as &[&str],
            &["Run", "Write a book"] as &[&str],
            true,
        ),
        (&["add", "Rest"], &["Run", "Write a book", "Rest"], false),
    ] {
        let life = LifeOs::start().await;
        start(&life, TODAY);

        let args = [&["duo-cycle", "priority"], args].concat();
        let run = life.run_while(RENAME_2, &args).await;

        assert_eq!(run.exit, 0, "{run:?}");
        let priorities = cycle(&life)["priorities"].take();
        let priorities = priorities.as_array().unwrap();
        let kept: Vec<_> = priorities.iter().map(|p| &p["title"]).collect();
        assert_eq!(kept, titles);
        assert_eq!(priorities[0]["achieved"], achieved);
    }
}

#[tokio::test]
async fn a_number_that_means_another_priority_now_is_stale() {
    const SWAP: &str = "UPDATE duo_cycles SET version = version + 1; \
                        UPDATE duo_priorities SET title = \
                        CASE position WHEN 0 THEN 'Write' ELSE 'Run' END";
    const REMOVE_2: &str = "UPDATE duo_cycles SET version = version + 1; \
                            DELETE FROM duo_priorities WHERE position = 1";
    for (change, args, left) in [
        (
            SWAP,
            &["achieve", "2"] as &[&str],
            &["Write", "Run"] as &[&str],
        ),
        (REMOVE_2, &["achieve", "2"], &["Run"]),
        (
            RENAME_2,
            &["edit", "1", "--title", "Swim"],
            &["Run", "Write a book"],
        ),
        (RENAME_2, &["remove", "1"], &["Run", "Write a book"]),
    ] {
        let life = LifeOs::start().await;
        start(&life, TODAY);

        let args = [&["duo-cycle", "priority"], args].concat();
        let run = life.run_while(change, &args).await;

        assert_eq!((run.exit, &run.error()["code"]), (4, &json!("stale")));
        let priorities = cycle(&life)["priorities"].take();
        let priorities = priorities.as_array().unwrap();
        let kept: Vec<_> = priorities.iter().map(|p| &p["title"]).collect();
        assert_eq!(kept, left, "{args:?}");
        assert!(priorities.iter().all(|p| p["achieved"] == false));
    }
}

#[tokio::test]
async fn a_duo_cycle_that_is_over_is_reviewed() {
    let life = LifeOs::start().await;
    let none = refused(&life, &["review", "show"]);
    assert_eq!(none.0, "not_found");
    let current = start(&life, TODAY);
    let not_over = refused(
        &life,
        &["review", "edit", "--on", TODAY, "--notes", "So far"],
    );
    assert_eq!(not_over.0, "not_found");
    let (first, last) = (start(&life, "2026-09-07"), start(&life, "2026-11-09"));
    let review = |args: &[&str]| {
        life.json(&[&["duo-cycle", "review"], args].concat())["duo_cycle_review"].take()
    };

    let empty = json!({
        "duo_cycle_id": last["id"],
        "start": "2026-11-09",
        "end": "2027-01-03",
        "notes": "",
        "completed": false,
        "version": 0,
    });
    assert_eq!(review(&["show"]), empty);

    review(&["edit", "--notes", "Ran most weeks."]);
    let edited = review(&["edit", "--append", "--notes", "- Less late work"]);
    assert_eq!(edited["notes"], "Ran most weeks.\n\n- Less late work");
    let stale = ["review", "complete", "--if-version", "1"];
    assert_eq!(refused(&life, &stale).0, "stale");
    assert_eq!(
        review(&["complete", "--if-version", "2"])["completed"],
        true
    );
    let locked = refused(&life, &["review", "edit", "--notes", "Other"]);
    assert_eq!(locked.0, "refused");
    assert!(locked.1.contains("reopen it to change it"), "{}", locked.1);
    assert_eq!(
        life.run(&["duo-cycle", "review", "show"]).stdout,
        "DuoCycle review of 2026-11-09 to 2027-01-03, complete\n\n\
         Ran most weeks.\n\n- Less late work\n"
    );
    assert_eq!(review(&["reopen"])["version"], 4);

    let earlier = review(&["edit", "--on", "2026-09-30", "--notes", "Too much at once"]);
    assert_eq!(earlier["duo_cycle_id"], first["id"]);
    let cycles = life.json(&["annual-review", "show", "2026"])["rollup"]["duo_cycles"].take();
    assert_eq!(
        [&cycles[0]["review"], &cycles[1]["review"]["completed"]],
        [
            &json!({ "notes": "Too much at once", "completed": false }),
            &json!(false)
        ]
    );
    let text = life.run(&["annual-review", "show", "2026"]).stdout;
    assert!(text.contains("  2  Write\nToo much at once\n"), "{text}");
    // The review leaves the DuoCycle itself as it was.
    assert_eq!(cycle(&life), {
        let mut now = current;
        now["week"] = json!(1);
        now
    });
}
