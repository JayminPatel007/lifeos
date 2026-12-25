//! Topics, Topic links and the Topic page through the real `server` binary
//! and the gRPC client only.

mod common;

use std::net::SocketAddr;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::knowledge_service_client::KnowledgeServiceClient;
use proto::lifeos::v1::{
    Action, CompleteActionRequest, CreateActionRequest, CreateAspirationRequest, CreateGoalRequest,
    CreateTopicRequest, GetAspirationDashboardRequest, GetTopicPageRequest, GetTopicPageResponse,
    Goal, GoalStatus, ListFocusRequest, ListTopicsRequest, Priority, RescheduleActionRequest,
    SetActionTopicsRequest, SetGoalStatusRequest, SetGoalTopicsRequest, Topic, UpdateTopicRequest,
};
use tonic::transport::Channel;
use tonic::{Code, Status};
use uuid::Uuid;

const TODAY: &str = "2027-03-01";
const TOMORROW: &str = "2027-03-02";

struct Clients {
    alignment: AlignmentServiceClient<Channel>,
    focus: FocusServiceClient<Channel>,
    knowledge: KnowledgeServiceClient<Channel>,
}

async fn connect(addr: SocketAddr) -> Clients {
    let url = format!("http://{addr}");
    Clients {
        alignment: AlignmentServiceClient::connect(url.clone())
            .await
            .expect("connect to server"),
        focus: FocusServiceClient::connect(url.clone())
            .await
            .expect("connect to server"),
        knowledge: KnowledgeServiceClient::connect(url)
            .await
            .expect("connect to server"),
    }
}

fn new_topic(title: &str, description: &str) -> CreateTopicRequest {
    CreateTopicRequest {
        id: Uuid::now_v7().to_string(),
        title: title.into(),
        description: description.into(),
    }
}

async fn create_topic(c: &mut Clients, req: CreateTopicRequest) -> Topic {
    c.knowledge
        .create_topic(req)
        .await
        .expect("CreateTopic succeeds")
        .into_inner()
        .topic
        .unwrap()
}

async fn list_topics(c: &mut Clients) -> Vec<Topic> {
    c.knowledge
        .list_topics(ListTopicsRequest {})
        .await
        .expect("ListTopics succeeds")
        .into_inner()
        .topics
        .into_iter()
        .map(|summary| summary.topic.unwrap())
        .collect()
}

/// Stores the aspiration "Health that lasts" and a Goal under it.
/// Returns the aspiration id and the Goal.
async fn seed_goal(c: &mut Clients, title: &str) -> (String, Goal) {
    let aspiration_id = Uuid::now_v7().to_string();
    c.alignment
        .create_aspiration(CreateAspirationRequest {
            id: aspiration_id.clone(),
            title: "Health that lasts".into(),
            why: String::new(),
        })
        .await
        .expect("CreateAspiration succeeds");
    let goal = c
        .alignment
        .create_goal(CreateGoalRequest {
            id: Uuid::now_v7().to_string(),
            aspiration_id: aspiration_id.clone(),
            title: title.into(),
            target: "2027-06-30".into(),
            created_on: "2027-01-04".into(),
            starts_on: None,
        })
        .await
        .expect("CreateGoal succeeds")
        .into_inner()
        .goal
        .unwrap();
    (aspiration_id, goal)
}

async fn create_action(c: &mut Clients, title: &str, do_date: &str) -> Action {
    c.focus
        .create_action(CreateActionRequest {
            id: Uuid::now_v7().to_string(),
            title: title.into(),
            do_date: do_date.into(),
            priority: Priority::P2.into(),
            project_id: None,
            ..CreateActionRequest::default()
        })
        .await
        .expect("CreateAction succeeds")
        .into_inner()
        .action
        .unwrap()
}

/// An Action due on `on` and completed on `on`.
async fn done_action(c: &mut Clients, title: &str, on: &str) -> Action {
    let action = create_action(c, title, on).await;
    c.focus
        .complete_action(CompleteActionRequest {
            id: action.id,
            on: on.into(),
        })
        .await
        .expect("CompleteAction succeeds")
        .into_inner()
        .action
        .unwrap()
}

async fn try_set_action_topics(
    c: &mut Clients,
    action_id: &str,
    topic_ids: &[&str],
) -> Result<Action, Status> {
    c.knowledge
        .set_action_topics(SetActionTopicsRequest {
            action_id: action_id.into(),
            topic_ids: topic_ids.iter().map(|id| (*id).to_owned()).collect(),
        })
        .await
        .map(|r| r.into_inner().action.unwrap())
}

async fn set_action_topics(c: &mut Clients, action_id: &str, topic_ids: &[&str]) -> Action {
    try_set_action_topics(c, action_id, topic_ids)
        .await
        .expect("SetActionTopics succeeds")
}

