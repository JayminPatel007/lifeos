//! Dropping a Goal, a Project, or a Routine, and taking the drop back, through the real `server` binary
//! and the gRPC client only.

mod common;

use std::time::{Duration, Instant};

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::cycle_service_client::CycleServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::{
    AddRoutineTodayRequest, CompleteActionRequest, CreateActionRequest, CreateAspirationRequest,
    CreateGoalRequest, CreateProjectRequest, CreateRoutineRequest, DropActionRequest,
    DropGoalRequest, DropGoalResponse, DropProjectRequest, DropProjectResponse, DropRoutineRequest,
    DropRoutineResponse, Dropped, DroppedGoal, EditRoutineRequest, GetDailyEntryRequest,
    GoalStatus, ListActionsRequest, ListAlignmentRequest, PlanRoutinesRequest, Priority,
    ProjectStatus, RoutineStatus, SaveDailyEntryRequest, SetGoalStatusRequest,
    SetProjectStatusRequest, SetRoutineStatusRequest, TakeBackDropRequest,
};
use sqlx::migrate::Migrate;
use sqlx::{Connection, PgConnection};
use tonic::transport::Channel;
use tonic::{Code, Status};
use uuid::Uuid;

/// The day of each drop here.
const TODAY: &str = "2027-01-28";

/// A server with one Life Aspiration.
struct Rig {
    alignment: AlignmentServiceClient<Channel>,
    focus: FocusServiceClient<Channel>,
    cycles: CycleServiceClient<Channel>,
    aspiration: String,
    _server: ServerProcess,
    db: TestDatabase,
}

impl Rig {
    async fn start() -> Self {
        let db = TestDatabase::create().await;
        let server = ServerProcess::start(&db.url());
        let url = format!("http://{}", server.addr);
        let mut alignment = AlignmentServiceClient::connect(url.clone()).await.unwrap();
        let focus = FocusServiceClient::connect(url.clone()).await.unwrap();
        let cycles = CycleServiceClient::connect(url).await.unwrap();
        let aspiration = new_id();
        let request = CreateAspirationRequest {
            id: aspiration.clone(),
            title: "Health that lasts".into(),
            why: String::new(),
        };
        alignment.create_aspiration(request).await.unwrap();
        Rig {
            alignment,
            focus,
            cycles,
            aspiration,
            _server: server,
            db,
        }
    }

    async fn goal(&mut self, status: GoalStatus) -> String {
        let id = new_id();
        let request = CreateGoalRequest {
            id: id.clone(),
            aspiration_id: self.aspiration.clone(),
            title: "Swim 1 km without stopping".into(),
            target: "2027-06-30".into(),
            created_on: "2027-01-04".into(),
            starts_on: None,
        };
        self.alignment.create_goal(request).await.unwrap();
        if status != GoalStatus::NotStarted {
            self.set_goal(&id, GoalStatus::Active).await.unwrap();
        }
        if status == GoalStatus::Completed {
            self.set_goal(&id, status).await.unwrap();
        }
        id
    }

    async fn set_goal(&mut self, id: &str, status: GoalStatus) -> Result<(), Status> {
        let request = SetGoalStatusRequest {
            goal_id: id.to_owned(),
            status: status.into(),
        };
        self.alignment.set_goal_status(request).await.map(drop)
    }

    async fn drop_goal(&mut self, id: &str) -> Result<DropGoalResponse, Status> {
        let request = DropGoalRequest {
            goal_id: id.to_owned(),
            today: TODAY.into(),
        };
        let reply = self.alignment.drop_goal(request).await?;
        Ok(reply.into_inner())
    }

    async fn take_back(&mut self, dropped: &Dropped) -> Result<(), Status> {
        let request = TakeBackDropRequest {
            dropped: Some(dropped.clone()),
        };
        self.alignment.take_back_drop(request).await.map(drop)
    }

