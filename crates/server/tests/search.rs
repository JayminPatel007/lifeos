//! Search through the real `server` binary and the gRPC client.

mod common;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::search_hit::Item;
use proto::lifeos::v1::search_service_client::SearchServiceClient;
use proto::lifeos::v1::{
    Activity, AddRoutineTodayRequest, CreateActionRequest, CreateAspirationRequest,
    CreateGoalRequest, CreateProjectRequest, CreateRoutineRequest, FindByIdStartRequest, FoundGoal,
    FoundLifeAspiration, FoundProject, GoalStatus, IdKind, Priority, ProjectStatus, SearchHit,
    SearchRequest,
};
use tonic::Code;
use tonic::transport::Channel;
use uuid::Uuid;

async fn search(client: &mut SearchServiceClient<Channel>, query: &str) -> Vec<SearchHit> {
    let request = SearchRequest {
        query: query.into(),
        ..Default::default()
    };
    client.search(request).await.unwrap().into_inner().hits
}

#[tokio::test]
async fn a_query_needs_a_word() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let url = format!("http://{}", server.addr);
    let mut client = SearchServiceClient::connect(url).await.unwrap();

    for blank in ["", " \n", "\u{301}"] {
        let request = SearchRequest {
            query: blank.into(),
            ..Default::default()
        };
        let refused = client.search(request).await.unwrap_err();
        assert_eq!(refused.code(), Code::InvalidArgument, "{blank:?}");
    }
}

/// Finding every kind instead could show a private text that nobody asked for.
#[tokio::test]
async fn a_kind_that_it_does_not_know_is_refused() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let url = format!("http://{}", server.addr);
    let mut client = SearchServiceClient::connect(url).await.unwrap();

    for kind in [0, 99] {
        let request = SearchRequest {
            query: "friends".into(),
            kinds: vec![kind],
        };
        let refused = client.search(request).await.unwrap_err();
        assert_eq!(refused.code(), Code::InvalidArgument, "{kind}");
    }
}

#[tokio::test]
async fn a_goal_and_a_project_say_which_page_shows_them() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let url = format!("http://{}", server.addr);
    let mut alignment = AlignmentServiceClient::connect(url.clone()).await.unwrap();
    let mut client = SearchServiceClient::connect(url).await.unwrap();
    let id = || Uuid::now_v7().to_string();
    let (aspiration_id, goal_id, project_id) = (id(), id(), id());
    let aspiration = CreateAspirationRequest {
        id: aspiration_id.clone(),
        title: "A home people visit".into(),
        why: "Every street needs a table".into(),
    };
    alignment.create_aspiration(aspiration).await.unwrap();
    let goal = CreateGoalRequest {
        id: goal_id.clone(),
        aspiration_id: aspiration_id.clone(),
        title: "A street party in May".into(),
        target: "2027-05-31".into(),
        created_on: "2027-01-04".into(),
        starts_on: None,
    };
    alignment.create_goal(goal).await.unwrap();
    let project = CreateProjectRequest {
        id: project_id.clone(),
        goal_id: goal_id.clone(),
        title: "Close the street".into(),
        target: "2027-04-30".into(),
    };
    alignment.create_project(project).await.unwrap();

    let hits = search(&mut client, "street").await;

    let found: Vec<_> = hits.into_iter().map(|hit| hit.item.unwrap()).collect();
    assert_eq!(
        found,
        [
            Item::Goal(FoundGoal {
                id: goal_id.clone(),
                aspiration_id: aspiration_id.clone(),
                status: GoalStatus::NotStarted.into(),
            }),
            Item::Project(FoundProject {
                id: project_id,
                goal_id,
                aspiration_id: aspiration_id.clone(),
                status: ProjectStatus::Planned.into(),
            }),
            Item::LifeAspiration(FoundLifeAspiration {
                id: aspiration_id,
                activity: Activity::Active.into(),
            }),
        ]
    );
}

#[tokio::test]
async fn the_title_of_a_routine_finds_one_of_its_actions() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let url = format!("http://{}", server.addr);
    let mut alignment = AlignmentServiceClient::connect(url.clone()).await.unwrap();
    let mut focus = FocusServiceClient::connect(url.clone()).await.unwrap();
    let mut client = SearchServiceClient::connect(url).await.unwrap();
    let id = || Uuid::now_v7().to_string();
    let (aspiration_id, goal_id, routine_id) = (id(), id(), id());
    let aspiration = CreateAspirationRequest {
        id: aspiration_id.clone(),
        title: "Health that lasts".into(),
        why: String::new(),
    };
    alignment.create_aspiration(aspiration).await.unwrap();
    let goal = CreateGoalRequest {
        id: goal_id.clone(),
        aspiration_id,
        title: "Half marathon".into(),
        target: "2027-06-30".into(),
        created_on: "2027-01-04".into(),
        starts_on: None,
    };
    alignment.create_goal(goal).await.unwrap();
    let routine = CreateRoutineRequest {
        id: routine_id.clone(),
        goal_id: Some(goal_id),
        title: "Morning run".into(),
        created_on: "2027-01-04".into(),
        ..CreateRoutineRequest::default()
    };
    alignment.create_routine(routine).await.unwrap();
    for today in ["2027-01-11", "2027-01-13", "2027-01-12"] {
        let request = AddRoutineTodayRequest {
            routine_id: routine_id.clone(),
            action_id: id(),
            today: today.into(),
            priority: Priority::P2.into(),
        };
        focus.add_routine_today(request).await.unwrap();
    }

    let hits = search(&mut client, "run").await;

    let days: Vec<_> = (hits.iter())
        .map(|hit| match &hit.item {
            Some(Item::Action(action)) => action.do_date.as_str(),
            other => panic!("{other:?} is no Action"),
        })
        .collect();
    assert_eq!(days, ["2027-01-13"]);
}

#[tokio::test]
async fn the_start_of_an_id_finds_the_newest_of_its_kind() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let url = format!("http://{}", server.addr);
    let mut focus = FocusServiceClient::connect(url.clone()).await.unwrap();
    let mut client = SearchServiceClient::connect(url).await.unwrap();
    let id = |number: u32| format!("0198b1c2-7d3e-7a10-9c44-0000000000{number:02}");
    for number in 1..=11 {
        let request = CreateActionRequest {
            id: id(number),
            title: format!("Action {number}"),
            do_date: "2027-01-11".into(),
            priority: Priority::P2.into(),
            ..Default::default()
        };
        focus.create_action(request).await.unwrap();
    }
    let mut find = async |start: &str, kind: IdKind| {
        let (start, kind) = (start.to_owned(), kind.into());
        let request = FindByIdStartRequest { start, kind };
        client.find_by_id_start(request).await
    };

    let all = find("0198b1c2", IdKind::Action).await.unwrap().into_inner();
    let newest: Vec<_> = (2..=11).rev().map(id).collect();
    let found: Vec<_> = all.matches.iter().map(|found| found.id.clone()).collect();
    assert_eq!((found, all.more), (newest, true));
    let one = find(&id(1)[..36], IdKind::Action).await.unwrap();
    assert_eq!(one.into_inner().matches[0].title, "Action 1");
    let other = find("0198b1c2", IdKind::Goal).await.unwrap().into_inner();
    assert_eq!((other.matches.len(), other.more), (0, false));
    for (start, kind) in [("019", IdKind::Action), ("0198", IdKind::Unspecified)] {
        let refused = find(start, kind).await.unwrap_err();
        assert_eq!(refused.code(), Code::InvalidArgument);
    }
}
