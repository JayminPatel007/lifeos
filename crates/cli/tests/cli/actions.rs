use serde_json::{Value, json};
use uuid::Uuid;

use crate::rig::{LifeOs, TODAY, YESTERDAY};

const TOMORROW: &str = "2027-01-12";

fn titles(items: &Value) -> Vec<&str> {
    let items = items.as_array().expect("a list of Actions");
    items
        .iter()
        .map(|item| item["title"].as_str().expect("an Action has a title"))
        .collect()
}

fn id_of(answer: &Value) -> String {
    answer["action"]["id"].as_str().expect("an id").to_owned()
}

#[tokio::test]
async fn add_stores_every_field() {
    let life = LifeOs::start().await;
    let goal_id = life.create_goal().await;
    let project_id = life.create_project(&goal_id, "Build a base").await;
    let id = Uuid::new_v4().to_string();

    let added = life.json(&[
        "action",
        "add",
        "Buy shoes",
        "--do",
        "tomorrow",
        "--priority",
        "p1",
        "--project",
        &project_id,
        "--id",
        &id,
    ]);

    assert_eq!(
        added,
        json!({
            "schema_version": 1,
            "action": {
                "id": id,
                "title": "Buy shoes",
                "state": "open",
                "do_date": TOMORROW,
                "time": null,
                "priority": "p1",
                "project_id": project_id,
                "routine_id": null,
                "completed_on": null,
                "dropped_on": null,
            },
        })
    );
}

#[tokio::test]
async fn add_is_for_today_and_p2_unless_told_otherwise() {
    let life = LifeOs::start().await;

    let added = life.run(&["action", "add", "Buy milk"]);

    assert_eq!(added.exit, 0);
    let today = life.json(&["today"]);
    let open = &today["open"];
    assert_eq!(titles(open), ["Buy milk"]);
    assert_eq!(open[0]["do_date"], TODAY);
    assert_eq!(open[0]["priority"], "p2");
    let id = open[0]["id"].as_str().unwrap();
    assert_eq!(
        added.stdout,
        format!("Added \"Buy milk\" for {TODAY}, p2.\nId: {id}\n")
    );
}

#[tokio::test]
async fn the_same_add_twice_leaves_one_action() {
    let life = LifeOs::start().await;
    let id = Uuid::new_v4().to_string();

    let first = life.json(&["action", "add", "Buy milk", "--id", &id]);
    assert_eq!(
        life.json(&["action", "add", "Buy milk", "--id", &id]),
        first
    );
    assert_eq!(titles(&life.json(&["today"])["open"]), ["Buy milk"]);

    let other = life.run(&["action", "add", "Buy bread", "--id", &id, "--json"]);
    assert_eq!(other.exit, 4);
    let error = other.error();
    assert_eq!(error["code"], "conflict");
    assert_eq!(error["action_id"], Value::Null);
    assert_eq!(titles(&life.json(&["today"])["open"]), ["Buy milk"]);
}

#[tokio::test]
async fn an_action_is_completed_reopened_moved_and_dropped() {
    let life = LifeOs::start().await;
    let id = id_of(&life.json(&["action", "add", "Buy milk"]));

    let done = life.json(&["action", "complete", &id]);
    assert_eq!(done["action"]["state"], "done");
    assert_eq!(done["action"]["completed_on"], TODAY);
    let today = life.json(&["today"]);
    assert_eq!(titles(&today["open"]), [""; 0]);
    assert_eq!(titles(&today["completed_today"]), ["Buy milk"]);

    let earlier = life.json(&["action", "complete", &id, "--on", YESTERDAY]);
    assert_eq!(earlier["action"]["completed_on"], YESTERDAY);

    let open = life.json(&["action", "reopen", &id]);
    assert_eq!(open["action"]["state"], "open");
    assert_eq!(open["action"]["completed_on"], Value::Null);
    assert_eq!(titles(&life.json(&["today"])["open"]), ["Buy milk"]);

    let moved = life.json(&["action", "move", &id, "--to", "tomorrow"]);
    assert_eq!(moved["action"]["do_date"], TOMORROW);
    assert_eq!(titles(&life.json(&["today"])["open"]), [""; 0]);

    let dropped = life.json(&["action", "drop", &id]);
    assert_eq!(dropped["action"]["state"], "dropped");
    assert_eq!(dropped["action"]["dropped_on"], TODAY);
}

#[tokio::test]
async fn each_change_says_what_it_did() {
    let life = LifeOs::start().await;
    let id = id_of(&life.json(&["action", "add", "Buy milk"]));

    for (command, says) in [
        (
            &["complete", &id] as &[&str],
            "Completed \"Buy milk\" on 2027-01-11.",
        ),
        (&["reopen", &id], "Reopened \"Buy milk\", for 2027-01-11."),
        (
            &["move", &id, "--to", TOMORROW],
            "Moved \"Buy milk\" to 2027-01-12.",
        ),
        (&["drop", &id], "Dropped \"Buy milk\" on 2027-01-11."),
    ] {
        let run = life.run(&[&["action"], command].concat());

        assert_eq!(run.exit, 0, "{run:?}");
        assert_eq!(run.stdout, format!("{says}\nId: {id}\n"));
    }
}

#[tokio::test]
async fn the_server_can_refuse() {
    let life = LifeOs::start().await;
    let id = id_of(&life.json(&["action", "add", "Buy milk"]));
    life.json(&["action", "complete", &id]);
    let unknown = Uuid::new_v4().to_string();

    for (command, code) in [
        (&["complete", &unknown] as &[&str], "not_found"),
        (&["add", "Buy bread", "--project", &unknown], "not_found"),
        (&["drop", &id], "refused"),
        (&["move", &id, "--to", "tomorrow"], "refused"),
    ] {
        let run = life.run(&[&["action"], command, &["--json"]].concat());

        assert_eq!(run.exit, 4, "{run:?}");
        assert_eq!(run.error()["code"], code);
    }
}

#[tokio::test]
async fn a_title_comes_back_unchanged() {
    let life = LifeOs::start().await;
    let title = r#"Read "It's $(whoami)" `now` \n 👩‍👩‍👧 – ñ"#;

    let added = life.json(&["action", "add", title]);

    assert_eq!(added["action"]["title"], title);
    assert_eq!(titles(&life.json(&["today"])["open"]), [title]);
    assert!(life.run(&["today"]).stdout.contains(title));
}

#[tokio::test]
async fn a_control_character_does_not_reach_the_terminal() {
    let life = LifeOs::start().await;
    let title = "Buy\nmilk\u{1b}[31m\u{202e}now";

    let added = life.run(&["action", "add", title]);

    let today = life.run(&["today"]).stdout;
    assert!(added.stdout.contains("Buy milk [31m now"), "{added:?}");
    assert!(today.contains("Buy milk [31m now\n"), "{today:?}");
    assert_eq!(titles(&life.json(&["today"])["open"]), [title]);
}
