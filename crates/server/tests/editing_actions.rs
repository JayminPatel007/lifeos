//! Renaming, prioritizing, and dropping an Action through the real `server`
//! binary and the gRPC client. The migration test alone writes SQL, because
//! it needs rows from before the migration.

mod common;

use std::net::SocketAddr;

use common::{ServerProcess, TestDatabase, create_projects};
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::cycle_service_client::CycleServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::knowledge_service_client::KnowledgeServiceClient;
use proto::lifeos::v1::{
    Action, AddRoutineTodayRequest, CompleteActionRequest, CreateActionRequest,
    CreateRoutineRequest, DropActionRequest, GetAspirationDashboardRequest, GetDailyEntryRequest,
    GetWeeklyReviewRequest, ListActionsRequest, ListAlignmentRequest, ListFocusRequest,
    ListNotablesRequest, MarkNotableRequest, NotableItem, NotableKind, Priority, ProjectStatus,
    RenameActionRequest, ReopenActionRequest, RescheduleActionRequest, SaveDailyEntryRequest,
    SetActionPriorityRequest, SetProjectStatusRequest,
};
use sqlx::migrate::Migrate;
use sqlx::{Connection, PgConnection};
use tonic::transport::Channel;
use tonic::{Code, Status};
use uuid::Uuid;

/// A Friday and the Monday after it.
const FRIDAY: &str = "2027-01-08";
const TODAY: &str = "2027-01-11";
const TOMORROW: &str = "2027-01-12";

type Focus = FocusServiceClient<Channel>;
type Cycles = CycleServiceClient<Channel>;

fn id() -> String {
    Uuid::now_v7().to_string()
}

async fn connect(addr: SocketAddr) -> (Focus, Cycles) {
    let url = format!("http://{addr}");
    (
        FocusServiceClient::connect(url.clone()).await.unwrap(),
        CycleServiceClient::connect(url).await.unwrap(),
    )
}

async fn create(focus: &mut Focus, title: &str, do_date: &str, project: Option<&str>) -> Action {
    focus
        .create_action(CreateActionRequest {
            id: id(),
            title: title.into(),
            do_date: do_date.into(),
            priority: Priority::P2.into(),
            project_id: project.map(Into::into),
            ..CreateActionRequest::default()
        })
        .await
        .expect("CreateAction succeeds")
        .into_inner()
        .action
        .unwrap()
}

async fn try_drop(focus: &mut Focus, action: &Action, on: &str) -> Result<Action, Status> {
    let request = DropActionRequest {
        id: action.id.clone(),
        on: on.into(),
    };
    let reply = focus.drop_action(request).await?;
    Ok(reply.into_inner().action.unwrap())
}

async fn try_reopen(focus: &mut Focus, action: &Action) -> Result<Action, Status> {
    let request = ReopenActionRequest {
        id: action.id.clone(),
    };
    let reply = focus.reopen_action(request).await?;
    Ok(reply.into_inner().action.unwrap())
}

/// Titles of the open Actions, Backlog first.
async fn open(focus: &mut Focus, today: &str) -> Vec<String> {
    let today = today.into();
    let view = focus.list_focus(ListFocusRequest { today }).await.unwrap();
    let open = view.into_inner().open;
    open.into_iter().map(|a| a.action.unwrap().title).collect()
}

async fn star(cycles: &mut Cycles, date: &str, actions: &[&Action]) -> Result<(), Status> {
    let expected_version = stars(cycles, date).await.1;
    cycles
        .save_daily_entry(SaveDailyEntryRequest {
            date: date.into(),
            success_ids: actions.iter().map(|a| a.id.clone()).collect(),
            reflection: "Calm".into(),
            expected_version,
        })
        .await
        .map(|_| ())
}

/// The success ids of `date`, and the entry's version.
async fn stars(cycles: &mut Cycles, date: &str) -> (Vec<String>, i64) {
    let date = date.into();
    let entry = cycles.get_daily_entry(GetDailyEntryRequest { date }).await;
    let entry = entry.unwrap().into_inner().daily_entry.unwrap();
    (entry.success_ids, entry.version)
}

