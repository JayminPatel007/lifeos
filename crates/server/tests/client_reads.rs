//! The whole-app reads behind the Mac client: ListActions, ListAlignment, and
//! ListInteractions, through the real `server` binary and the gRPC client only.

mod common;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::knowledge_service_client::KnowledgeServiceClient;
use proto::lifeos::v1::{
    AddInteractionRequest, CompleteActionRequest, CreateActionRequest, CreateAspirationRequest,
    CreateGoalRequest, CreatePersonRequest, CreateProjectRequest, CreateRoutineRequest,
    ListActionsRequest, ListAlignmentRequest, ListInteractionsRequest, Priority,
};
use tonic::Code;
use uuid::Uuid;

fn id() -> String {
    Uuid::now_v7().to_string()
}

fn range(from: &str, to: &str) -> ListActionsRequest {
    ListActionsRequest {
        from: from.into(),
        to: to.into(),
    }
}

#[tokio::test]
async fn list_actions_has_every_open_action_and_those_done_in_the_range() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = FocusServiceClient::connect(format!("http://{}", server.addr))
        .await
        .expect("connect");
    for (title, day, done) in [
        ("done before", "2027-01-05", Some("2027-01-09")),
        ("done on the first day", "2027-01-05", Some("2027-01-10")),
        ("done on the last day", "2027-01-06", Some("2027-01-12")),
        ("done after", "2027-01-07", Some("2027-01-13")),
        ("open long ago", "2026-01-01", None),
        ("open far ahead", "2028-01-01", None),
    ] {
        let action = id();
        focus
            .create_action(CreateActionRequest {
                id: action.clone(),
                title: title.into(),
                do_date: day.into(),
                priority: Priority::P1.into(),
                project_id: None,
                ..CreateActionRequest::default()
            })
            .await
            .expect("CreateAction succeeds");
        if let Some(on) = done {
            focus
                .complete_action(CompleteActionRequest {
                    id: action,
                    on: on.into(),
                })
                .await
                .expect("CompleteAction succeeds");
        }
    }
    let actions = focus
        .list_actions(range("2027-01-10", "2027-01-12"))
        .await
        .expect("ListActions succeeds")
        .into_inner()
        .actions;
    let titles: Vec<&str> = actions.iter().map(|a| a.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "open long ago",
            "done on the first day",
            "done on the last day",
            "open far ahead"
        ]
    );
    for (from, to) in [("2027-01-10", "2027-01-09"), ("2027-01-01", "2028-02-05")] {
        let refused = focus.list_actions(range(from, to)).await.unwrap_err();
        assert_eq!(refused.code(), Code::InvalidArgument, "{from} to {to}");
    }
}

#[tokio::test]
async fn list_alignment_has_every_aspiration_and_what_is_under_it() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = AlignmentServiceClient::connect(format!("http://{}", server.addr))
        .await
        .expect("connect");
    for (aspiration, target) in [("Health", "2027-06-30"), ("Work", "2027-03-31")] {
        let (aspiration_id, goal_id) = (id(), id());
        alignment
            .create_aspiration(CreateAspirationRequest {
                id: aspiration_id.clone(),
                title: aspiration.into(),
                why: String::new(),
            })
            .await
            .expect("CreateAspiration succeeds");
        alignment
            .create_goal(CreateGoalRequest {
                id: goal_id.clone(),
                aspiration_id,
                title: format!("{aspiration} goal"),
                target: target.into(),
                created_on: "2027-01-04".into(),
            })
            .await
            .expect("CreateGoal succeeds");
        alignment
            .create_project(CreateProjectRequest {
                id: id(),
                goal_id: goal_id.clone(),
                title: format!("{aspiration} project"),
                target: target.into(),
            })
            .await
            .expect("CreateProject succeeds");
        alignment
            .create_routine(CreateRoutineRequest {
                id: id(),
                goal_id,
                title: format!("{aspiration} routine"),
                weekdays: vec![],
            })
            .await
            .expect("CreateRoutine succeeds");
    }
    let all = alignment
        .list_alignment(ListAlignmentRequest {})
        .await
        .expect("ListAlignment succeeds")
        .into_inner();
    let titles = |t: Vec<&String>| t.into_iter().cloned().collect::<Vec<_>>();
    assert_eq!(
        titles(all.aspirations.iter().map(|a| &a.title).collect()),
        ["Health", "Work"]
    );
    assert_eq!(
        titles(all.goals.iter().map(|g| &g.title).collect()),
        ["Work goal", "Health goal"],
        "by target date"
    );
    assert_eq!(
        titles(all.projects.iter().map(|p| &p.title).collect()),
        ["Work project", "Health project"]
    );
    assert_eq!(
        titles(all.routines.iter().map(|r| &r.title).collect()),
        ["Health routine", "Work routine"]
    );
}

#[tokio::test]
async fn list_interactions_starts_on_its_first_day() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut knowledge = KnowledgeServiceClient::connect(format!("http://{}", server.addr))
        .await
        .expect("connect");
    let person_id = id();
    knowledge
        .create_person(CreatePersonRequest {
            id: person_id.clone(),
            name: "Anika".into(),
            note: String::new(),
            topic_ids: vec![],
        })
        .await
        .expect("CreatePerson succeeds");
    for on in ["2027-01-09", "2027-01-10", "2027-01-20"] {
        knowledge
            .add_interaction(AddInteractionRequest {
                topic_ids: vec![],
                id: id(),
                person_id: person_id.clone(),
                on: on.into(),
                note: String::new(),
            })
            .await
            .expect("AddInteraction succeeds");
    }
    let days: Vec<String> = knowledge
        .list_interactions(ListInteractionsRequest {
            from: "2027-01-10".into(),
        })
        .await
        .expect("ListInteractions succeeds")
        .into_inner()
        .interactions
        .into_iter()
        .map(|i| i.on)
        .collect();
    assert_eq!(days, ["2027-01-20", "2027-01-10"]);
}
