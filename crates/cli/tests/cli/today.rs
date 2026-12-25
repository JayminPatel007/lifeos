use std::process::Stdio;

use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::cycle_service_client::CycleServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::{
    CompleteActionRequest, CreateActionRequest, CreateRoutineRequest, Priority,
    SaveDailyEntryRequest, SetActionTimeRequest,
};
use serde_json::json;
use uuid::Uuid;

use crate::rig::{LifeOs, TODAY, YESTERDAY, lifeos_command};

const MONDAY: u32 = 1;

pub async fn create_action(
    life: &LifeOs,
    title: &str,
    do_date: &str,
    priority: Priority,
    project_id: Option<&str>,
) -> String {
    let id = Uuid::new_v4().to_string();
    FocusServiceClient::new(life.channel().await)
        .create_action(CreateActionRequest {
            id: id.clone(),
            title: title.into(),
            do_date: do_date.into(),
            priority: priority.into(),
            project_id: project_id.map(Into::into),
            ..CreateActionRequest::default()
        })
        .await
        .expect("CreateAction succeeds");
    id
}

/// Stores a Routine that comes every Monday, as `TODAY` is, and returns its id.
pub async fn create_monday_routine(life: &LifeOs, goal_id: &str, title: &str) -> String {
    let id = Uuid::new_v4().to_string();
    AlignmentServiceClient::new(life.channel().await)
        .create_routine(CreateRoutineRequest {
            id: id.clone(),
            goal_id: Some(goal_id.into()),
            title: title.into(),
            weekdays: vec![MONDAY],
            month_day: None,
            created_on: "2027-01-04".into(),
            starts_on: None,
        })
        .await
        .expect("CreateRoutine succeeds");
    id
}

/// No other client ever opens this LifeOS, so only `today` can plan the Routine.
#[tokio::test]
async fn today_brings_a_planned_routine_once() {
    let life = LifeOs::start().await;
    let goal_id = life.create_goal().await;
    let routine_id = create_monday_routine(&life, &goal_id, "Morning run").await;

    let first = life.json(&["today"]);

    let open = first["open"].as_array().unwrap();
    assert_eq!(open.len(), 1, "{first}");
    assert_eq!(open[0]["title"], "Morning run");
    assert_eq!(open[0]["do_date"], TODAY);
    assert_eq!(
        open[0]["routine"],
        json!({ "id": routine_id, "title": "Morning run" })
    );
    assert_eq!(life.json(&["today"]), first);
    let text = life.run(&["today"]).stdout;
    assert!(text.contains("Morning run  [Routine]\n"), "{text}");
}

#[tokio::test]
async fn today_lists_the_backlog_today_and_what_is_done() {
    let life = LifeOs::start().await;
    let goal_id = life.create_goal().await;
    let project_id = life.create_project(&goal_id, "Open Fieldnote").await;
    let backlog = create_action(&life, "Renew the passport", YESTERDAY, Priority::P2, None).await;
    let urgent = create_action(
        &life,
        "Fix the sign-up email",
        TODAY,
        Priority::Urgent,
        Some(&project_id),
    )
    .await;
    let done = create_action(&life, "Buy milk", TODAY, Priority::Quick, None).await;
    create_action(&life, "Plan the trip", "2027-01-12", Priority::Urgent, None).await;
    let mut focus = FocusServiceClient::new(life.channel().await);
    focus
        .complete_action(CompleteActionRequest {
            id: done.clone(),
            on: TODAY.into(),
        })
        .await
        .expect("CompleteAction succeeds");
    focus
        .set_action_time(SetActionTimeRequest {
            id: urgent.clone(),
            time: Some("15:30".into()),
        })
        .await
        .expect("SetActionTime succeeds");
    CycleServiceClient::new(life.channel().await)
        .save_daily_entry(SaveDailyEntryRequest {
            date: TODAY.into(),
            success_ids: vec![urgent.clone(), done.clone()],
            reflection: String::new(),
            expected_version: 0,
        })
        .await
        .expect("SaveDailyEntry succeeds");

    assert_eq!(
        life.json(&["today"]),
        json!({
            "schema_version": 1,
            "date": TODAY,
            "open": [
                {
                    "id": urgent,
                    "title": "Fix the sign-up email",
                    "state": "open",
                    "do_date": TODAY,
                    "time": "15:30",
                    "deadline": null,
                    "note": "",
                    "waiting_since": null,
                    "priority": "urgent",
                    "timing": "today",
                    "starred": true,
                    "project": { "id": project_id, "title": "Open Fieldnote" },
                    "routine": null,
                    "neurobit_id": null,
                    "person": null,
                    "topic_ids": [],
                    "completed_on": null,
                    "dropped_on": null,
                },
                {
                    "id": backlog,
                    "title": "Renew the passport",
                    "state": "open",
                    "do_date": YESTERDAY,
                    "time": null,
                    "deadline": null,
                    "note": "",
                    "waiting_since": null,
                    "priority": "p2",
                    "timing": "backlog",
                    "starred": false,
                    "project": null,
                    "routine": null,
                    "neurobit_id": null,
                    "person": null,
                    "topic_ids": [],
                    "completed_on": null,
                    "dropped_on": null,
                },
            ],
            "waiting": [],
            "completed_today": [
                {
                    "id": done,
                    "title": "Buy milk",
                    "state": "done",
                    "do_date": TODAY,
                    "time": null,
                    "deadline": null,
                    "note": "",
                    "waiting_since": null,
                    "priority": "quick",
                    "timing": null,
                    "starred": true,
                    "project": null,
                    "routine": null,
                    "neurobit_id": null,
                    "person": null,
                    "topic_ids": [],
                    "completed_on": TODAY,
                    "dropped_on": null,
                },
            ],
        })
    );

    let text = life.run(&["today"]);
    assert_eq!(text.exit, 0);
    assert_eq!(
        text.stdout,
        format!(
            "\
Monday, 11 January 2027

Backlog (1)
  {backlog}    p2               Renew the passport  [from 2027-01-10]

Today (1)
  {urgent}  ★ urgent    15:30  Fix the sign-up email  [Project: Open Fieldnote]

Done today (1)
  {done}  ★ quick            Buy milk

★ is a success Action: it would make the day a success.
"
        )
    );
}

#[tokio::test]
async fn an_empty_day_says_so() {
    let life = LifeOs::start().await;

    assert_eq!(
        life.json(&["today"]),
        json!({ "schema_version": 1, "date": TODAY, "open": [], "waiting": [], "completed_today": [] })
    );
    assert_eq!(
        life.run(&["today"]).stdout,
        "Monday, 11 January 2027\n\nNo open Actions for today or in the Backlog.\n"
    );
}

/// As in `lifeos today | head -1`, with a reader that is gone before the answer.
#[tokio::test]
async fn a_closed_pipe_is_no_failure() {
    let life = LifeOs::start().await;
    let addr = life.addr().to_string();
    let mut child = lifeos_command(&["today", "--server", &addr, "--today", TODAY])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run lifeos");
    drop(child.stdout.take());

    let output = child.wait_with_output().expect("wait for lifeos");

    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}