#[tokio::test]
async fn a_rename_and_a_new_priority_are_stored_and_change_nothing_else() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut focus, _) = connect(server.addr).await;
    let dentist = create(&mut focus, "Dentist at 16:30", TODAY, None).await;

    let rename = |id: &str, title: &str| RenameActionRequest {
        id: id.into(),
        title: title.into(),
    };
    let renamed = focus.rename_action(rename(&dentist.id, " Dentist ")).await;
    let prioritize = |id: &str, priority: i32| SetActionPriorityRequest {
        id: id.into(),
        priority,
    };
    let p1 = i32::from(Priority::P1);
    let changed = focus.set_action_priority(prioritize(&dentist.id, p1)).await;

    let title = "Dentist".to_owned();
    let expected = Action { title, ..dentist };
    assert_eq!(
        renamed.unwrap().into_inner().action.as_ref(),
        Some(&expected)
    );
    let expected = Action {
        priority: p1,
        ..expected
    };
    assert_eq!(changed.unwrap().into_inner().action, Some(expected.clone()));

    let unknown = id();
    for (request, code, field) in [
        (rename(&expected.id, "  "), Code::InvalidArgument, "title: "),
        (rename("nope", "Dentist"), Code::InvalidArgument, "id: "),
        (rename(&unknown, "Dentist"), Code::NotFound, "id: "),
    ] {
        let status = focus.rename_action(request).await.unwrap_err();
        assert_eq!(status.code(), code, "{status:?}");
        assert!(status.message().starts_with(field), "{status:?}");
    }
    for (request, code, field) in [
        (
            prioritize(&expected.id, 0),
            Code::InvalidArgument,
            "priority: ",
        ),
        (prioritize(&unknown, p1), Code::NotFound, "id: "),
    ] {
        let status = focus.set_action_priority(request).await.unwrap_err();
        assert_eq!(status.code(), code, "{status:?}");
        assert!(status.message().starts_with(field), "{status:?}");
    }
    assert_eq!(open(&mut focus, TODAY).await, ["Dentist"]);
}

#[tokio::test]
async fn a_dropped_action_leaves_the_backlog_and_reopening_brings_it_back() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut focus, _) = connect(server.addr).await;
    let shelves = create(&mut focus, "Clean the shelves", FRIDAY, None).await;
    let done = create(&mut focus, "Call bank", TODAY, None).await;
    let complete = CompleteActionRequest {
        id: done.id.clone(),
        on: TODAY.into(),
    };
    focus.complete_action(complete).await.unwrap();

    let dropped = try_drop(&mut focus, &shelves, TODAY).await.unwrap();
    let again = try_drop(&mut focus, &shelves, TOMORROW).await.unwrap();

    let expected = Action {
        dropped_on: Some(TODAY.into()),
        ..shelves.clone()
    };
    assert_eq!(dropped, expected);
    assert_eq!(again, expected, "a retry keeps the first day");
    assert!(open(&mut focus, TODAY).await.is_empty());
    let refused = try_drop(&mut focus, &done, TODAY).await.unwrap_err();
    assert_eq!(refused.code(), Code::FailedPrecondition, "{refused:?}");
    let moved = RescheduleActionRequest {
        id: shelves.id.clone(),
        to: TOMORROW.into(),
        today: TODAY.into(),
    };
    let refused = focus.reschedule_action(moved).await.unwrap_err();
    assert_eq!(refused.code(), Code::FailedPrecondition, "{refused:?}");

    assert_eq!(try_reopen(&mut focus, &shelves).await.unwrap(), shelves);
    assert_eq!(open(&mut focus, TODAY).await, ["Clean the shelves"]);
}

#[tokio::test]
async fn list_actions_has_what_was_dropped_or_due_in_the_range() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut focus, _) = connect(server.addr).await;
    for (title, due, dropped) in [
        ("due and dropped before", "2027-01-04", "2027-01-05"),
        ("due before, dropped in it", "2027-01-05", TODAY),
        ("due in it, dropped after", TODAY, "2027-01-20"),
        ("due and dropped after", "2027-01-19", "2027-01-20"),
    ] {
        let action = create(&mut focus, title, due, None).await;
        try_drop(&mut focus, &action, dropped).await.unwrap();
    }

    let range = ListActionsRequest {
        from: TODAY.into(),
        to: TOMORROW.into(),
    };
    let listed = focus.list_actions(range).await.unwrap().into_inner();

    let titles: Vec<_> = listed.actions.into_iter().map(|a| a.title).collect();
    assert_eq!(
        titles,
        ["due before, dropped in it", "due in it, dropped after"]
    );
}

