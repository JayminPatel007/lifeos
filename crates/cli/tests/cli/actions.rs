use proto::lifeos::v1::knowledge_service_client::KnowledgeServiceClient;
use proto::lifeos::v1::{CreateNeuroBitRequest, CreateTopicRequest, NeuroBitKind};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::rig::{LifeOs, TODAY, YESTERDAY, lifeos};
use crate::today::create_monday_routine;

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
                "deadline": null,
                "note": "",
                "waiting_since": null,
                "priority": "p1",
                "project_id": project_id,
                "routine_id": null,
                "neurobit_id": null,
                "person_id": null,
                "topic_ids": [],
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
async fn a_day_and_a_time_are_taken_as_people_say_them() {
    let life = LifeOs::start().await;
    let add = ["action", "add", "Plan", "--do", "friday", "--time", "3pm"];
    let added = life.run(&add);
    assert!(
        (added.stdout).starts_with("Added \"Plan\" for 2027-01-15 at 15:00, p2.\n"),
        "{added:?}"
    );
    let id = id_of(&life.json(&["action", "add", "Dentist", "--do", "monday"]));

    for (to, day) in [
        ("+2d", "2027-01-13"),
        ("in 3 weeks", "2027-02-01"),
        ("in a day", "2027-01-12"),
        ("next monday", "2027-01-18"),
        ("Thu", "2027-01-14"),
    ] {
        let moved = life.json(&["action", "move", &id, "--to", to]);
        assert_eq!(moved["action"]["do_date"], day, "{to}");
    }
    let timed = life.json(&["action", "time", &id, "3:30 pm"]);
    assert_eq!(timed["action"]["time"], "15:30");
    let done = life.run(&["action", "complete", &id, "--on", "yesterday"]);
    assert_eq!(
        done.stdout,
        format!("Completed \"Dentist\" on {YESTERDAY}.\nId: {id}\n")
    );
}

#[tokio::test]
async fn several_actions_change_in_one_command_or_none_does() {
    let life = LifeOs::start().await;
    let add = |title: &str| id_of(&life.json(&["action", "add", title]));
    let (milk, bread, run) = (add("Buy milk"), add("Buy bread"), add("Run"));

    let moved = life.json(&["action", "move", &bread, &milk, "--to", "tomorrow"]);

    assert_eq!(titles(&moved["actions"]), ["Buy bread", "Buy milk"]);
    assert_eq!(moved["actions"][0]["do_date"], TOMORROW);
    assert_eq!(moved["action"], Value::Null);
    let done = life.run(&["action", "complete", &milk, &bread]);
    assert_eq!(
        done.stdout,
        format!(
            "Completed 2 Actions.\n  {milk}  Buy milk  [done {TODAY}]\n  \
             {bread}  Buy bread  [done {TODAY}]\n"
        )
    );

    let refused = life.run(&["action", "drop", &run, &milk, "--json"]);
    assert_eq!(
        (refused.exit, &refused.error()["code"]),
        (4, &json!("refused"))
    );
    let refused = life.run(&["action", "drop", &run, &milk]).stderr;
    assert_eq!(
        refused,
        "error: “Buy milk”: a done Action cannot be moved or dropped, and cannot wait. \
         None of them changed\n"
    );
    assert_eq!(titles(&life.json(&["today"])["open"]), ["Run"]);
    let dropped = life.json(&["action", "drop", &run, &add("Swim")]);
    assert_eq!(dropped["actions"][1]["state"], "dropped");
}