    async fn project(&mut self, goal: &str, status: ProjectStatus) -> String {
        let id = new_id();
        let request = CreateProjectRequest {
            id: id.clone(),
            goal_id: goal.to_owned(),
            title: "Build a base".into(),
            target: "2027-03-31".into(),
        };
        self.alignment.create_project(request).await.unwrap();
        let steps: &[ProjectStatus] = match status {
            ProjectStatus::Planned => &[],
            ProjectStatus::Completed => &[ProjectStatus::Active, ProjectStatus::Completed],
            _ => &[status],
        };
        for step in steps {
            self.set_project(&id, *step).await.unwrap();
        }
        id
    }

    async fn set_project(&mut self, id: &str, status: ProjectStatus) -> Result<(), Status> {
        let request = SetProjectStatusRequest {
            project_id: id.to_owned(),
            status: status.into(),
        };
        self.alignment.set_project_status(request).await.map(drop)
    }

    async fn drop_project(&mut self, id: &str) -> Result<DropProjectResponse, Status> {
        let request = DropProjectRequest {
            project_id: id.to_owned(),
            today: TODAY.into(),
        };
        let reply = self.alignment.drop_project(request).await?;
        Ok(reply.into_inner())
    }

    async fn action(&mut self, project: &str, do_date: &str) -> String {
        let id = new_id();
        let request = CreateActionRequest {
            id: id.clone(),
            title: "Easy run".into(),
            do_date: do_date.into(),
            priority: Priority::P1.into(),
            project_id: Some(project.to_owned()),
            ..CreateActionRequest::default()
        };
        self.focus.create_action(request).await.unwrap();
        id
    }

    async fn routine(&mut self, goal: &str) -> String {
        let id = new_id();
        let request = CreateRoutineRequest {
            id: id.clone(),
            goal_id: Some(goal.to_owned()),
            title: "Morning run".into(),
            weekdays: vec![],
            month_day: None,
            created_on: "2027-01-04".into(),
            starts_on: None,
        };
        self.alignment.create_routine(request).await.unwrap();
        id
    }

    async fn set_routine(&mut self, id: &str, status: RoutineStatus) -> Result<(), Status> {
        let request = SetRoutineStatusRequest {
            routine_id: id.to_owned(),
            status: status.into(),
        };
        self.alignment.set_routine_status(request).await.map(drop)
    }

    async fn drop_routine(&mut self, id: &str) -> Result<DropRoutineResponse, Status> {
        let request = DropRoutineRequest {
            routine_id: id.to_owned(),
            today: TODAY.into(),
        };
        let reply = self.alignment.drop_routine(request).await?;
        Ok(reply.into_inner())
    }

    /// The Action that the Routine has on `day` then.
    async fn add_routine(&mut self, routine: &str, day: &str) -> String {
        let request = AddRoutineTodayRequest {
            routine_id: routine.to_owned(),
            action_id: new_id(),
            today: day.into(),
            priority: Priority::P1.into(),
        };
        let added = self.focus.add_routine_today(request).await.unwrap();
        added.into_inner().action.unwrap().id
    }

    async fn star(&mut self, day: &str, ids: &[&String]) {
        let entry = self
            .cycles
            .get_daily_entry(GetDailyEntryRequest { date: day.into() });
        let entry = entry.await.unwrap().into_inner().daily_entry.unwrap();
        let request = SaveDailyEntryRequest {
            date: day.into(),
            success_ids: ids.iter().map(|id| id.to_string()).collect(),
            reflection: entry.reflection,
            expected_version: entry.version,
        };
        self.cycles.save_daily_entry(request).await.unwrap();
    }

    async fn stars(&mut self, day: &str) -> Vec<String> {
        let entry = self
            .cycles
            .get_daily_entry(GetDailyEntryRequest { date: day.into() });
        entry
            .await
            .unwrap()
            .into_inner()
            .daily_entry
            .unwrap()
            .success_ids
    }

