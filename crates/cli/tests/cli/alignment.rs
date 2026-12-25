use proto::lifeos::v1::cycle_service_client::CycleServiceClient;
use proto::lifeos::v1::knowledge_service_client::KnowledgeServiceClient;
use proto::lifeos::v1::{
    DefineTrackerRequest, ScaleKind, SetGoalTopicsRequest, TrackerKind, tracker_kind,
};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::actions::create_topic;
use crate::rig::{LifeOs, TODAY, YESTERDAY, lifeos};

const LONG: &str = "To \"keep up\" with $(them), and it's `fine`.\n\n- 👩‍👩‍👧 – ñ\n\nAlways.";

fn id_of(answer: &Value, thing: &str) -> String {
    answer[thing]["id"].as_str().expect("an id").to_owned()
}

fn create_aspiration(life: &LifeOs, title: &str) -> String {
    id_of(&life.json(&["aspiration", "create", title]), "aspiration")
}

fn create_goal(life: &LifeOs, title: &str, aspiration: &str, target: &str) -> String {
    let create = ["goal", "create", title, "--aspiration", aspiration];
    let created = life.json(&[&create as &[&str], &["--target", target]].concat());
    id_of(&created, "goal")
}

fn create_project(life: &LifeOs, title: &str, goal: &str, target: &str) -> String {
    let create = ["project", "create", title, "--goal", goal];
    let created = life.json(&[&create as &[&str], &["--target", target]].concat());
    id_of(&created, "project")
}

async fn create_tracker(life: &LifeOs, name: &str) -> String {
    let id = Uuid::new_v4().to_string();
    CycleServiceClient::new(life.channel().await)
        .define_tracker(DefineTrackerRequest {
            id: id.clone(),
            name: name.into(),
            kind: Some(TrackerKind {
                kind: Some(tracker_kind::Kind::Scale(ScaleKind {})),
            }),
        })
        .await
        .expect("DefineTracker succeeds");
    id
}

fn titles(items: &Value) -> Vec<&str> {
    let items = items.as_array().expect("a list");
    (items.iter())
        .map(|item| item["title"].as_str().expect("a title"))
        .collect()
}

/// What the skill shows: a Goal with a Project and its first Action.
#[tokio::test]
async fn a_goal_is_planned_down_to_its_first_action() {
    let life = LifeOs::start().await;
    let create = ["aspiration", "create", "Health that lasts", "--why"];
    let health = life.json(&[&create as &[&str], &["For the children"]].concat());
    let health_id = id_of(&health, "aspiration");
    assert_eq!(
        health,
        json!({
            "schema_version": 1,
            "aspiration": {
                "id": health_id,
                "title": "Health that lasts",
                "why": "For the children",
                "activity": "active",
            },
        })
    );
    let show_health = ["aspiration", "show", &health_id];
    assert_eq!(
        life.json(&show_health)["aspiration"]["needs_active_goal"],
        true
    );

    let goal_id = create_goal(&life, "Run a 10K", &health_id, "2027-06-30");
    let started = life.json(&["goal", "status", &goal_id, "active"]);
    assert_eq!(
        started,
        json!({
            "schema_version": 1,
            "goal": {
                "id": goal_id,
                "title": "Run a 10K",
                "status": "active",
                "target": "2027-06-30",
                "starts_on": null,
                "created_on": TODAY,
                "aspiration_id": health_id,
                "topic_ids": [],
                "tracker_id": null,
            "number_to_reach": null,
                "number_to_reach": null,
            },
        })
    );
    let project_id = create_project(&life, "Build a base", &goal_id, "2027-03-31");
    let started = life.json(&["project", "status", &project_id, "active"]);
    let project = json!({
        "id": project_id,
        "title": "Build a base",
        "status": "active",
        "target": "2027-03-31",
        "goal_id": goal_id,
    });
    assert_eq!(started["project"], project);
    let open_actions = |life: &LifeOs| {
        let shown = life.json(&show_health);
        shown["aspiration"]["goals"][0]["projects"][0]["open_actions"].clone()
    };
    assert_eq!(open_actions(&life), 0);
    life.json(&["action", "add", "Buy shoes", "--project", &project_id]);
    assert_eq!(open_actions(&life), 1);

    let create = ["routine", "create", "Morning run", "--goal", &goal_id];
    let routine = life.json(&[&create as &[&str], &["--days", "fri,mon"]].concat());
    let routine_id = id_of(&routine, "routine");
    assert_eq!(
        routine["routine"],
        json!({
            "id": routine_id,
            "title": "Morning run",
            "status": "active",
            "days": ["mon", "fri"],
            "month_day": null,
        "starts_on": null,
        "created_on": TODAY,
            "goal_id": goal_id,
        })
    );
    assert_eq!(
        titles(&life.json(&["today"])["open"]),
        ["Buy shoes", "Morning run"]
    );

    assert_eq!(
        life.json(&show_health)["aspiration"],
        json!({
            "id": health_id,
            "title": "Health that lasts",
            "why": "For the children",
            "activity": "active",
            "needs_active_goal": false,
            "goals": [{
                "id": goal_id,
                "title": "Run a 10K",
                "status": "active",
                "target": "2027-06-30",
                "starts_on": null,
                "created_on": TODAY,
                "projects": [{
                    "id": project_id,
                    "title": "Build a base",
                    "status": "active",
                    "target": "2027-03-31",
                    "open_actions": 1,
                }],
                "routines": [{
                    "id": routine_id,
                    "title": "Morning run",
                    "status": "active",
                    "days": ["mon", "fri"],
                    "month_day": null,
        "starts_on": null,
        "created_on": TODAY,
                }],
            }],
        })
    );
    assert_eq!(
        life.run(&show_health).stdout,
        format!(
            "Health that lasts\nId: {health_id}\n\nWhy\nFor the children\n\nGoals (1)\n  \
             {goal_id}  2027-06-30  active       Run a 10K\n    \
             Project  {project_id}  2027-03-31  active     Build a base  [open Actions: 1]\n    \
             Routine  {routine_id}  active   mon,fri                      Morning run\n"
        )
    );
}

