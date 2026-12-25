use proto::lifeos::v1 as pb;
use proto::lifeos::v1::cycle_service_client::CycleServiceClient;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::rig::{LifeOs, TODAY, YESTERDAY};

const LONG: &str =
    "Ran \"6 km\", and it's $(fine) `now` \\n.\n\n- 👩‍👩‍👧 came along\n\t- ñ – done\n\nNext: rest.";

const WEEKLY: &str = "weekly-review";
const ANNUAL: &str = "annual-review";

/// Runs `lifeos <review> <args>`, and returns the review.
fn change(life: &LifeOs, review: &str, args: &[&str]) -> Value {
    life.json(&[&[review], args].concat())[review.replace('-', "_")].take()
}

fn show(life: &LifeOs, review: &str) -> Value {
    change(life, review, &["show"])
}

fn refused(life: &LifeOs, review: &str, args: &[&str]) -> (String, String) {
    let run = life.run(&[&[review], args, &["--json"]].concat());
    assert_eq!(run.exit, 4, "{run:?}");
    let error = run.error();
    let part = |name: &str| error[name].as_str().unwrap().to_owned();
    (part("code"), part("message"))
}

fn steps(done: &[&str]) -> Value {
    let all = [
        "pillars",
        "aspirations-without-goal",
        "stalled-projects",
        "duo-cycle-priorities",
        "plan-next-week",
    ];
    (all.iter())
        .map(|step| json!({ "step": step, "done": done.contains(step) }))
        .collect()
}

async fn define_tracker(life: &LifeOs, name: &str, kind: pb::tracker_kind::Kind) -> String {
    let id = Uuid::new_v4().to_string();
    CycleServiceClient::new(life.channel().await)
        .define_tracker(pb::DefineTrackerRequest {
            id: id.clone(),
            name: name.into(),
            kind: Some(pb::TrackerKind { kind: Some(kind) }),
        })
        .await
        .expect("DefineTracker succeeds");
    id
}

async fn record(life: &LifeOs, tracker_id: &str, on: &str, value: pb::tracked_value::Value) {
    CycleServiceClient::new(life.channel().await)
        .record_value(pb::RecordValueRequest {
            tracker_id: tracker_id.into(),
            on: on.into(),
            value: Some(pb::TrackedValue { value: Some(value) }),
            today: TODAY.into(),
        })
        .await
        .expect("RecordValue succeeds");
}

/// A Number, a Scale, and a Yes/No Tracker with values on last week's days.
async fn track(life: &LifeOs) -> [Value; 3] {
    use pb::tracked_value::Value::{Number, Scale, YesNo};
    use pb::tracker_kind::Kind;
    let hours = pb::NumberKind {
        unit: "h".into(),
        decimals: 1,
    };
    let sleep = define_tracker(life, "Sleep", Kind::Number(hours)).await;
    let mood = define_tracker(life, "Mood", Kind::Scale(pb::ScaleKind {})).await;
    let read = define_tracker(life, "Read", Kind::YesNo(pb::YesNoKind {})).await;
    for (on, hours) in [
        ("2027-01-04", "7.50"),
        ("2027-01-05", "6"),
        (YESTERDAY, "8"),
    ] {
        record(life, &sleep, on, Number(hours.into())).await;
    }
    record(life, &mood, YESTERDAY, Scale(4)).await;
    record(life, &read, YESTERDAY, YesNo(true)).await;
    record(life, &read, "2027-01-09", YesNo(false)).await;
    [(sleep, "Sleep"), (mood, "Mood"), (read, "Read")]
        .map(|(id, name)| json!({ "id": id, "title": name }))
}