#[tokio::test]
async fn dropping_takes_the_star_of_a_day_that_goes_on_and_keeps_that_of_a_day_that_passed() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut focus, mut cycles) = connect(server.addr).await;
    let old = create(&mut focus, "Reply to Anika", FRIDAY, None).await;
    let shelves = create(&mut focus, "Clean the shelves", TODAY, None).await;
    let run = create(&mut focus, "Run 5K", TODAY, None).await;
    star(&mut cycles, FRIDAY, &[&old]).await.unwrap();
    star(&mut cycles, TODAY, &[&shelves, &run]).await.unwrap();

    try_drop(&mut focus, &old, TODAY).await.unwrap();
    try_drop(&mut focus, &shelves, TODAY).await.unwrap();

    assert_eq!(
        stars(&mut cycles, FRIDAY).await,
        (vec![old.id.clone()], 1),
        "Friday is over, so its record stays"
    );
    assert_eq!(stars(&mut cycles, TODAY).await, (vec![run.id.clone()], 2));
    let refused = star(&mut cycles, TODAY, &[&run, &shelves]).await;
    assert_eq!(refused.unwrap_err().code(), Code::FailedPrecondition);
    // Friday's review still counts it as a success Action that was not done.
    let review = cycles
        .get_weekly_review(GetWeeklyReviewRequest {
            week: "2027-01-04".into(),
        })
        .await
        .unwrap()
        .into_inner();
    let friday = &review.rollup.unwrap().days[4];
    let shown: Vec<_> = friday.success.iter().map(|s| (&*s.id, s.done)).collect();
    assert_eq!(shown, [(&*old.id, false)]);
    assert_eq!(friday.completed, 0);
}

#[tokio::test]
async fn a_star_that_races_a_drop_never_stays_on_a_dropped_action() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut focus, mut cycles) = connect(server.addr).await;
    let first = chrono::NaiveDate::from_ymd_opt(2027, 2, 1).unwrap();
    for round in 0..20 {
        let day = (first + chrono::Days::new(round)).to_string();
        let action = create(&mut focus, "Plan the week", &day, None).await;
        let (mut racing, _) = connect(server.addr).await;
        let success = [&action];

        let (starred, dropped) = tokio::join!(star(&mut cycles, &day, &success), async {
            if round % 2 == 1 {
                tokio::time::sleep(std::time::Duration::from_millis(1)).await;
            }
            try_drop(&mut racing, &action, &day).await
        });

        if let Err(status) = starred {
            assert!(
                matches!(status.code(), Code::FailedPrecondition | Code::Aborted),
                "{status:?}"
            );
        }
        dropped.expect("the drop lands");
        let left = stars(&mut cycles, &day).await.0;
        assert!(left.is_empty(), "round {round}: {left:?}");
    }
}

#[tokio::test]
async fn a_dropped_action_is_no_next_action_and_keeps_its_notable() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut focus, _) = connect(server.addr).await;
    let url = format!("http://{}", server.addr);
    let mut alignment = AlignmentServiceClient::connect(url.clone()).await.unwrap();
    let mut knowledge = KnowledgeServiceClient::connect(url).await.unwrap();
    let [shoes] = create_projects(server.addr, &["Buy running shoes"])
        .await
        .try_into()
        .unwrap();
    alignment
        .set_project_status(SetProjectStatusRequest {
            project_id: shoes.clone(),
            status: ProjectStatus::Active.into(),
        })
        .await
        .unwrap();
    let action = create(&mut focus, "Try on a pair", TODAY, Some(&shoes)).await;
    knowledge
        .mark_notable(MarkNotableRequest {
            id: id(),
            item: Some(NotableItem {
                kind: NotableKind::Action.into(),
                id: action.id.clone(),
            }),
            today: TODAY.into(),
            note: "The shop closed.".into(),
        })
        .await
        .unwrap();

    try_drop(&mut focus, &action, TODAY).await.unwrap();

    let everything = alignment.list_alignment(ListAlignmentRequest {}).await;
    let aspiration_id = everything.unwrap().into_inner().aspirations[0].id.clone();
    let dashboard = alignment
        .get_aspiration_dashboard(GetAspirationDashboardRequest { aspiration_id })
        .await
        .unwrap()
        .into_inner();
    let health = &dashboard.goals[0].project_health;
    assert_eq!(health.len(), 1);
    assert_eq!(health[0].open_actions, 0);
    let marked = knowledge
        .list_notables(ListNotablesRequest { year: None })
        .await
        .unwrap()
        .into_inner()
        .notables;
    assert_eq!(marked.len(), 1);
}

