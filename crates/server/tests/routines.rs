//! Routines through the real `server` binary and the gRPC client only,
//! except the last test, which writes SQL to prove the CHECK on `actions`.

mod common;

use std::net::SocketAddr;

use common::{ServerProcess, TestDatabase, create_projects};
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::{
    Action, Activity, AddRoutineTodayRequest, CreateAspirationRequest, CreateGoalRequest,
    CreateRoutineRequest, DropRoutineRequest, EditGoalRequest, EditRoutineRequest,
    GetAspirationDashboardRequest, GetAspirationDashboardResponse, GoalStatus,
    ListAlignmentRequest, ListFocusRequest, ListFocusResponse, PlanRoutinesRequest, Priority,
    RescheduleActionRequest, Routine, RoutineStatus, SetAspirationActivityRequest,
    SetGoalStatusRequest, SetRoutineStatusRequest, TakeBackDropRequest, Timing,
};
use sqlx::{Connection, PgConnection};
use tonic::Code;
use tonic::transport::Channel;
use uuid::Uuid;

const TODAY: &str = "2027-01-11";
const TOMORROW: &str = "2027-01-12";

struct Clients {
    alignment: AlignmentServiceClient<Channel>,
    focus: FocusServiceClient<Channel>,
}

async fn connect(addr: SocketAddr) -> Clients {
    let url = format!("http://{addr}");
    Clients {
        alignment: AlignmentServiceClient::connect(url.clone())
            .await
            .expect("connect to server"),
        focus: FocusServiceClient::connect(url)
            .await
            .expect("connect to server"),
    }
}

/// Stores the aspiration "Health that lasts" with the Goal "Run a 10K".
/// Returns the aspiration id and the goal id.
async fn seed_goal(c: &mut Clients) -> (String, String) {
    let aspiration_id = Uuid::now_v7().to_string();
    c.alignment
        .create_aspiration(CreateAspirationRequest {
            id: aspiration_id.clone(),
            title: "Health that lasts".into(),
            why: String::new(),
        })
        .await
        .expect("CreateAspiration succeeds");
    let goal_id = Uuid::now_v7().to_string();
    c.alignment
        .create_goal(CreateGoalRequest {
            id: goal_id.clone(),
            aspiration_id: aspiration_id.clone(),
            title: "Run a 10K".into(),
            target: "2027-06-30".into(),
            created_on: "2027-01-04".into(),
            starts_on: None,
        })
        .await
        .expect("CreateGoal succeeds");
    (aspiration_id, goal_id)
}

fn create_request(goal_id: &str, title: &str) -> CreateRoutineRequest {
    CreateRoutineRequest {
        id: Uuid::now_v7().to_string(),
        goal_id: Some(goal_id.into()),
        title: title.into(),
        weekdays: vec![],
        month_day: None,
        created_on: "2027-01-04".into(),
        starts_on: None,
    }
}

async fn create_routine(c: &mut Clients, goal_id: &str, title: &str) -> Routine {
    c.alignment
        .create_routine(create_request(goal_id, title))
        .await
        .expect("CreateRoutine succeeds")
        .into_inner()
        .routine
        .expect("CreateRoutine returns the Routine")
}

async fn set_status(c: &mut Clients, routine_id: &str, status: RoutineStatus) -> Routine {
    c.alignment
        .set_routine_status(SetRoutineStatusRequest {
            routine_id: routine_id.into(),
            status: status.into(),
        })
        .await
        .expect("SetRoutineStatus succeeds")
        .into_inner()
        .routine
        .expect("SetRoutineStatus returns the Routine")
}

fn add_request(routine_id: &str, today: &str, priority: Priority) -> AddRoutineTodayRequest {
    AddRoutineTodayRequest {
        routine_id: routine_id.into(),
        action_id: Uuid::now_v7().to_string(),
        today: today.into(),
        priority: priority.into(),
    }
}

async fn add_today(c: &mut Clients, req: AddRoutineTodayRequest) -> Action {
    c.focus
        .add_routine_today(req)
        .await
        .expect("AddRoutineToday succeeds")
        .into_inner()
        .action
        .expect("AddRoutineToday returns the Action")
}

