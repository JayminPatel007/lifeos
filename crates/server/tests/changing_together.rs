//! Changing several Actions at once, and taking that back, through the real `server` binary and
//! the gRPC client only.

mod common;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::change_actions_request::{Change, Move};
use proto::lifeos::v1::cycle_service_client::CycleServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::{
    Action, ActionBefore, AddRoutineTodayRequest, ChangeActionsRequest, CompleteActionRequest,
    CreateActionRequest, CreateAspirationRequest, CreateGoalRequest, CreateRoutineRequest,
    GetDailyEntryRequest, ListActionsRequest, Priority, SaveDailyEntryRequest,
    TakeBackChangeRequest,
};
use tonic::transport::Channel;
use tonic::{Code, Status};
use uuid::Uuid;

const TUESDAY: &str = "2027-01-26";
const WEDNESDAY: &str = "2027-01-27";
const TODAY: &str = "2027-01-28";
const TOMORROW: &str = "2027-01-29";

struct Rig {
    alignment: AlignmentServiceClient<Channel>,
    focus: FocusServiceClient<Channel>,
    cycles: CycleServiceClient<Channel>,
    _server: ServerProcess,
    _db: TestDatabase,
}

fn new_id() -> String {
    Uuid::now_v7().to_string()
}

fn to(day: &str) -> Change {
    Change::Move(Move {
        to: day.into(),
        today: TODAY.into(),
    })
}

impl Rig {
    async fn start() -> Self {
        let db = TestDatabase::create().await;
        let server = ServerProcess::start(&db.url());
        let url = format!("http://{}", server.addr);
        Rig {
            alignment: AlignmentServiceClient::connect(url.clone()).await.unwrap(),
            focus: FocusServiceClient::connect(url.clone()).await.unwrap(),
            cycles: CycleServiceClient::connect(url).await.unwrap(),
            _server: server,
            _db: db,
        }
    }

    async fn action(&mut self, title: &str, do_date: &str) -> String {
        let request = CreateActionRequest {
            id: new_id(),
            title: title.into(),
            do_date: do_date.into(),
            priority: Priority::P2.into(),
            ..CreateActionRequest::default()
        };
        let stored = self.focus.create_action(request).await.unwrap();
        stored.into_inner().action.unwrap().id
    }

    /// The Actions that a new Routine has on `days`.
    async fn routine_on(&mut self, title: &str, days: &[&str]) -> Vec<String> {
        let (aspiration, goal, routine) = (new_id(), new_id(), new_id());
        let request = CreateAspirationRequest {
            id: aspiration.clone(),
            title: "Health that lasts".into(),
            why: String::new(),
        };
        self.alignment.create_aspiration(request).await.unwrap();
        let request = CreateGoalRequest {
            id: goal.clone(),
            aspiration_id: aspiration,
            title: "Run a 10K".into(),
            target: "2027-06-30".into(),
            created_on: "2027-01-04".into(),
            starts_on: None,
        };
        self.alignment.create_goal(request).await.unwrap();
        let request = CreateRoutineRequest {
            id: routine.clone(),
            goal_id: Some(goal),
            title: title.into(),
            weekdays: vec![],
            month_day: None,
            created_on: "2027-01-04".into(),
            starts_on: None,
        };
        self.alignment.create_routine(request).await.unwrap();
        let mut ids = Vec::new();
        for day in days {
            let request = AddRoutineTodayRequest {
                routine_id: routine.clone(),
                action_id: new_id(),
                today: day.to_string(),
                priority: Priority::P2.into(),
            };
            let added = self.focus.add_routine_today(request).await.unwrap();
            ids.push(added.into_inner().action.unwrap().id);
        }
        ids
    }

    async fn star(&mut self, day: &str, ids: &[&String]) {
        let request = GetDailyEntryRequest { date: day.into() };
        let entry = self.cycles.get_daily_entry(request).await.unwrap();
        let request = SaveDailyEntryRequest {
            date: day.into(),
            success_ids: ids.iter().map(|id| id.to_string()).collect(),
            reflection: "A good day".into(),
            expected_version: entry.into_inner().daily_entry.unwrap().version,
        };
        self.cycles.save_daily_entry(request).await.unwrap();
    }

