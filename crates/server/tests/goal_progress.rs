//! What says how a Goal is going: the Tracker that measures it, that Tracker
//! over a period, and what was last done. Through the real `server` binary and
//! the gRPC client. The migration test alone writes SQL, because it needs rows
//! from before the migration.

mod common;

use common::{
    ServerProcess, TestDatabase, archive_tracker, create_projects, define_tracker, record_value,
};
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::cycle_service_client::CycleServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::tracked_value::Value;
use proto::lifeos::v1::tracker_kind::Kind;
use proto::lifeos::v1::{
    AddRoutineTodayRequest, CompleteActionRequest, CreateActionRequest, CreateRoutineRequest,
    DropActionRequest, EditGoalRequest, Goal, GoalStatus, ListActionsRequest, ListAlignmentRequest,
    ListTrackersRequest, ListValuesRequest, NumberKind, Priority, ScaleKind, SetGoalStatusRequest,
    SetGoalTrackerRequest, SummarizeTrackersRequest, TrackedValue, TrackerEntry, TrackerSummary,
    YesNoKind,
};
use sqlx::migrate::Migrate;
use sqlx::{Connection, PgConnection};
use tonic::transport::Channel;
use tonic::{Code, Status};
use uuid::Uuid;

type Alignment = AlignmentServiceClient<Channel>;
type Cycles = CycleServiceClient<Channel>;
type Focus = FocusServiceClient<Channel>;

async fn connect(server: &ServerProcess) -> (Alignment, Cycles, Focus) {
    let url = format!("http://{}", server.addr);
    (
        AlignmentServiceClient::connect(url.clone()).await.unwrap(),
        CycleServiceClient::connect(url.clone()).await.unwrap(),
        FocusServiceClient::connect(url).await.unwrap(),
    )
}

fn hours() -> Kind {
    Kind::Number(NumberKind {
        unit: "h".into(),
        decimals: 1,
    })
}

async fn goals(alignment: &mut Alignment) -> Vec<Goal> {
    let all = alignment.list_alignment(ListAlignmentRequest {}).await;
    all.unwrap().into_inner().goals
}

async fn measure(
    alignment: &mut Alignment,
    goal: &str,
    tracker: Option<&str>,
) -> Result<Goal, Status> {
    reach(alignment, goal, tracker, None).await
}

async fn reach(
    alignment: &mut Alignment,
    goal: &str,
    tracker: Option<&str>,
    number: Option<&str>,
) -> Result<Goal, Status> {
    let request = SetGoalTrackerRequest {
        goal_id: goal.into(),
        tracker_id: tracker.map(Into::into),
        number_to_reach: number.map(Into::into),
    };
    let reply = alignment.set_goal_tracker(request).await?;
    Ok(reply.into_inner().goal.unwrap())
}

async fn summaries(cycles: &mut Cycles, from: &str, to: &str) -> Vec<TrackerSummary> {
    let request = SummarizeTrackersRequest {
        from: from.into(),
        to: to.into(),
    };
    let reply = cycles.summarize_trackers(request).await.unwrap();
    reply.into_inner().trackers
}

#[tokio::test]
async fn a_goal_keeps_the_tracker_it_names_until_it_names_none() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut alignment, mut cycles, _) = connect(&server).await;
    create_projects(server.addr, &["Plan"]).await;
    let goal = goals(&mut alignment).await.remove(0);
    assert_eq!(goal.tracker_id, None, "a new Goal has none");
    let sleep = define_tracker(&mut cycles, "Sleep", hours()).await;

    for _ in 0..2 {
        let measured = measure(&mut alignment, &goal.id, Some(&sleep.id)).await;
        let expected = Goal {
            tracker_id: Some(sleep.id.clone()),
            ..goal.clone()
        };
        assert_eq!(measured.unwrap(), expected);
        assert_eq!(goals(&mut alignment).await, [expected]);
    }

    let edit = EditGoalRequest {
        goal_id: goal.id.clone(),
        aspiration_id: goal.aspiration_id.clone(),
        title: "Sleep well".into(),
        target: goal.target.clone(),
        starts_on: None,
    };
    alignment.edit_goal(edit).await.unwrap();
    let status = SetGoalStatusRequest {
        goal_id: goal.id.clone(),
        status: GoalStatus::Active.into(),
    };
    alignment.set_goal_status(status).await.unwrap();
    archive_tracker(&mut cycles, &sleep).await;
    let kept = goals(&mut alignment).await.remove(0);
    assert_eq!(
        (kept.title.as_str(), kept.tracker_id.as_ref()),
        ("Sleep well", Some(&sleep.id)),
        "an edit, a new status, and an archived Tracker change nothing about it"
    );

    let unknown = Uuid::now_v7().to_string();
    for (goal, tracker, code, field) in [
        (&unknown, &sleep.id, Code::NotFound, "goal_id: "),
        (&goal.id, &unknown, Code::NotFound, "tracker_id: "),
        (
            &goal.id,
            &"sleep".to_owned(),
            Code::InvalidArgument,
            "tracker_id: ",
        ),
    ] {
        let refused = measure(&mut alignment, goal, Some(tracker)).await;
        let refused = refused.unwrap_err();
        assert_eq!(refused.code(), code, "{refused:?}");
        assert!(refused.message().starts_with(field), "{refused:?}");
    }
    assert_eq!(
        goals(&mut alignment).await[0].tracker_id,
        Some(sleep.id),
        "a refused change changes nothing"
    );

    let cleared = measure(&mut alignment, &goal.id, None).await.unwrap();
    assert_eq!(cleared.tracker_id, None);
    assert_eq!(goals(&mut alignment).await[0].tracker_id, None);
}