#[tokio::test]
async fn a_weekly_review_shows_what_happened_in_the_week() {
    let life = LifeOs::start().await;
    let [sleep, mood, read] = track(&life).await;
    let goal = life.create_goal().await;
    let base = life.create_project(&goal, "Build a base").await;
    let language = life.json(&["aspiration", "create", "Learn Spanish"])["aspiration"]["id"].take();
    let add = |title| {
        let added = life.json(&["action", "add", title, "--do", YESTERDAY]);
        added["action"]["id"].as_str().unwrap().to_owned()
    };
    let (run, call) = (add("Run"), add("Call the bank"));
    life.json(&["day", "star", &run, "--on", YESTERDAY]);
    life.json(&["day", "star", &call, "--on", YESTERDAY]);
    life.json(&["action", "complete", &run, "--on", YESTERDAY]);
    let reflect = [
        "day",
        "reflect",
        "--on",
        YESTERDAY,
        "--reflection",
        "Slept well.",
    ];
    life.json(&reflect);
    let start = [
        "duo-cycle",
        "create",
        "--start",
        "2026-12-28",
        "--priority",
        "Run",
    ];
    let cycle = life.json(&start)["duo_cycle"]["id"].take();

    // Sunday is in the week of the Monday before it.
    let shown = life.json(&[WEEKLY, "show", "--week", YESTERDAY]);

    assert_eq!(shown["schema_version"], 1);
    assert_eq!(
        shown["weekly_review"],
        json!({
            "week": "2027-01-04",
            "steps": steps(&[]),
            "notes": "",
            "completed": false,
            "version": 0,
        })
    );
    let rollup = &shown["rollup"];
    let days = rollup["days"].as_array().unwrap();
    assert_eq!(days.len(), 7);
    assert_eq!(
        days[1],
        json!({
            "date": "2027-01-05",
            "actions_completed": 0,
            "success": [],
            "reflection": "",
            "values": [{ "tracker": sleep, "value": "6" }],
        })
    );
    assert_eq!(
        days[6],
        json!({
            "date": YESTERDAY,
            "actions_completed": 1,
            "success": [
                { "id": run, "title": "Run", "done": true },
                { "id": call, "title": "Call the bank", "done": false },
            ],
            "reflection": "Slept well.",
            "values": [
                { "tracker": sleep, "value": "8" },
                { "tracker": mood, "value": "4" },
                { "tracker": read, "value": "yes" },
            ],
        })
    );
    assert_eq!(rollup["aspirations_without_goal"], 1);
    assert_eq!(
        rollup["unserved_aspirations"],
        json!([{ "id": language, "title": "Learn Spanish" }])
    );
    assert_eq!(rollup["stalled_projects"], 1);
    assert_eq!(
        rollup["projects_without_action"],
        json!([{ "id": base, "title": "Build a base" }])
    );
    assert_eq!(rollup["duo_cycle"], json!({ "id": cycle, "week": 2 }));
    assert_eq!(
        rollup["trackers"],
        json!([
            { "tracker": sleep, "days_recorded": 3, "average": "7.2", "yes_days": null },
            { "tracker": mood, "days_recorded": 1, "average": "4", "yes_days": null },
            { "tracker": read, "days_recorded": 2, "average": null, "yes_days": 1 },
        ])
    );

    let text = life.run(&[WEEKLY, "show", "--week", YESTERDAY]).stdout;
    for line in [
        "Weekly review of Monday, 4 January 2027, open",
        "  [ ] pillars                   Reflect on your Pillars",
        "No notes.",
        "Life Aspirations with no active Goal: 1",
        &format!("  {}  Learn Spanish", language.as_str().unwrap()),
        "Projects with no next Action: 1",
        &format!("  {base}  Build a base"),
        "Week of the DuoCycle: 2",
        "  Sleep: average 7.2, days recorded 3",
        "  Read: yes on 1, days recorded 2",
        "Sunday, 10 January",
        "  ★ Run  [done]",
        "  ★ Call the bank",
        "  Read: yes",
        "Slept well.",
    ] {
        assert!(text.lines().any(|shown| shown == line), "{line:?}\n{text}");
    }

    // What is missing now says nothing about a week that is over.
    assert_eq!(rollup["asks_for_fixes"], true);
    life.json(&[WEEKLY, "complete", "--week", YESTERDAY]);
    for (week, asks) in [(YESTERDAY, false), ("2027-01-03", false), (TODAY, true)] {
        let shown = life.json(&[WEEKLY, "show", "--week", week]);
        assert_eq!(shown["rollup"]["asks_for_fixes"], asks, "{week}");
        let text = life.run(&[WEEKLY, "show", "--week", week]).stdout;
        assert_eq!(text.contains("with no active Goal: 1"), asks, "{text}");
        assert_eq!(text.contains("with no next Action: 1"), asks, "{text}");
    }
}