async fn list(c: &mut Clients, today: &str) -> ListFocusResponse {
    c.focus
        .list_focus(ListFocusRequest {
            today: today.into(),
        })
        .await
        .expect("ListFocus succeeds")
        .into_inner()
}

async fn dashboard(c: &mut Clients, aspiration_id: &str) -> GetAspirationDashboardResponse {
    c.alignment
        .get_aspiration_dashboard(GetAspirationDashboardRequest {
            aspiration_id: aspiration_id.into(),
        })
        .await
        .expect("GetAspirationDashboard succeeds")
        .into_inner()
}

/// Each open Action as (title, timing, routine title).
fn open_rows(view: &ListFocusResponse) -> Vec<(String, Timing, Option<String>)> {
    view.open
        .iter()
        .map(|row| {
            let action = row.action.as_ref().expect("each open row has an Action");
            let routine = action.routine_id.as_ref().map(|id| {
                view.routine_titles
                    .get(id)
                    .expect("a Routine's Action has its routine title")
                    .clone()
            });
            (action.title.clone(), row.timing(), routine)
        })
        .collect()
}

#[tokio::test]
async fn add_today_twice_on_one_day_returns_the_same_action_and_stores_one_row() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let (_, goal) = seed_goal(&mut c).await;
    let run = create_routine(&mut c, &goal, "Morning run").await;

    let first = add_today(&mut c, add_request(&run.id, TODAY, Priority::P2)).await;
    // A new action_id and another priority, as a second click would send.
    let second = add_today(&mut c, add_request(&run.id, TODAY, Priority::Urgent)).await;

    assert_eq!(second, first);
    assert_eq!(
        first,
        Action {
            id: first.id.clone(),
            title: "Morning run".into(),
            do_date: TODAY.into(),
            priority: Priority::P2.into(),
            completed_on: None,
            dropped_on: None,
            passed_days: vec![],
            project_id: None,
            routine_id: Some(run.id.clone()),
            topic_ids: vec![],
            time: None,
            neurobit_id: None,
            ..Action::default()
        }
    );
    let view = list(&mut c, TODAY).await;
    assert_eq!(view.open.len(), 1, "{view:?}");
}

#[tokio::test]
async fn a_retry_with_the_same_action_id_returns_the_stored_action() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let (_, goal) = seed_goal(&mut c).await;
    let run = create_routine(&mut c, &goal, "Morning run").await;
    let req = add_request(&run.id, TODAY, Priority::P2);

    let first = add_today(&mut c, req.clone()).await;
    let retried = add_today(&mut c, req).await;

    assert_eq!(retried, first);
    assert_eq!(list(&mut c, TODAY).await.open.len(), 1);
}

#[tokio::test]
async fn add_today_on_the_next_day_creates_a_new_action() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let (_, goal) = seed_goal(&mut c).await;
    let run = create_routine(&mut c, &goal, "Morning run").await;

    let today = add_today(&mut c, add_request(&run.id, TODAY, Priority::P2)).await;
    let tomorrow = add_today(&mut c, add_request(&run.id, TOMORROW, Priority::P2)).await;

    assert_ne!(tomorrow.id, today.id);
    assert_eq!(tomorrow.do_date, TOMORROW);
    let run_title = || Some("Morning run".to_owned());
    assert_eq!(
        open_rows(&list(&mut c, TOMORROW).await),
        [
            ("Morning run".into(), Timing::Backlog, run_title()),
            ("Morning run".into(), Timing::Today, run_title()),
        ]
    );
}

#[tokio::test]
async fn a_paused_routine_is_failed_precondition_until_resumed() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let (_, goal) = seed_goal(&mut c).await;
    let run = create_routine(&mut c, &goal, "Morning run").await;

    let paused = set_status(&mut c, &run.id, RoutineStatus::Paused).await;
    let paused_again = set_status(&mut c, &run.id, RoutineStatus::Paused).await;
    let refused = c
        .focus
        .add_routine_today(add_request(&run.id, TODAY, Priority::P2))
        .await
        .unwrap_err();

    assert_eq!(paused.status(), RoutineStatus::Paused);
    assert_eq!(paused_again, paused);
    assert_eq!(refused.code(), Code::FailedPrecondition, "{refused:?}");
    assert!(list(&mut c, TODAY).await.open.is_empty());

    let resumed = set_status(&mut c, &run.id, RoutineStatus::Active).await;
    assert_eq!(resumed.status(), RoutineStatus::Active);
    add_today(&mut c, add_request(&run.id, TODAY, Priority::P2)).await;
    assert_eq!(list(&mut c, TODAY).await.open.len(), 1);
}