#[tokio::test]
async fn a_goal_keeps_the_number_to_reach_with_its_tracker() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut alignment, mut cycles, _) = connect(&server).await;
    create_projects(server.addr, &["Plan"]).await;
    let goal = goals(&mut alignment).await.remove(0).id;
    let sleep = define_tracker(&mut cycles, "Sleep", hours()).await.id;
    let energy = define_tracker(&mut cycles, "Energy", Kind::Scale(ScaleKind {}))
        .await
        .id;

    let set = reach(&mut alignment, &goal, Some(&sleep), Some("7.50")).await;
    assert_eq!(set.unwrap().number_to_reach.as_deref(), Some("7.5"));
    for (tracker, number) in [
        (Some(&energy), "4"),
        (Some(&sleep), "7.55"),
        (Some(&sleep), "many"),
        (None, "20"),
    ] {
        let tracker = tracker.map(String::as_str);
        let refused = reach(&mut alignment, &goal, tracker, Some(number)).await;
        let refused = refused.unwrap_err();
        assert_eq!(refused.code(), Code::InvalidArgument, "{refused:?}");
        assert!(refused.message().starts_with("number_to_reach: "));
    }
    let kept = goals(&mut alignment).await.remove(0);
    assert_eq!(
        (kept.tracker_id.as_ref(), kept.number_to_reach.as_deref()),
        (Some(&sleep), Some("7.5")),
        "a refused change changes nothing"
    );
    let cleared = measure(&mut alignment, &goal, Some(&sleep)).await.unwrap();
    assert_eq!(cleared.number_to_reach, None);
}

#[tokio::test]
async fn the_latest_value_of_a_tracker_is_found_however_long_ago() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (_, mut cycles, _) = connect(&server).await;
    let users = define_tracker(&mut cycles, "Beta users", hours()).await;
    define_tracker(&mut cycles, "Energy", Kind::Scale(ScaleKind {})).await;
    for (day, number) in [
        ("2025-03-01", "5"),
        ("2025-03-02", "8"),
        ("2027-01-29", "9"),
    ] {
        record_value(&mut cycles, &users, day, Value::Number(number.into())).await;
    }
    archive_tracker(&mut cycles, &users).await;
    for (to, latest) in [
        ("2025-02-28", None),
        ("2027-01-28", Some(("2025-03-02", "8"))),
        ("2027-01-29", Some(("2027-01-29", "9"))),
    ] {
        let request = SummarizeTrackersRequest {
            from: to.into(),
            to: to.into(),
        };
        let reply = cycles.summarize_trackers(request).await.unwrap();
        let expected: Vec<_> = (latest.into_iter())
            .map(|(on, number)| TrackerEntry {
                tracker_id: users.id.clone(),
                on: on.into(),
                value: Some(TrackedValue {
                    value: Some(Value::Number(number.into())),
                }),
            })
            .collect();
        assert_eq!(reply.into_inner().latest, expected, "until {to}");
    }
}