#[tokio::test]
async fn a_list_leaves_out_long_texts_and_names_each_parent() {
    let life = LifeOs::start().await;
    for (thing, things, none) in [
        ("aspiration", "aspirations", "No Life Aspirations.\n"),
        ("goal", "goals", "No Goals found.\n"),
        ("project", "projects", "No Projects found.\n"),
        ("routine", "routines", "No Routines.\n"),
    ] {
        assert_eq!(
            life.json(&[thing, "list"]),
            json!({ "schema_version": 1, things: [] })
        );
        assert_eq!(life.run(&[thing, "list"]).stdout, none);
    }

    let health = create_aspiration(&life, "Health");
    let work = create_aspiration(&life, "Work");
    let ship = create_goal(&life, "Ship it", &work, "2027-02-01");
    let race = create_goal(&life, "Race", &health, "2027-09-01");
    let run = create_goal(&life, "Run a 10K", &health, "2027-06-30");
    life.json(&["goal", "status", &run, "active"]);
    let shoes = create_project(&life, "Find shoes", &run, "2027-05-01");
    let base = create_project(&life, "Build a base", &run, "2027-03-31");
    create_project(&life, "Write the page", &ship, "2027-01-20");
    life.json(&["project", "status", &shoes, "on-hold"]);
    life.json(&["routine", "create", "Morning run", "--goal", &run]);

    assert_eq!(
        life.json(&["aspiration", "list"])["aspirations"],
        json!([
            { "id": health, "title": "Health", "activity": "active" },
            { "id": work, "title": "Work", "activity": "active" },
        ])
    );
    let goals = |filter: &[&str]| life.json(&[&["goal", "list"], filter].concat())["goals"].take();
    // By Life Aspiration first, though "Ship it" has the first target.
    assert_eq!(titles(&goals(&[])), ["Run a 10K", "Race", "Ship it"]);
    assert_eq!(
        titles(&goals(&["--aspiration", &health])),
        ["Run a 10K", "Race"]
    );
    assert_eq!(
        titles(&goals(&["--status", "not-started"])),
        ["Race", "Ship it"]
    );
    let not_started = ["--aspiration", &health, "--status", "not-started"];
    assert_eq!(
        goals(&not_started),
        json!([{
            "id": race,
            "title": "Race",
            "status": "not-started",
            "target": "2027-09-01",
            "starts_on": null,
            "created_on": TODAY,
            "aspiration": { "id": health, "title": "Health" },
            "topic_ids": [],
            "tracker_id": null,
            "number_to_reach": null,
        }])
    );
    let projects =
        |filter: &[&str]| life.json(&[&["project", "list"], filter].concat())["projects"].take();
    assert_eq!(
        titles(&projects(&[])),
        ["Write the page", "Build a base", "Find shoes"]
    );
    assert_eq!(
        titles(&projects(&["--goal", &run])),
        ["Build a base", "Find shoes"]
    );
    assert_eq!(titles(&projects(&["--status", "on-hold"])), ["Find shoes"]);
    let base_view = json!({
        "id": base,
        "title": "Build a base",
        "status": "planned",
        "target": "2027-03-31",
        "goal": { "id": run, "title": "Run a 10K" },
    });
    assert_eq!(
        projects(&["--goal", &run, "--status", "planned"]),
        json!([base_view])
    );
    assert_eq!(life.json(&["project", "show", &base])["project"], base_view);

    let routine = life.json(&["routine", "list"])["routines"][0].take();
    assert_eq!(
        (&routine["days"], &routine["goal"]),
        (&json!([]), &json!({ "id": run, "title": "Run a 10K" }))
    );
    let show = ["routine", "show", routine["id"].as_str().unwrap()];
    assert_eq!(life.json(&show)["routine"], routine);

    let text = life.run(&["goal", "list", "--aspiration", &work]).stdout;
    assert_eq!(
        text,
        format!("{ship}  2027-02-01  not-started  Ship it  [Life Aspiration: Work]\n")
    );
    let text = life.run(&["project", "show", &base]).stdout;
    assert_eq!(
        text,
        format!(
            "Build a base\nId: {base}\nStatus: planned\nTarget: 2027-03-31\n\
             Goal: {run}  Run a 10K\n"
        )
    );
}

#[tokio::test]
async fn show_lists_every_action_of_a_project() {
    let life = LifeOs::start().await;
    let health = create_aspiration(&life, "Health");
    let goal = create_goal(&life, "Run a 10K", &health, "2027-06-30");
    let base = create_project(&life, "Build a base", &goal, "2027-03-31");
    let add = |title: &str, date: &str| {
        let added = life.json(&["action", "add", title, "--project", &base, "--do", date]);
        id_of(&added, "action")
    };
    let (run, shoes, map) = (
        add("Easy run", "+3d"),
        add("Buy shoes", "today"),
        add("Draw a map", "+1d"),
    );
    life.json(&["action", "add", "Of no Project"]);
    life.json(&["action", "complete", &shoes]);
    life.json(&["action", "drop", &map]);

    let shown = life.json(&["project", "show", &base]);
    assert_eq!(
        titles(&shown["actions"]),
        ["Buy shoes", "Draw a map", "Easy run"]
    );
    let states: Vec<_> = (0..3).map(|n| &shown["actions"][n]["state"]).collect();
    assert_eq!(states, ["done", "dropped", "open"]);
    let text = life.run(&["project", "show", &base]).stdout;
    let last = format!(
        "  {run}  {}  open     Easy run\n",
        shown["actions"][2]["do_date"].as_str().unwrap()
    );
    assert!(
        text.contains("\nActions:\n") && text.ends_with(&last),
        "{text}"
    );
}