#[tokio::test]
async fn a_routines_action_lists_with_the_routine_title() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let (_, goal) = seed_goal(&mut c).await;
    let run = create_routine(&mut c, &goal, "Morning run").await;
    add_today(&mut c, add_request(&run.id, TODAY, Priority::P2)).await;

    let view = list(&mut c, TODAY).await;

    assert_eq!(
        open_rows(&view),
        [(
            "Morning run".into(),
            Timing::Today,
            Some("Morning run".into())
        )]
    );
    assert_eq!(view.routine_titles.len(), 1, "{view:?}");
    assert!(view.project_titles.is_empty(), "{view:?}");
}

#[tokio::test]
async fn the_dashboard_lists_routines_under_their_goal_in_creation_order() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let (aspiration, goal) = seed_goal(&mut c).await;
    let stretch = create_routine(&mut c, &goal, "Stretch").await;
    let run = create_routine(&mut c, &goal, "Morning run").await;
    let run = set_status(&mut c, &run.id, RoutineStatus::Paused).await;

    let view = dashboard(&mut c, &aspiration).await;

    assert_eq!(view.goals.len(), 1);
    assert_eq!(view.goals[0].routines, [stretch, run]);
}

#[tokio::test]
async fn routines_and_their_actions_survive_a_server_restart() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let (aspiration, goal) = seed_goal(&mut c).await;
    let run = create_routine(&mut c, &goal, "Morning run").await;
    let stretch = create_routine(&mut c, &goal, "Stretch").await;
    set_status(&mut c, &stretch.id, RoutineStatus::Paused).await;
    let added = add_today(&mut c, add_request(&run.id, TODAY, Priority::P2)).await;
    let before = (
        dashboard(&mut c, &aspiration).await,
        list(&mut c, TODAY).await,
    );
    drop(server);

    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let after = (
        dashboard(&mut c, &aspiration).await,
        list(&mut c, TODAY).await,
    );

    assert_eq!(before.0.goals[0].routines.len(), 2);
    assert_eq!(before.1.routine_titles.len(), 1);
    assert_eq!(after, before);
    let again = add_today(&mut c, add_request(&run.id, TODAY, Priority::P2)).await;
    assert_eq!(again, added);
}

#[tokio::test]
async fn create_routine_is_idempotent_and_refuses_a_changed_retry() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let (aspiration, goal) = seed_goal(&mut c).await;
    let req = create_request(&goal, "Morning run");

    let first = c.alignment.create_routine(req.clone()).await.unwrap();
    set_status(&mut c, &req.id, RoutineStatus::Paused).await;
    // A retry after midnight has another day.
    let tomorrow = CreateRoutineRequest {
        created_on: "2027-01-05".into(),
        ..req.clone()
    };
    let retried = c.alignment.create_routine(tomorrow).await.unwrap();
    let changed = c
        .alignment
        .create_routine(CreateRoutineRequest {
            title: "Evening run".into(),
            ..req.clone()
        })
        .await
        .unwrap_err();

    let first = first.into_inner().routine.unwrap();
    assert_eq!(first.status(), RoutineStatus::Active);
    let retried = retried.into_inner().routine.unwrap();
    assert_eq!(retried.status(), RoutineStatus::Paused);
    assert_eq!(retried.created_on, "2027-01-04");
    assert_eq!(changed.code(), Code::AlreadyExists, "{changed:?}");
    let view = dashboard(&mut c, &aspiration).await;
    assert_eq!(view.goals[0].routines, [retried]);
}

#[tokio::test]
async fn unknown_ids_are_not_found_naming_the_field() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let unknown = Uuid::now_v7().to_string();

    let create = c
        .alignment
        .create_routine(create_request(&unknown, "Morning run"))
        .await
        .unwrap_err();
    let status = c
        .alignment
        .set_routine_status(SetRoutineStatusRequest {
            routine_id: unknown.clone(),
            status: RoutineStatus::Paused.into(),
        })
        .await
        .unwrap_err();
    let add = c
        .focus
        .add_routine_today(add_request(&unknown, TODAY, Priority::P2))
        .await
        .unwrap_err();

    for (got, field) in [
        (create, "goal_id: "),
        (status, "routine_id: "),
        (add, "routine_id: "),
    ] {
        assert_eq!(got.code(), Code::NotFound, "{got:?}");
        assert!(got.message().starts_with(field), "{got:?}");
    }
}

