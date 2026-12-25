//! `lifeos undo`, which takes back the last change or refuses.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use serde_json::{Value, json};
use uuid::Uuid;

use crate::rig::{LifeOs, Run, TODAY, YESTERDAY, lifeos, lifeos_command, undo_folder};

const TOMORROW: &str = "2027-01-12";

fn add(life: &LifeOs, title: &str) -> String {
    let added = life.json(&["action", "add", title]);
    added["action"]["id"].as_str().unwrap().to_owned()
}

fn star(life: &LifeOs, id: &str) {
    life.json(&["day", "star", id]);
}

/// As another client, which keeps its last change elsewhere.
fn elsewhere(life: &LifeOs, args: &[&str]) {
    let run = run_in(&undo_folder().join("elsewhere"), life, args);
    assert_eq!(run.exit, 0, "{run:?}");
}

fn run_in(folder: &Path, life: &LifeOs, args: &[&str]) -> Run {
    let addr = life.addr().to_string();
    let args = [args, &["--server", &addr, "--today", TODAY]].concat();
    let mut command = lifeos_command(&args);
    Run::of(command.env("LIFEOS_UNDO_DIR", folder).output().unwrap())
}

/// The Action as `action show` has it, and the stars of its day in their order.
fn shown(life: &LifeOs, id: &str) -> (Value, Value) {
    (
        life.json(&["action", "show", id])["action"].take(),
        life.json(&["day", "show"])["day"]["success"].take(),
    )
}

fn refuses(life: &LifeOs, says: &str) {
    let run = life.run(&["undo", "--json"]);
    assert_eq!(run.exit, 4, "{run:?}");
    let error = run.error();
    assert_eq!(error["code"], "refused");
    let message = error["message"].as_str().unwrap();
    assert!(message.contains(says), "{message}");
}

#[tokio::test]
async fn a_moved_action_goes_back_with_its_star() {
    let life = LifeOs::start().await;
    let (mum, run) = (add(&life, "Call Mum"), add(&life, "Run"));
    star(&life, &mum);
    star(&life, &run);
    let was = shown(&life, &mum);

    let moved = life.json(&["action", "move", &mum, "--to", "tomorrow"]);
    assert_eq!(moved["action"]["moved_from"], TODAY);
    // Reading leaves the last change as it is.
    life.json(&["today"]);
    life.json(&["tracker", "list"]);

    let undone = life.run(&["undo"]);
    assert_eq!(
        undone.stdout,
        format!("Took back `lifeos action move`.\n  {mum}  ★ Call Mum  [for {TODAY}]\n")
    );
    assert_eq!(shown(&life, &mum), was);
    refuses(&life, "is taken back already");
    assert_eq!(shown(&life, &mum), was);

    let moved = life.run(&["action", "move", &mum, "--to", TOMORROW]);
    let says = format!("Moved \"Call Mum\" from {TODAY} to {TOMORROW}.");
    assert!(moved.stdout.starts_with(&says), "{moved:?}");
}

#[tokio::test]
async fn several_actions_go_back_together() {
    let life = LifeOs::start().await;
    let (mum, run) = (add(&life, "Call Mum"), add(&life, "Run"));
    star(&life, &run);
    life.json(&["action", "complete", &mum, "--on", YESTERDAY]);
    let was = [shown(&life, &mum), shown(&life, &run)];

    for change in [
        &["action", "complete", &mum, &run] as &[&str],
        &["action", "done", &run],
        &["action", "drop", &run],
    ] {
        life.json(change);
        let undone = life.json(&["undo"])["undone"].take();
        let name = [
            "action",
            if change[1] == "drop" {
                "drop"
            } else {
                "complete"
            },
        ];
        assert_eq!(undone["command"], name.join(" "));
        let last = undone["actions"].as_array().unwrap().last().unwrap();
        assert_eq!((&last["id"], &last["state"]), (&json!(run), &json!("open")));
        assert_eq!(last["starred"], true);
        assert_eq!([shown(&life, &mum), shown(&life, &run)], was, "{change:?}");
    }
}

