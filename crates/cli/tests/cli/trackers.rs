use serde_json::{Value, json};
use uuid::Uuid;

use crate::rig::{LifeOs, Run, TODAY, YESTERDAY};

const SLEEP: &[&str] = &[
    "Sleep",
    "--kind",
    "number",
    "--unit",
    "h",
    "--decimals",
    "1",
];
const ENERGY: &[&str] = &["Energy", "--kind", "scale"];
const RAN: &[&str] = &["Ran", "--kind", "yes-no"];

/// Adds a Tracker, and returns its id.
fn create(life: &LifeOs, args: &[&str]) -> String {
    let created = life.json(&[&["tracker", "create"], args].concat());
    created["tracker"]["id"].as_str().expect("an id").to_owned()
}

fn trackers(life: &LifeOs) -> Vec<Value> {
    let mut list = life.json(&["tracker", "list"]);
    serde_json::from_value(list["trackers"].take()).unwrap()
}

/// The names in the order of `tracker list`, with the position of each.
fn order(life: &LifeOs) -> Vec<(String, Option<u64>)> {
    (trackers(life).iter())
        .map(|tracker| {
            let name = tracker["name"].as_str().unwrap();
            (name.to_owned(), tracker["position"].as_u64())
        })
        .collect()
}

fn refused(run: &Run) -> (i32, String, String) {
    let error = run.error();
    let text = |field: &str| error[field].as_str().unwrap().to_owned();
    (run.exit, text("code"), text("message"))
}

#[tokio::test]
async fn list_has_every_tracker_with_todays_value() {
    let life = LifeOs::start().await;
    assert_eq!(life.run(&["tracker", "list"]).stdout, "No Trackers.\n");
    let (sleep, energy) = (create(&life, SLEEP), create(&life, ENERGY));
    let pages = create(&life, &["Pages", "--kind", "number"]);
    let ran = create(&life, RAN);
    life.json(&["tracker", "record", &sleep, "7.5"]);
    life.json(&["tracker", "record", &energy, "4", "--on", YESTERDAY]);
    life.json(&["tracker", "record", &ran, "no"]);
    life.json(&["tracker", "archive", &energy]);

    assert_eq!(
        life.json(&["tracker", "list"]),
        json!({
            "schema_version": 1,
            "date": TODAY,
            "trackers": [
                {
                    "id": sleep, "name": "Sleep", "kind": "number", "unit": "h", "decimals": 1,
                    "archived": false, "position": 1, "version": 1, "value_today": "7.5",
                },
                {
                    "id": pages, "name": "Pages", "kind": "number", "unit": null, "decimals": 0,
                    "archived": false, "position": 2, "version": 2, "value_today": null,
                },
                {
                    "id": ran, "name": "Ran", "kind": "yes-no", "unit": null, "decimals": null,
                    "archived": false, "position": 3, "version": 2, "value_today": "no",
                },
                {
                    "id": energy, "name": "Energy", "kind": "scale", "unit": null, "decimals": null,
                    "archived": true, "position": null, "version": 2, "value_today": null,
                },
            ],
        })
    );
    assert_eq!(
        life.run(&["tracker", "list"]).stdout,
        format!(
            "{sleep}  1  Sleep  [number, h]  7.5 h today\n\
             {pages}  2  Pages  [number]\n\
             {ran}  3  Ran  [yes-no]  no today\n\
             {energy}  -  Energy  [scale]  [archived]\n"
        )
    );
}

#[tokio::test]
async fn a_create_run_twice_adds_one() {
    let life = LifeOs::start().await;
    let id = Uuid::new_v4().to_string();
    let create = [&["tracker", "create"], SLEEP, &["--id", &id]].concat();

    let first = life.json(&create);
    assert_eq!(life.json(&create), first);

    assert_eq!(first["tracker"]["id"], id);
    assert_eq!(trackers(&life).len(), 1);

    let other_kind = ["tracker", "create", "Sleep", "--kind", "scale", "--id", &id];
    let run = life.run(&[&other_kind as &[&str], &["--json"]].concat());
    assert_eq!(refused(&run).1, "conflict");
}

