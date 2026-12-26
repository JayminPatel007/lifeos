use std::thread;

use serde_json::{Value, json};
use uuid::Uuid;

use crate::rig::{LifeOs, TODAY, YESTERDAY};

const LONG: &str =
    "Read \"chapter 4\", and it's $(fine) `now` \\n.\n\n- 👩‍👩‍👧 agreed\n\t- ñ – done\n\nMore soon.";

fn new_id() -> String {
    Uuid::new_v4().to_string()
}

fn id_in(answer: &Value, thing: &str) -> String {
    let id = answer[thing]["id"].as_str();
    id.unwrap_or_else(|| panic!("no id in {answer}")).to_owned()
}

fn topic(life: &LifeOs, title: &str) -> String {
    id_in(&life.json(&["topic", "create", title]), "topic")
}

fn person(life: &LifeOs, name: &str) -> String {
    id_in(&life.json(&["person", "create", name]), "person")
}

fn action(life: &LifeOs, title: &str) -> String {
    id_in(&life.json(&["action", "add", title]), "action")
}

fn neurobit(life: &LifeOs, title: &str, kind: &str) -> String {
    let created = life.json(&["neurobit", "create", title, "--kind", kind]);
    id_in(&created, "neurobit")
}

/// The arguments of an edit, and the fields it changes.
type Edit<'a> = (&'a [&'a str], &'a [(&'a str, Value)]);

/// Runs each edit of the table, and checks that `show` then has every other field as it was.
fn each_edit_leaves_the_rest(life: &LifeOs, thing: &str, edits: &[Edit], show: impl Fn() -> Value) {
    let mut expected = show();
    for (edit, changes) in edits {
        for (field, value) in *changes {
            assert_ne!(expected[field], *value, "{edit:?} changes nothing");
            expected[field] = value.clone();
        }
        if let Some(version) = expected.get("version").and_then(Value::as_i64) {
            expected["version"] = json!(version + 1);
        }

        let answer = life.json(&[&[thing], *edit].concat());

        assert_eq!(answer[thing], expected, "{edit:?}");
        assert_eq!(show(), expected, "{edit:?}");
    }
}

/// `create` twice with one id leaves one, and other fields are a conflict.
fn a_repeat_adds_nothing(life: &LifeOs, create: &[&str], other: &[&str], list: (&[&str], &str)) {
    let id = new_id();
    let first = life.json(&[create, &["--id", &id]].concat());
    assert_eq!(life.json(&[create, &["--id", &id]].concat()), first);

    let refused = life.run(&[other, &["--id", &id, "--json"]].concat());
    assert_eq!(refused.exit, 4, "{refused:?}");
    assert_eq!(refused.error()["code"], "conflict", "{refused:?}");

    let (command, things) = list;
    let listed = life.json(command);
    let ids: Vec<_> = (listed[things].as_array().unwrap().iter())
        .map(|thing| thing["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [id]);
}

#[tokio::test]
async fn a_repeated_create_leaves_one() {
    let life = LifeOs::start().await;

    a_repeat_adds_nothing(
        &life,
        &["topic", "create", "Running", "--description", "Races"],
        &["topic", "create", "Sleep"],
        (&["topic", "list"], "topics"),
    );
    a_repeat_adds_nothing(
        &life,
        &["neurobit", "create", "Why We Sleep", "--kind", "media"],
        &["neurobit", "create", "Why We Sleep", "--kind", "note"],
        (&["neurobit", "list"], "neurobits"),
    );
    a_repeat_adds_nothing(
        &life,
        &["person", "create", "Ana Silva", "--note", "Met at a race"],
        &["person", "create", "Ben"],
        (&["person", "list"], "people"),
    );
    let ana = life.json(&["person", "list"])["people"][0]["id"].take();
    let ana = ana.as_str().unwrap();
    a_repeat_adds_nothing(
        &life,
        &["interaction", "add", ana, "--note", "Called"],
        &["interaction", "add", ana, "--note", "Wrote"],
        (&["interaction", "list"], "interactions"),
    );
    let ben = person(&life, "Ben");
    a_repeat_adds_nothing(
        &life,
        &["notable", "mark", "person", ana, "--note", "She helped"],
        &["notable", "mark", "person", &ben],
        (&["notable", "list"], "notables"),
    );
}

#[tokio::test]
async fn each_field_of_a_topic_changes_alone() {
    let life = LifeOs::start().await;
    let create = ["topic", "create", "Running", "--description", "Races."];
    let id = id_in(&life.json(&create), "topic");

    each_edit_leaves_the_rest(
        &life,
        "topic",
        &[
            (
                &["edit", &id, "--title", "Trail running"],
                &[("title", json!("Trail running"))],
            ),
            (
                &["edit", &id, "--append", "--description", "And rest."],
                &[("description", json!("Races.\n\nAnd rest."))],
            ),
            (
                &["edit", &id, "--description", "- Rest"],
                &[("description", json!("- Rest"))],
            ),
            (
                &["edit", &id, "--description", ""],
                &[("description", json!(""))],
            ),
        ],
        || life.json(&["topic", "show", &id])["topic"].take(),
    );
}

#[tokio::test]
async fn each_field_of_a_neurobit_changes_alone() {
    let life = LifeOs::start().await;
    let (sleep, health) = (topic(&life, "Sleep"), topic(&life, "Health"));
    let (sleep_link, health_link) = (
        json!({ "id": sleep, "title": "Sleep" }),
        json!({ "id": health, "title": "Health" }),
    );
    let created = life.json(&[
        "neurobit",
        "create",
        "Why We Sleep",
        "--kind",
        "media",
        "--url",
        "https://example.com/sleep",
        "--body",
        "Priya suggested it.",
        "--topic",
        &sleep,
    ]);
    let id = id_in(&created, "neurobit");
    assert_eq!(
        created,
        json!({
            "schema_version": 1,
            "neurobit": {
                "id": id,
                "title": "Why We Sleep",
                "kind": "media",
                "stage": "plan",
                "rating": null,
                "url": "https://example.com/sleep",
                "body": "Priya suggested it.",
                "topics": [sleep_link],
                "version": 1,
            },
        })
    );

    let with_both = {
        let mut both = [(&sleep, &sleep_link), (&health, &health_link)];
        both.sort_by_key(|(id, _)| *id);
        json!(both.map(|(_, link)| link))
    };
    each_edit_leaves_the_rest(
        &life,
        "neurobit",
        &[
            (
                &["stage", &id, "completed"],
                &[("stage", json!("completed"))],
            ),
            (&["rate", &id, "4"], &[("rating", json!(4))]),
            // From here on, each edit has a stage and a rating to lose.
            (
                &["edit", &id, "--title", "Why we sleep"],
                &[("title", json!("Why we sleep"))],
            ),
            (
                &["edit", &id, "--url", "https://example.com/b"],
                &[("url", json!("https://example.com/b"))],
            ),
            (
                &["edit", &id, "--append", "--body", "She was right."],
                &[("body", json!("Priya suggested it.\n\nShe was right."))],
            ),
            (
                &["edit", &id, "--add-topic", &health],
                &[("topics", with_both)],
            ),
            (
                &["edit", &id, "--remove-topic", &sleep],
                &[("topics", json!([health_link]))],
            ),
            (
                &["edit", &id, "--topic", &sleep],
                &[("topics", json!([sleep_link]))],
            ),
            (&["edit", &id, "--no-url"], &[("url", Value::Null)]),
            (&["edit", &id, "--no-topics"], &[("topics", json!([]))]),
            (&["rate", &id, "--no-rating"], &[("rating", Value::Null)]),
            (&["rate", &id, "5"], &[("rating", json!(5))]),
            // The server clears the rating of what is not completed.
            (
                &["stage", &id, "viewing"],
                &[("stage", json!("viewing")), ("rating", Value::Null)],
            ),
            (&["edit", &id, "--body", LONG], &[("body", json!(LONG))]),
        ],
        || life.json(&["neurobit", "show", &id])["neurobit"].take(),
    );
}

#[tokio::test]
async fn one_create_saves_a_book_that_is_finished_and_rated() {
    let life = LifeOs::start().await;
    let create = ["neurobit", "create", "Why We Sleep", "--kind", "media"];

    let rated = life.json(
        &[
            &create as &[&str],
            &["--stage", "completed", "--rating", "4"],
        ]
        .concat(),
    );
    let viewing = life.json(&[&create as &[&str], &["--stage", "viewing"]].concat());

    let state = |bit: &Value| {
        let bit = &bit["neurobit"];
        (
            bit["stage"].clone(),
            bit["rating"].clone(),
            bit["version"].clone(),
        )
    };
    assert_eq!(state(&rated), (json!("completed"), json!(4), json!(1)));
    let id = id_in(&rated, "neurobit");
    assert_eq!(life.json(&["neurobit", "show", &id]), rated);
    assert_eq!(state(&viewing), (json!("viewing"), Value::Null, json!(1)));
}

#[tokio::test]
async fn each_field_of_a_person_changes_alone() {
    let life = LifeOs::start().await;
    let running = topic(&life, "Running");
    let create = ["person", "create", "Ana Silva", "--note", "Met at a race."];
    let created = life.json(&[&create as &[&str], &["--topic", &running]].concat());
    let id = id_in(&created, "person");
    let link = json!({ "id": running, "title": "Running" });
    assert_eq!(
        created["person"],
        json!({
            "id": id,
            "name": "Ana Silva",
            "note": "Met at a race.",
            "topics": [link],
            "version": 1,
        })
    );

    each_edit_leaves_the_rest(
        &life,
        "person",
        &[
            (&["edit", &id, "--name", "Ana"], &[("name", json!("Ana"))]),
            (
                &["edit", &id, "--append", "--note", "Has two dogs."],
                &[("note", json!("Met at a race.\n\nHas two dogs."))],
            ),
            (
                &["edit", &id, "--remove-topic", &running],
                &[("topics", json!([]))],
            ),
            (
                &["edit", &id, "--add-topic", &running],
                &[("topics", json!([link]))],
            ),
            (&["edit", &id, "--no-topics"], &[("topics", json!([]))]),
            (
                &["edit", &id, "--topic", &running],
                &[("topics", json!([link]))],
            ),
            (&["edit", &id, "--note", LONG], &[("note", json!(LONG))]),
        ],
        || life.json(&["person", "show", &id])["person"].take(),
    );
}

#[tokio::test]
async fn each_field_of_an_interaction_changes_alone() {
    let life = LifeOs::start().await;
    let running = topic(&life, "Running");
    let ana = person(&life, "Ana Silva");
    let link = json!({ "id": running, "title": "Running" });
    // An edit finds it however old it is.
    let created = life.json(&[
        "interaction",
        "add",
        &ana,
        "--on",
        "1999-12-31",
        "--note",
        "Called.",
        "--topic",
        &running,
    ]);
    let id = id_in(&created, "interaction");
    assert_eq!(
        created["interaction"],
        json!({
            "id": id,
            "person": { "id": ana, "title": "Ana Silva" },
            "on": "1999-12-31",
            "note": "Called.",
            "topics": [link],
        })
    );

    each_edit_leaves_the_rest(
        &life,
        "interaction",
        &[
            (
                &["edit", &id, "--append", "--note", "Wrote."],
                &[("note", json!("Called.\n\nWrote."))],
            ),
            (
                &["edit", &id, "--remove-topic", &running],
                &[("topics", json!([]))],
            ),
            (
                &["edit", &id, "--add-topic", &running],
                &[("topics", json!([link]))],
            ),
            (&["edit", &id, "--no-topics"], &[("topics", json!([]))]),
            (
                &["edit", &id, "--topic", &running],
                &[("topics", json!([link]))],
            ),
            (
                &["edit", &id, "--on", YESTERDAY],
                &[("on", json!(YESTERDAY))],
            ),
            (&["edit", &id, "--note", ""], &[("note", json!(""))]),
        ],
        || life.json(&["person", "show", &ana])["interactions"][0].take(),
    );
}

#[tokio::test]
async fn a_long_text_comes_from_a_file_or_stdin() {
    let life = LifeOs::start().await;
    let ana = person(&life, "Ana Silva");
    let note = neurobit(&life, "Training plan", "note");
    let path = std::env::temp_dir().join(format!("lifeos-{}.md", Uuid::new_v4()));
    std::fs::write(&path, LONG).unwrap();
    let file = path.to_str().unwrap();

    let from_file = life.json(&["person", "edit", &ana, "--note-file", file]);
    let created = life.json(&["topic", "create", "Running", "--description-file", file]);
    std::fs::remove_file(&path).unwrap();
    let edit = ["neurobit", "edit", &note, "--body-file", "-"];
    let from_stdin = life.run_with_stdin(&edit, LONG);

    assert_eq!(from_file["person"]["note"], LONG);
    assert_eq!(created["topic"]["description"], LONG);
    assert_eq!(from_stdin.exit, 0, "{from_stdin:?}");
    let shown = life.json(&["neurobit", "show", &note]);
    assert_eq!(shown["neurobit"]["body"], LONG);
    let text = life.run(&["neurobit", "show", &note]).stdout;
    assert_eq!(
        text,
        format!("Training plan\nId: {note}\nKind: note\n\n{LONG}\n")
    );
}

#[tokio::test]
async fn an_old_version_is_stale_and_changes_nothing() {
    let life = LifeOs::start().await;
    let running = topic(&life, "Running");
    let ana = person(&life, "Ana Silva");
    let bit = neurobit(&life, "Why We Sleep", "media");
    life.json(&["person", "edit", &ana, "--note", "Newer"]);
    life.json(&["neurobit", "stage", &bit, "completed"]);

    for (show, edit) in [
        (
            ["person", "show", &ana],
            &["edit", &ana, "--note", "Mine"] as &[&str],
        ),
        (
            ["person", "show", &ana],
            &["edit", &ana, "--add-topic", &running],
        ),
        (
            ["neurobit", "show", &bit],
            &["edit", &bit, "--append", "--body", "Mine"],
        ),
        (
            ["neurobit", "show", &bit],
            &["edit", &bit, "--add-topic", &running],
        ),
        (["neurobit", "show", &bit], &["rate", &bit, "3"]),
        (["neurobit", "show", &bit], &["stage", &bit, "viewing"]),
    ] {
        let thing = show[0];
        let before = life.json(&show);

        let old = life.run(&[&[thing], edit, &["--if-version", "1", "--json"]].concat());

        assert_eq!(old.exit, 4, "{old:?}");
        assert_eq!(old.error()["code"], "stale");
        assert_eq!(life.json(&show), before);

        let version = before[thing]["version"].to_string();
        let current = life.json(&[&[thing], edit, &["--if-version", &version]].concat());
        assert_ne!(current[thing], before[thing], "{edit:?}");
    }
}

#[tokio::test]
async fn topics_added_at_once_are_all_kept() {
    let life = LifeOs::start().await;
    let mut topics = ["Running", "Sleep", "Health"].map(|title| topic(&life, title));
    topics.sort_unstable();
    let ana = person(&life, "Ana Silva");
    let bit = neurobit(&life, "Why We Sleep", "media");

    for (thing, id) in [("person", &ana), ("neurobit", &bit)] {
        thread::scope(|scope| {
            for topic in &topics {
                scope.spawn(|| life.json(&[thing, "edit", id, "--add-topic", topic]));
            }
        });

        let shown = life.json(&[thing, "show", id]);
        let kept: Vec<_> = (shown[thing]["topics"].as_array().unwrap().iter())
            .map(|topic| topic["id"].as_str().unwrap())
            .collect();
        assert_eq!(kept, topics);
    }
}

#[tokio::test]
async fn the_topics_of_an_action_and_a_goal_change_alone() {
    let life = LifeOs::start().await;
    let goal = life.create_goal().await;
    let mut ids = ["Running", "Sleep"].map(|title| topic(&life, title));
    ids.sort_unstable();
    let [first, second] = &ids;
    let open = action(&life, "Buy shoes");
    // One that ended years ago, and one that was dropped, are found as well.
    let done = action(&life, "Run");
    life.json(&["action", "move", &done, "--to", "2019-03-01"]);
    life.json(&["action", "complete", &done, "--on", "2019-03-02"]);
    let dropped = action(&life, "Swim");
    life.json(&["action", "move", &dropped, "--to", "2035-01-01"]);
    life.json(&["action", "drop", &dropped]);

    for (flags, topics) in [
        (
            &["--topic", first, "--topic", second] as &[&str],
            json!([first, second]),
        ),
        (&["--remove-topic", first], json!([second])),
        (&["--add-topic", first], json!([first, second])),
        (&["--no-topics"], json!([])),
        (&["--add-topic", second], json!([second])),
        (
            &["--add-topic", first, "--remove-topic", second],
            json!([first]),
        ),
        (&["--topic", second], json!([second])),
    ] {
        for (id, title) in [(&open, "Buy shoes"), (&done, "Run"), (&dropped, "Swim")] {
            // The title it has changes nothing, and answers the Action.
            let read = || life.json(&["action", "rename", id, title])["action"].take();
            let mut expected = read();
            expected["topic_ids"] = topics.clone();

            let changed = life.json(&[&["action", "topics", id], flags].concat());

            assert_eq!(changed["action"], expected, "{flags:?}");
            assert_eq!(read(), expected, "{flags:?}");
        }

        let changed = life.json(&[&["goal", "topics", &goal], flags].concat());
        assert_eq!(changed["goal"]["topic_ids"], topics, "{flags:?}");
    }
    let page = life.json(&["topic", "show", second]);
    assert_eq!(
        page["goals"],
        json!([{ "id": goal, "title": "Run a 10K", "status": "active", "target": "2027-06-30", "starts_on": null, "created_on": "2027-01-04" }])
    );
}

#[tokio::test]
async fn a_topic_shows_what_links_to_it() {
    let life = LifeOs::start().await;
    let id = topic(&life, "Running");
    let empty = life.run(&["topic", "show", &id]).stdout;
    assert_eq!(
        empty,
        format!("Running\nId: {id}\n\nNothing links to it.\n")
    );
    let other = topic(&life, "Sleep");
    let goal = life.create_goal().await;
    let (open, done) = (action(&life, "Buy shoes"), action(&life, "Stretch"));
    life.json(&["action", "complete", &done]);
    life.json(&["goal", "topics", &goal, "--topic", &id]);
    for action in [&open, &done] {
        life.json(&["action", "topics", action, "--topic", &id]);
    }
    let bit = neurobit(&life, "Training plan", "note");
    life.json(&["neurobit", "edit", &bit, "--add-topic", &id]);
    let ana = person(&life, "Ana Silva");
    life.json(&["person", "edit", &ana, "--add-topic", &id]);
    let add = ["interaction", "add", &ana, "--note", "A secret", "--topic"];
    let old = life.json(&[&add as &[&str], &[&id, "--on", "2020-01-01"]].concat());
    let new = life.json(&[&add as &[&str], &[&id]].concat());
    life.json(&[&add as &[&str], &[&other]].concat());

    let page = life.json(&["topic", "show", &id]);

    let ids = |things: &str| -> Vec<&str> {
        (page[things].as_array().unwrap().iter())
            .map(|thing| thing["id"].as_str().unwrap())
            .collect()
    };
    assert_eq!(ids("goals"), [&goal]);
    assert_eq!(ids("open_actions"), [&open]);
    assert_eq!(ids("recent_done"), [&done]);
    assert_eq!(ids("neurobits"), [&bit]);
    assert_eq!(
        page["people"],
        json!([{ "id": ana, "name": "Ana Silva", "last_interaction": TODAY }])
    );
    let ana = json!({ "id": ana, "title": "Ana Silva" });
    assert_eq!(
        page["interactions"],
        json!([
            { "id": id_in(&new, "interaction"), "person": ana, "on": TODAY },
            { "id": id_in(&old, "interaction"), "person": ana, "on": "2020-01-01" },
        ])
    );
    let text = life.run(&["topic", "show", &id]).stdout;
    assert!(text.contains("\nPeople (1)\n"), "{text}");
    assert!(!text.contains("secret"), "{text}");

    assert_eq!(
        life.json(&["topic", "list"])["topics"][0],
        json!({
            "id": id, "title": "Running",
            "goals": 1, "actions": 2, "neurobits": 1, "people": 1,
        })
    );
}

#[tokio::test]
async fn neurobits_are_listed_by_kind_and_stage_without_their_texts() {
    let life = LifeOs::start().await;
    let create = ["neurobit", "create", "--body", "A secret", "--kind"];
    for (title, kind) in [
        ("a", "media"),
        ("b", "media"),
        ("c", "note"),
        ("d", "document"),
    ] {
        life.json(&[&create as &[&str], &[kind, title]].concat());
    }
    let all = life.json(&["neurobit", "list"]);
    let b = all["neurobits"][1]["id"].as_str().unwrap();
    life.json(&["neurobit", "stage", b, "viewing"]);

    for (filter, titles) in [
        (&[] as &[&str], json!(["a", "b", "c", "d"])),
        (&["--kind", "media"], json!(["a", "b"])),
        (&["--kind", "note"], json!(["c"])),
        (&["--kind", "document"], json!(["d"])),
        (&["--stage", "viewing"], json!(["b"])),
        (&["--kind", "media", "--stage", "plan"], json!(["a"])),
        (&["--stage", "completed"], json!([])),
    ] {
        let list = life.json(&[&["neurobit", "list"], filter].concat());

        let listed: Vec<_> = (list["neurobits"].as_array().unwrap().iter())
            .map(|bit| bit["title"].clone())
            .collect();
        assert_eq!(json!(listed), titles, "{filter:?}");
        assert!(!list.to_string().contains("secret"), "{list}");
    }
    let text = life.run(&["neurobit", "list", "--stage", "viewing"]).stdout;
    assert_eq!(text, format!("{b}  media     viewing    b\n"));
}

#[tokio::test]
async fn people_and_interactions_come_newest_first() {
    let life = LifeOs::start().await;
    let ana = id_in(
        &life.json(&["person", "create", "Ana", "--note", "A secret"]),
        "person",
    );
    let ben = person(&life, "Ben");
    for (who, on, note) in [
        (&ana, "2026-12-11", "Old enough"),
        (&ben, YESTERDAY, "Called"),
        (&ana, TODAY, "Ran\nand talked"),
        (&ana, "2026-12-12", "Wrote"),
        (&ben, "2027-01-02", "Met"),
    ] {
        life.json(&["interaction", "add", who, "--on", on, "--note", note]);
    }
    let notes = |answer: &Value| -> Vec<String> {
        (answer["interactions"].as_array().unwrap().iter())
            .map(|i| i["note"].as_str().unwrap().to_owned())
            .collect()
    };

    // 30 days before today.
    let list = life.json(&["interaction", "list"]);
    assert_eq!(list["from"], "2026-12-12");
    assert_eq!(notes(&list), ["Ran\nand talked", "Called", "Met", "Wrote"]);
    let since = life.json(&["interaction", "list", "--from", YESTERDAY]);
    assert_eq!(notes(&since), ["Ran\nand talked", "Called"]);
    let show = life.json(&["person", "show", &ana]);
    assert_eq!(notes(&show), ["Ran\nand talked", "Wrote", "Old enough"]);
    let text = life.run(&["person", "show", &ana]).stdout;
    assert!(text.contains("Ana\n    Ran\n    and talked\n"), "{text}");

    let people = life.json(&["person", "list"]);
    assert_eq!(
        people["people"][0],
        json!({ "id": ana, "name": "Ana", "last_interaction": TODAY, "topics": [] })
    );
}

#[tokio::test]
async fn a_search_finds_a_word_in_every_title_and_text() {
    let life = LifeOs::start().await;
    let create = |args: &[&str]| id_in(&life.json(args), args[0]);
    let body = "Long runs by heart-rate, not by pace.";
    let book = create(&[
        "neurobit", "create", "80/20", "--kind", "media", "--body", body,
    ]);
    neurobit(&life, "Why We Sleep", "media");
    let topic = create(&[
        "topic",
        "create",
        "Running",
        "--description",
        "Heart-rate zones",
    ]);
    let ana = create(&[
        "person",
        "create",
        "Ana",
        "--note",
        "Has a heart-rate strap",
    ]);
    let old = [
        "interaction",
        "add",
        &ana,
        "--on",
        "1999-12-31",
        "--note",
        "Lent me her HEART-RATE strap",
    ];
    let talk = create(&old);
    let named = neurobit(&life, "Heart-rate log", "note");

    let found = life.json(&["search", "heart-rate"]);

    let hit = |kind: &str, id: &str, title: &str, excerpt: &str| {
        json!({
            "kind": kind, "id": id, "title": title, "excerpt": excerpt,
            "person_id": null, "on": null, "action": null, "status": null, "goal_id": null,
        })
    };
    let mut talked = hit("interaction", &talk, "Ana", "Lent me her HEART-RATE strap");
    talked["person_id"] = json!(ana);
    talked["on"] = json!("1999-12-31");
    assert_eq!(
        found,
        json!({
            "schema_version": 1,
            "query": "heart-rate",
            "total": 5,
            "hits": [
                hit("neurobit", &named, "Heart-rate log", ""),
                hit("topic", &topic, "Running", "Heart-rate zones"),
                hit("neurobit", &book, "80/20", body),
                hit("person", &ana, "Ana", "Has a heart-rate strap"),
                talked,
            ],
        })
    );
    assert_eq!(
        life.run(&["search", "strap lent"]).stdout,
        format!("{talk}  interaction  Ana  [on 1999-12-31]\n    Lent me her HEART-RATE strap\n")
    );
    assert_eq!(
        life.run(&["search", "swimming"]).stdout,
        "Nothing has \"swimming\".\n"
    );
}

#[tokio::test]
async fn a_search_finds_actions_and_says_what_became_of_each() {
    let life = LifeOs::start().await;
    let add =
        |title: &str, on: &str| id_in(&life.json(&["action", "add", title, "--do", on]), "action");
    let sent = add("Send the first invites", YESTERDAY);
    let later = add("Send the beta invites", "2027-01-20");
    let quote = add("Ask the printer for a quote", TODAY);
    let party = add("Invites for the party", TODAY);
    life.json(&["action", "complete", &sent, "--on", YESTERDAY]);
    life.json(&["action", "drop", &party]);
    life.json(&["action", "wait", &quote]);
    life.json(&["action", "note", &quote, "200 invites\non thick paper"]);

    let found = life.json(&["search", "invites"]);

    let action = |id: &str, title: &str, excerpt: &str, changes: &[(&str, &str)]| {
        let mut place = json!({
            "state": "open", "do_date": TODAY,
            "waiting_since": null, "completed_on": null, "dropped_on": null,
        });
        for (field, value) in changes {
            place[*field] = json!(value);
        }
        json!({
            "kind": "action", "id": id, "title": title, "excerpt": excerpt,
            "person_id": null, "on": null, "action": place, "status": null, "goal_id": null,
        })
    };
    let done = [
        ("state", "done"),
        ("do_date", YESTERDAY),
        ("completed_on", YESTERDAY),
    ];
    assert_eq!(
        found["hits"],
        json!([
            action(
                &later,
                "Send the beta invites",
                "",
                &[("do_date", "2027-01-20")]
            ),
            action(
                &party,
                "Invites for the party",
                "",
                &[("state", "dropped"), ("dropped_on", TODAY)]
            ),
            action(&sent, "Send the first invites", "", &done),
            action(
                &quote,
                "Ask the printer for a quote",
                "200 invites on thick paper",
                &[("waiting_since", TODAY)]
            ),
        ])
    );
    assert_eq!(
        life.run(&["search", "invites"]).stdout,
        format!(
            "{later}  action       Send the beta invites  [for 2027-01-20]\n\
             {party}  action       Invites for the party  [dropped {TODAY}]\n\
             {sent}  action       Send the first invites  [done {YESTERDAY}]\n\
             {quote}  action       Ask the printer for a quote  [for {TODAY}, waiting since {TODAY}]\n    \
             200 invites on thick paper\n"
        )
    );
}

#[tokio::test]
async fn a_search_finds_life_aspirations_goals_and_projects_and_says_how_each_stands() {
    let life = LifeOs::start().await;
    let why = "Every party begins at our table";
    let home = id_in(
        &life.json(&["aspiration", "create", "A home people visit", "--why", why]),
        "aspiration",
    );
    let goal = |title: &str| {
        let target = ["--aspiration", &home, "--target", "2027-05-31"];
        id_in(
            &life.json(&[&["goal", "create", title], &target[..]].concat()),
            "goal",
        )
    };
    let given_up = goal("A dinner party every week");
    let street = goal("A street party in May");
    life.json(&["goal", "status", &given_up, "dropped"]);
    life.json(&["goal", "status", &street, "active"]);
    let target = ["--goal", &street, "--target", "2027-04-30"];
    let plan = id_in(
        &life.json(&[&["project", "create", "Plan the party"], &target[..]].concat()),
        "project",
    );
    life.json(&["project", "status", &plan, "on-hold"]);

    let found = life.json(&["search", "party"]);

    let hit = |kind: &str, id: &str, title: &str, excerpt: &str, status: &str, goal: Value| {
        json!({
            "kind": kind, "id": id, "title": title, "excerpt": excerpt, "person_id": null,
            "on": null, "action": null, "status": status, "goal_id": goal,
        })
    };
    assert_eq!(
        found["hits"],
        json!([
            hit(
                "goal",
                &street,
                "A street party in May",
                "",
                "active",
                Value::Null
            ),
            hit(
                "goal",
                &given_up,
                "A dinner party every week",
                "",
                "dropped",
                Value::Null
            ),
            hit(
                "project",
                &plan,
                "Plan the party",
                "",
                "on-hold",
                json!(street)
            ),
            hit(
                "aspiration",
                &home,
                "A home people visit",
                why,
                "active",
                Value::Null
            ),
        ])
    );
    let kinds = [
        "--kind",
        "aspiration",
        "--kind",
        "goal",
        "--kind",
        "project",
    ];
    assert_eq!(
        life.run(&[&["search", "party"], &kinds[..]].concat())
            .stdout,
        format!(
            "{street}  goal         A street party in May  [active]\n\
             {given_up}  goal         A dinner party every week  [dropped]\n\
             {plan}  project      Plan the party  [on-hold]\n\
             {home}  aspiration   A home people visit  [active]\n    {why}\n"
        )
    );
    assert_eq!(
        life.json(&["search", "party", "--kind", "project"])["total"],
        1
    );
}

#[tokio::test]
async fn a_search_finds_reflections_and_reviews_and_says_which_each_is() {
    let life = LifeOs::start().await;
    let lonely = "I have not had friends over once.";
    let lesson = "Every plan to see friends was the first thing to go.";
    life.json(&[
        "day",
        "reflect",
        "--on",
        "1999-12-31",
        "--reflection",
        lonely,
    ]);
    life.json(&["day", "reflect", "--reflection", "Slept well."]);
    life.json(&["weekly-review", "edit", "--notes", "Called two friends"]);
    let start = "2026-11-09";
    life.json(&["duo-cycle", "create", "--start", start, "--priority", "Run"]);
    let looked_back = "Saw friends every week";
    life.json(&["duo-cycle", "review", "edit", "--notes", looked_back]);
    life.json(&["annual-review", "edit", "2026", "--highlights", "New job"]);
    life.json(&["annual-review", "edit", "2026", "--lessons", lesson]);
    let ask = id_in(&life.json(&["action", "add", "Ask friends over"]), "action");
    let monday = life.json(&["weekly-review", "show"])["weekly_review"]["week"].clone();

    let found = life.json(&["search", "friends"]);

    let hit = |kind: &str, id: &Value, title: &str, excerpt: &str, on: &Value| {
        json!({
            "kind": kind, "id": id, "title": title, "excerpt": excerpt,
            "person_id": null, "on": on, "action": null, "status": null, "goal_id": null,
        })
    };
    let day = json!("1999-12-31");
    assert_eq!(found["hits"][0]["id"], json!(ask));
    assert_eq!(
        found["hits"].as_array().unwrap()[1..],
        [
            hit("reflection", &day, "Reflection", lonely, &day),
            hit(
                "weekly-review",
                &monday,
                "Weekly review",
                "Called two friends",
                &monday
            ),
            hit(
                "duo-cycle-review",
                &json!(start),
                "DuoCycle review",
                looked_back,
                &json!(start)
            ),
            hit(
                "annual-review",
                &json!("2026"),
                "Annual review",
                lesson,
                &Value::Null
            ),
        ]
    );
    let monday = monday.as_str().unwrap();
    let reviews = ["--kind", "weekly-review", "--kind", "annual-review"];
    assert_eq!(
        life.run(&[&["search", "friends"], &reviews[..]].concat())
            .stdout,
        format!(
            "{monday}  weekly-review\n    Called two friends\n2026  annual-review\n    {lesson}\n"
        )
    );
    let actions = life.json(&["search", "friends", "--kind", "action"]);
    assert_eq!(
        (&actions["total"], &actions["hits"][0]["id"]),
        (&json!(1), &json!(ask))
    );
    assert_eq!(life.json(&["search", "reflection"])["total"], 0);
}

#[tokio::test]
async fn a_notable_is_marked_edited_and_removed() {
    let life = LifeOs::start().await;
    let goal = life.create_goal().await;
    let project = life.create_project(&goal, "Build a base").await;
    let run = action(&life, "Run");
    let bit = neurobit(&life, "Why We Sleep", "media");
    let ana = person(&life, "Ana");

    for (kind, item, title) in [
        ("action", &run, "Run"),
        ("goal", &goal, "Run a 10K"),
        ("project", &project, "Build a base"),
        ("neurobit", &bit, "Why We Sleep"),
        ("person", &ana, "Ana"),
    ] {
        let marked = life.json(&["notable", "mark", kind, item, "--note", "It helped"]);
        let id = id_in(&marked, "notable");
        let mut expected = json!({
            "id": id,
            "item": { "kind": kind, "id": item, "title": title },
            "marked_on": TODAY,
            "note": "It helped",
        });
        assert_eq!(marked["notable"], expected);
        let twice = life.run(&["notable", "mark", kind, item, "--json"]);
        assert_eq!(
            (twice.exit, &twice.error()["code"]),
            (4, &json!("conflict"))
        );

        for note in ["A lot", ""] {
            expected["note"] = json!(note);
            let edited = life.json(&["notable", "edit", &id, "--note", note]);
            assert_eq!(edited["notable"], expected);
        }
        let list = life.json(&["notable", "list", "--year", "2027"]);
        assert_eq!(list["notables"], json!([expected]));
        let other_year = life.json(&["notable", "list", "--year", "2026"]);
        assert_eq!(other_year["notables"], json!([]));

        // The id of the item is not the id of the mark.
        let wrong = life.json(&["notable", "unmark", item]);
        assert_eq!(wrong["unmarked"], Value::Null);
        assert_eq!(life.json(&["notable", "unmark", &id])["unmarked"], expected);
        assert_eq!(
            life.json(&["notable", "unmark", &id])["unmarked"],
            Value::Null
        );
        assert_eq!(life.json(&["notable", "list"])["notables"], json!([]));
    }
}

#[tokio::test]
async fn the_server_refuses_in_its_own_words() {
    let life = LifeOs::start().await;
    topic(&life, "Running");
    let sleep = topic(&life, "Sleep");
    let ana = person(&life, "Ana");
    let note = neurobit(&life, "Training plan", "note");
    let media = neurobit(&life, "Why We Sleep", "media");
    let run = action(&life, "Run");
    let unknown = new_id();

    for (command, code, says) in [
        (
            &["topic", "create", "running"] as &[&str],
            "conflict",
            "titled",
        ),
        (
            &["topic", "edit", &sleep, "--title", "RUNNING"],
            "conflict",
            "titled",
        ),
        (
            &["topic", "edit", &unknown, "--title", "Food"],
            "not_found",
            "no Topic",
        ),
        (&["topic", "show", &unknown], "not_found", "no Topic"),
        (&["neurobit", "show", &unknown], "not_found", "no NeuroBit"),
        (
            &["neurobit", "edit", &unknown, "--no-url"],
            "not_found",
            "no NeuroBit",
        ),
        (
            &["neurobit", "edit", &note, "--topic", &unknown],
            "not_found",
            "no Topic",
        ),
        (
            &["neurobit", "stage", &note, "viewing"],
            "invalid",
            "only Media",
        ),
        (&["neurobit", "rate", &media, "4"], "refused", "Completed"),
        (
            &[
                "neurobit", "create", "Tea", "--kind", "media", "--stage", "viewing", "--rating",
                "4",
            ],
            "refused",
            "Completed",
        ),
        (
            &[
                "neurobit", "create", "Tea", "--kind", "note", "--stage", "plan",
            ],
            "invalid",
            "only Media",
        ),
        (
            &["neurobit", "list", "--kind", "note", "--stage", "plan"],
            "invalid",
            "only Media",
        ),
        (&["person", "show", &unknown], "not_found", "no Person"),
        (
            &["person", "edit", &unknown, "--name", "Ben"],
            "not_found",
            "no Person",
        ),
        (&["interaction", "add", &unknown], "not_found", "no Person"),
        (
            &["interaction", "add", &ana, "--topic", &unknown],
            "not_found",
            "no Topic",
        ),
        (
            &["interaction", "edit", &unknown, "--note", "x"],
            "not_found",
            "no interaction",
        ),
        (
            &["notable", "mark", "action", &unknown],
            "not_found",
            "no Action",
        ),
        (
            &["notable", "edit", &unknown, "--note", "x"],
            "not_found",
            "no Notable",
        ),
        (
            &["action", "topics", &unknown, "--no-topics"],
            "not_found",
            "no Action",
        ),
        (
            &["action", "topics", &unknown, "--add-topic", &sleep],
            "not_found",
            "no Action",
        ),
        (
            &["action", "topics", &run, "--add-topic", &unknown],
            "not_found",
            "no Topic",
        ),
        (
            &["goal", "topics", &unknown, "--no-topics"],
            "not_found",
            "no Goal",
        ),
        (
            &["goal", "topics", &unknown, "--add-topic", &sleep],
            "not_found",
            "no Goal",
        ),
    ] {
        let run = life.run(&[command, &["--json"]].concat());

        assert_eq!(run.exit, 4, "{command:?} {run:?}");
        let error = run.error();
        assert_eq!(error["code"], code, "{command:?} {error}");
        assert!(error["message"].as_str().unwrap().contains(says), "{error}");
    }
    life.json(&["neurobit", "stage", &media, "viewing"]);
    let back = life.run(&["neurobit", "stage", &media, "plan", "--json"]);
    assert_eq!((back.exit, &back.error()["code"]), (4, &json!("refused")));
}