#[tokio::test]
async fn nothing_goes_back_over_what_changed_since() {
    let life = LifeOs::start().await;
    let (mum, run) = (add(&life, "Call Mum"), add(&life, "Run"));
    let to_tomorrow = ["action", "move", &mum, &run, "--to", "tomorrow"];

    life.json(&to_tomorrow);
    elsewhere(&life, &["action", "complete", &run]);
    refuses(&life, "“Run”: it changed after that, so it cannot go back");
    assert_eq!(shown(&life, &mum).0["do_date"], TOMORROW);
    assert_eq!(shown(&life, &run).0["state"], "done");

    // Once it is as the change left it, the undo works.
    elsewhere(&life, &["action", "reopen", &run]);
    elsewhere(&life, &["day", "star", &mum, "--on", TOMORROW]);
    refuses(&life, "“Call Mum”: it changed after that");
    elsewhere(&life, &["day", "unstar", &mum, "--on", TOMORROW]);
    life.json(&["undo"]);
    assert_eq!(shown(&life, &mum).0["do_date"], TODAY);
}

#[tokio::test]
async fn a_star_without_room_stays_lost_and_the_answer_says_so() {
    let life = LifeOs::start().await;
    let others = ["A", "B", "C"].map(|title| add(&life, title));
    let mum = add(&life, "Call Mum");
    star(&life, &mum);
    life.json(&["action", "drop", &mum]);
    for id in &others {
        elsewhere(&life, &["day", "star", id]);
    }

    let undone = life.run(&["undo"]).stdout;

    let line = format!("  {mum}  Call Mum  [for {TODAY}]  [its star did not come back]\n");
    assert!(undone.ends_with(&line), "{undone}");
}

/// So an undo never takes back an older change than the last.
#[tokio::test]
async fn only_the_last_change_is_taken_back() {
    let life = LifeOs::start().await;
    let mum = add(&life, "Call Mum");
    life.json(&["action", "move", &mum, "--to", "tomorrow"]);

    // What was refused changed nothing, so the move is still the last change.
    let unknown = Uuid::new_v4().to_string();
    assert_eq!(life.run(&["action", "drop", &unknown]).exit, 4);
    assert_eq!(life.run(&["action", "rename", &mum]).exit, 2);
    life.json(&["undo"]);
    assert_eq!(shown(&life, &mum).0["do_date"], TODAY);

    life.json(&["action", "move", &mum, "--to", "tomorrow"]);
    life.json(&["action", "rename", &mum, "Call Dad"]);
    refuses(
        &life,
        "the last change was `lifeos action rename`, and undo cannot take that back",
    );
    life.json(&["action", "complete", &mum]);
    life.json(&["action", "complete", &mum]);
    refuses(
        &life,
        "was `lifeos action complete`, and it changed nothing",
    );
    assert_eq!(shown(&life, &mum).0["state"], "done");

    life.json(&["action", "reopen", &mum]);
    life.json(&["action", "drop", &mum]);
    let addr = life.stop().to_string();
    let at = ["--server", &addr, "--today", TODAY];
    // An undo that did not get through can run again.
    for _ in 0..2 {
        assert_eq!(lifeos(&[&["undo"] as &[&str], &at].concat()).exit, 3);
    }
    // Nobody knows whether this one landed.
    let lost = lifeos(&[&["action", "reopen", &mum] as &[&str], &at].concat());
    assert_eq!(lost.exit, 3, "{lost:?}");
    let undo = lifeos(&[&["undo"] as &[&str], &at].concat());
    assert_eq!(undo.exit, 4, "{undo:?}");
    assert!(undo.stderr.contains("`lifeos action reopen`"), "{undo:?}");
}