#[tokio::test]
async fn each_edit_of_a_tracker_changes_one_thing() {
    let life = LifeOs::start().await;
    let id = create(&life, SLEEP);
    create(&life, ENERGY);
    create(&life, RAN);
    let mut tracker = life.json(&["tracker", "create", "Pages", "--kind", "number"]);
    assert_eq!(tracker["tracker"]["position"], 4);
    tracker = trackers(&life)[0].clone();
    tracker.as_object_mut().unwrap().remove("value_today");

    for (command, changes) in [
        (
            &["rename", &id, "Rest"] as &[&str],
            json!({ "name": "Rest" }),
        ),
        (&["move", &id, "3"], json!({ "position": 3 })),
        (&["rename", &id, "Sleep"], json!({ "name": "Sleep" })),
        // An active one keeps its place, and its version.
        (&["restore", &id], json!({})),
        (
            &["archive", &id],
            json!({ "archived": true, "position": null }),
        ),
        (&["archive", &id], json!({})),
        (&["rename", &id, "Rest"], json!({ "name": "Rest" })),
        (
            &["restore", &id],
            json!({ "archived": false, "position": 4 }),
        ),
        (&["move", &id, "1"], json!({ "position": 1 })),
    ] {
        let changes = changes.as_object().unwrap();
        for (field, value) in changes {
            tracker[field] = value.clone();
        }
        if !changes.is_empty() {
            tracker["version"] = json!(tracker["version"].as_i64().unwrap() + 1);
        }

        let changed = life.json(&[&["tracker"], command].concat());

        assert_eq!(changed["tracker"], tracker, "{command:?}");
    }
    let names = ["Rest", "Energy", "Ran", "Pages"];
    let in_order: Vec<_> = (names.iter().zip(1..))
        .map(|(name, position)| ((*name).to_owned(), Some(position)))
        .collect();
    assert_eq!(order(&life), in_order);
}

#[tokio::test]
async fn an_old_version_is_stale_and_changes_nothing() {
    let life = LifeOs::start().await;
    let (id, other) = (create(&life, SLEEP), create(&life, ENERGY));
    create(&life, RAN);
    life.json(&["tracker", "archive", &other]);
    for (id, name) in [(&id, "Rest"), (&other, "Mood")] {
        life.json(&["tracker", "rename", id, name]);
    }
    let before = trackers(&life);

    for command in [
        &["rename", &id, "Naps"] as &[&str],
        &["move", &id, "2"],
        &["archive", &id],
        &["restore", &other],
    ] {
        let old = ["--if-version", "1", "--json"];
        let run = life.run(&[&["tracker"], command, &old].concat());

        assert_eq!((run.exit, &run.error()["code"]), (4, &json!("stale")));
        assert_eq!(trackers(&life), before, "{command:?}");
    }

    let current = before[0]["version"].to_string();
    let saved = life.json(&["tracker", "rename", &id, "Naps", "--if-version", &current]);
    assert_eq!(saved["tracker"]["name"], "Naps");
}

#[tokio::test]
async fn a_value_is_read_by_the_trackers_kind() {
    let life = LifeOs::start().await;
    let (sleep, energy, ran) = (
        create(&life, SLEEP),
        create(&life, ENERGY),
        create(&life, RAN),
    );
    let warmth = [
        "Coldest",
        "--kind",
        "number",
        "--unit",
        "°C",
        "--decimals",
        "2",
    ];
    let coldest = create(&life, &warmth);

    for (id, typed, stored, text) in [
        (&sleep, "7.5", "7.5", "\"Sleep\" on 2027-01-11: 7.5 h."),
        (&sleep, "8.00", "8", "8 h."),
        (&energy, "4", "4", "\"Energy\" on 2027-01-11: 4 of 5."),
        (&ran, "yes", "yes", "\"Ran\" on 2027-01-11: yes."),
        (&ran, "No", "no", "no."),
        (&coldest, "-2", "-2", "-2 °C."),
        (&coldest, "-0.05", "-0.05", "-0.05 °C."),
        (&coldest, "999999999.99", "999999999.99", "999999999.99 °C."),
    ] {
        let record = ["tracker", "record", id, typed];
        let run = life.run(&record);
        assert!(run.stdout.contains(text), "{run:?}");

        let recorded = life.json(&record)["tracked_value"].take();
        assert_eq!(recorded["tracker"]["id"], **id);
        assert_eq!(recorded["date"], TODAY);
        assert_eq!(recorded["value"], stored);
    }
    let before = trackers(&life);

    for (id, typed, fits) in [
        (&sleep, "7.55", "up to 1 decimal place,"),
        (&sleep, "7,5", "such as 7.5"),
        (&sleep, "yes", "\"Sleep\""),
        (&sleep, "1234567890", "9 digits"),
        (&energy, "6", "from 1 to 5"),
        (&energy, "4.5", "from 1 to 5"),
        (&energy, "-1", "from 1 to 5"),
        (&ran, "1", "yes or no"),
    ] {
        let (exit, code, message) = refused(&life.run(&["tracker", "record", id, typed, "--json"]));

        assert_eq!((exit, code.as_str()), (2, "usage"), "{typed}");
        assert!(message.contains(fits), "{message}");
    }
    assert_eq!(trackers(&life), before);
}