    /// Everything that a drop can touch, to compare before and after.
    async fn everything(&mut self) -> String {
        let all = self.alignment.list_alignment(ListAlignmentRequest {});
        let all = all.await.unwrap().into_inner();
        let days = ListActionsRequest {
            from: "2027-01-01".into(),
            to: "2027-12-31".into(),
        };
        let mut actions = self
            .focus
            .list_actions(days)
            .await
            .unwrap()
            .into_inner()
            .actions;
        actions.sort_by(|a, b| a.id.cmp(&b.id));
        let stars = [self.stars("2027-01-27").await, self.stars(TODAY).await];
        format!("{all:#?}\n{actions:#?}\n{stars:#?}")
    }

    async fn sql(&self, statement: &'static str) {
        let mut sql = PgConnection::connect(&self.db.url()).await.unwrap();
        sqlx::raw_sql(statement).execute(&mut sql).await.unwrap();
    }

    async fn goal_status(&mut self, id: &str) -> GoalStatus {
        let all = self.alignment.list_alignment(ListAlignmentRequest {});
        let goals = all.await.unwrap().into_inner().goals;
        goals.iter().find(|goal| goal.id == id).unwrap().status()
    }
}

fn new_id() -> String {
    Uuid::now_v7().to_string()
}

#[tokio::test]
async fn a_goal_comes_back_as_it_was_before_the_drop() {
    let mut rig = Rig::start().await;
    for before in [GoalStatus::NotStarted, GoalStatus::Active] {
        let goal = rig.goal(before).await;

        let reply = rig.drop_goal(&goal).await.unwrap();

        assert_eq!(reply.goal.unwrap().status(), GoalStatus::Dropped);
        let dropped = reply.dropped.unwrap();
        let was = dropped.goal.clone().unwrap();
        assert_eq!((&was.goal_id, was.status()), (&goal, before));
        let again = rig.drop_goal(&goal).await.unwrap().dropped.unwrap();
        assert_eq!(again, Dropped::default(), "a second drop drops nothing");

        // The second is a retry.
        for _ in 0..2 {
            rig.take_back(&dropped).await.unwrap();
            assert_eq!(rig.goal_status(&goal).await, before);
        }
    }
}

#[tokio::test]
async fn what_changed_after_the_drop_stays() {
    let mut rig = Rig::start().await;
    let goal = rig.goal(GoalStatus::NotStarted).await;
    let dropped = rig.drop_goal(&goal).await.unwrap().dropped.unwrap();
    rig.set_goal(&goal, GoalStatus::Active).await.unwrap();

    rig.take_back(&dropped).await.unwrap();

    assert_eq!(rig.goal_status(&goal).await, GoalStatus::Active);
}

#[tokio::test]
async fn a_drop_the_rules_do_not_allow_is_refused() {
    let mut rig = Rig::start().await;
    let done = rig.goal(GoalStatus::Completed).await;

    let refused = rig.drop_goal(&done).await.unwrap_err();
    assert_eq!(refused.code(), Code::FailedPrecondition);
    let refused = rig.drop_goal(&new_id()).await.unwrap_err();
    assert_eq!(refused.code(), Code::NotFound);
    // One way to drop a Goal, so that each drop can be taken back.
    let refused = rig.set_goal(&done, GoalStatus::Dropped).await.unwrap_err();
    assert_eq!(refused.code(), Code::InvalidArgument);

    // No drop can have come from a Completed Goal.
    let goal = rig.goal(GoalStatus::Active).await;
    rig.drop_goal(&goal).await.unwrap();
    let forged = Dropped {
        goal: Some(DroppedGoal {
            goal_id: goal.clone(),
            status: GoalStatus::Completed.into(),
        }),
        ..Dropped::default()
    };
    let refused = rig.take_back(&forged).await.unwrap_err();
    assert_eq!(refused.code(), Code::FailedPrecondition);
    assert_eq!(rig.goal_status(&goal).await, GoalStatus::Dropped);
}