#[tokio::test]
async fn a_dropped_goal_comes_back_with_all_that_went_along() {
    let life = LifeOs::start().await;
    let goal = life.create_goal().await;
    let base = life.create_project(&goal, "Build a base").await;
    let race = life.create_project(&goal, "Find a race").await;
    life.json(&["project", "status", &race, "on-hold"]);
    let added = life.json(&["action", "add", "Easy run", "--project", &base]);
    let run = added["action"]["id"].as_str().unwrap().to_owned();
    star(&life, &run);
    let is = || {
        let projects = life.json(&["project", "list"])["projects"].take();
        (life.json(&["goal", "list"]), projects, shown(&life, &run))
    };
    let was = is();

    life.json(&["goal", "status", &goal, "dropped"]);
    let undone = life.json(&["undo"])["undone"].take();
    assert_eq!(is(), was);
    assert_eq!(undone["command"], "goal status");
    assert_eq!(
        undone["goal"],
        json!({ "id": goal, "title": "Run a 10K", "status": "active" })
    );
    assert_eq!(undone["projects"].as_array().unwrap().len(), 2);
    assert_eq!(undone["actions"][0]["starred"], true);

    life.json(&["project", "status", &race, "dropped"]);
    let undone = life.run(&["undo"]).stdout;
    assert_eq!(
        undone,
        format!("Took back `lifeos project status`.\n  {race}  Project: Find a race  [on-hold]\n")
    );
    assert_eq!(is(), was);

    // The status is another change, so the drop is not the last any more.
    life.json(&["goal", "status", &goal, "dropped"]);
    life.json(&["goal", "status", &goal, "active"]);
    refuses(&life, "`lifeos goal status`, and undo cannot");

    life.json(&["project", "status", &base, "active"]);
    life.json(&["project", "status", &base, "dropped"]);
    elsewhere(&life, &["project", "status", &base, "active"]);
    refuses(&life, "the Project is not dropped any more");
}

#[tokio::test]
async fn a_dropped_routine_comes_back_as_it_was() {
    let life = LifeOs::start().await;
    let garden = life.json(&["aspiration", "create", "Garden"])["aspiration"]["id"].take();
    let create = [
        "goal",
        "create",
        "Grow beans",
        "--aspiration",
        garden.as_str().unwrap(),
        "--target",
        "2027-06-30",
    ];
    let goal = life.json(&create)["goal"]["id"].take();
    let create = [
        "routine",
        "create",
        "Water",
        "--goal",
        goal.as_str().unwrap(),
    ];
    let id = life.json(&create)["routine"]["id"].take();
    let id = id.as_str().unwrap();
    let action = life.json(&["routine", "add-today", id])["action"]["id"].take();
    let action = action.as_str().unwrap();
    star(&life, action);
    life.json(&["routine", "pause", id]);

    life.json(&["routine", "drop", id]);
    let undone = life.json(&["undo"])["undone"].take();

    let back = json!({ "id": id, "title": "Water", "status": "paused" });
    assert_eq!(undone["routine"], back);
    assert_eq!(undone["actions"][0]["id"], action);
    assert_eq!(undone["actions"][0]["starred"], true);
    let status = || life.json(&["routine", "show", id])["routine"]["status"].take();
    assert_eq!(status(), "paused");

    life.json(&["routine", "drop", id]);
    let text = life.run(&["undo"]).stdout;
    let line = format!("Took back `lifeos routine drop`.\n  {id}  Routine: Water  [paused]\n");
    assert!(text.starts_with(&line), "{text}");

    life.json(&["routine", "drop", id]);
    elsewhere(&life, &["routine", "resume", id]);
    refuses(&life, "the Routine is not dropped any more");
    assert_eq!(status(), "active");
}