#[tokio::test]
async fn moving_a_routines_action_onto_a_day_it_has_one_is_failed_precondition() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let (_, goal) = seed_goal(&mut c).await;
    let run = create_routine(&mut c, &goal, "Morning run").await;
    let today = add_today(&mut c, add_request(&run.id, TODAY, Priority::P2)).await;
    add_today(&mut c, add_request(&run.id, TOMORROW, Priority::P2)).await;

    let refused = c
        .focus
        .reschedule_action(RescheduleActionRequest {
            id: today.id.clone(),
            to: TOMORROW.into(),
            today: TODAY.into(),
        })
        .await
        .unwrap_err();

    assert_eq!(refused.code(), Code::FailedPrecondition, "{refused:?}");
    let view = list(&mut c, TODAY).await;
    assert_eq!(view.open[0].action.as_ref(), Some(&today));
}

/// No RPC can store an Action with both links: `ActionLink` holds one, and
/// CreateAction, LinkAction and AddRoutineToday each write one. So this
/// test writes SQL to prove the CHECK refuses a row with both.
#[tokio::test]
async fn the_database_refuses_an_action_with_a_project_and_a_routine() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let (_, goal) = seed_goal(&mut c).await;
    let run = create_routine(&mut c, &goal, "Morning run").await;
    let action = add_today(&mut c, add_request(&run.id, TODAY, Priority::P2)).await;
    let [shoes] = create_projects(server.addr, &["Buy running shoes"])
        .await
        .try_into()
        .unwrap();

    let mut sql = PgConnection::connect(&db.url()).await.unwrap();
    let refused = sqlx::query("UPDATE actions SET project_id = $1 WHERE id = $2")
        .bind(Uuid::parse_str(&shoes).unwrap())
        .bind(Uuid::parse_str(&action.id).unwrap())
        .execute(&mut sql)
        .await
        .unwrap_err();
    sql.close().await.unwrap();

    let refused = refused.into_database_error().expect("a database error");
    assert!(refused.is_check_violation(), "{refused:?}");
    assert_eq!(refused.constraint(), Some("actions_one_link"));
    assert_eq!(list(&mut c, TODAY).await.open[0].action, Some(action));
}

async fn activate_goal(c: &mut Clients, goal_id: &str) {
    set_goal(c, goal_id, GoalStatus::Active).await;
}

async fn set_goal(c: &mut Clients, goal_id: &str, status: GoalStatus) {
    c.alignment
        .set_goal_status(SetGoalStatusRequest {
            goal_id: goal_id.into(),
            status: status.into(),
        })
        .await
        .expect("SetGoalStatus succeeds");
}

async fn plan(c: &mut Clients, today: &str) -> Vec<Action> {
    let request = PlanRoutinesRequest {
        today: today.into(),
    };
    c.focus
        .plan_routines(request)
        .await
        .expect("PlanRoutines succeeds")
        .into_inner()
        .actions
}