    async fn stars(&mut self, day: &str) -> Vec<String> {
        let request = GetDailyEntryRequest { date: day.into() };
        let entry = self.cycles.get_daily_entry(request).await.unwrap();
        entry.into_inner().daily_entry.unwrap().success_ids
    }

    async fn change(
        &mut self,
        ids: &[&String],
        change: Change,
    ) -> Result<Vec<ActionBefore>, Status> {
        let request = ChangeActionsRequest {
            ids: ids.iter().map(|id| id.to_string()).collect(),
            change: Some(change),
        };
        Ok(self
            .focus
            .change_actions(request)
            .await?
            .into_inner()
            .before)
    }

    async fn take_back(&mut self, before: &[ActionBefore]) -> Result<(), Status> {
        let request = TakeBackChangeRequest {
            before: before.to_vec(),
            today: TODAY.into(),
            made: None,
        };
        self.focus.take_back_change(request).await.map(drop)
    }

    async fn actions(&mut self) -> Vec<Action> {
        let request = ListActionsRequest {
            from: "2027-01-01".into(),
            to: "2027-12-31".into(),
        };
        let listed = self.focus.list_actions(request).await.unwrap();
        let mut actions = listed.into_inner().actions;
        actions.sort_by(|a, b| a.id.cmp(&b.id));
        actions
    }

    async fn find(&mut self, id: &str) -> Action {
        let mut actions = self.actions().await;
        actions.retain(|action| action.id == id);
        actions.remove(0)
    }

    /// Everything that a change can touch, to compare before and after.
    async fn everything(&mut self) -> String {
        let actions = self.actions().await;
        let mut stars = Vec::new();
        for day in [TUESDAY, WEDNESDAY, TODAY, TOMORROW] {
            stars.push(self.stars(day).await);
        }
        format!("{actions:#?}\n{stars:#?}")
    }
}

#[tokio::test]
async fn several_actions_of_several_days_change_and_all_come_back() {
    let mut rig = Rig::start().await;
    let late = rig.action("Renew the insurance", TUESDAY).await;
    let missed = rig.action("Reply to Anika", WEDNESDAY).await;
    let first = rig.action("Fix the sign-up", TODAY).await;
    let kept = rig.action("Call Mum", TODAY).await;
    let last = rig.action("Easy run", TODAY).await;
    rig.star(WEDNESDAY, &[&missed]).await;
    rig.star(TODAY, &[&first, &kept, &last]).await;
    let was = rig.everything().await;
    let all = [&last, &late, &first, &missed];

    for (change, stars) in [
        (to(TOMORROW), vec![kept.clone()]),
        (Change::DropOn(TODAY.into()), vec![kept.clone()]),
        (
            Change::CompleteOn(TODAY.into()),
            vec![first.clone(), kept.clone(), last.clone()],
        ),
    ] {
        let before = rig.change(&all, change).await.unwrap();
        assert_eq!(before.len(), 4);
        assert_ne!(rig.everything().await, was);
        assert_eq!(rig.stars(TODAY).await, stars);
        // A day that had passed keeps its star.
        assert_eq!(rig.stars(WEDNESDAY).await, std::slice::from_ref(&missed));

        rig.take_back(&before).await.unwrap();
        assert_eq!(rig.everything().await, was);
    }
}