#[tokio::test]
async fn trackers_are_summarized_over_the_days_asked_for() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (_, mut cycles, _) = connect(&server).await;
    let sleep = define_tracker(&mut cycles, "Sleep", hours()).await;
    let energy = define_tracker(&mut cycles, "Energy", Kind::Scale(ScaleKind {})).await;
    let ran = define_tracker(&mut cycles, "Ran", Kind::YesNo(YesNoKind {})).await;
    for (tracker, day, value) in [
        (&sleep, "2026-12-31", Value::Number("1".into())),
        (&sleep, "2027-01-01", Value::Number("6.8".into())),
        (&sleep, "2027-01-28", Value::Number("7.3".into())),
        (&sleep, "2027-01-29", Value::Number("1".into())),
        (&energy, "2027-01-10", Value::Scale(3)),
        (&energy, "2027-01-11", Value::Scale(4)),
        (&ran, "2027-01-10", Value::YesNo(true)),
        (&ran, "2027-01-11", Value::YesNo(false)),
    ] {
        record_value(&mut cycles, tracker, day, value).await;
    }
    let summary = |tracker: &str, days_recorded, average: Option<&str>, yes_days| TrackerSummary {
        tracker_id: tracker.into(),
        days_recorded,
        average: average.map(Into::into),
        yes_days,
    };
    assert_eq!(
        summaries(&mut cycles, "2027-01-01", "2027-01-28").await,
        [
            summary(&sleep.id, 2, Some("7.1"), None),
            summary(&energy.id, 2, Some("3.5"), None),
            summary(&ran.id, 2, None, Some(1)),
        ]
    );

    archive_tracker(&mut cycles, &sleep).await;
    let with_archived = summaries(&mut cycles, "2027-01-28", "2027-01-28").await;
    assert_eq!(
        with_archived,
        [
            summary(&energy.id, 0, None, None),
            summary(&ran.id, 0, None, Some(0)),
            summary(&sleep.id, 1, Some("7.3"), None),
        ]
    );
    let after = summaries(&mut cycles, "2027-02-01", "2027-02-28").await;
    assert!(after.iter().all(|s| s.tracker_id != sleep.id), "{after:?}");

    for (from, to) in [("2027-01-10", "2027-01-09"), ("2027-01-01", "2028-01-02")] {
        let request = SummarizeTrackersRequest {
            from: from.into(),
            to: to.into(),
        };
        let refused = cycles.summarize_trackers(request).await.unwrap_err();
        assert_eq!(refused.code(), Code::InvalidArgument, "{from} to {to}");
    }
}

#[tokio::test]
async fn what_was_last_done_is_found_however_long_ago() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut alignment, _, mut focus) = connect(&server).await;
    let projects = create_projects(server.addr, &["Plan", "Shoes", "Race"]).await;
    let (plan, shoes, race) = (&projects[0], &projects[1], &projects[2]);
    let day = "2027-01-28";
    let mut create = async |title: &str, project: Option<&String>, done: Option<&str>| {
        let id = Uuid::now_v7().to_string();
        let action = CreateActionRequest {
            id: id.clone(),
            title: title.into(),
            do_date: "2026-01-05".into(),
            priority: Priority::P1.into(),
            project_id: project.cloned(),
            ..CreateActionRequest::default()
        };
        focus.create_action(action).await.unwrap();
        if let Some(on) = done {
            let (id, on) = (id.clone(), on.into());
            let done = CompleteActionRequest { id, on };
            focus.complete_action(done).await.unwrap();
        }
        id
    };
    create("Older", Some(plan), Some("2026-01-05")).await;
    create("First of two", Some(plan), Some("2026-02-01")).await;
    create("Second of two", Some(plan), Some("2026-02-01")).await;
    create("Laces", Some(shoes), Some("2026-03-01")).await;
    create("Still open", Some(race), None).await;
    let dropped = create("Dropped", Some(race), None).await;
    create("For no Goal", None, Some(day)).await;
    let drop = DropActionRequest {
        id: dropped,
        on: day.into(),
    };
    focus.drop_action(drop).await.unwrap();

    let routine_id = Uuid::now_v7().to_string();
    let routine = CreateRoutineRequest {
        id: routine_id.clone(),
        goal_id: Some(goals(&mut alignment).await[0].id.clone()),
        title: "Morning run".into(),
        weekdays: vec![],
        month_day: None,
        created_on: "2027-01-04".into(),
        starts_on: None,
    };
    alignment.create_routine(routine).await.unwrap();
    let run = Uuid::now_v7().to_string();
    let add = AddRoutineTodayRequest {
        routine_id,
        action_id: run.clone(),
        today: "2026-02-10".into(),
        priority: Priority::P2.into(),
    };
    focus.add_routine_today(add).await.unwrap();
    let done = CompleteActionRequest {
        id: run,
        on: "2026-02-10".into(),
    };
    focus.complete_action(done).await.unwrap();

    let today = ListActionsRequest {
        from: day.into(),
        to: day.into(),
    };
    let listed = focus.list_actions(today).await.unwrap().into_inner();
    let last: Vec<_> = listed
        .last_done
        .iter()
        .map(|a| (a.title.as_str(), a.completed_on.as_deref().unwrap()))
        .collect();
    assert_eq!(
        last,
        [
            ("Laces", "2026-03-01"),
            ("Morning run", "2026-02-10"),
            ("Second of two", "2026-02-01"),
        ]
    );
}