/// 28 January 2027 is a Thursday, day 4.
#[tokio::test]
async fn a_routine_puts_itself_on_the_list_once_on_each_of_its_days() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let (_, goal_id) = seed_goal(&mut c).await;
    let mut request = create_request(&goal_id, "Spanish");
    request.weekdays = vec![5, 4];
    let routine = c
        .alignment
        .create_routine(request)
        .await
        .expect("CreateRoutine succeeds")
        .into_inner()
        .routine
        .unwrap();
    assert_eq!(routine.weekdays, [4, 5]);
    create_routine(&mut c, &goal_id, "By hand").await;

    // The Goal is not started yet.
    assert!(plan(&mut c, "2027-01-28").await.is_empty());
    activate_goal(&mut c, &goal_id).await;
    let planned = plan(&mut c, "2027-01-28").await;
    assert_eq!(planned.len(), 1);
    assert_eq!(planned[0].title, "Spanish");
    assert_eq!(planned[0].do_date, "2027-01-28");
    assert_eq!(planned[0].routine_id, Some(routine.id.clone()));

    // Moving it does not bring it back, and Friday has it already.
    c.focus
        .reschedule_action(RescheduleActionRequest {
            id: planned[0].id.clone(),
            to: "2027-01-29".into(),
            today: TODAY.into(),
        })
        .await
        .expect("RescheduleAction succeeds");
    assert!(plan(&mut c, "2027-01-28").await.is_empty());
    assert!(plan(&mut c, "2027-01-29").await.is_empty());

    // An edit counts from the next day that is not planned yet.
    let edited = c
        .alignment
        .edit_routine(EditRoutineRequest {
            routine_id: routine.id.clone(),
            title: "Spanish lesson".into(),
            weekdays: vec![6],
            month_day: None,
            starts_on: None,
        })
        .await
        .expect("EditRoutine succeeds")
        .into_inner()
        .routine
        .unwrap();
    assert_eq!(
        (edited.title.as_str(), &edited.weekdays[..]),
        ("Spanish lesson", &[6][..])
    );
    let saturday = plan(&mut c, "2027-01-30").await;
    assert_eq!(saturday.len(), 1);
    assert_eq!(saturday[0].title, "Spanish lesson");

    set_status(&mut c, &routine.id, RoutineStatus::Paused).await;
    assert!(plan(&mut c, "2027-02-06").await.is_empty());
}

/// 12 January 2027 is a Tuesday, day 2.
#[tokio::test]
async fn a_routine_without_a_goal_comes_on_its_days_and_goes_with_its_actions() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let (aspiration, goal) = seed_goal(&mut c).await;
    let mut request = create_request(&goal, "Take the bins out");
    (request.goal_id, request.weekdays) = (None, vec![2]);
    let created = c.alignment.create_routine(request.clone()).await;
    let bins = created.unwrap().into_inner().routine.unwrap();
    assert_eq!(bins.goal_id, None);
    let retried = c.alignment.create_routine(request.clone()).await;
    assert_eq!(retried.unwrap().into_inner().routine, Some(bins.clone()));
    request.goal_id = Some(goal);
    let other = c.alignment.create_routine(request).await.unwrap_err();
    assert_eq!(other.code(), Code::AlreadyExists);

    let planned = plan(&mut c, TOMORROW).await;
    let dates = planned.iter().map(|a| (&*a.title, &*a.do_date));
    assert_eq!(dates.collect::<Vec<_>>(), [("Take the bins out", TOMORROW)]);
    assert_eq!(planned[0].routine_id.as_ref(), Some(&bins.id));
    assert!(plan(&mut c, TOMORROW).await.is_empty(), "once");
    set_status(&mut c, &bins.id, RoutineStatus::Paused).await;
    assert!(plan(&mut c, "2027-01-19").await.is_empty());

    let request = DropRoutineRequest {
        routine_id: bins.id.clone(),
        today: "2027-01-19".into(),
    };
    let reply = c.alignment.drop_routine(request).await.unwrap();
    let dropped = reply.into_inner().dropped.unwrap();
    assert_eq!(dropped.actions[0].action_id, planned[0].id);
    let request = TakeBackDropRequest {
        dropped: Some(dropped),
    };
    c.alignment.take_back_drop(request).await.unwrap();
    let request = ListAlignmentRequest {};
    let all = c.alignment.list_alignment(request).await.unwrap();
    let back = &all.into_inner().routines[0];
    assert_eq!(
        (back.status(), &back.goal_id),
        (RoutineStatus::Paused, &None)
    );
    let view = dashboard(&mut c, &aspiration).await;
    assert!(view.goals[0].routines.is_empty(), "{view:?}");
}

#[tokio::test]
async fn a_day_that_is_not_in_the_week_is_refused() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let (_, goal_id) = seed_goal(&mut c).await;
    let mut request = create_request(&goal_id, "Spanish");
    request.weekdays = vec![8];
    let status = c.alignment.create_routine(request).await.unwrap_err();
    assert_eq!(status.code(), Code::InvalidArgument);
}