#[tokio::test]
async fn an_annual_review_shows_what_happened_in_the_year() {
    let life = LifeOs::start().await;
    // The first thing there is. What comes next is from before it.
    life.json(&["action", "add", "Call the plumber", "--do", "2027-04-01"]);
    let first = life.json(&[ANNUAL, "show"])["rollup"].take();
    assert_eq!(
        (&first["weeks"], &first["weeks_since"]),
        (&json!(40), &json!("2027-03-29"))
    );
    for (year, shown) in [
        (
            "2027",
            "Weekly reviews completed: 0 of 40, since 2027-03-29",
        ),
        ("2028", "Weekly reviews completed: 0 of 52"),
        ("2026", "Weekly reviews completed: 0"),
    ] {
        let text = life.run(&[ANNUAL, "show", year]).stdout;
        assert!(text.lines().any(|line| line == shown), "{shown:?}\n{text}");
    }

    let [sleep, _, read] = track(&life).await;
    let goal = life.create_goal().await;
    life.json(&["action", "add", "Run"]);
    let run = life.json(&["today"])["open"][0]["id"].take();
    life.json(&["action", "complete", run.as_str().unwrap()]);
    let start = ["duo-cycle", "create", "--start", TODAY, "--priority", "Run"];
    let cycle = life.json(&start)["duo_cycle"]["id"].take();
    life.json(&["duo-cycle", "priority", "edit", "1", "--goal", &goal]);
    life.json(&["duo-cycle", "priority", "achieve", "1"]);
    life.json(&[WEEKLY, "complete"]);
    proto::lifeos::v1::alignment_service_client::AlignmentServiceClient::new(life.channel().await)
        .set_goal_status(pb::SetGoalStatusRequest {
            goal_id: goal.clone(),
            status: pb::GoalStatus::Completed.into(),
        })
        .await
        .expect("SetGoalStatus succeeds");

    let aspiration = life.json(&["aspiration", "list"])["aspirations"][0]["id"].take();
    let create = ["goal", "create", "Send a newsletter", "--aspiration"];
    let of = [aspiration.as_str().unwrap(), "--target", "2028-06-30"];
    let newsletter = life.json(&[&create as &[&str], &of].concat())["goal"]["id"].take();
    life.json(&["goal", "status", newsletter.as_str().unwrap(), "dropped"]);

    let shown = life.json(&[ANNUAL, "show"]);

    assert_eq!(
        shown["annual_review"],
        json!({
            "year": 2027,
            "highlights": "",
            "lessons": "",
            "next_focus": "",
            "completed": false,
            "version": 0,
        })
    );
    let mut rollup = shown["rollup"].clone();
    let trackers = rollup["trackers"].take();
    assert_eq!(
        rollup,
        json!({
            "actions_completed": 1,
            "goals_completed": [{ "id": goal, "title": "Run a 10K", "target": "2027-06-30" }],
            "goals_dropped": [{
                "id": newsletter,
                "title": "Send a newsletter",
                "target": "2028-06-30",
                "dropped_on": TODAY,
            }],
            "duo_cycles": [{
                "id": cycle,
                "start": TODAY,
                "priorities": [{
                    "number": 1,
                    "title": "Run",
                    "goal": { "id": goal, "title": "Run a 10K" },
                    "achieved": true,
                }],
                "achieved": 1,
                "review": null,
            }],
            "weekly_reviews_completed": 1,
            "weeks": 52,
            "weeks_since": null,
            "notables": [
                { "kind": "action", "count": 0 },
                { "kind": "goal", "count": 0 },
                { "kind": "project", "count": 0 },
                { "kind": "neurobit", "count": 0 },
                { "kind": "person", "count": 0 },
            ],
            "trackers": null,
        })
    );
    let months = |january: &str| {
        let mut months = vec![Value::Null; 12];
        months[0] = json!(january);
        months
    };
    let days = |january: u32| {
        let mut days = vec![0; 12];
        days[0] = january;
        days
    };
    assert_eq!(
        trackers[0],
        json!({
            "tracker": sleep,
            "days_recorded": 3,
            "average": "7.2",
            "yes_days": null,
            "months": months("7.2"),
            "month_days": days(3),
        })
    );
    assert_eq!(
        trackers[2],
        json!({
            "tracker": read,
            "days_recorded": 2,
            "average": null,
            "yes_days": 1,
            "months": months("0.5"),
            "month_days": days(2),
        })
    );

    let text = life.run(&[ANNUAL, "show", "2027"]).stdout;
    for line in [
        "Annual review of 2027, open",
        "Next year's focus",
        "Weekly reviews completed: 1 of 52",
        "Dropped Goals",
        &format!(
            "  {}  2027-01-11  Send a newsletter",
            newsletter.as_str().unwrap()
        ),
        "DuoCycle from 2027-01-11, 1 of 1 achieved",
        "  1  Run  [achieved]  [Goal: Run a 10K]",
    ] {
        assert!(text.lines().any(|shown| shown == line), "{line:?}\n{text}");
    }
    let other = life.json(&[ANNUAL, "show", "2026"]);
    assert_eq!(other["annual_review"]["year"], 2026);
    assert_eq!(other["rollup"]["actions_completed"], 0);
}