#[tokio::test]
async fn a_goal_takes_along_what_is_not_over_and_only_that_comes_back() {
    let mut rig = Rig::start().await;
    let goal = rig.goal(GoalStatus::Active).await;
    let mut projects = Vec::new();
    let mut went = Vec::new();
    for status in [
        ProjectStatus::Planned,
        ProjectStatus::Active,
        ProjectStatus::OnHold,
        ProjectStatus::Completed,
    ] {
        let project = rig.project(&goal, status).await;
        went.push(rig.action(&project, "2027-02-03").await);
        projects.push((project, status));
    }
    let gone = rig.project(&goal, ProjectStatus::Active).await;
    rig.action(&gone, TODAY).await;
    rig.drop_project(&gone).await.unwrap();
    went.push(rig.action(&gone, TODAY).await);
    let routine = rig.routine(&goal).await;
    let missed = rig.add_routine(&routine, "2027-01-27").await;
    let run = rig.add_routine(&routine, TODAY).await;
    went.extend([missed, run.clone()]);
    let other = rig.goal(GoalStatus::Active).await;
    let other = rig.project(&other, ProjectStatus::Active).await;
    let stays = rig.action(&other, TODAY).await;
    rig.star(TODAY, &[&run, &stays]).await;
    let was = rig.everything().await;

    let reply = rig.drop_goal(&goal).await.unwrap();

    let dropped = reply.dropped.unwrap();
    let mut actions: Vec<_> = (dropped.actions.iter())
        .map(|action| action.action_id.clone())
        .collect();
    actions.sort();
    went.sort();
    assert_eq!(actions, went);
    let mut before: Vec<_> = (dropped.projects.iter())
        .map(|project| (project.project_id.clone(), project.status()))
        .collect();
    before.sort();
    projects.pop();
    projects.sort();
    assert_eq!(before, projects);
    assert_eq!(rig.stars(TODAY).await, [stays]);

    rig.take_back(&dropped).await.unwrap();
    assert_eq!(rig.everything().await, was);
}

#[tokio::test]
async fn an_action_whose_routine_has_another_that_day_stays_dropped() {
    let mut rig = Rig::start().await;
    let goal = rig.goal(GoalStatus::Active).await;
    let routine = rig.routine(&goal).await;
    let first = rig.add_routine(&routine, TODAY).await;
    let dropped = rig.drop_goal(&goal).await.unwrap().dropped.unwrap();
    rig.set_goal(&goal, GoalStatus::Active).await.unwrap();
    let second = rig.add_routine(&routine, TODAY).await;
    assert_ne!(first, second);
    let was = rig.everything().await;

    rig.take_back(&dropped).await.unwrap();

    assert_eq!(rig.everything().await, was);
}

#[tokio::test]
async fn a_project_and_its_open_actions_come_back_as_they_were() {
    let mut rig = Rig::start().await;
    let goal = rig.goal(GoalStatus::Active).await;
    for before in [
        ProjectStatus::Planned,
        ProjectStatus::Active,
        ProjectStatus::OnHold,
    ] {
        let project = rig.project(&goal, before).await;
        let missed = rig.action(&project, "2027-01-27").await;
        let first = rig.action(&project, TODAY).await;
        let last = rig.action(&project, TODAY).await;
        let later = rig.action(&project, "2027-02-03").await;
        let (done, gone) = (
            rig.action(&project, TODAY).await,
            rig.action(&project, TODAY).await,
        );
        let sibling = rig.project(&goal, ProjectStatus::Active).await;
        let other = rig.action(&sibling, TODAY).await;
        rig.star("2027-01-27", &[&missed]).await;
        rig.star(TODAY, &[&first, &other, &last]).await;
        let complete = CompleteActionRequest {
            id: done,
            on: TODAY.into(),
        };
        rig.focus.complete_action(complete).await.unwrap();
        let drop_one = DropActionRequest {
            id: gone,
            on: TODAY.into(),
        };
        rig.focus.drop_action(drop_one).await.unwrap();
        let was = rig.everything().await;

        let reply = rig.drop_project(&project).await.unwrap();

        assert_eq!(reply.project.unwrap().status(), ProjectStatus::Dropped);
        let dropped = reply.dropped.unwrap();
        let mut went: Vec<_> = (dropped.actions.iter())
            .map(|action| (action.action_id.clone(), action.star))
            .collect();
        went.sort();
        let mut expected = vec![
            (missed.clone(), None),
            (first, Some(0)),
            (last, Some(2)),
            (later, None),
        ];
        expected.sort();
        assert_eq!(went, expected);
        assert_eq!(rig.stars(TODAY).await, [other]);
        assert_eq!(
            rig.stars("2027-01-27").await,
            [missed],
            "that day has passed"
        );
        let again = rig.drop_project(&project).await.unwrap().dropped.unwrap();
        assert_eq!(again, Dropped::default(), "a second drop drops nothing");

        rig.take_back(&dropped).await.unwrap();
        let now = rig.everything().await;
        assert_eq!(now, was);
        rig.take_back(&dropped).await.unwrap();
        assert_eq!(rig.everything().await, was, "a retry changes nothing");
        // The next round has the days to itself.
        rig.star("2027-01-27", &[]).await;
        rig.star(TODAY, &[]).await;
    }
}