#[tokio::test]
async fn a_monthly_routine_comes_on_its_day_or_the_last_of_a_shorter_month() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let (_, goal_id) = seed_goal(&mut c).await;
    activate_goal(&mut c, &goal_id).await;
    let mut request = create_request(&goal_id, "Pay rent");
    request.month_day = Some(31);
    let created = c.alignment.create_routine(request.clone()).await;
    let routine = created.expect("CreateRoutine succeeds").into_inner();
    let routine = routine.routine.unwrap();
    assert_eq!(
        (&routine.weekdays[..], routine.month_day),
        (&[][..], Some(31))
    );
    // The same create again finds the day as it was stored.
    let again = c.alignment.create_routine(request).await;
    assert_eq!(again.unwrap().into_inner().routine, Some(routine.clone()));

    assert!(plan(&mut c, "2027-02-27").await.is_empty());
    assert_eq!(plan(&mut c, "2027-02-28").await.len(), 1);
    assert!(plan(&mut c, "2027-02-28").await.is_empty());
    assert!(plan(&mut c, "2027-03-30").await.is_empty());
    assert_eq!(plan(&mut c, "2027-03-31").await.len(), 1);
    // LifeOS was not opened on 30 April.
    let late = plan(&mut c, "2027-05-02").await;
    assert_eq!(late.len(), 1);
    assert_eq!(late[0].do_date, "2027-04-30");
    assert!(plan(&mut c, "2027-05-02").await.is_empty());

    // While its Goal is over, its days are passed over.
    set_goal(&mut c, &goal_id, GoalStatus::Completed).await;
    assert!(plan(&mut c, "2027-06-02").await.is_empty());
    activate_goal(&mut c, &goal_id).await;
    assert!(plan(&mut c, "2027-06-02").await.is_empty());

    // An edit without it leaves no day, as an edit without days of the week does.
    let edit = EditRoutineRequest {
        routine_id: routine.id,
        title: "Pay rent".into(),
        weekdays: vec![],
        month_day: None,
        starts_on: None,
    };
    let edited = c.alignment.edit_routine(edit).await.unwrap().into_inner();
    assert_eq!(edited.routine.unwrap().month_day, None);
    assert!(plan(&mut c, "2027-06-30").await.is_empty());
}

#[tokio::test]
async fn a_day_that_no_month_has_and_both_kinds_of_days_are_refused() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let (_, goal_id) = seed_goal(&mut c).await;
    for (weekdays, month_day) in [(vec![], 0), (vec![], 32), (vec![1], 1)] {
        let mut request = create_request(&goal_id, "Pay rent");
        (request.weekdays, request.month_day) = (weekdays, Some(month_day));
        let status = c.alignment.create_routine(request).await.unwrap_err();
        assert_eq!(status.code(), Code::InvalidArgument);
        assert!(status.message().starts_with("month_day"), "{status:?}");
    }
}

/// 1 March 2027 is a Monday.
#[tokio::test]
async fn a_goal_begins_on_its_start_and_its_routine_brings_nothing_before() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let (aspiration_id, _) = seed_goal(&mut c).await;
    let spanish = CreateGoalRequest {
        id: Uuid::now_v7().to_string(),
        aspiration_id: aspiration_id.clone(),
        title: "Learn Spanish".into(),
        target: "2027-06-30".into(),
        created_on: "2027-01-04".into(),
        starts_on: Some("2027-03-01".into()),
    };
    let created = c.alignment.create_goal(spanish.clone()).await.unwrap();
    let goal = created.into_inner().goal.unwrap();
    assert_eq!(goal.starts_on.as_deref(), Some("2027-03-01"));
    let mut paid = create_request(&goal.id, "Pay the teacher");
    paid.month_day = Some(2);
    let mut lesson = create_request(&goal.id, "Lesson");
    (lesson.weekdays, lesson.starts_on) = ((1..=7).collect(), Some("2027-03-06".into()));
    for request in [paid, lesson] {
        c.alignment.create_routine(request).await.unwrap();
    }

    assert!(plan(&mut c, "2027-02-28").await.is_empty());
    let view = dashboard(&mut c, &aspiration_id).await;
    let status = |view: &GetAspirationDashboardResponse| {
        let goals = view.goals.iter().filter_map(|health| health.goal.as_ref());
        goals
            .map(|goal| (goal.title.clone(), goal.status()))
            .collect::<Vec<_>>()
    };
    let at = |status| ("Learn Spanish".to_owned(), status);
    assert!(status(&view).contains(&at(GoalStatus::NotStarted)));

    // LifeOS was closed until the 5th. The 2nd is caught up with, and 2 February is not.
    let planned = plan(&mut c, "2027-03-05").await;
    let dates = planned.iter().map(|a| (&*a.title, &*a.do_date));
    assert_eq!(
        dates.collect::<Vec<_>>(),
        [("Pay the teacher", "2027-03-02")]
    );
    let view = dashboard(&mut c, &aspiration_id).await;
    assert!(status(&view).contains(&at(GoalStatus::Active)));
    assert_eq!(plan(&mut c, "2027-03-06").await.len(), 1);

    // A retry of the create finds the Goal as it is now.
    let again = c.alignment.create_goal(spanish).await.unwrap();
    assert_eq!(
        again.into_inner().goal.unwrap().status(),
        GoalStatus::Active
    );
}