#[tokio::test]
async fn show_names_what_a_goal_links_to() {
    let life = LifeOs::start().await;
    let health = create_aspiration(&life, "Health");
    let goal = create_goal(&life, "Run a 10K", &health, "2027-06-30");
    let other = create_goal(&life, "Sleep", &health, "2027-06-30");
    let project = create_project(&life, "Build a base", &goal, "2027-03-31");
    create_project(&life, "Darken the bedroom", &other, "2027-03-31");
    let topic = create_topic(&life, "Running").await;
    let tracker = create_tracker(&life, "Energy").await;
    KnowledgeServiceClient::new(life.channel().await)
        .set_goal_topics(SetGoalTopicsRequest {
            goal_id: goal.clone(),
            topic_ids: vec![topic.clone()],
        })
        .await
        .expect("SetGoalTopics succeeds");
    life.json(&["goal", "tracker", &goal, &tracker]);

    assert_eq!(
        life.json(&["goal", "show", &goal])["goal"],
        json!({
            "id": goal,
            "title": "Run a 10K",
            "status": "not-started",
            "target": "2027-06-30",
            "starts_on": null,
            "created_on": TODAY,
            "aspiration": { "id": health, "title": "Health" },
            "topics": [{ "id": topic, "title": "Running" }],
            "tracker": { "id": tracker, "title": "Energy" },
            "number_to_reach": null,
            "latest_value": null,
            "projects": [{
                "id": project,
                "title": "Build a base",
                "status": "planned",
                "target": "2027-03-31",
            }],
            "routines": [],
        })
    );
    assert_eq!(
        life.run(&["goal", "show", &goal]).stdout,
        format!(
            "Run a 10K\nId: {goal}\nStatus: not-started\nTarget: 2027-06-30\nCreated: {TODAY}\n\
             Life Aspiration: {health}  Health\nTracker: {tracker}  Energy\n\
             Topic: {topic}  Running\n\nProjects (1)\n  \
             {project}  2027-03-31  planned    Build a base\n\nRoutines (0)\n"
        )
    );
}

#[tokio::test]
async fn show_says_how_close_a_goal_is_to_its_number() {
    let life = LifeOs::start().await;
    let work = create_aspiration(&life, "Work");
    let goal = create_goal(&life, "Open to customers", &work, "2027-06-30");
    let create = ["tracker", "create", "Beta users", "--kind", "number"];
    let users = id_of(&life.json(&create), "tracker");
    life.json(&["tracker", "record", &users, "8", "--on", YESTERDAY]);

    let set = ["goal", "tracker", &goal, &users, "--reach", "20"];
    assert_eq!(life.json(&set)["goal"]["number_to_reach"], "20");
    let listed = life.json(&["goal", "list"]);
    assert_eq!(listed["goals"][0]["number_to_reach"], "20");
    let shown = life.json(&["goal", "show", &goal])["goal"].take();
    assert_eq!(shown["number_to_reach"], "20");
    assert_eq!(
        shown["latest_value"],
        json!({ "date": YESTERDAY, "value": "8" })
    );
    let text = life.run(&["goal", "show", &goal]).stdout;
    let close = format!("Number to reach: 20\nLatest value: 8, on {YESTERDAY}\n");
    assert!(text.contains(&close), "{text}");
    let text = life.run(&set).stdout;
    assert!(text.contains("now, up to 20."), "{text}");
}

/// A command without its thing and id, the field it changes, and the value after.
type FieldChange<'a> = (&'a [&'a str], &'a str, Value);

#[tokio::test]
async fn a_goal_and_a_routine_start_on_a_later_day() {
    let life = LifeOs::start().await;
    let aspiration = create_aspiration(&life, "Home");
    let create = ["goal", "create", "Spanish", "--aspiration", &aspiration];
    let dates = ["--target", "2027-06-30", "--starts", "2027-03-01"];

    let run = life.run(&[&create[..], &dates].concat());

    let says = "Added the Goal \"Spanish\", to reach by 2027-06-30, starting on 2027-03-01.";
    assert!(run.stdout.starts_with(says), "{}", run.stdout);
    let goals = life.run(&["goal", "list"]).stdout;
    assert!(
        goals.contains("not-started  Spanish, starting on 2027-03-01"),
        "{goals}"
    );
    let goal = id_of(
        &json!({ "goal": life.json(&["goal", "list"])["goals"][0] }),
        "goal",
    );
    let create = ["routine", "create", "Lesson", "--goal", &goal];
    let days = ["--days", "mon,wed", "--starts", "2027-03-03"];
    let run = life.run(&[&create[..], &days].concat());
    let says = "Added the Routine \"Lesson\", on mon,wed, from 2027-03-03.";
    assert!(run.stdout.starts_with(says), "{}", run.stdout);

    let late = ["--target", "2027-02-01", "--starts", "2027-02-02"];
    let create = ["goal", "create", "Late", "--aspiration", &aspiration];
    let run = life.run(&[&create[..], &late].concat());
    assert!(
        run.stderr.contains("cannot start after its target"),
        "{}",
        run.stderr
    );

    for (today, status, open) in [
        ("2027-02-28", "not-started", 0),
        ("2027-03-01", "active", 0),
        ("2027-03-03", "active", 1),
    ] {
        let addr = life.addr().to_string();
        let run = lifeos(&["today", "--json", "--server", &addr, "--today", today]);
        let on_the_day: Value = serde_json::from_str(&run.stdout).unwrap();
        assert_eq!(
            on_the_day["open"].as_array().unwrap().len(),
            open,
            "{today}"
        );
        assert_eq!(
            life.json(&["goal", "show", &goal])["goal"]["status"],
            status
        );
    }
}