#[tokio::test]
async fn each_field_of_a_weekly_review_changes_alone() {
    let life = LifeOs::start().await;
    change(&life, WEEKLY, &["check", "pillars"]);
    let mut review = change(&life, WEEKLY, &["edit", "--notes", "Rest."]);
    assert_eq!(review["steps"], steps(&["pillars"]));

    for (args, field, value) in [
        (
            &["check", "plan-next-week"] as &[&str],
            "steps",
            steps(&["pillars", "plan-next-week"]),
        ),
        (&["uncheck", "pillars"], "steps", steps(&["plan-next-week"])),
        (&["edit", "--notes", "Run."], "notes", json!("Run.")),
        (
            &["edit", "--append", "--notes", "- Rest."],
            "notes",
            json!("Run.\n\n- Rest."),
        ),
        (&["complete"], "completed", json!(true)),
        (&["reopen"], "completed", json!(false)),
        (&["edit", "--notes", ""], "notes", json!("")),
    ] {
        review[field] = value;
        review["version"] = json!(review["version"].as_i64().unwrap() + 1);

        assert_eq!(change(&life, WEEKLY, args), review, "{args:?}");
        assert_eq!(show(&life, WEEKLY), review, "{args:?}");
    }

    // A repeat changes nothing, and neither does another week.
    assert_eq!(change(&life, WEEKLY, &["check", "plan-next-week"]), review);
    let last_week = change(&life, WEEKLY, &["check", "pillars", "--week", YESTERDAY]);
    assert_eq!(last_week["week"], "2027-01-04");
    assert_eq!(show(&life, WEEKLY), review);
}