#[tokio::test]
async fn a_change_that_takes_the_star_away_says_so() {
    let life = LifeOs::start().await;
    let add = |title: &str, day: &str| {
        let id = id_of(&life.json(&["action", "add", title, "--do", day]));
        life.json(&["day", "star", &id, "--on", day]);
        id
    };
    let (mum, run) = (add("Call Mum", TODAY), add("Run", TODAY));

    let moved = life.json(&["action", "move", &mum, "--to", "2027-01-18"]);
    assert_eq!(moved["action"]["star_lost_on"], TODAY);
    let back = life.json(&["action", "move", &mum, "--to", "today"]);
    assert_eq!(back["action"].get("star_lost_on"), None);
    life.json(&["day", "star", &mum]);
    assert_eq!(
        life.run(&["action", "move", &mum, "--to", "2027-01-18"])
            .stdout,
        format!(
            "Moved \"Call Mum\" from {TODAY} to 2027-01-18. It is no longer a success Action of {TODAY}.\n\
             Id: {mum}\n"
        )
    );
    let swim = add("Swim", TOMORROW);
    let both = life.run(&["action", "drop", &run, &swim]).stdout;
    assert_eq!(
        both,
        format!(
            "Dropped 2 Actions.\n\
             \x20 {run}  Run  [dropped {TODAY}]  [no longer a success Action of {TODAY}]\n\
             \x20 {swim}  Swim  [dropped {TODAY}]  [no longer a success Action of {TOMORROW}]\n"
        )
    );

    // A done one keeps its star, and so does a day that has passed.
    let milk = add("Buy milk", TODAY);
    let done = life.json(&["action", "complete", &milk]);
    assert_eq!(done["action"].get("star_lost_on"), None);
    let late = add("Reply to Anika", YESTERDAY);
    let moved = life.json(&["action", "move", &late, "--to", "today"]);
    assert_eq!(moved["action"].get("star_lost_on"), None);
    let kept = life.json(&["day", "show", YESTERDAY]);
    assert_eq!(kept["day"]["success"][0]["id"], json!(late));
}

#[tokio::test]
async fn the_backlog_moves_but_for_what_its_routine_brings_again() {
    let life = LifeOs::start().await;
    let empty = ["action", "move", "--backlog", "--to", "today"];
    assert_eq!(life.run(&empty).stdout, "Nothing in the Backlog moved.\n");
    let goal_id = life.create_goal().await;
    let routine = create_monday_routine(&life, &goal_id, "Morning run").await;
    let add = |title: &str, day: &str| id_of(&life.json(&["action", "add", title, "--do", day]));
    let first = add("Reply to Anika", YESTERDAY);
    let second = add("Renew the insurance", "2027-01-04");
    let waits = add("Hear from the bank", YESTERDAY);
    life.json(&["action", "wait", &waits]);
    let addr = life.addr().to_string();
    let missed = ["routine", "add-today", &routine, "--json"];
    let on_sunday = ["--server", &addr, "--today", YESTERDAY];
    let missed = lifeos(&[&missed as &[&str], &on_sunday].concat());
    let missed: Value = serde_json::from_str(&missed.stdout).unwrap();
    let missed = id_of(&missed);

    let moved = life.json(&["action", "move", "--backlog", "--to", "today"]);

    let mut ids: Vec<_> = (moved["actions"].as_array().unwrap().iter())
        .map(|action| action["id"].as_str().unwrap())
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, [&first, &second]);
    assert_eq!(moved["actions"][0]["do_date"], TODAY);
    assert_eq!(
        moved["stayed"],
        json!([{ "id": missed, "title": "Morning run" }])
    );
    let again = life.run(&["action", "move", "--backlog", "--to", "today"]);
    assert_eq!(
        again.stdout,
        format!(
            "Nothing in the Backlog moved.\n\
             1 Action left, as the Routine has another on {TODAY}:\n  {missed}  Morning run\n"
        )
    );
    let waiting = &life.json(&["today"])["waiting"][0];
    assert_eq!(waiting["do_date"], YESTERDAY);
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
            "Moved \"Buy milk\" from 2027-01-11 to 2027-01-12.",
        ),
        (&["drop", &id], "Dropped \"Buy milk\" on 2027-01-11."),
    ] {
        let run = life.run(&[&["action"], command].concat());

        assert_eq!(run.exit, 0, "{run:?}");
        assert_eq!(run.stdout, format!("{says}\nId: {id}\n"));
    }
}