#[tokio::test]
async fn a_project_status_that_cannot_be_dropped_is_refused() {
    let mut rig = Rig::start().await;
    let goal = rig.goal(GoalStatus::Active).await;
    let done = rig.project(&goal, ProjectStatus::Completed).await;

    let refused = rig.drop_project(&done).await.unwrap_err();
    assert_eq!(refused.code(), Code::FailedPrecondition);
    let refused = rig.drop_project(&new_id()).await.unwrap_err();
    assert_eq!(refused.code(), Code::NotFound);
    let refused = rig.set_project(&done, ProjectStatus::Dropped).await;
    assert_eq!(refused.unwrap_err().code(), Code::InvalidArgument);

    // Started again, it is Active, and no longer comes back with an undo.
    let project = rig.project(&goal, ProjectStatus::OnHold).await;
    let dropped = rig.drop_project(&project).await.unwrap().dropped.unwrap();
    rig.set_project(&project, ProjectStatus::Active)
        .await
        .unwrap();
    let active = rig.everything().await;
    rig.take_back(&dropped).await.unwrap();
    assert_eq!(rig.everything().await, active);
}

#[tokio::test]
async fn a_routine_and_its_open_actions_come_back_as_they_were() {
    let mut rig = Rig::start().await;
    let goal = rig.goal(GoalStatus::Active).await;
    for before in [RoutineStatus::Active, RoutineStatus::Paused] {
        let routine = rig.routine(&goal).await;
        let done = rig.add_routine(&routine, "2027-01-26").await;
        let complete = CompleteActionRequest {
            id: done,
            on: "2027-01-26".into(),
        };
        rig.focus.complete_action(complete).await.unwrap();
        let missed = rig.add_routine(&routine, "2027-01-27").await;
        let run = rig.add_routine(&routine, TODAY).await;
        rig.set_routine(&routine, before).await.unwrap();
        rig.star(TODAY, &[&run]).await;
        let was = rig.everything().await;

        let reply = rig.drop_routine(&routine).await.unwrap();

        assert_eq!(reply.routine.unwrap().status(), RoutineStatus::Dropped);
        let dropped = reply.dropped.unwrap();
        assert_eq!(dropped.routine.as_ref().unwrap().status(), before);
        let went: Vec<_> = (dropped.actions.iter())
            .map(|action| (action.action_id.clone(), action.star))
            .collect();
        assert_eq!(went, [(missed, None), (run, Some(0))]);
        assert_eq!(rig.stars(TODAY).await, [""; 0]);
        let again = rig.drop_routine(&routine).await.unwrap().dropped.unwrap();
        assert_eq!(again, Dropped::default(), "a second drop drops nothing");

        // The second is a retry.
        for _ in 0..2 {
            rig.take_back(&dropped).await.unwrap();
            assert_eq!(rig.everything().await, was);
        }
        rig.star(TODAY, &[]).await;
    }
}

