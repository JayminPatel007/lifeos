use std::thread;

use serde_json::{Value, json};
use uuid::Uuid;

use crate::rig::{LifeOs, TODAY, YESTERDAY};

const LONG: &str =
    "Ran \"6 km\", and it's $(fine) `now` \\n.\n\n- 👩‍👩‍👧 came along\n\t- ñ – done\n\nTomorrow: rest.";

fn add(life: &LifeOs, title: &str) -> String {
    let added = life.json(&["action", "add", title]);
    added["action"]["id"].as_str().expect("an id").to_owned()
}

fn day(life: &LifeOs) -> Value {
    life.json(&["day", "show"])["day"].take()
}

fn reflect(life: &LifeOs, text: &str) -> Value {
    life.json(&["day", "reflect", "--reflection", text])["day"].take()
}

#[tokio::test]
async fn a_star_and_a_reflection_leave_each_other() {
    let life = LifeOs::start().await;
    let (milk, call) = (add(&life, "Buy milk"), add(&life, "Call the bank"));
    assert_eq!(
        life.json(&["day", "show"]),
        json!({
            "schema_version": 1,
            "day": { "date": TODAY, "success": [], "reflection": "", "version": 0 },
        })
    );

    life.json(&["day", "star", &milk]);
    reflect(&life, "Slept well.");
    let starred = life.json(&["day", "star", &call]);

    let milk_and_call = json!([
        { "id": milk, "title": "Buy milk" },
        { "id": call, "title": "Call the bank" },
    ]);
    assert_eq!(starred["day"]["success"], milk_and_call);
    assert_eq!(starred["day"]["reflection"], "Slept well.");
    assert_eq!(starred["day"]["version"], 3);
    assert_eq!(day(&life), starred["day"]);
    // A star that is there already changes nothing.
    assert_eq!(life.json(&["day", "star", &milk]), starred);

    let unstarred = life.json(&["day", "unstar", &milk]);
    assert_eq!(unstarred["day"]["success"], json!([milk_and_call[1]]));
    assert_eq!(unstarred["day"]["reflection"], "Slept well.");

    let text = life.run(&["day", "show"]).stdout;
    assert_eq!(
        text,
        format!(
            "Monday, 11 January 2027\n\nSuccess Actions (1)\n  {call}  ★ Call the bank\n\n\
             Reflection\nSlept well.\n"
        )
    );
}

#[tokio::test]
async fn a_long_reflection_comes_back_unchanged() {
    let life = LifeOs::start().await;
    let path = std::env::temp_dir().join(format!("lifeos-{}.md", Uuid::new_v4()));
    std::fs::write(&path, LONG).unwrap();

    let file = path.to_str().unwrap();
    let from_file = life.json(&["day", "reflect", "--reflection-file", file]);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(from_file["day"]["reflection"], LONG);

    reflect(&life, "");
    assert_eq!(day(&life)["reflection"], "");
    let run = life.run_with_stdin(&["day", "reflect", "--reflection-file", "-"], LONG);
    assert_eq!(run.exit, 0, "{run:?}");
    assert_eq!(day(&life)["reflection"], LONG);
    let text = life.run(&["day", "show"]).stdout;
    assert!(text.ends_with(&format!("Reflection\n{LONG}\n")), "{text}");

    assert_eq!(reflect(&life, "- a list")["reflection"], "- a list");
}

#[tokio::test]
async fn append_adds_a_paragraph_to_the_day() {
    let life = LifeOs::start().await;
    let append = [
        "day",
        "reflect",
        "--append",
        "--on",
        YESTERDAY,
        "--reflection",
    ];

    life.json(&[&append as &[&str], &["Slept well."]].concat());
    let both = life.json(&[&append as &[&str], &["Ran."]].concat());

    assert_eq!(both["day"]["date"], YESTERDAY);
    assert_eq!(both["day"]["reflection"], "Slept well.\n\nRan.");
    assert_eq!(day(&life)["reflection"], "");
}