/// Rows from before the migration keep their meaning: the same Goals, with no
/// Tracker, and the same Trackers with their values. A Goal can name one from
/// then on. An install comes from release 1.1.0, which ended at migration 18.
#[tokio::test]
async fn the_goal_tracker_migration_keeps_what_was_stored_before_it() {
    for last in [18, 20] {
        keeps_what_was_stored_at(last).await;
    }
}

async fn keeps_what_was_stored_at(last: i64) {
    static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!();
    let db = TestDatabase::create().await;
    let mut sql = PgConnection::connect(&db.url()).await.unwrap();
    let table = &MIGRATOR.table_name;
    sql.ensure_migrations_table(table).await.unwrap();
    for migration in MIGRATOR.iter().filter(|m| m.version <= last) {
        sql.apply(table, migration).await.unwrap();
    }
    let date = |day: &str| day.parse::<chrono::NaiveDate>().unwrap();
    let (health, sleep) = (Uuid::now_v7(), Uuid::now_v7());
    sqlx::query("INSERT INTO life_aspirations VALUES ($1, 'Health', '', 'active')")
        .bind(health)
        .execute(&mut sql)
        .await
        .unwrap();
    let stored = [
        ("Sleep well", "active", "2027-03-31", "2026-12-14"),
        ("Run a 10K", "completed", "2027-06-30", "2026-12-15"),
        ("Swim 1 km", "not_started", "2027-09-30", "2027-01-04"),
        ("Climb", "dropped", "2027-10-31", "2027-01-05"),
    ];
    for (title, status, target, created_on) in stored {
        sqlx::query(
            "INSERT INTO goals (id, aspiration_id, title, target, status, created_on) \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(Uuid::now_v7())
        .bind(health)
        .bind(title)
        .bind(date(target))
        .bind(status)
        .bind(date(created_on))
        .execute(&mut sql)
        .await
        .unwrap();
    }
    sqlx::query(
        "INSERT INTO trackers (id, name, name_key, kind, unit, decimals, position, version) \
         VALUES ($1, 'Sleep', 'sleep', 'number', 'h', 1, 0, 3)",
    )
    .bind(sleep)
    .execute(&mut sql)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO tracker_entries (tracker_id, kind, on_date, hundredths) \
         VALUES ($1, 'number', '2027-01-07', 740)",
    )
    .bind(sleep)
    .execute(&mut sql)
    .await
    .unwrap();
    sql.close().await.unwrap();

    let server = ServerProcess::start(&db.url());
    let (mut alignment, mut cycles, _) = connect(&server).await;

    let kept = goals(&mut alignment).await;
    let rows: Vec<_> = kept
        .iter()
        .map(|g| {
            assert_eq!(g.tracker_id, None, "{}", g.title);
            let status = g.status().as_str_name().trim_start_matches("GOAL_STATUS_");
            let status = status.to_lowercase();
            (g.title.clone(), status, g.target.clone(), &*g.created_on)
        })
        .collect();
    let expected = stored.map(|(title, status, target, created_on)| {
        (title.into(), status.into(), target.into(), created_on)
    });
    assert_eq!(rows, expected);
    let trackers = cycles.list_trackers(ListTrackersRequest {}).await.unwrap();
    let trackers = trackers.into_inner().trackers;
    assert_eq!(
        (trackers.len(), &*trackers[0].name, trackers[0].version),
        (1, "Sleep", 3)
    );
    let days = ListValuesRequest {
        from: "2027-01-01".into(),
        to: "2027-01-31".into(),
    };
    let values = cycles.list_values(days).await.unwrap().into_inner().entries;
    assert_eq!(
        values[0].value.as_ref().unwrap().value,
        Some(Value::Number("7.4".into()))
    );

    let sleep = sleep.to_string();
    let measured = measure(&mut alignment, &kept[0].id, Some(&sleep)).await;
    assert_eq!(measured.unwrap().tracker_id, Some(sleep));
}