#[tokio::test]
async fn a_routine_dropped_by_itself_stays_so_when_its_goal_comes_back() {
    let mut rig = Rig::start().await;
    let goal = rig.goal(GoalStatus::Active).await;
    let (gone, runs) = (rig.routine(&goal).await, rig.routine(&goal).await);
    rig.add_routine(&gone, TODAY).await;
    let first = rig.drop_routine(&gone).await.unwrap().dropped.unwrap();
    let kept = rig.add_routine(&runs, TODAY).await;
    let was = rig.everything().await;

    let dropped = rig.drop_goal(&goal).await.unwrap().dropped.unwrap();

    assert_eq!(dropped.routine, None);
    assert_eq!(dropped.actions[0].action_id, kept);
    assert_eq!(dropped.actions.len(), 1);
    rig.take_back(&dropped).await.unwrap();
    assert_eq!(rig.everything().await, was);

    rig.take_back(&first).await.unwrap();
    assert_ne!(rig.everything().await, was);
}

#[tokio::test]
async fn a_dropped_routine_brings_nothing_until_it_is_resumed() {
    let mut rig = Rig::start().await;
    let goal = rig.goal(GoalStatus::Active).await;
    let routine = rig.routine(&goal).await;
    let edit = EditRoutineRequest {
        routine_id: routine.clone(),
        title: "Morning run".into(),
        weekdays: (1..=7).collect(),
        month_day: None,
        starts_on: None,
    };
    rig.alignment.edit_routine(edit).await.unwrap();
    let dropped = rig.drop_routine(&routine).await.unwrap().dropped.unwrap();
    let plan = PlanRoutinesRequest {
        today: TODAY.into(),
    };

    let was = rig.everything().await;
    rig.focus.plan_routines(plan.clone()).await.unwrap();
    assert_eq!(rig.everything().await, was);
    let add = AddRoutineTodayRequest {
        routine_id: routine.clone(),
        action_id: new_id(),
        today: TODAY.into(),
        priority: Priority::P1.into(),
    };
    let refused = rig.focus.add_routine_today(add).await.unwrap_err();
    assert_eq!(refused.message(), "a Dropped Routine makes no Actions");

    let refused = rig.set_routine(&routine, RoutineStatus::Paused).await;
    assert_eq!(refused.unwrap_err().code(), Code::FailedPrecondition);
    let refused = rig.set_routine(&routine, RoutineStatus::Dropped).await;
    assert_eq!(refused.unwrap_err().code(), Code::InvalidArgument);
    let refused = rig.drop_routine(&new_id()).await.unwrap_err();
    assert_eq!(refused.code(), Code::NotFound);

    rig.set_routine(&routine, RoutineStatus::Active)
        .await
        .unwrap();
    rig.focus.plan_routines(plan).await.unwrap();
    let active = rig.everything().await;
    assert_ne!(active, was);
    rig.take_back(&dropped).await.unwrap();
    assert_eq!(rig.everything().await, active, "it is no longer dropped");
}

#[tokio::test]
async fn a_drop_that_fails_midway_changes_nothing() {
    let mut rig = Rig::start().await;
    let goal = rig.goal(GoalStatus::Active).await;
    let project = rig.project(&goal, ProjectStatus::Active).await;
    let action = rig.action(&project, TODAY).await;
    rig.star(TODAY, &[&action]).await;
    // The Actions are written after the entry, the Goal, and the Project.
    rig.sql(
        "CREATE FUNCTION fail() RETURNS trigger LANGUAGE plpgsql \
         AS $$ BEGIN RAISE EXCEPTION 'the disk is full'; END $$; \
         CREATE TRIGGER fail BEFORE UPDATE ON actions FOR EACH ROW EXECUTE FUNCTION fail()",
    )
    .await;
    let was = rig.everything().await;
    let failed = rig.drop_goal(&goal).await.unwrap_err();
    assert_eq!(failed.code(), Code::Internal);
    assert_eq!(rig.everything().await, was);

    rig.sql("ALTER TABLE actions DISABLE TRIGGER fail").await;
    let dropped = rig.drop_goal(&goal).await.unwrap().dropped.unwrap();
    rig.sql("ALTER TABLE actions ENABLE TRIGGER fail").await;
    let was = rig.everything().await;
    let failed = rig.take_back(&dropped).await.unwrap_err();
    assert_eq!(failed.code(), Code::Internal);
    assert_eq!(rig.everything().await, was);
}