#[tokio::test]
async fn record_says_which_value_it_replaced() {
    let life = LifeOs::start().await;
    let (sleep, energy, ran) = (
        create(&life, SLEEP),
        create(&life, ENERGY),
        create(&life, RAN),
    );

    for (id, typed, text, replaced) in [
        (&sleep, "7.4", "\"Sleep\" on 2027-01-11: 7.4 h.", None),
        (
            &sleep,
            "7",
            "\"Sleep\" on 2027-01-11: 7 h. It was 7.4 h.",
            Some("7.4"),
        ),
        // The same value again, also when it is typed in another way.
        (&sleep, "7.0", "\"Sleep\" on 2027-01-11: 7 h.", None),
        (&energy, "2", "\"Energy\" on 2027-01-11: 2 of 5.", None),
        (
            &energy,
            "4",
            "\"Energy\" on 2027-01-11: 4 of 5. It was 2 of 5.",
            Some("2"),
        ),
        (&ran, "no", "\"Ran\" on 2027-01-11: no.", None),
        (
            &ran,
            "yes",
            "\"Ran\" on 2027-01-11: yes. It was no.",
            Some("no"),
        ),
    ] {
        // Two days with the same values, one for each kind of answer.
        let run = life.run(&["tracker", "record", id, typed]);
        assert_eq!(run.stdout, format!("Recorded {text}\n"));
        let recorded = life.json(&["tracker", "record", id, typed, "--on", YESTERDAY]);
        assert_eq!(recorded["replaced_value"], json!(replaced), "{typed}");
    }

    life.json(&["tracker", "clear", &sleep]);
    let recorded = life.json(&["tracker", "record", &sleep, "8"]);
    let sleep_ref = json!({ "id": sleep, "name": "Sleep", "kind": "number", "unit": "h" });
    assert_eq!(
        recorded,
        json!({
            "schema_version": 1,
            "tracked_value": { "tracker": sleep_ref, "date": TODAY, "value": "8" },
            "replaced_value": null,
        })
    );
}