async fn try_set_goal_topics(
    c: &mut Clients,
    goal_id: &str,
    topic_ids: &[&str],
) -> Result<Goal, Status> {
    c.knowledge
        .set_goal_topics(SetGoalTopicsRequest {
            goal_id: goal_id.into(),
            topic_ids: topic_ids.iter().map(|id| (*id).to_owned()).collect(),
        })
        .await
        .map(|r| r.into_inner().goal.unwrap())
}

async fn set_goal_topics(c: &mut Clients, goal_id: &str, topic_ids: &[&str]) -> Goal {
    try_set_goal_topics(c, goal_id, topic_ids)
        .await
        .expect("SetGoalTopics succeeds")
}

async fn page(c: &mut Clients, topic_id: &str, today: &str) -> GetTopicPageResponse {
    c.knowledge
        .get_topic_page(GetTopicPageRequest {
            id: topic_id.into(),
            today: today.into(),
        })
        .await
        .expect("GetTopicPage succeeds")
        .into_inner()
}

fn titles(actions: &[Action]) -> Vec<&str> {
    actions.iter().map(|a| a.title.as_str()).collect()
}

fn goal_titles(goals: &[Goal]) -> Vec<&str> {
    goals.iter().map(|g| g.title.as_str()).collect()
}

fn assert_status(result: Result<impl std::fmt::Debug, Status>, code: Code, field: &str) {
    let status = result.unwrap_err();
    assert_eq!(status.code(), code, "{status:?}");
    assert!(
        status.message().starts_with(&format!("{field}: ")),
        "{status:?}"
    );
}

#[tokio::test]
async fn a_second_topic_named_running_after_running_is_already_exists() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let running = create_topic(&mut c, new_topic("Running", "Shoes and pace")).await;

    let result = c.knowledge.create_topic(new_topic(" running ", "")).await;

    assert_status(result, Code::AlreadyExists, "title");
    assert_eq!(list_topics(&mut c).await, [running]);
}

#[tokio::test]
async fn of_concurrent_creates_of_running_and_running_exactly_one_lands() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let mut creates = tokio::task::JoinSet::new();
    for n in 0..16 {
        let mut client = connect(server.addr).await;
        let title = if n % 2 == 0 { "Running" } else { "running" };
        creates.spawn(async move {
            client
                .knowledge
                .create_topic(new_topic(title, ""))
                .await
                .map(|r| r.into_inner().topic.unwrap())
        });
    }

    let mut landed = Vec::new();
    while let Some(result) = creates.join_next().await {
        match result.unwrap() {
            Ok(topic) => landed.push(topic),
            Err(status) => {
                assert_eq!(status.code(), Code::AlreadyExists, "{status:?}");
                assert!(status.message().starts_with("title: "), "{status:?}");
            }
        }
    }

    assert_eq!(landed.len(), 1, "{landed:?}");
    assert_eq!(list_topics(&mut c).await, landed);
}

#[tokio::test]
async fn repeating_a_create_is_idempotent_and_other_fields_are_already_exists() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let req = new_topic(" Running ", " Shoes and pace ");

    let first = create_topic(&mut c, req.clone()).await;
    let second = create_topic(&mut c, req.clone()).await;

    assert_eq!(
        first,
        Topic {
            id: req.id.clone(),
            title: "Running".into(),
            description: "Shoes and pace".into(),
        }
    );
    assert_eq!(second, first);
    let other = CreateTopicRequest {
        description: "Something else".into(),
        ..req
    };
    assert_status(
        c.knowledge.create_topic(other).await,
        Code::AlreadyExists,
        "id",
    );
    assert_eq!(list_topics(&mut c).await, [first]);
}

#[tokio::test]
async fn a_bad_title_is_invalid_argument() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    for title in ["   ".to_owned(), "a".repeat(61)] {
        let result = c.knowledge.create_topic(new_topic(&title, "")).await;
        assert_status(result, Code::InvalidArgument, "title");
    }
    assert_eq!(list_topics(&mut c).await, []);
}

#[tokio::test]
async fn topics_list_by_title_with_case_ignored() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    for title in ["running", "Cooking", "baking"] {
        create_topic(&mut c, new_topic(title, "")).await;
    }

    let listed: Vec<String> = list_topics(&mut c)
        .await
        .into_iter()
        .map(|t| t.title)
        .collect();

    assert_eq!(listed, ["baking", "Cooking", "running"]);
}