#[tokio::test]
async fn an_old_version_is_stale_and_changes_nothing() {
    let life = LifeOs::start().await;
    let read = reflect(&life, "Slept well.")["version"].to_string();
    let newer = reflect(&life, "Slept badly.");

    for how in [&[] as &[&str], &["--append"]] {
        let save = ["day", "reflect", "--reflection", "Mine", "--if-version"];
        let run = life.run(&[&save as &[&str], &[&read, "--json"], how].concat());

        assert_eq!(run.exit, 4, "{run:?}");
        assert_eq!(run.error()["code"], "stale");
        assert_eq!(day(&life), newer);
    }

    let version = newer["version"].to_string();
    let save = ["day", "reflect", "--reflection", "Mine", "--if-version"];
    let saved = life.json(&[&save as &[&str], &[&version]].concat());
    assert_eq!(saved["day"]["reflection"], "Mine");
}

#[tokio::test]
async fn stars_added_at_once_are_all_kept() {
    let life = LifeOs::start().await;
    let ids = ["Buy milk", "Call the bank", "Run"].map(|title| add(&life, title));

    thread::scope(|scope| {
        for id in &ids {
            scope.spawn(|| life.json(&["day", "star", id]));
        }
    });

    let day = day(&life);
    let mut kept: Vec<_> = (day["success"].as_array().unwrap().iter())
        .map(|action| action["id"].as_str().unwrap())
        .collect();
    kept.sort_unstable();
    let mut ids = ids.each_ref().map(String::as_str);
    ids.sort_unstable();
    assert_eq!(kept, ids);
}

/// The loser of a race hears it, and never undoes what the winner wrote.
#[tokio::test]
async fn paragraphs_added_at_once_are_kept_or_stale() {
    let life = LifeOs::start().await;
    let texts: Vec<_> = (0..8).map(|n| format!("Paragraph {n}.")).collect();

    let saved: Vec<_> = thread::scope(|scope| {
        let runs: Vec<_> = (texts.iter())
            .map(|text| {
                let life = &life;
                scope.spawn(move || {
                    life.run(&["day", "reflect", "--append", "--reflection", text, "--json"])
                })
            })
            .collect();
        (runs.into_iter().zip(&texts))
            .filter_map(|(run, text)| {
                let run = run.join().unwrap();
                if run.exit != 0 {
                    assert_eq!((run.exit, &run.error()["code"]), (4, &json!("stale")));
                    return None;
                }
                Some(text.as_str())
            })
            .collect()
    });

    let day = day(&life);
    let mut kept: Vec<_> = day["reflection"].as_str().unwrap().split("\n\n").collect();
    kept.sort_unstable();
    assert_eq!(kept, saved);
}

#[tokio::test]
async fn a_fourth_star_names_the_three_that_hold_the_day() {
    let life = LifeOs::start().await;
    let ids = ["a", "b", "c", "d"].map(|title| add(&life, title));
    for id in &ids[..3] {
        life.json(&["day", "star", id]);
    }

    let fourth = life.run(&["day", "star", &ids[3], "--json"]);
    assert_eq!(fourth.exit, 4);
    assert_eq!(
        fourth.error(),
        json!({
            "code": "invalid",
            "message": "a day has up to 3 success Actions, and 2027-01-11 has “a”, “b”, “c”. \
                        Take the star from one of them first, with `lifeos day unstar <id>`",
            "success": [
                { "id": ids[0], "title": "a" },
                { "id": ids[1], "title": "b" },
                { "id": ids[2], "title": "c" },
            ],
        })
    );
    let text = life.run(&["day", "star", &ids[3]]).stderr;
    let [a, b, c, _] = &ids;
    assert!(
        text.ends_with(&format!("\n\n  {a}  ★ a\n  {b}  ★ b\n  {c}  ★ c\n")),
        "{text}"
    );
    life.json(&["day", "unstar", &ids[0]]);
    life.json(&["day", "star", &ids[3]]);

    let other_day = life.run(&["day", "star", &ids[3], "--on", YESTERDAY, "--json"]);
    assert_eq!(
        (other_day.exit, other_day.error()["code"].as_str()),
        (4, Some("refused"))
    );
}