#[tokio::test]
async fn a_routine_without_a_goal_is_upkeep() {
    let life = LifeOs::start().await;
    let create = ["routine", "create", "Take the bins out", "--days", "mon"];
    let says = life.run(&create).stdout;
    assert!(
        says.starts_with(
            "Added the Routine \"Take the bins out\", on mon. It serves no Goal, so its Actions are upkeep.\n"
        ),
        "{says}"
    );
    let listed = life.json(&["routine", "list"])["routines"][0].take();
    assert_eq!(listed["goal"], Value::Null);
    let id = listed["id"].as_str().unwrap();

    let today = life.json(&["today"])["open"][0].take();
    assert_eq!(today["routine"]["id"], id);
    let list = life.run(&["routine", "list"]).stdout;
    assert!(list.ends_with("Take the bins out  [Upkeep]\n"), "{list}");
    let shown = life.run(&["routine", "show", id]).stdout;
    assert!(shown.ends_with("\nGoal: none, it is upkeep\n"), "{shown}");

    let edited = life.json(&["routine", "edit", id, "--days", "tue"])["routine"].take();
    assert_eq!(
        (&edited["days"], &edited["goal_id"]),
        (&json!(["tue"]), &Value::Null)
    );
    life.json(&["routine", "drop", id]);
    let undone = life.json(&["undo"])["undone"].take();
    assert_eq!(undone["routine"]["status"], "active");
    assert_eq!(undone["actions"][0]["title"], "Take the bins out");
}

/// 11 January 2027 is a Monday and day 11.
#[tokio::test]
async fn a_monthly_routine_comes_on_its_day_and_says_so() {
    let life = LifeOs::start().await;
    let goal = create_goal(
        &life,
        "Save",
        &create_aspiration(&life, "Money"),
        "2027-06-30",
    );
    life.json(&["goal", "status", &goal, "active"]);
    let add = |title: &str, day: &str| {
        let create = ["routine", "create", title, "--goal", &goal];
        life.json(&[&create as &[&str], &["--month-day", day]].concat())["routine"].take()
    };

    let rent = add("Pay rent", "11");
    add("Close the books", "31");

    assert_eq!(
        (&rent["days"], &rent["month_day"]),
        (&json!([]), &json!(11))
    );
    assert_eq!(titles(&life.json(&["today"])["open"]), ["Pay rent"]);
    let list = life.run(&["routine", "list"]).stdout;
    assert!(
        list.contains("active   every month on day 31        Close the books"),
        "{list}"
    );
    let id = rent["id"].as_str().unwrap();
    let shown = life.run(&["routine", "show", id]).stdout;
    assert!(shown.contains("\nComes every month on day 11\n"), "{shown}");

    // The days of the week take the place of the day of the month, and back.
    let edited = life.json(&["routine", "edit", id, "--days", "mon"]);
    assert_eq!(edited["routine"]["days"], json!(["mon"]));
    assert_eq!(edited["routine"]["month_day"], Value::Null);
    let edited = life
        .run(&["routine", "edit", id, "--month-day", "30"])
        .stdout;
    assert!(
        edited.starts_with(
            "Saved the Routine \"Pay rent\", every month on day 30, or its last day.\n"
        ),
        "{edited}"
    );
}

/// Each change leaves every other field as it was.
#[tokio::test]
async fn each_field_of_a_goal_a_project_and_a_routine_changes_alone() {
    let life = LifeOs::start().await;
    let health = create_aspiration(&life, "Health");
    let work = create_aspiration(&life, "Work");
    let goal = create_goal(&life, "Run a 10K", &health, "2027-06-30");
    let topic = create_topic(&life, "Running").await;
    let (energy, mood) = (
        create_tracker(&life, "Energy").await,
        create_tracker(&life, "Mood").await,
    );
    KnowledgeServiceClient::new(life.channel().await)
        .set_goal_topics(SetGoalTopicsRequest {
            goal_id: goal.clone(),
            topic_ids: vec![topic],
        })
        .await
        .expect("SetGoalTopics succeeds");
    life.json(&["goal", "tracker", &goal, &energy]);
    let project = create_project(&life, "Build a base", &goal, "2027-03-31");
    let create = ["routine", "create", "Morning run", "--goal", &goal];
    let routine = life.json(&[&create as &[&str], &["--days", "mon,wed"]].concat());
    let routine = id_of(&routine, "routine");

    let tables: [(&str, &str, &[FieldChange]); 3] = [
        (
            "goal",
            &goal,
            &[
                (
                    &["edit", "--starts", "2027-03-01"],
                    "starts_on",
                    json!("2027-03-01"),
                ),
                (&["edit", "--no-start"], "starts_on", Value::Null),
                (&["status", "active"], "status", json!("active")),
                (&["edit", "--title", "Run"], "title", json!("Run")),
                (
                    &["edit", "--target", "2027-07-31"],
                    "target",
                    json!("2027-07-31"),
                ),
                (
                    &["edit", "--aspiration", &work],
                    "aspiration_id",
                    json!(work),
                ),
                (&["tracker", &mood], "tracker_id", json!(mood)),
                (&["tracker", "--no-tracker"], "tracker_id", Value::Null),
                (&["status", "completed"], "status", json!("completed")),
                (&["edit", "--title", "Jog"], "title", json!("Jog")),
            ],
        ),
        (
            "project",
            &project,
            &[
                (&["status", "on-hold"], "status", json!("on-hold")),
                (&["edit", "--title", "Base"], "title", json!("Base")),
                (
                    &["edit", "--target", "tomorrow"],
                    "target",
                    json!("2027-01-12"),
                ),
                (&["status", "active"], "status", json!("active")),
                (&["status", "completed"], "status", json!("completed")),
                (&["status", "active"], "status", json!("active")),
                (&["status", "dropped"], "status", json!("dropped")),
            ],
        ),
        (
            "routine",
            &routine,
            &[
                (&["pause"], "status", json!("paused")),
                (&["edit", "--title", "Run"], "title", json!("Run")),
                (
                    &["edit", "--days", "sun,tue"],
                    "days",
                    json!(["tue", "sun"]),
                ),
                (&["edit", "--no-days"], "days", json!([])),
                (&["edit", "--month-day", "31"], "month_day", json!(31)),
                (&["edit", "--title", "Pay rent"], "title", json!("Pay rent")),
                (
                    &["edit", "--starts", "2027-03-01"],
                    "starts_on",
                    json!("2027-03-01"),
                ),
                (&["edit", "--no-days"], "month_day", Value::Null),
                (&["edit", "--no-start"], "starts_on", Value::Null),
                (&["resume"], "status", json!("active")),
            ],
        ),
    ];
    for (thing, id, changes) in tables {
        // Editing a title to what it is changes nothing, and answers with all.
        let title = life.json(&[thing, "show", id])[thing]["title"].take();
        let same = ["edit", id, "--title", title.as_str().unwrap()];
        let mut record = life.json(&[&[thing], &same as &[&str]].concat())[thing].take();
        for (command, field, value) in changes {
            let (verb, rest) = command.split_first().unwrap();
            let before = life.json(&[thing, "show", id])[thing].take();
            record[field] = value.clone();

            let changed = life.json(&[&[thing, *verb, id], rest].concat());

            assert_eq!(changed[thing], record, "{thing} {command:?}");
            let after = life.json(&[thing, "show", id])[thing].take();
            let shown_as = field.trim_end_matches("_id");
            for (name, value) in after.as_object().unwrap() {
                let is_same = *value == before[name];
                assert_eq!(is_same, name != shown_as, "{thing} {command:?}: {name}");
            }
        }
    }

    let both = ["--title", "Run far", "--target", "2027-08-31"];
    let changed = life.json(&[&["goal", "edit", &goal] as &[&str], &both].concat());
    assert_eq!(changed["goal"]["title"], "Run far");
    assert_eq!(changed["goal"]["target"], "2027-08-31");
}