/// The client gives up after 2 seconds.
#[tokio::test]
async fn a_goal_with_a_thousand_actions_drops_within_the_time_of_a_request() {
    let mut rig = Rig::start().await;
    let goal = rig.goal(GoalStatus::Active).await;
    let project = rig.project(&goal, ProjectStatus::Active).await;
    rig.action(&project, TODAY).await;
    rig.sql(
        "INSERT INTO actions (id, title, do_date, priority, project_id) \
         SELECT gen_random_uuid(), title, do_date + n, priority, project_id \
         FROM actions, generate_series(1, 999) n",
    )
    .await;

    let started = Instant::now();
    let dropped = rig.drop_goal(&goal).await.unwrap().dropped.unwrap();
    rig.take_back(&dropped).await.unwrap();

    assert_eq!(dropped.actions.len(), 1000);
    let took = started.elapsed();
    assert!(took < Duration::from_secs(2), "both took {took:?}");
}

/// The Projects and Routines from before the migrations keep their statuses.
#[tokio::test]
async fn the_migrations_of_dropping_keep_what_was_stored_before_them() {
    static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!();
    let db = TestDatabase::create().await;
    let mut sql = PgConnection::connect(&db.url()).await.unwrap();
    let table = &MIGRATOR.table_name;
    sql.ensure_migrations_table(table).await.unwrap();
    for migration in MIGRATOR.iter().filter(|m| m.version < 24) {
        sql.apply(table, migration).await.unwrap();
    }
    sqlx::raw_sql(
        "INSERT INTO life_aspirations (id, title, why, activity) \
         VALUES (gen_random_uuid(), 'Health', '', 'active'); \
         INSERT INTO goals (id, aspiration_id, title, target, status, created_on) \
         SELECT gen_random_uuid(), id, 'Run', '2027-06-30', 'dropped', '2027-01-04' \
         FROM life_aspirations; \
         INSERT INTO projects (id, goal_id, title, target, status) \
         SELECT gen_random_uuid(), g.id, s, '2027-06-30', s FROM goals g, \
         unnest(ARRAY['planned', 'active', 'on_hold', 'completed']) s; \
         INSERT INTO routines (id, goal_id, title, status) \
         SELECT gen_random_uuid(), g.id, s, s FROM goals g, unnest(ARRAY['active', 'paused']) s",
    )
    .execute(&mut sql)
    .await
    .unwrap();

    let server = ServerProcess::start(&db.url());
    let url = format!("http://{}", server.addr);
    let mut alignment = AlignmentServiceClient::connect(url).await.unwrap();
    let all = alignment.list_alignment(ListAlignmentRequest {}).await;

    let all = all.unwrap().into_inner();
    let mut routines: Vec<_> = (all.routines.iter())
        .map(|routine| (routine.title.as_str(), routine.status()))
        .collect();
    routines.sort();
    let expected = [
        ("active", RoutineStatus::Active),
        ("paused", RoutineStatus::Paused),
    ];
    assert_eq!(routines, expected);
    let projects = all.projects;
    let mut kept: Vec<_> = (projects.iter())
        .map(|project| (project.title.as_str(), project.status()))
        .collect();
    kept.sort();
    let expected = [
        ("active", ProjectStatus::Active),
        ("completed", ProjectStatus::Completed),
        ("on_hold", ProjectStatus::OnHold),
        ("planned", ProjectStatus::Planned),
    ];
    assert_eq!(kept, expected);
}