#[tokio::test]
async fn a_life_aspiration_is_active_again() {
    let life = LifeOs::start().await;
    let id = life.json(&["aspiration", "create", "Garden"])["aspiration"]["id"].take();
    let id = id.as_str().unwrap();
    let activity = || life.json(&["aspiration", "show", id])["aspiration"]["activity"].take();
    let status = |activity| ["aspiration", "status", id, activity];

    life.json(&status("inactive"));
    let undone = life.run(&["undo"]).stdout;
    assert_eq!(
        undone,
        format!(
            "Took back `lifeos aspiration status`.\n  {id}  Life Aspiration: Garden  [active]\n"
        )
    );
    assert_eq!(activity(), "active");

    life.json(&status("active"));
    refuses(&life, "it changed nothing");
    life.json(&status("inactive"));
    life.json(&status("active"));
    assert_eq!(
        life.json(&["undo"])["undone"]["aspiration"],
        json!({ "id": id, "title": "Garden", "activity": "inactive" })
    );

    life.json(&status("active"));
    elsewhere(&life, &status("inactive"));
    refuses(&life, "was changed back already");
    assert_eq!(activity(), "inactive");
}

#[tokio::test]
async fn a_removed_duo_cycle_comes_back_with_its_goals() {
    let life = LifeOs::start().await;
    let goal = life.create_goal().await;
    let create = ["duo-cycle", "create", "--start", "2027-03-15"];
    life.json(
        &[
            &create as &[&str],
            &["--priority", "Run", "--priority", "Read"],
        ]
        .concat(),
    );
    let on = ["--on", "2027-03-15"];
    let link = ["duo-cycle", "priority", "edit", "1", "--goal", &goal];
    life.json(&[&link as &[&str], &on].concat());
    let is = || {
        let mut cycle = life.json(&["duo-cycle", "list"])["duo_cycles"][0].take();
        cycle["version"].take();
        cycle
    };
    let was = is();
    let remove = ["duo-cycle", "remove", on[0], on[1]];

    life.json(&remove);
    let undone = life.json(&["undo"])["undone"].take();
    assert_eq!(undone["duo_cycle"]["priorities"], was["priorities"]);
    assert_eq!(is(), was);

    // Its days are another one's by now.
    life.json(&remove);
    elsewhere(
        &life,
        &[&create as &[&str], &["--priority", "Swim"]].concat(),
    );
    let run = life.run(&["undo"]);
    assert_eq!(run.exit, 4, "{run:?}");
    assert_eq!(is()["priorities"][0]["title"], "Swim");
}

#[tokio::test]
async fn each_lifeos_has_a_last_change_of_its_own() {
    let (life, other) = (LifeOs::start().await, LifeOs::start().await);
    let folder = undo_folder().join(Uuid::new_v4().to_string());
    let run = |life: &LifeOs, args: &[&str]| run_in(&folder, life, args);
    let nothing = run(&other, &["undo"]);
    assert_eq!(nothing.exit, 4);
    assert!(
        nothing.stderr.contains("nothing to take back"),
        "{nothing:?}"
    );
    let mum = add(&life, "Call Mum");
    assert_eq!(run(&life, &["action", "drop", &mum]).exit, 0);

    let nothing = run(&other, &["undo"]);
    assert!(
        nothing.stderr.contains("nothing to take back"),
        "{nothing:?}"
    );

    // It can hold what the user wrote.
    let mode = |path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let files: Vec<_> = (fs::read_dir(&folder).unwrap())
        .map(|file| file.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1, "{files:?}");
    assert_eq!(
        (mode(folder.clone()), mode(files[0].clone())),
        (0o700, 0o600)
    );
    assert_eq!(run(&life, &["undo"]).exit, 0);

    // A folder that cannot be written stops no change.
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
    let dropped = run(&life, &["action", "drop", &mum, "--json"]);
    assert_eq!(dropped.exit, 0, "{dropped:?}");
    let warning: Value = serde_json::from_str(&dropped.stderr).unwrap();
    assert_eq!(warning["warning"]["code"], "no_undo");
    // An error is the only document on stderr.
    let refused = run(&life, &["action", "move", &mum, "--to", "today", "--json"]);
    assert_eq!(refused.error()["code"], "refused");
    let undo = run(&life, &["undo"]);
    assert!(undo.stderr.contains("taken back already"), "{undo:?}");
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
    fs::remove_dir_all(&folder).unwrap();
}