#[tokio::test]
async fn add_repeats_all_that_it_saved_and_a_link_says_its_name() {
    let life = LifeOs::start().await;
    let goal_id = life.create_goal().await;
    let project = life.create_project(&goal_id, "Open the beta").await;
    let topic = create_topic(&life, "Running").await;
    let note = create_note(&life, "Training plan").await;
    let person = life.json(&["person", "create", "Priya Nair"]);
    let person = person["person"]["id"].as_str().unwrap();

    let add = ["action", "add", "Book a room", "--do", "2027-02-01"];
    let more = ["--time", "15:00", "--project", &project];
    let added = life.run(&[&add as &[&str], &more].concat()).stdout;
    assert!(
        added.starts_with(
            "Added \"Book a room\" for 2027-02-01 at 15:00, p2, in Open the beta.\nId: "
        ),
        "{added}"
    );
    let more = [
        "--deadline",
        "2027-02-03",
        "--person",
        person,
        "--neurobit",
        &note,
        "--note",
        "For 8",
        "--topic",
        &topic,
    ];
    let added = life.run(&[&add as &[&str], &more].concat()).stdout;
    assert!(
        added.starts_with(
            "Added \"Book a room\" for 2027-02-01, p2, about Priya Nair, using Training plan, \
             due by 2027-02-03, with a note, linked to 1 Topic.\n"
        ),
        "{added}"
    );

    let id = id_of(&life.json(&["action", "add", "Call"]));
    for (command, says) in [
        (
            ["link", &id, "--project", &project].as_slice(),
            "Linked \"Call\" to the Project Open the beta.",
        ),
        (
            &["neurobit", &id, &note],
            "\"Call\" uses the NeuroBit Training plan now.",
        ),
        (
            &["person", &id, person],
            "\"Call\" is about Priya Nair now.",
        ),
    ] {
        let run = life.run(&[&["action"], command].concat());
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

pub async fn create_topic(life: &LifeOs, title: &str) -> String {
    let id = Uuid::new_v4().to_string();
    KnowledgeServiceClient::new(life.channel().await)
        .create_topic(CreateTopicRequest {
            id: id.clone(),
            title: title.into(),
            description: String::new(),
        })
        .await
        .expect("CreateTopic succeeds");
    id
}

async fn create_note(life: &LifeOs, title: &str) -> String {
    let id = Uuid::new_v4().to_string();
    KnowledgeServiceClient::new(life.channel().await)
        .create_neuro_bit(CreateNeuroBitRequest {
            id: id.clone(),
            title: title.into(),
            kind: NeuroBitKind::Note.into(),
            url: String::new(),
            body: String::new(),
            topic_ids: vec![],
            stage: None,
            rating: None,
        })
        .await
        .expect("CreateNeuroBit succeeds");
    id
}

/// Each change leaves every other field as it was.
#[tokio::test]
async fn each_field_of_an_action_changes_alone() {
    let life = LifeOs::start().await;
    let goal_id = life.create_goal().await;
    let project_id = life.create_project(&goal_id, "Build a base").await;
    let other_project = life.create_project(&goal_id, "Find a coach").await;
    let topic_id = create_topic(&life, "Running").await;
    let (note, other_note) = (
        create_note(&life, "Training plan").await,
        create_note(&life, "Shoe sizes").await,
    );
    let add = life.json(&[
        "action",
        "add",
        "Buy shoes",
        "--do",
        "tomorrow",
        "--priority",
        "p3",
        "--time",
        "15:30",
        "--project",
        &project_id,
        "--neurobit",
        &note,
        "--topic",
        &topic_id,
    ]);
    let id = id_of(&add);
    let mut action = add["action"].clone();
    assert_eq!(action["time"], "15:30");
    assert_eq!(action["topic_ids"], json!([topic_id]));

    for (command, field, value) in [
        (
            &["rename", &id, "Buy trail shoes"] as &[&str],
            "title",
            json!("Buy trail shoes"),
        ),
        (&["priority", &id, "p1"], "priority", json!("p1")),
        (
            &["note", &id, "For the race"],
            "note",
            json!("For the race"),
        ),
        (&["time", &id, "08:05"], "time", json!("08:05")),
        (&["time", &id, "--no-time"], "time", Value::Null),
        (
            &["deadline", &id, "friday"],
            "deadline",
            json!("2027-01-15"),
        ),
        (&["deadline", &id, "--no-deadline"], "deadline", Value::Null),
        (
            &["link", &id, "--project", &other_project],
            "project_id",
            json!(other_project),
        ),
        (&["link", &id, "--no-project"], "project_id", Value::Null),
        (
            &["neurobit", &id, &other_note],
            "neurobit_id",
            json!(other_note),
        ),
        (
            &["neurobit", &id, "--no-neurobit"],
            "neurobit_id",
            Value::Null,
        ),
    ] {
        action[field] = value;

        let changed = life.json(&[&["action"], command].concat());

        assert_eq!(changed["action"], action, "{command:?}");
    }
}

#[tokio::test]
async fn an_action_names_the_person_it_is_about() {
    let life = LifeOs::start().await;
    let person = |name: &str| {
        let created = life.json(&["person", "create", name]);
        created["person"]["id"].as_str().unwrap().to_owned()
    };
    let (priya, omar) = (person("Priya Nair"), person("Omar"));

    let added = life.json(&["action", "add", "Ask about pricing", "--person", &priya]);

    assert_eq!(added["action"]["person_id"], json!(priya));
    let id = id_of(&added);
    let named = json!({ "id": priya, "title": "Priya Nair" });
    assert_eq!(life.json(&["today"])["open"][0]["person"], named);
    assert_eq!(
        life.json(&["action", "list"])["actions"][0]["person"],
        named
    );
    for list in [&["today"] as &[&str], &["action", "list"]] {
        let text = life.run(list).stdout;
        let line = "Ask about pricing  [Person: Priya Nair]\n";
        assert!(text.contains(line), "{text}");
    }
    let changed = life.json(&["action", "person", &id, &omar]);
    assert_eq!(changed["action"]["person_id"], json!(omar));
    let cleared = life.json(&["action", "person", &id, "--no-person"]);
    assert_eq!(cleared["action"]["person_id"], Value::Null);
}

#[tokio::test]
async fn an_action_that_waits_has_a_list_of_its_own() {
    let life = LifeOs::start().await;
    let id = id_of(&life.json(&["action", "add", "Hear from the landlord"]));

    let waiting = life.json(&["action", "wait", &id, "--since", "2027-01-08"]);

    assert_eq!(waiting["action"]["waiting_since"], "2027-01-08");
    let today = life.json(&["today"]);
    assert_eq!(today["open"], json!([]));
    assert_eq!(today["waiting"][0]["id"], json!(id));
    assert_eq!(today["waiting"][0]["timing"], Value::Null);
    let text = life.run(&["today"]).stdout;
    assert!(text.contains("\nWaiting (1)\n"), "{text}");
    assert!(
        text.contains("the landlord  [since 2027-01-08]\n"),
        "{text}"
    );
    let text = life.run(&["action", "list"]).stdout;
    assert!(text.contains("  [waiting since 2027-01-08]\n"), "{text}");
    let future = life.run(&["action", "wait", &id, "--since", "tomorrow"]);
    assert_eq!(future.exit, 2, "{}", future.stderr);

    let resumed = life.json(&["action", "resume", &id]);
    assert_eq!(resumed["action"]["waiting_since"], Value::Null);
    let today = life.json(&["today"]);
    assert_eq!(today["open"][0]["id"], json!(id));
    assert_eq!(today["waiting"], json!([]));
}

#[tokio::test]
async fn a_deadline_stands_beside_the_do_date() {
    let life = LifeOs::start().await;

    let added = life.json(&["action", "add", "Send the tax return", "--deadline", "+2d"]);

    assert_eq!(added["action"]["do_date"], TODAY);
    assert_eq!(added["action"]["deadline"], "2027-01-13");
    for list in [&["today"] as &[&str], &["action", "list"]] {
        let text = life.run(list).stdout;
        assert!(text.contains("tax return  [due 2027-01-13]\n"), "{text}");
    }
    let id = id_of(&added);
    let again = [
        "action",
        "add",
        "Send the tax return",
        "--id",
        &id,
        "--deadline",
    ];
    for (deadline, day) in [("+2d", "2027-01-13"), ("in 3 days", "2027-01-14")] {
        let repeated = life.json(&[&again as &[&str], &[deadline]].concat());
        assert_eq!(repeated["action"]["id"], json!(id));
        assert_eq!(repeated["action"]["deadline"], day);
    }
    let moved = life.json(&["action", "move", &id, "--to", "2027-01-20"]);
    assert_eq!(moved["action"]["deadline"], "2027-01-14");
}

#[tokio::test]
async fn a_note_is_written_added_to_and_cleared() {
    let life = LifeOs::start().await;
    let ask = "- Ask about pricing";

    let added = life.json(&["action", "add", "Call Priya", "--note", ask]);

    assert_eq!(added["action"]["note"], ask);
    let id = id_of(&added);
    assert_eq!(life.json(&["today"])["open"][0]["note"], ask);
    assert!(life.run(&["today"]).stdout.contains("Call Priya  [note]"));
    let list = life.run(&["action", "list"]).stdout;
    assert!(list.contains("Call Priya  [note]"), "{list}");
    life.json(&["action", "complete", &id]);
    let longer = life.json(&["action", "note", &id, "And dates.", "--append"]);
    assert_eq!(
        longer["action"]["note"],
        "- Ask about pricing\n\nAnd dates."
    );
    assert_eq!(
        life.run(&["action", "note", &id, ""]).stdout,
        format!("\"Call Priya\" has no note now.\nId: {id}\n")
    );
    assert_eq!(life.json(&["today"])["completed_today"][0]["note"], "");
}

#[tokio::test]
async fn list_has_every_open_action_and_the_others_of_the_days() {
    let life = LifeOs::start().await;
    let goal_id = life.create_goal().await;
    let project_id = life.create_project(&goal_id, "Build a base").await;
    let topic_id = create_topic(&life, "Running").await;
    let note = create_note(&life, "Training plan").await;
    assert_eq!(life.json(&["action", "list"])["actions"], json!([]));
    let future = id_of(&life.json(&[
        "action",
        "add",
        "Race",
        "--do",
        "2027-03-01",
        "--project",
        &project_id,
        "--topic",
        &topic_id,
        "--neurobit",
        &note,
    ]));
    let done = id_of(&life.json(&["action", "add", "Stretch"]));
    life.json(&["day", "star", &done]);
    life.json(&["action", "complete", &done, "--on", YESTERDAY]);
    let dropped = id_of(&life.json(&["action", "add", "Swim", "--do", "2027-02-01"]));
    life.json(&["action", "drop", &dropped]);
    life.json(&["day", "star", &future, "--on", "2027-03-01"]);

    let today = life.json(&["action", "list"]);

    assert_eq!(
        (&today["from"], &today["to"]),
        (&json!(TODAY), &json!(TODAY))
    );
    assert_eq!(titles(&today["actions"]), ["Stretch", "Swim", "Race"]);
    let race = &today["actions"][2];
    assert_eq!(race["starred"], true);
    assert_eq!(
        race["project"],
        json!({ "id": project_id, "title": "Build a base" })
    );
    assert_eq!(
        race["topics"],
        json!([{ "id": topic_id, "title": "Running" }])
    );
    assert_eq!(
        race["neurobit"],
        json!({ "id": note, "title": "Training plan" })
    );
    assert_eq!(today["actions"][0]["starred"], true);
    assert_eq!(today["actions"][1]["starred"], false);
    let text = life.run(&["action", "list"]).stdout;
    assert!(
        text.contains("★ p2               Stretch  [done]\n"),
        "{text}"
    );
    assert!(text.contains("Swim  [dropped]\n"), "{text}");
    assert!(
        text.contains("Race  [Project: Build a base]  [NeuroBit: Training plan]  [Topic: Running]"),
        "{text}"
    );

    // One end alone also names a range, on either side of today.
    let past = life.json(&["action", "list", "--to", "2027-01-05"]);
    assert_eq!(
        (&past["from"], &past["to"]),
        (&json!("2027-01-05"), &json!("2027-01-05"))
    );
    assert_eq!(titles(&past["actions"]), ["Race"]);
    let ahead = life.json(&["action", "list", "--from", "2027-02-01"]);
    assert_eq!(
        (&ahead["from"], &ahead["to"]),
        (&json!("2027-02-01"), &json!("2027-02-01"))
    );
    assert_eq!(titles(&ahead["actions"]), ["Swim", "Race"]);
}

#[tokio::test]
async fn show_has_all_of_one_action_however_long_ago() {
    let life = LifeOs::start().await;
    let goal_id = life.create_goal().await;
    let project_id = life.create_project(&goal_id, "Build a base").await;
    let topic_id = create_topic(&life, "Running").await;
    let added = life.json(&[
        "action",
        "add",
        "Buy shoes",
        "--time",
        "15:30",
        "--deadline",
        "friday",
        "--note",
        "Size 42\nNot white",
        "--project",
        &project_id,
        "--topic",
        &topic_id,
    ]);
    let id = id_of(&added);
    life.json(&["day", "star", &id]);

    let shown = life.json(&["action", "show", &id]);

    let listed = life.json(&["action", "list"])["actions"][0].take();
    let mut expected = listed.clone();
    expected["passed_days"] = json!([]);
    assert_eq!(shown, json!({ "schema_version": 1, "action": expected }));
    assert_eq!(listed["starred"], true);
    let addr = life.addr().to_string();
    let next_day = |args: &[&str]| {
        let run = lifeos(&[args, &["--server", &addr, "--today", TOMORROW]].concat());
        assert_eq!(run.exit, 0, "{run:?}");
        run.stdout
    };
    next_day(&["action", "move", &id, "--to", "today"]);
    assert_eq!(
        next_day(&["action", "show", &id]),
        format!(
            "Buy shoes\nId: {id}\nState: open\nDo Date: {TOMORROW}\nTime: 15:30\n\
             Deadline: 2027-01-15\nPriority: p2\nProject: {project_id}  Build a base\n\
             Topic: {topic_id}  Running\nWas planned for: {TODAY}\n\nNote\nSize 42\nNot white\n"
        )
    );

    life.json(&["action", "complete", &id, "--on", "2020-05-01"]);
    let old = life.json(&["action", "show", &id]);
    assert_eq!(old["action"]["completed_on"], "2020-05-01");
    let unknown = life.run(&["action", "show", &topic_id, "--json"]);
    assert_eq!(
        (unknown.exit, &unknown.error()["code"]),
        (4, &json!("not_found"))
    );
}

#[tokio::test]
async fn the_start_of_an_id_does_when_only_one_fits() {
    let life = LifeOs::start().await;
    let goal = life.create_goal().await;
    let project = life.create_project(&goal, "Open the beta").await;
    let topic = create_topic(&life, "Running").await;
    let add = |title: &str, id: &str| life.json(&["action", "add", title, "--id", id]);
    let (milk, bread) = (
        "0198b1c2-7d3e-7a10-9c44-5a1f0e6b2d71",
        "0198b1c2-7d3f-7a10-9c44-5a1f0e6b2d71",
    );
    add("Buy milk", milk);
    add("Buy bread", bread);

    let done = life.json(&["action", "complete", "0198B1C2-7d3e"]);
    assert_eq!(done["action"]["id"], milk);

    let several = life.run(&["action", "drop", "0198b1c2", "--json"]);
    assert_eq!(several.exit, 4);
    assert_eq!(
        several.error(),
        json!({
            "code": "ambiguous",
            "message": "more than one Action has an id that starts with 0198b1c2: “Buy bread”, \
                        “Buy milk”. Type more of the id",
            "matches": [
                { "id": bread, "title": "Buy bread" },
                { "id": milk, "title": "Buy milk" },
            ],
        })
    );
    let text = life.run(&["action", "drop", "0198"]).stderr;
    assert!(
        text.ends_with(&format!("\n\n  {bread}  Buy bread\n  {milk}  Buy milk\n")),
        "{text}"
    );
    assert_eq!(titles(&life.json(&["today"])["open"]), ["Buy bread"]);

    // Only a thing of the right kind fits.
    let none = life.run(&["action", "link", bread, "--project", "0198b1c2", "--json"]);
    assert_eq!((none.exit, &none.error()["code"]), (4, &json!("not_found")));
    let shoes = life.json(&[
        "action",
        "add",
        "Buy shoes",
        "--project",
        &project[..8],
        "--topic",
        &topic[..8],
    ]);
    assert_eq!(shoes["action"]["project_id"], json!(project));
    assert_eq!(shoes["action"]["topic_ids"], json!([topic]));
    let more = [
        "action",
        "topics",
        "0198b1c2-7d3f",
        "--add-topic",
        &topic[..8],
    ];
    assert_eq!(life.json(&more)["action"]["topic_ids"], json!([topic]));
}

/// Each kind has a table of its own on the server.
#[tokio::test]
async fn every_kind_of_thing_has_a_short_id() {
    let life = LifeOs::start().await;
    let id = |answer: Value, thing: &str| answer[thing]["id"].as_str().unwrap().to_owned();
    let create = |args: &[&str], thing: &str| id(life.json(args), thing)[..13].to_owned();
    let aspiration = create(&["aspiration", "create", "Health"], "aspiration");
    let target = ["--target", "2027-06-30"];
    let goal = ["goal", "create", "Run a 10K", "--aspiration", &aspiration];
    let goal = create(&[&goal as &[&str], &target].concat(), "goal");
    let project = ["project", "create", "Build a base", "--goal", &goal];
    let project = create(&[&project as &[&str], &target].concat(), "project");
    let routine = ["routine", "create", "Morning run", "--goal", &goal];
    let routine = create(&[&routine as &[&str], &["--no-days"]].concat(), "routine");
    let tracker = create(&["tracker", "create", "Ran", "--kind", "yes-no"], "tracker");
    let topic = create(&["topic", "create", "Running"], "topic");
    let note = create(&["neurobit", "create", "Tea", "--kind", "note"], "neurobit");
    let person = create(&["person", "create", "Ana Silva"], "person");
    let talk = create(&["interaction", "add", &person], "interaction");
    let mark = create(&["notable", "mark", "person", &person], "notable");

    for (args, says) in [
        (["aspiration", "show", &aspiration].as_slice(), "Health"),
        (&["goal", "show", &goal], "Run a 10K"),
        (&["project", "show", &project], "Build a base"),
        (&["routine", "show", &routine], "Morning run"),
        (&["tracker", "record", &tracker, "yes"], "Ran"),
        (&["topic", "show", &topic], "Running"),
        (&["neurobit", "show", &note], "Tea"),
        (&["person", "show", &person], "Ana Silva"),
        (
            &["interaction", "edit", &talk, "--note", "Called"],
            "Called",
        ),
        (
            &["notable", "edit", &mark, "--note", "It helped"],
            "It helped",
        ),
    ] {
        let run = life.run(args);
        assert_eq!(run.exit, 0, "{run:?}");
        assert!(run.stdout.contains(says), "{run:?}");
    }
}

#[tokio::test]
async fn list_can_leave_out_other_days_and_other_projects() {
    let life = LifeOs::start().await;
    let goal = life.create_goal().await;
    let base = life.create_project(&goal, "Build a base").await;
    let race = life.create_project(&goal, "Pick a race").await;
    let add = |title: &str, day: &str, more: &[&str]| {
        id_of(&life.json(&[&["action", "add", title, "--do", day], more].concat()))
    };
    let of_base: &[&str] = &["--project", &base];
    add("Backlog", YESTERDAY, of_base);
    add("Today", TODAY, &[]);
    let done = add("Done early", "2027-03-01", of_base);
    life.json(&["action", "complete", &done, "--on", TOMORROW]);
    let dropped = add("Dropped", "2027-01-13", &[]);
    life.json(&["action", "drop", &dropped]);
    add("First day", TOMORROW, &[]);
    add("Last day", "2027-01-18", of_base);
    add("Day after", "2027-01-19", of_base);
    let days: &[&str] = &["--from", TOMORROW, "--to", "2027-01-18"];

    for (flags, expected) in [
        (
            [days, &["--days-only"]].concat(),
            &["First day", "Dropped", "Last day", "Done early"] as &[&str],
        ),
        (
            [days, of_base].concat(),
            &["Backlog", "Last day", "Day after", "Done early"],
        ),
        (
            [days, of_base, &["--days-only"]].concat(),
            &["Last day", "Done early"],
        ),
        (vec!["--days-only"], &["Today", "Dropped"]),
        (vec!["--project", &race], &[]),
    ] {
        let list = life.json(&[&["action", "list"], flags.as_slice()].concat());
        assert_eq!(titles(&list["actions"]), expected, "{flags:?}");
    }

    let none = life.run(&["action", "list", "--project", &race]).stdout;
    assert_eq!(
        none,
        format!("No open Actions of this Project, and no others from {TODAY} to {TODAY}.\n")
    );
    let past = ["--to", "2026-12-01", "--from", "2026-12-01", "--days-only"];
    let none = life.run(&[&["action", "list"], &past as &[&str]].concat());
    assert_eq!(none.stdout, "No Actions from 2026-12-01 to 2026-12-01.\n");
    let unknown = Uuid::new_v4().to_string();
    let refused = life.run(&["action", "list", "--project", &unknown, "--json"]);
    assert_eq!(
        (refused.exit, &refused.error()["code"]),
        (4, &json!("not_found"))
    );
}

#[tokio::test]
async fn a_half_done_add_says_that_the_action_exists() {
    let life = LifeOs::start().await;
    let topic_id = create_topic(&life, "Running").await;
    let unknown = Uuid::new_v4().to_string();
    let add = ["action", "add", "Buy shoes", "--time", "15:30", "--topic"];

    let half = life.run(&[&add as &[&str], &[&unknown, "--json"]].concat());

    assert_eq!(half.exit, 4);
    let error = half.error();
    assert_eq!(error["code"], "not_found");
    let id = error["action_id"].as_str().unwrap();
    let message = error["message"].as_str().unwrap();
    assert!(
        message.contains(&format!("added with the id {id}")),
        "{message}"
    );
    // The message says to repeat it with the id, corrected.
    let whole = life.json(&[&add as &[&str], &[&topic_id, "--id", id]].concat());
    assert_eq!(whole["action"]["topic_ids"], json!([topic_id]));
    let later = ["action", "add", "Buy shoes", "--time", "16:00", "--id", id];
    assert_eq!(life.json(&later)["action"]["time"], "16:00");
    assert_eq!(titles(&life.json(&["today"])["open"]), ["Buy shoes"]);
}

#[tokio::test]
async fn a_routine_comes_on_today_once() {
    let life = LifeOs::start().await;
    let goal_id = life.create_goal().await;
    let routine_id = create_monday_routine(&life, &goal_id, "Morning run").await;

    let first = life.json(&["routine", "add-today", &routine_id, "--priority", "p1"]);

    assert_eq!(first["action"]["title"], "Morning run");
    assert_eq!(first["action"]["priority"], "p1");
    assert_eq!(first["action"]["routine_id"], json!(routine_id));
    assert_eq!(life.json(&["routine", "add-today", &routine_id]), first);
    assert_eq!(titles(&life.json(&["today"])["open"]), ["Morning run"]);
}