#[tokio::test]
async fn values_and_summary_name_each_tracker() {
    let life = LifeOs::start().await;
    let (sleep, ran, energy) = (
        create(&life, SLEEP),
        create(&life, RAN),
        create(&life, ENERGY),
    );
    let days = ["2027-01-09", YESTERDAY, TODAY];
    for (id, values) in [(&sleep, ["7.5", "6", "8"]), (&ran, ["yes", "no", "yes"])] {
        for (day, value) in days.iter().zip(values) {
            life.json(&["tracker", "record", id, value, "--on", day]);
        }
    }
    let sleep_ref = json!({ "id": sleep, "name": "Sleep", "kind": "number", "unit": "h" });
    let ran_ref = json!({ "id": ran, "name": "Ran", "kind": "yes-no", "unit": null });
    let energy_ref = json!({ "id": energy, "name": "Energy", "kind": "scale", "unit": null });

    let cleared = life.json(&["tracker", "clear", &sleep, "--on", YESTERDAY]);
    assert_eq!(
        cleared["tracked_value"],
        json!({ "tracker": sleep_ref, "date": YESTERDAY, "value": null })
    );
    let clear = ["tracker", "clear", &sleep, "--on", YESTERDAY];
    assert_eq!(
        life.run(&clear).stdout,
        "\"Sleep\" has no value on 2027-01-10 now.\n"
    );

    let period = ["--from", YESTERDAY, "--to", "today"];
    let mut values = life.json(&[&["tracker", "values"] as &[&str], &period].concat());
    assert_eq!(
        (&values["from"], &values["to"]),
        (&json!(YESTERDAY), &json!(TODAY))
    );
    // One day's values are in the order of the Trackers' ids.
    let mut values: Vec<Value> = serde_json::from_value(values["values"].take()).unwrap();
    values.sort_by_key(|value| (value["date"].to_string(), value["value"].to_string()));
    assert_eq!(
        values,
        [
            json!({ "tracker": ran_ref, "date": YESTERDAY, "value": "no" }),
            json!({ "tracker": sleep_ref, "date": TODAY, "value": "8" }),
            json!({ "tracker": ran_ref, "date": TODAY, "value": "yes" }),
        ]
    );

    let period = ["--from", days[0], "--to", TODAY];
    let summary = [&["tracker", "summary"] as &[&str], &period].concat();
    assert_eq!(
        life.json(&summary),
        json!({
            "schema_version": 1,
            "from": days[0],
            "to": TODAY,
            "summaries": [
                { "tracker": sleep_ref, "days_recorded": 2, "average": "7.8", "yes_days": null },
                { "tracker": ran_ref, "days_recorded": 3, "average": null, "yes_days": 2 },
                { "tracker": energy_ref, "days_recorded": 0, "average": null, "yes_days": null },
            ],
        })
    );
    assert_eq!(
        life.run(&summary).stdout,
        format!(
            "2027-01-09 to 2027-01-11\n\n\
             {sleep}  Sleep  7.8 h on average, 2 days recorded\n\
             {ran}  Ran  yes on 2 of 3 days recorded\n\
             {energy}  Energy  nothing recorded\n"
        )
    );
}

#[tokio::test]
async fn a_refusal_keeps_the_servers_words() {
    let life = LifeOs::start().await;
    let (sleep, energy) = (create(&life, SLEEP), create(&life, ENERGY));
    life.json(&["tracker", "archive", &energy]);
    let unknown = Uuid::new_v4().to_string();

    for (command, code, says) in [
        (
            &["rename", &sleep, "ENERGY"] as &[&str],
            "conflict",
            "another Tracker is named",
        ),
        (
            &["record", &sleep, "7", "--on", "2027-01-12"],
            "invalid",
            "is after today",
        ),
        (
            &["record", &energy, "4"],
            "refused",
            "takes no new values; restore it first",
        ),
        (&["clear", &energy], "refused", "restore it first"),
        // The user's position, not the server's.
        (
            &["move", &sleep, "2"],
            "refused",
            "position 2 is past the last of 1 active Trackers",
        ),
        (&["move", &energy, "1"], "refused", "restore it first"),
        (
            &["values", "--from", TODAY, "--to", YESTERDAY],
            "invalid",
            "is before",
        ),
        (
            &["summary", "--from", "2025-01-01", "--to", TODAY],
            "invalid",
            "at most 366 days",
        ),
        (&["rename", &unknown, "Rest"], "not_found", &unknown),
        (&["move", &unknown, "1"], "not_found", &unknown),
        (&["archive", &unknown], "not_found", &unknown),
        (&["restore", &unknown], "not_found", &unknown),
        (&["record", &unknown, "yes"], "not_found", &unknown),
        (&["clear", &unknown], "not_found", &unknown),
    ] {
        let run = life.run(&[&["tracker"], command, &["--json"]].concat());
        let (exit, found, message) = refused(&run);

        assert_eq!((exit, found.as_str()), (4, code), "{command:?}: {message}");
        assert!(message.contains(says), "{message}");
    }

    for name in ["1", "2", "3", "4", "5", "6", "7"] {
        create(&life, &[name, "--kind", "scale"]);
    }
    for command in [
        &["restore", &energy] as &[&str],
        &["create", "9", "--kind", "scale"],
    ] {
        let run = life.run(&[&["tracker"], command, &["--json"]].concat());
        let (exit, code, message) = refused(&run);
        assert_eq!((exit, code.as_str()), (4, "refused"));
        assert!(message.contains("at most 8 Trackers"), "{message}");
    }
}