#[tokio::test]
async fn each_field_of_an_annual_review_changes_alone() {
    let life = LifeOs::start().await;
    let all = [
        "edit",
        "--highlights",
        "Ran.",
        "--lessons",
        "Rest.",
        "--next-focus",
        "Write.",
    ];
    let mut review = change(&life, ANNUAL, &all);
    assert_eq!(
        review,
        json!({
            "year": 2027,
            "highlights": "Ran.",
            "lessons": "Rest.",
            "next_focus": "Write.",
            "completed": false,
            "version": 1,
        })
    );

    for (args, field, value) in [
        (
            &["edit", "--highlights", "Swam."] as &[&str],
            "highlights",
            json!("Swam."),
        ),
        (
            &["edit", "2027", "--append", "--lessons", "- Eat."],
            "lessons",
            json!("Rest.\n\n- Eat."),
        ),
        (&["edit", "--next-focus", ""], "next_focus", json!("")),
        (&["complete"], "completed", json!(true)),
        (&["reopen"], "completed", json!(false)),
    ] {
        review[field] = value;
        review["version"] = json!(review["version"].as_i64().unwrap() + 1);

        assert_eq!(change(&life, ANNUAL, args), review, "{args:?}");
        assert_eq!(show(&life, ANNUAL), review, "{args:?}");
    }

    let both = [
        "edit",
        "--append",
        "--highlights",
        "Won.",
        "--next-focus",
        "Read.",
    ];
    let both = change(&life, ANNUAL, &both);
    assert_eq!(both["highlights"], "Swam.\n\nWon.");
    assert_eq!(both["lessons"], review["lessons"]);
    assert_eq!(both["next_focus"], "Read.");

    let last_year = change(&life, ANNUAL, &["edit", "2026", "--lessons", "Old."]);
    assert_eq!(last_year["year"], 2026);
    assert_eq!(show(&life, ANNUAL), both);
}

#[tokio::test]
async fn long_texts_come_back_unchanged() {
    let life = LifeOs::start().await;
    let path = std::env::temp_dir().join(format!("lifeos-{}.md", Uuid::new_v4()));
    std::fs::write(&path, LONG).unwrap();
    let file = path.to_str().unwrap();

    let from_file = change(&life, WEEKLY, &["edit", "--notes-file", file]);
    let files = ["edit", "--highlights-file", file, "--lessons-file", file];
    let from_files = change(&life, ANNUAL, &files);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(from_file["notes"], LONG);
    assert_eq!(from_files["highlights"], LONG);
    assert_eq!(from_files["lessons"], LONG);

    for (review, flag, field) in [
        (WEEKLY, "--notes-file", "notes"),
        (ANNUAL, "--next-focus-file", "next_focus"),
    ] {
        let last = ["edit", flag, "-"];
        let run = life.run_with_stdin(&[&[review], &last as &[&str]].concat(), LONG);
        assert_eq!(run.exit, 0, "{run:?}");
        assert_eq!(show(&life, review)[field], LONG);
        let text = life.run(&[review, "show"]).stdout;
        assert!(text.contains(LONG), "{text}");
    }
}

#[tokio::test]
async fn a_complete_review_is_read_only_until_it_is_reopened() {
    let life = LifeOs::start().await;
    change(&life, WEEKLY, &["check", "pillars"]);
    for (review, changes) in [
        (
            WEEKLY,
            &[
                &["check", "plan-next-week"] as &[&str],
                &["uncheck", "pillars"],
                &["edit", "--notes", "Rest."],
                &["edit", "--append", "--notes", "Rest."],
            ] as &[&[&str]],
        ),
        (
            ANNUAL,
            &[
                &["edit", "--lessons", "Rest."],
                &["edit", "--append", "--next-focus", "Rest."],
            ],
        ),
    ] {
        let complete = change(&life, review, &["complete"]);
        for args in changes {
            let (code, message) = refused(&life, review, args);
            assert_eq!(code, "refused", "{args:?}");
            assert!(
                message.contains("review is complete; reopen it to change it"),
                "{message}"
            );
            assert_eq!(show(&life, review), complete);
        }
        // To complete it again changes nothing.
        assert_eq!(change(&life, review, &["complete"]), complete);

        change(&life, review, &["reopen"]);
        change(&life, review, changes[0]);
    }
}