#[tokio::test]
async fn a_routine_can_be_added_again_on_the_day_its_action_was_dropped() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut focus, _) = connect(server.addr).await;
    let url = format!("http://{}", server.addr);
    let mut alignment = AlignmentServiceClient::connect(url).await.unwrap();
    create_projects(server.addr, &[]).await;
    let everything = alignment.list_alignment(ListAlignmentRequest {}).await;
    let goal_id = everything.unwrap().into_inner().goals[0].id.clone();
    let routine_id = id();
    alignment
        .create_routine(CreateRoutineRequest {
            id: routine_id.clone(),
            goal_id: Some(goal_id),
            title: "Morning run".into(),
            weekdays: vec![],
            month_day: None,
            created_on: "2027-01-04".into(),
            starts_on: None,
        })
        .await
        .unwrap();
    let mut add = async || {
        let request = AddRoutineTodayRequest {
            routine_id: routine_id.clone(),
            action_id: id(),
            today: TODAY.into(),
            priority: Priority::P2.into(),
        };
        let reply = focus.add_routine_today(request).await.unwrap();
        reply.into_inner().action.unwrap()
    };
    let first = add().await;
    let (mut other, _) = connect(server.addr).await;

    try_drop(&mut other, &first, TODAY).await.unwrap();
    let second = add().await;

    assert_ne!(second.id, first.id);
    assert_eq!(open(&mut other, TODAY).await, ["Morning run"]);
    // The day has room for one, so the first cannot come back beside it.
    let refused = try_reopen(&mut other, &first).await.unwrap_err();
    assert_eq!(refused.code(), Code::FailedPrecondition, "{refused:?}");
    try_drop(&mut other, &second, TODAY).await.unwrap();
    try_reopen(&mut other, &first).await.unwrap();
}

/// Rows from 1.1.0 keep their meaning: what was open is open, what was done
/// is done, and every star stays.
#[tokio::test]
async fn the_dropping_migration_keeps_what_was_stored_before_it() {
    static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!();
    let db = TestDatabase::create().await;
    let mut sql = PgConnection::connect(&db.url()).await.unwrap();
    let table = &MIGRATOR.table_name;
    sql.ensure_migrations_table(table).await.unwrap();
    for migration in MIGRATOR.iter().filter(|m| m.version < 19) {
        sql.apply(table, migration).await.unwrap();
    }
    let rows = [
        ("Open and starred", FRIDAY, None),
        ("Done and starred", FRIDAY, Some(TODAY)),
        ("Open today", TODAY, None),
    ];
    let mut ids = vec![];
    for (title, due, done) in rows {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO actions (id, title, do_date, priority, completed_on) \
             VALUES ($1, $2, $3::date, 'p1', $4::date)",
        )
        .bind(id)
        .bind(title)
        .bind(due.parse::<chrono::NaiveDate>().unwrap())
        .bind(done.map(|d: &str| d.parse::<chrono::NaiveDate>().unwrap()))
        .execute(&mut sql)
        .await
        .unwrap();
        ids.push(id);
    }
    sqlx::query("INSERT INTO daily_entries VALUES ($1::date, 'Calm', 4)")
        .bind(FRIDAY.parse::<chrono::NaiveDate>().unwrap())
        .execute(&mut sql)
        .await
        .unwrap();
    for (position, id) in [(1_i16, ids[1]), (2, ids[0])] {
        sqlx::query("INSERT INTO daily_entry_stars VALUES ($1::date, $2, $3)")
            .bind(FRIDAY.parse::<chrono::NaiveDate>().unwrap())
            .bind(id)
            .bind(position)
            .execute(&mut sql)
            .await
            .unwrap();
    }
    sql.close().await.unwrap();

    let server = ServerProcess::start(&db.url());
    let (mut focus, mut cycles) = connect(server.addr).await;

    let range = ListActionsRequest {
        from: FRIDAY.into(),
        to: TODAY.into(),
    };
    let listed = focus.list_actions(range).await.unwrap().into_inner();
    let states: Vec<_> = listed
        .actions
        .iter()
        .map(|a| (&*a.title, a.completed_on.as_deref(), &a.dropped_on))
        .collect();
    assert_eq!(
        states,
        [
            ("Open and starred", None, &None),
            ("Done and starred", Some(TODAY), &None),
            ("Open today", None, &None),
        ]
    );
    let starred = vec![ids[1].to_string(), ids[0].to_string()];
    assert_eq!(stars(&mut cycles, FRIDAY).await, (starred, 4));
}