#[tokio::test]
async fn each_change_says_what_it_did() {
    let life = LifeOs::start().await;
    let health = create_aspiration(&life, "Health");
    let goal = create_goal(&life, "Run a 10K", &health, "2027-06-30");
    let project = create_project(&life, "Build a base", &goal, "2027-03-31");
    let create = ["routine", "create", "Morning run", "--goal", &goal];
    let routine = id_of(&life.json(&create), "routine");

    for (command, says, id) in [
        (
            &["goal", "edit", &goal, "--title", "Run"] as &[&str],
            "Saved the Goal \"Run\", to reach by 2027-06-30.",
            &goal,
        ),
        (
            &["goal", "tracker", &goal, "--no-tracker"],
            "No Tracker measures the Goal \"Run\" now.",
            &goal,
        ),
        (
            &["project", "edit", &project, "--target", TODAY],
            "Saved the Project \"Build a base\", to finish by 2027-01-11.",
            &project,
        ),
        (
            &["project", "status", &project, "on-hold"],
            "The Project \"Build a base\" is on-hold now.",
            &project,
        ),
        (
            &["goal", "status", &goal, "dropped"],
            "The Goal \"Run\" is dropped now, with 1 Project.",
            &goal,
        ),
        (
            &["routine", "edit", &routine, "--days", "mon,wed"],
            "Saved the Routine \"Morning run\", on mon,wed.",
            &routine,
        ),
        (
            &["routine", "edit", &routine, "--no-days"],
            "Saved the Routine \"Morning run\", on no days by itself.",
            &routine,
        ),
        (
            &["routine", "pause", &routine],
            "Paused the Routine \"Morning run\".",
            &routine,
        ),
        (
            &["routine", "resume", &routine],
            "Resumed the Routine \"Morning run\".",
            &routine,
        ),
    ] {
        let run = life.run(command);

        assert_eq!(run.exit, 0, "{run:?}");
        assert_eq!(run.stdout, format!("{says}\nId: {id}\n"));
    }
}

/// 11 January 2027 is a Monday.
#[tokio::test]
async fn an_inactive_life_aspiration_asks_for_nothing() {
    let life = LifeOs::start().await;
    let garden = create_aspiration(&life, "Garden");
    let goal = create_goal(&life, "Grow beans", &garden, "2027-06-30");
    life.json(&["goal", "status", &goal, "active"]);
    let project = create_project(&life, "Build beds", &goal, "2027-03-31");
    life.json(&["project", "status", &project, "active"]);
    create_aspiration(&life, "Street");
    let missing = || {
        let rollup = life.json(&["weekly-review", "show"])["rollup"].take();
        (
            rollup["aspirations_without_goal"].clone(),
            rollup["stalled_projects"].clone(),
        )
    };
    assert_eq!(missing(), (json!(1), json!(1)));

    let run = life.run(&["aspiration", "status", &garden, "inactive"]);

    let says = "The Life Aspiration \"Garden\" is inactive now.";
    assert_eq!(run.stdout, format!("{says}\nId: {garden}\n"));
    assert_eq!(missing(), (json!(1), json!(0)));
    let create = ["routine", "create", "Water", "--goal", &goal];
    life.json(&[&create as &[&str], &["--days", "mon"]].concat());
    assert_eq!(life.json(&["today"])["open"], json!([]));
    let shown = life.json(&["aspiration", "show", &garden])["aspiration"].take();
    assert_eq!(shown["goals"][0]["status"], "active");
    assert_eq!(shown["goals"][0]["routines"][0]["status"], "active");

    let back = life.json(&["aspiration", "status", &garden, "active"]);
    assert_eq!(back["aspiration"]["activity"], "active");
    assert_eq!(missing(), (json!(1), json!(1)));
    assert_eq!(titles(&life.json(&["today"])["open"]), ["Water"]);
}