#[tokio::test]
async fn an_update_replaces_title_and_description_and_keeps_titles_unique() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let running = create_topic(&mut c, new_topic("Running", "")).await;
    let cooking = create_topic(&mut c, new_topic("Cooking", "")).await;
    let update = |id: &str, title: &str, description: &str| UpdateTopicRequest {
        id: id.into(),
        title: title.into(),
        description: description.into(),
    };

    let renamed = c
        .knowledge
        .update_topic(update(&running.id, " running ", " Trail and road "))
        .await
        .expect("UpdateTopic succeeds")
        .into_inner()
        .topic
        .unwrap();

    assert_eq!(
        renamed,
        Topic {
            id: running.id.clone(),
            title: "running".into(),
            description: "Trail and road".into(),
        }
    );
    assert_status(
        c.knowledge
            .update_topic(update(&cooking.id, "RUNNING", ""))
            .await,
        Code::AlreadyExists,
        "title",
    );
    assert_status(
        c.knowledge
            .update_topic(update(&Uuid::now_v7().to_string(), "Baking", ""))
            .await,
        Code::NotFound,
        "id",
    );
    assert_eq!(list_topics(&mut c).await, [cooking, renamed]);
}

#[tokio::test]
async fn linking_an_unknown_topic_action_or_goal_is_not_found_and_changes_nothing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let running = create_topic(&mut c, new_topic("Running", "")).await;
    let (_, goal) = seed_goal(&mut c, "Run a 10K").await;
    let action = create_action(&mut c, "Order shoes", TODAY).await;
    let action = set_action_topics(&mut c, &action.id, &[&running.id]).await;
    let goal = set_goal_topics(&mut c, &goal.id, &[&running.id]).await;
    let unknown = Uuid::now_v7().to_string();

    assert_status(
        try_set_action_topics(&mut c, &action.id, &[&running.id, &unknown]).await,
        Code::NotFound,
        "topic_ids",
    );
    assert_status(
        try_set_goal_topics(&mut c, &goal.id, &[&unknown]).await,
        Code::NotFound,
        "topic_ids",
    );
    assert_status(
        try_set_action_topics(&mut c, &unknown, &[&running.id]).await,
        Code::NotFound,
        "action_id",
    );
    assert_status(
        try_set_goal_topics(&mut c, &unknown, &[&running.id]).await,
        Code::NotFound,
        "goal_id",
    );

    let shown = page(&mut c, &running.id, TODAY).await;
    assert_eq!(shown.open_actions, [action]);
    assert_eq!(shown.goals, [goal]);
}

#[tokio::test]
async fn a_sixth_topic_is_invalid_argument_and_a_repeated_one_counts_once() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let mut ids = Vec::new();
    for title in [
        "Running", "Cooking", "Baking", "Reading", "Writing", "Coding",
    ] {
        ids.push(create_topic(&mut c, new_topic(title, "")).await.id);
    }
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let action = create_action(&mut c, "Order shoes", TODAY).await;

    assert_status(
        try_set_action_topics(&mut c, &action.id, &ids).await,
        Code::InvalidArgument,
        "topic_ids",
    );
    let mut five_and_a_repeat = ids[..5].to_vec();
    five_and_a_repeat.push(ids[0]);
    let stored = set_action_topics(&mut c, &action.id, &five_and_a_repeat).await;

    let mut expected: Vec<String> = ids[..5].iter().map(|id| (*id).to_owned()).collect();
    expected.sort();
    assert_eq!(stored.topic_ids, expected);
}

#[tokio::test]
async fn the_page_lists_a_linked_goal_open_action_and_recent_completions_only() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let running = create_topic(&mut c, new_topic("Running", "Shoes and pace")).await;
    let (_, goal) = seed_goal(&mut c, "Run a 10K").await;
    let (_, unlinked_goal) = seed_goal(&mut c, "Read more").await;
    c.alignment
        .set_goal_status(SetGoalStatusRequest {
            goal_id: goal.id.clone(),
            status: GoalStatus::Active.into(),
        })
        .await
        .expect("SetGoalStatus succeeds");
    let goal = set_goal_topics(&mut c, &goal.id, &[&running.id]).await;
    let mut linked = Vec::new();
    for (title, done_on) in [
        ("Order shoes", None),
        ("Long run", Some("2027-02-26")),
        ("Track day", Some("2027-01-31")),
        ("Old race", Some("2027-01-30")),
        ("Ancient race", Some("2027-01-20")),
    ] {
        let action = match done_on {
            None => create_action(&mut c, title, TODAY).await,
            Some(on) => done_action(&mut c, title, on).await,
        };
        linked.push(set_action_topics(&mut c, &action.id, &[&running.id]).await);
    }
    create_action(&mut c, "Call bank", TODAY).await;

    let shown = page(&mut c, &running.id, TODAY).await;

    assert_eq!(shown.topic, Some(running));
    assert_eq!(shown.goals, std::slice::from_ref(&goal));
    assert_eq!(shown.goals[0].status, i32::from(GoalStatus::Active));
    assert_eq!(titles(&shown.open_actions), ["Order shoes"]);
    assert_eq!(shown.open_actions[0], linked[0]);
    assert_eq!(titles(&shown.recent_done), ["Long run", "Track day"]);
    assert!(!goal_titles(&shown.goals).contains(&unlinked_goal.title.as_str()));
}

