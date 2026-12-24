//! Dropping a Goal, and taking the drop back, through the real `server` binary
//! and the gRPC client only.

mod common;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::{
    CreateAspirationRequest, CreateGoalRequest, DropGoalRequest, DropGoalResponse, Dropped,
    DroppedGoal, GoalStatus, ListAlignmentRequest, SetGoalStatusRequest, TakeBackDropRequest,
};
use tonic::transport::Channel;
use tonic::{Code, Status};
use uuid::Uuid;

/// A server with one Life Aspiration.
struct Rig {
    alignment: AlignmentServiceClient<Channel>,
    aspiration: String,
    _server: ServerProcess,
    _db: TestDatabase,
}

impl Rig {
    async fn start() -> Self {
        let db = TestDatabase::create().await;
        let server = ServerProcess::start(&db.url());
        let url = format!("http://{}", server.addr);
        let mut alignment = AlignmentServiceClient::connect(url).await.unwrap();
        let aspiration = new_id();
        let request = CreateAspirationRequest {
            id: aspiration.clone(),
            title: "Health that lasts".into(),
            why: String::new(),
        };
        alignment.create_aspiration(request).await.unwrap();
        Rig {
            alignment,
            aspiration,
            _server: server,
            _db: db,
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
    };
    let refused = rig.take_back(&forged).await.unwrap_err();
    assert_eq!(refused.code(), Code::FailedPrecondition);
    assert_eq!(rig.goal_status(&goal).await, GoalStatus::Dropped);
}