#[tokio::test]
async fn the_server_refuses_a_year_and_a_text_in_its_own_words() {
    let life = LifeOs::start().await;

    let (code, message) = refused(&life, ANNUAL, &["show", "10000"]);
    assert_eq!(code, "invalid");
    assert!(message.contains("1 to 9999"), "{message}");

    let long = "a".repeat(10_001);
    let (code, message) = refused(&life, ANNUAL, &["edit", "--lessons", &long]);
    assert_eq!(code, "invalid");
    assert!(message.contains("10000 characters"), "{message}");
    assert_eq!(show(&life, ANNUAL)["version"], 0);
}

#[tokio::test]
async fn an_old_version_is_stale_and_changes_nothing() {
    let life = LifeOs::start().await;
    for (review, edit) in [
        (WEEKLY, ["edit", "--notes", "Mine."]),
        (ANNUAL, ["edit", "--lessons", "Mine."]),
    ] {
        let read = show(&life, review)["version"].to_string();
        for (args, then) in [
            (&edit as &[&str], "complete"),
            (&["complete"], "reopen"),
            (&["reopen"], "complete"),
        ] {
            let newer = change(&life, review, &[then]);

            let stale = [args, &["--if-version", &read]].concat();
            assert_eq!(refused(&life, review, &stale).0, "stale", "{args:?}");
            assert_eq!(show(&life, review), newer);
        }

        let version = show(&life, review)["version"].to_string();
        let reopened = change(&life, review, &["reopen", "--if-version", &version]);
        assert_eq!(reopened["completed"], false);
    }
}

#[tokio::test]
async fn a_change_meanwhile_is_kept() {
    const NOTES: &str = "UPDATE weekly_reviews SET version = version + 1, notes = 'Theirs.'";
    const COMPLETE: &str = "UPDATE weekly_reviews SET version = version + 1, completed = true";
    const LESSONS: &str = "UPDATE annual_reviews SET version = version + 1, lessons = 'Theirs.'";
    for (review, theirs, mine, code, left) in [
        (
            WEEKLY,
            NOTES,
            &["check", "plan-next-week"] as &[&str],
            None,
            json!({
                "notes": "Theirs.",
                "steps": steps(&["pillars", "plan-next-week"]),
                "completed": false,
            }),
        ),
        (
            WEEKLY,
            NOTES,
            &["edit", "--append", "--notes", "Mine."],
            Some("stale"),
            json!({ "notes": "Theirs." }),
        ),
        // To complete it is a commitment to the notes as they were.
        (
            WEEKLY,
            NOTES,
            &["complete"],
            Some("stale"),
            json!({ "notes": "Theirs.", "completed": false }),
        ),
        (
            WEEKLY,
            COMPLETE,
            &["uncheck", "pillars"],
            Some("refused"),
            json!({ "steps": steps(&["pillars"]), "completed": true }),
        ),
        (
            ANNUAL,
            LESSONS,
            &["edit", "--highlights", "Mine."],
            Some("stale"),
            json!({ "lessons": "Theirs.", "highlights": "Ran." }),
        ),
        (
            ANNUAL,
            LESSONS,
            &["complete"],
            Some("stale"),
            json!({ "lessons": "Theirs.", "completed": false }),
        ),
    ] {
        let life = LifeOs::start().await;
        change(&life, WEEKLY, &["check", "pillars"]);
        change(&life, ANNUAL, &["edit", "--highlights", "Ran."]);

        let run = life.run_while(theirs, &[&[review], mine].concat()).await;

        match code {
            Some(code) => assert_eq!((run.exit, &run.error()["code"]), (4, &json!(code))),
            None => assert_eq!(run.exit, 0, "{run:?}"),
        }
        let shown = show(&life, review);
        for (field, value) in left.as_object().unwrap() {
            assert_eq!(&shown[field], value, "{mine:?}");
        }
    }
}