#[tokio::test]
async fn unlinking_removes_items_from_the_next_page() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let running = create_topic(&mut c, new_topic("Running", "")).await;
    let cooking = create_topic(&mut c, new_topic("Cooking", "")).await;
    let (_, goal) = seed_goal(&mut c, "Run a 10K").await;
    let action = create_action(&mut c, "Order shoes", TODAY).await;
    set_goal_topics(&mut c, &goal.id, &[&running.id, &cooking.id]).await;
    set_action_topics(&mut c, &action.id, &[&running.id]).await;
    assert_eq!(page(&mut c, &running.id, TODAY).await.goals.len(), 1);

    let goal = set_goal_topics(&mut c, &goal.id, &[&cooking.id]).await;
    let action = set_action_topics(&mut c, &action.id, &[]).await;

    let shown = page(&mut c, &running.id, TODAY).await;
    assert_eq!(shown.goals, []);
    assert_eq!(shown.open_actions, []);
    assert_eq!(action.topic_ids, Vec::<String>::new());
    assert_eq!(page(&mut c, &cooking.id, TODAY).await.goals, [goal]);
}

#[tokio::test]
async fn a_topic_change_racing_a_reschedule_keeps_both() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let running = create_topic(&mut c, new_topic("Running", "")).await;
    let mut actions = Vec::new();
    for n in 0..10 {
        actions.push(create_action(&mut c, &format!("Run {n}"), TODAY).await.id);
    }

    let start = std::sync::Arc::new(tokio::sync::Barrier::new(2 * actions.len()));
    let mut writes = tokio::task::JoinSet::new();
    for id in &actions {
        let (mut a, mut b) = (connect(server.addr).await, connect(server.addr).await);
        let (id, again, topic) = (id.clone(), id.clone(), running.id.clone());
        let (start_a, start_b) = (start.clone(), start.clone());
        writes.spawn(async move {
            start_a.wait().await;
            a.focus
                .reschedule_action(RescheduleActionRequest {
                    id,
                    to: TOMORROW.into(),
                    today: TODAY.into(),
                })
                .await
                .map(drop)
        });
        writes.spawn(async move {
            start_b.wait().await;
            try_set_action_topics(&mut b, &again, &[&topic])
                .await
                .map(drop)
        });
    }
    while let Some(result) = writes.join_next().await {
        result.unwrap().expect("each write succeeds");
    }

    let shown = page(&mut c, &running.id, TODAY).await;
    assert_eq!(shown.open_actions.len(), actions.len());
    for action in &shown.open_actions {
        assert_eq!(action.do_date, TOMORROW, "{action:?}");
    }
}

#[tokio::test]
async fn links_survive_a_restart_and_show_on_focus_rows_and_dashboard_goals() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let running = create_topic(&mut c, new_topic("Running", "Shoes and pace")).await;
    let (aspiration_id, goal) = seed_goal(&mut c, "Run a 10K").await;
    let action = create_action(&mut c, "Order shoes", TODAY).await;
    let goal = set_goal_topics(&mut c, &goal.id, &[&running.id]).await;
    let action = set_action_topics(&mut c, &action.id, &[&running.id]).await;
    let before = page(&mut c, &running.id, TODAY).await;
    drop(server);

    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    assert_eq!(page(&mut c, &running.id, TODAY).await, before);
    assert_eq!(list_topics(&mut c).await, std::slice::from_ref(&running));
    let focus = c
        .focus
        .list_focus(ListFocusRequest {
            today: TODAY.into(),
        })
        .await
        .expect("ListFocus succeeds")
        .into_inner();
    assert_eq!(focus.open[0].action.as_ref(), Some(&action));
    assert_eq!(action.topic_ids, std::slice::from_ref(&running.id));
    let dashboard = c
        .alignment
        .get_aspiration_dashboard(GetAspirationDashboardRequest { aspiration_id })
        .await
        .expect("GetAspirationDashboard succeeds")
        .into_inner();
    assert_eq!(dashboard.goals[0].goal.as_ref(), Some(&goal));
    assert_eq!(goal.topic_ids, [running.id]);
}

#[tokio::test]
async fn an_unknown_topic_has_no_page() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    let result = c
        .knowledge
        .get_topic_page(GetTopicPageRequest {
            id: Uuid::now_v7().to_string(),
            today: TODAY.into(),
        })
        .await;

    assert_status(result, Code::NotFound, "id");
}