#[tokio::test]
async fn a_dropped_project_names_the_open_actions_that_went_with_it() {
    let life = LifeOs::start().await;
    let health = create_aspiration(&life, "Health");
    let goal = create_goal(&life, "Run a 10K", &health, "2027-06-30");
    for (titles, says) in [
        (&[] as &[&str], ""),
        (&["Buy shoes"], ", with 1 Action"),
        (&["Easy run", "Long run"], ", with 2 Actions"),
    ] {
        let project = create_project(&life, "Build a base", &goal, "2027-03-31");
        let add = |title: &&str| {
            let added = life.json(&["action", "add", title, "--project", &project]);
            id_of(&added, "action")
        };
        let mut open: Vec<String> = titles.iter().map(add).collect();
        let done = add(&"Pick a plan");
        life.json(&["action", "complete", &done]);
        let status = ["project", "status", &project, "dropped"];

        let mut dropped = life.json(&status);

        let ids = dropped["dropped"]["action_ids"].as_array_mut().unwrap();
        ids.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
        open.sort();
        assert_eq!(*ids, open);
        let listed = life.json(&["project", "list", "--status", "dropped"]);
        let listed = listed["projects"].as_array().unwrap();
        assert!(listed.iter().any(|one| one["id"] == project));

        // Started again, it has none of them until each is reopened.
        life.json(&["project", "status", &project, "active"]);
        for id in &open {
            life.json(&["action", "reopen", id]);
        }
        let run = life.run(&status);
        let now = format!("The Project \"Build a base\" is dropped now{says}.");
        assert_eq!(run.stdout, format!("{now}\nId: {project}\n"));
    }
}

#[tokio::test]
async fn a_dropped_routine_names_the_open_actions_that_went_with_it() {
    let life = LifeOs::start().await;
    let health = create_aspiration(&life, "Health");
    let goal = create_goal(&life, "Run a 10K", &health, "2027-06-30");
    let create = ["routine", "create", "Morning run", "--goal", &goal];
    let routine = id_of(&life.json(&create), "routine");
    let drop = ["routine", "drop", &routine];
    let added = life.json(&["routine", "add-today", &routine]);
    let run = id_of(&added, "action");
    life.json(&["day", "star", &run]);

    let dropped = life.json(&drop);

    assert_eq!(dropped["routine"]["status"], "dropped");
    let went = json!({ "action_ids": [run], "star_lost_ids": [run] });
    assert_eq!(dropped["dropped"], went);
    let list = life.run(&["routine", "list"]).stdout;
    assert!(list.contains("  dropped  "), "{list}");

    // Resumed, it comes alone.
    life.json(&["routine", "resume", &routine]);
    assert_eq!(life.json(&["today"])["open"], json!([]));
    let says = "The Routine \"Morning run\" is dropped now.";
    assert_eq!(life.run(&drop).stdout, format!("{says}\nId: {routine}\n"));
    life.json(&["routine", "resume", &routine]);
    life.json(&["routine", "add-today", &routine]);
    let says = "The Routine \"Morning run\" is dropped now, with 1 Action.";
    assert_eq!(life.run(&drop).stdout, format!("{says}\nId: {routine}\n"));
}

#[tokio::test]
async fn a_dropped_goal_names_what_went_with_it() {
    let life = LifeOs::start().await;
    let health = create_aspiration(&life, "Health");
    let goal = create_goal(&life, "Run a 10K", &health, "2027-06-30");
    let base = create_project(&life, "Build a base", &goal, "2027-03-31");
    let race = create_project(&life, "Pick a race", &goal, "2027-03-31");
    life.json(&["project", "status", &race, "active"]);
    let shoes = create_project(&life, "Buy shoes", &goal, "2027-03-31");
    for status in ["active", "completed"] {
        life.json(&["project", "status", &shoes, status]);
    }
    let added = life.json(&["action", "add", "Easy run", "--project", &base]);
    let run = id_of(&added, "action");
    life.json(&["day", "star", &run]);

    let mut answer = life.json(&["goal", "status", &goal, "dropped"]);

    let projects = answer["dropped"]["projects"].as_array_mut().unwrap();
    projects.sort_by_key(|project| project["status_before"].to_string());
    let expected = json!([
        { "id": race, "status_before": "active" },
        { "id": base, "status_before": "planned" },
    ]);
    assert_eq!(answer["dropped"]["projects"], expected);
    assert_eq!(answer["dropped"]["action_ids"], json!([run]));
    assert_eq!(answer["dropped"]["star_lost_ids"], json!([run]));

    let again = life.run(&["goal", "status", &goal, "dropped"]);
    let says = "The Goal \"Run a 10K\" is dropped now.";
    assert_eq!(again.stdout, format!("{says}\nId: {goal}\n"));
    let next = create_goal(&life, "Swim", &health, "2027-06-30");
    let pool = create_project(&life, "Find a pool", &next, "2027-03-31");
    for title in ["Ask about lanes", "Buy goggles"] {
        let added = life.json(&["action", "add", title, "--project", &pool]);
        life.json(&["day", "star", &id_of(&added, "action")]);
    }
    let run = life.run(&["goal", "status", &next, "dropped"]);
    let says =
        "The Goal \"Swim\" is dropped now, with 1 Project and 2 Actions (2 of them starred).";
    assert_eq!(run.stdout, format!("{says}\nId: {next}\n"));
}

#[tokio::test]
async fn the_same_create_twice_leaves_one() {
    let life = LifeOs::start().await;
    let parent = create_aspiration(&life, "Health");
    let goal = create_goal(&life, "Run a 10K", &parent, "2027-06-30");

    for (thing, things, fields) in [
        ("aspiration", "aspirations", &["--why", "Why not"] as &[_]),
        (
            "goal",
            "goals",
            &["--aspiration", &parent, "--target", "2027-06-30"],
        ),
        (
            "project",
            "projects",
            &["--goal", &goal, "--target", "2027-06-30"],
        ),
        (
            "routine",
            "routines",
            &["--goal", &goal, "--days", "mon,wed"],
        ),
    ] {
        let id = Uuid::new_v4().to_string();
        let create = |title| [&[thing, "create", title, "--id", &id], fields].concat();
        let count = || {
            let listed = life.json(&[thing, "list"]);
            listed[things].as_array().unwrap().len()
        };
        let before = count();

        let first = life.json(&create("The same"));
        assert_eq!(first[thing]["id"], json!(id));
        assert_eq!(life.json(&create("The same")), first);
        assert_eq!(count(), before + 1);

        let other = life.run(&[&create("Another") as &[&str], &["--json"]].concat());
        assert_eq!(other.exit, 4, "{other:?}");
        assert_eq!(other.error()["code"], "conflict");
        assert_eq!(count(), before + 1);
    }
}