#[tokio::test]
async fn a_goal_activated_by_hand_has_no_start_left() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let (aspiration_id, goal_id) = seed_goal(&mut c).await;
    let edit = |target: &str, start: Option<&str>| EditGoalRequest {
        goal_id: goal_id.clone(),
        aspiration_id: aspiration_id.clone(),
        title: "Run a 10K".into(),
        target: target.into(),
        starts_on: start.map(Into::into),
    };
    let late = edit("2027-02-28", Some("2027-03-01"));
    let refused = c.alignment.edit_goal(late).await.unwrap_err();
    assert_eq!(refused.code(), Code::InvalidArgument);
    assert!(refused.message().starts_with("starts_on"), "{refused:?}");

    let planned = edit("2027-06-30", Some("2027-03-01"));
    c.alignment.edit_goal(planned.clone()).await.unwrap();
    activate_goal(&mut c, &goal_id).await;

    let view = dashboard(&mut c, &aspiration_id).await;
    let goal = view.goals[0].goal.as_ref().unwrap();
    assert_eq!(
        (goal.status(), &goal.starts_on),
        (GoalStatus::Active, &None)
    );
    let refused = c.alignment.edit_goal(planned).await.unwrap_err();
    assert_eq!(refused.code(), Code::FailedPrecondition);
}

#[tokio::test]
async fn an_inactive_life_aspiration_keeps_its_goals_and_stops_their_routines() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let (health, goal) = seed_goal(&mut c).await;
    activate_goal(&mut c, &goal).await;
    let mut run = create_request(&goal, "Morning run");
    run.weekdays = (1..=7).collect();
    c.alignment.create_routine(run).await.unwrap();
    assert_eq!(plan(&mut c, TODAY).await.len(), 1);
    let was = dashboard(&mut c, &health).await;
    let mut alignment = c.alignment.clone();
    let mut set = async |id: &str, activity: Activity| {
        let request = SetAspirationActivityRequest {
            aspiration_id: id.into(),
            activity: activity.into(),
        };
        let reply = alignment.set_aspiration_activity(request).await;
        reply.map(|reply| {
            let reply = reply.into_inner();
            (reply.aspiration.unwrap().activity(), reply.changed)
        })
    };

    let inactive = Activity::Inactive;
    assert_eq!(set(&health, inactive).await.unwrap(), (inactive, true));
    assert_eq!(set(&health, inactive).await.unwrap(), (inactive, false));

    assert!(plan(&mut c, TOMORROW).await.is_empty());
    assert_eq!(list(&mut c, TOMORROW).await.open.len(), 1, "today's stays");
    let mut now = dashboard(&mut c, &health).await;
    assert_eq!(now.aspiration.as_ref().unwrap().activity(), inactive);
    now.aspiration = was.aspiration.clone();
    assert_eq!(now, was, "nothing under it changed");

    assert_eq!(
        set(&health, Activity::Active).await.unwrap(),
        (Activity::Active, true)
    );
    assert_eq!(plan(&mut c, TOMORROW).await.len(), 1);

    let unknown = set(&Uuid::now_v7().to_string(), inactive).await;
    assert_eq!(unknown.unwrap_err().code(), Code::NotFound);
    let unspecified = set(&health, Activity::Unspecified).await;
    assert_eq!(unspecified.unwrap_err().code(), Code::InvalidArgument);
}