#[tokio::test]
async fn one_that_cannot_change_leaves_all_as_they_were() {
    let mut rig = Rig::start().await;
    let open = rig.action("Fix the sign-up", TODAY).await;
    rig.star(TODAY, &[&open]).await;
    let done = rig.action("Call Mum", TODAY).await;
    let request = CompleteActionRequest {
        id: done.clone(),
        on: TODAY.into(),
    };
    rig.focus.complete_action(request).await.unwrap();
    let runs = rig.routine_on("Easy run", &[WEDNESDAY, TODAY]).await;
    let late = rig.action("Reply to Anika", WEDNESDAY).await;
    let was = rig.everything().await;

    for (id, day, why) in [
        (
            &done,
            TOMORROW,
            "“Call Mum”: a done Action cannot be moved or dropped, and cannot wait. None of them changed",
        ),
        (
            &runs[0],
            TODAY,
            "“Easy run”: the Routine already has an Action that day. None of them changed",
        ),
    ] {
        let refused = rig.change(&[&late, &open, id], to(day)).await.unwrap_err();
        assert_eq!(refused.code(), Code::FailedPrecondition);
        assert_eq!(refused.message(), why);
        assert_eq!(rig.everything().await, was);
    }
    let alone = rig.change(&[&done], to(TOMORROW)).await.unwrap_err();
    assert_eq!(
        alone.message(),
        "“Call Mum”: a done Action cannot be moved or dropped, and cannot wait"
    );
    let unknown = rig.change(&[&open, &new_id()], to(TOMORROW)).await;
    assert_eq!(unknown.unwrap_err().code(), Code::NotFound);
    assert_eq!(rig.everything().await, was);
}

#[tokio::test]
async fn a_change_without_actions_or_without_a_change_is_refused() {
    let mut rig = Rig::start().await;
    let id = rig.action("Call Mum", TODAY).await;
    let none = rig.change(&[], to(TOMORROW)).await.unwrap_err();
    assert_eq!(none.code(), Code::InvalidArgument);
    let request = ChangeActionsRequest {
        ids: vec![id.clone()],
        change: None,
    };
    let none = rig.focus.change_actions(request).await.unwrap_err();
    assert_eq!(none.code(), Code::InvalidArgument);
    let none = rig.take_back(&[]).await.unwrap_err();
    assert_eq!(none.code(), Code::InvalidArgument);
    let twice = rig.change(&[&id, &id], to(TOMORROW)).await.unwrap();
    assert_eq!(twice.len(), 1, "a repeated id counts once");
}

/// The day of a star that comes back has another that leaves in the same write.
#[tokio::test]
async fn a_day_can_get_one_star_back_as_it_loses_another() {
    let mut rig = Rig::start().await;
    let (here, there) = (
        rig.action("Fix the sign-up", TODAY).await,
        rig.action("Call Mum", TOMORROW).await,
    );
    rig.star(TODAY, &[&here]).await;
    let mut before = rig.change(&[&here], to("2027-02-01")).await.unwrap();
    before.extend(rig.change(&[&there], to(TODAY)).await.unwrap());
    rig.star(TODAY, &[&there]).await;

    rig.take_back(&before).await.unwrap();

    assert_eq!(rig.stars(TODAY).await, [here]);
    assert_eq!(rig.find(&there).await.do_date, TOMORROW);
}

#[tokio::test]
async fn two_changes_at_once_both_land() {
    let mut rig = Rig::start().await;
    let mut ids = Vec::new();
    for number in 0..12 {
        ids.push(rig.action(&format!("Action {number}"), TODAY).await);
    }
    rig.star(TODAY, &[&ids[0], &ids[5], &ids[11]]).await;
    let change = |ids: Vec<String>, change| {
        let mut focus = rig.focus.clone();
        async move {
            let change = Some(change);
            let request = ChangeActionsRequest { ids, change };
            focus.change_actions(request).await
        }
    };
    let backwards: Vec<_> = ids.iter().rev().cloned().collect();

    let (moved, done) = tokio::join!(
        change(ids.clone(), Change::CompleteOn(TODAY.into())),
        change(backwards, Change::CompleteOn(WEDNESDAY.into())),
    );

    moved.unwrap();
    done.unwrap();
    for action in rig.actions().await {
        assert_eq!(action.completed_on.as_deref(), Some(WEDNESDAY));
    }
}