#[tokio::test]
async fn a_goal_created_again_on_another_day_keeps_its_day() {
    let life = LifeOs::start().await;
    let health = create_aspiration(&life, "Health");
    let id = Uuid::new_v4().to_string();
    let create = [
        "goal",
        "create",
        "Run a 10K",
        "--aspiration",
        &health,
        "--target",
        "2027-06-30",
        "--id",
        &id,
        "--json",
    ];
    let first = life.json(&create[..create.len() - 1]);

    let addr = life.addr().to_string();
    let next_day = ["--server", &addr, "--today", "2027-01-12"];
    let again = lifeos(&[&create as &[&str], &next_day].concat());

    assert_eq!(again.exit, 0, "{again:?}");
    let again: Value = serde_json::from_str(&again.stdout).unwrap();
    assert_eq!(again, first);
    assert_eq!(again["goal"]["created_on"], TODAY);
}

#[tokio::test]
async fn a_long_why_comes_back_unchanged() {
    let life = LifeOs::start().await;
    let path = std::env::temp_dir().join(format!("lifeos-{}.md", Uuid::new_v4()));
    std::fs::write(&path, LONG).unwrap();

    let create = ["aspiration", "create", "Health", "--why-file"];
    let from_file = life.json(&[&create as &[&str], &[path.to_str().unwrap()]].concat());
    std::fs::remove_file(&path).unwrap();
    let stdin = life.run_with_stdin(&[&create as &[&str], &["-"]].concat(), LONG);

    assert_eq!(from_file["aspiration"]["why"], LONG);
    assert_eq!(stdin.exit, 0, "{stdin:?}");
    let listed = life.json(&["aspiration", "list"]);
    let ids: Vec<_> = (listed["aspirations"].as_array().unwrap().iter())
        .map(|aspiration| aspiration["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids.len(), 2);
    for id in ids {
        let shown = life.json(&["aspiration", "show", id]);
        assert_eq!(shown["aspiration"]["why"], LONG);
        let text = life.run(&["aspiration", "show", id]).stdout;
        assert!(text.contains(&format!("\nWhy\n{LONG}\n")), "{text}");
    }
}

#[tokio::test]
async fn a_refusal_says_what_is_wrong() {
    let life = LifeOs::start().await;
    let health = create_aspiration(&life, "Health");
    let goal = create_goal(&life, "Run a 10K", &health, "2027-06-30");
    let project = create_project(&life, "Build a base", &goal, "2027-03-31");
    let create = ["routine", "create", "Lesson", "--goal", &goal];
    let gone = id_of(&life.json(&create), "routine");
    life.json(&["routine", "drop", &gone]);
    let id = &Uuid::new_v4().to_string();
    let target = "2027-06-30";
    let before = life.json(&["aspiration", "show", &health]);

    for (command, code, says) in [
        // In the server's words.
        (
            &["aspiration", "show", id] as &[&str],
            "not_found",
            "aspiration_id: no Life Aspiration has id",
        ),
        (
            &[
                "goal",
                "create",
                "Race",
                "--aspiration",
                id,
                "--target",
                target,
            ],
            "not_found",
            "aspiration_id: no Life Aspiration has id",
        ),
        (
            &["goal", "edit", &goal, "--aspiration", id],
            "not_found",
            "aspiration_id: no Life Aspiration has id",
        ),
        (
            &["goal", "status", id, "active"],
            "not_found",
            "goal_id: no Goal has id",
        ),
        (
            &["goal", "status", &goal, "completed"],
            "refused",
            "a NotStarted Goal cannot become Completed",
        ),
        (
            &["goal", "tracker", &goal, id],
            "not_found",
            "tracker_id: no Tracker has id",
        ),
        (
            &[
                "project", "create", "Shoes", "--goal", id, "--target", target,
            ],
            "not_found",
            "goal_id: no Goal has id",
        ),
        (
            &["project", "status", &project, "completed"],
            "refused",
            "a Planned Project cannot become Completed",
        ),
        (
            &["routine", "create", "Run", "--goal", id],
            "not_found",
            "goal_id: no Goal has id",
        ),
        (
            &["routine", "pause", id],
            "not_found",
            "routine_id: no Routine has id",
        ),
        (
            &["routine", "pause", &gone],
            "refused",
            "a Dropped Routine cannot become Paused",
        ),
        (
            &[
                "pillars", "edit", "--pillar", "Health", "--pillar", "health",
            ],
            "invalid",
            "Pillar 2 repeats an earlier Pillar",
        ),
        // The server has no call that refuses these.
        (&["goal", "show", id], "not_found", "`lifeos goal list`"),
        (
            &["goal", "edit", id, "--title", "Race"],
            "not_found",
            "`lifeos goal list`",
        ),
        (
            &["goal", "list", "--aspiration", id],
            "not_found",
            "`lifeos aspiration list`",
        ),
        (
            &["project", "show", id],
            "not_found",
            "`lifeos project list`",
        ),
        (
            &["project", "edit", id, "--title", "Shoes"],
            "not_found",
            "`lifeos project list`",
        ),
        (
            &["project", "list", "--goal", id],
            "not_found",
            "`lifeos goal list`",
        ),
        (
            &["routine", "show", id],
            "not_found",
            "`lifeos routine list`",
        ),
        (
            &["routine", "edit", id, "--no-days"],
            "not_found",
            "`lifeos routine list`",
        ),
    ] {
        let run = life.run(&[command, &["--json"]].concat());

        assert_eq!(run.exit, 4, "{run:?}");
        let error = run.error();
        assert_eq!(error["code"], code, "{error}");
        assert!(error["message"].as_str().unwrap().contains(says), "{error}");
    }
    assert_eq!(life.json(&["aspiration", "show", &health]), before);
}

#[tokio::test]
async fn pillars_and_purpose_leave_each_other() {
    let life = LifeOs::start().await;
    let show = |life: &LifeOs| life.json(&["pillars", "show"])["pillars_and_purpose"].take();
    assert_eq!(
        life.json(&["pillars", "show"]),
        json!({
            "schema_version": 1,
            "pillars_and_purpose": { "purpose": "", "pillars": [], "version": 0 },
        })
    );
    assert_eq!(
        life.run(&["pillars", "show"]).stdout,
        "No Purpose.\n\nNo Pillars.\n"
    );

    for (edit, stdin, purpose, pillars) in [
        (
            &["--pillar", "Health", "--pillar", "Family"] as &[&str],
            "",
            "",
            &["Health", "Family"] as &[&str],
        ),
        (&["--purpose-file", "-"], LONG, LONG, &["Health", "Family"]),
        (
            &["--purpose", "- To be here"],
            "",
            "- To be here",
            &["Health", "Family"],
        ),
        (
            &["--append", "--purpose", "And there."],
            "",
            "- To be here\n\nAnd there.",
            &["Health", "Family"],
        ),
        (
            &["--pillar", "Craft"],
            "",
            "- To be here\n\nAnd there.",
            &["Craft"],
        ),
        (&["--no-pillars", "--purpose", "Rest"], "", "Rest", &[]),
        (&["--pillar", "Craft", "--purpose", ""], "", "", &["Craft"]),
    ] {
        let run = life.run_with_stdin(&[&["pillars", "edit", "--json"], edit].concat(), stdin);

        assert_eq!(run.exit, 0, "{run:?}");
        let mut saved: Value = serde_json::from_str(&run.stdout).unwrap();
        let saved = saved["pillars_and_purpose"].take();
        assert_eq!(saved["purpose"], purpose, "{edit:?}");
        assert_eq!(saved["pillars"], json!(pillars), "{edit:?}");
        assert_eq!(show(&life), saved);
    }

    let edit = ["pillars", "edit", "--purpose", "To be here"];
    assert_eq!(
        life.run(&edit).stdout,
        "Saved.\n\nPurpose\nTo be here\n\nPillars (1)\n  Craft\n"
    );
}

#[tokio::test]
async fn the_guiding_principles_keep_their_paragraphs() {
    let life = LifeOs::start().await;
    let show = |life: &LifeOs| life.json(&["principles", "show"])["guiding_principles"].take();
    assert_eq!(
        life.json(&["principles", "show"]),
        json!({ "schema_version": 1, "guiding_principles": { "text": "", "version": 0 } })
    );
    assert_eq!(
        life.run(&["principles", "show"]).stdout,
        "No Guiding Principles.\n"
    );

    for (edit, stdin, text) in [
        (&["--text-file", "-"] as &[&str], LONG, LONG),
        (
            &["--text", "- Tell the truth\n- Kindly"],
            "",
            "- Tell the truth\n- Kindly",
        ),
        (
            &["--append", "--text", "Rest."],
            "",
            "- Tell the truth\n- Kindly\n\nRest.",
        ),
    ] {
        let run = life.run_with_stdin(&[&["principles", "edit", "--json"], edit].concat(), stdin);

        assert_eq!(run.exit, 0, "{run:?}");
        let mut saved: Value = serde_json::from_str(&run.stdout).unwrap();
        let saved = saved["guiding_principles"].take();
        assert_eq!(saved["text"], text, "{edit:?}");
        assert_eq!(show(&life), saved);
    }
    assert_eq!(
        life.run(&["principles", "show"]).stdout,
        "- Tell the truth\n- Kindly\n\nRest.\n"
    );

    let newer = show(&life);
    for fields in [
        &["--text", "Mine"] as &[&str],
        &["--text", "Mine", "--append"],
    ] {
        let edit = ["principles", "edit", "--if-version", "1", "--json"];
        let run = life.run(&[&edit, fields].concat());
        assert_eq!(run.exit, 4, "{run:?}");
        assert_eq!(run.error()["code"], "stale");
        assert_eq!(show(&life), newer);
    }
    let version = newer["version"].to_string();
    let edit = ["principles", "edit", "--text", "", "--if-version", &version];
    assert_eq!(life.run(&edit).stdout, "Saved.\n\nNo Guiding Principles.\n");
}

#[tokio::test]
async fn old_pillars_are_stale_and_change_nothing() {
    let life = LifeOs::start().await;
    let edit = ["pillars", "edit"];
    let save = |rest: &[&str]| life.json(&[&edit, rest].concat())["pillars_and_purpose"].take();
    let read = save(&["--purpose", "Mine"])["version"].to_string();
    let newer = save(&["--purpose", "Newer"]);

    for fields in [
        &["--purpose", "Mine"] as &[&str],
        &["--purpose", "Mine", "--append"],
        &["--pillar", "Health"],
        &["--no-pillars"],
    ] {
        let run = life.run(&[&edit, fields, &["--if-version", &read, "--json"]].concat());

        assert_eq!(run.exit, 4, "{run:?}");
        assert_eq!(run.error()["code"], "stale");
        assert_eq!(
            life.json(&["pillars", "show"])["pillars_and_purpose"],
            newer
        );
    }

    let version = newer["version"].to_string();
    let saved = save(&["--pillar", "Health", "--if-version", &version]);
    assert_eq!(saved["pillars"], json!(["Health"]));
}
