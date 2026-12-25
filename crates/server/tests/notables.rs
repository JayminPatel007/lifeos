//! Notables and Remembrance through the real `server` binary and the gRPC
//! client only, except where SQL proves what the database refuses.

mod common;

use std::net::SocketAddr;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::knowledge_service_client::KnowledgeServiceClient;
use proto::lifeos::v1::{
    CreateActionRequest, CreateAspirationRequest, CreateGoalRequest, CreateNeuroBitRequest,
    CreatePersonRequest, CreateProjectRequest, EditNotableRequest, ListNotablesRequest,
    MarkNotableRequest, NeuroBitKind, Notable, NotableItem, NotableKind, Priority,
    UnmarkNotableRequest,
};
use sqlx::{Connection, PgConnection};
use tonic::transport::Channel;
use tonic::{Code, Status};
use uuid::Uuid;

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

/// One stored item of each kind, by title (a Person by name).
struct Items {
    action: NotableItem,
    goal: NotableItem,
    project: NotableItem,
    neurobit: NotableItem,
    person: NotableItem,
}

fn item(kind: NotableKind, id: &str) -> NotableItem {
    NotableItem {
        kind: kind.into(),
        id: id.to_owned(),
    }
}

async fn seed_items(c: &mut Clients) -> Items {
    let aspiration = Uuid::now_v7().to_string();
    c.alignment
        .create_aspiration(CreateAspirationRequest {
            id: aspiration.clone(),
            title: "Health that lasts".into(),
            why: String::new(),
        })
        .await
        .expect("CreateAspiration succeeds");
    let goal = Uuid::now_v7().to_string();
    c.alignment
        .create_goal(CreateGoalRequest {
            id: goal.clone(),
            aspiration_id: aspiration,
            title: "Run a 10K".into(),
            target: "2027-06-30".into(),
            created_on: "2027-01-04".into(),
            starts_on: None,
        })
        .await
        .expect("CreateGoal succeeds");
    let project = Uuid::now_v7().to_string();
    c.alignment
        .create_project(CreateProjectRequest {
            id: project.clone(),
            goal_id: goal.clone(),
            title: "Build a base".into(),
            target: "2027-03-31".into(),
        })
        .await
        .expect("CreateProject succeeds");
    let action = Uuid::now_v7().to_string();
    c.focus
        .create_action(CreateActionRequest {
            id: action.clone(),
            title: "Order running shoes".into(),
            do_date: "2027-01-10".into(),
            priority: Priority::P2.into(),
            project_id: None,
            ..CreateActionRequest::default()
        })
        .await
        .expect("CreateAction succeeds");
    let neurobit = Uuid::now_v7().to_string();
    c.knowledge
        .create_neuro_bit(CreateNeuroBitRequest {
            id: neurobit.clone(),
            title: "Born to Run".into(),
            kind: NeuroBitKind::Media.into(),
            url: String::new(),
            body: String::new(),
            topic_ids: vec![],
            stage: None,
            rating: None,
        })
        .await
        .expect("CreateNeuroBit succeeds");
    let person = Uuid::now_v7().to_string();
    c.knowledge
        .create_person(CreatePersonRequest {
            id: person.clone(),
            name: "Coach Maya".into(),
            note: String::new(),
            topic_ids: vec![],
        })
        .await
        .expect("CreatePerson succeeds");
    Items {
        action: item(NotableKind::Action, &action),
        goal: item(NotableKind::Goal, &goal),
        project: item(NotableKind::Project, &project),
        neurobit: item(NotableKind::NeuroBit, &neurobit),
        person: item(NotableKind::Person, &person),
    }
}

fn mark_request(item: &NotableItem, today: &str, note: &str) -> MarkNotableRequest {
    MarkNotableRequest {
        id: Uuid::now_v7().to_string(),
        item: Some(item.clone()),
        today: today.into(),
        note: note.into(),
    }
}

async fn try_mark(c: &mut Clients, req: MarkNotableRequest) -> Result<Notable, Status> {
    c.knowledge
        .mark_notable(req)
        .await
        .map(|r| r.into_inner().notable.unwrap())
}

async fn mark(c: &mut Clients, item: &NotableItem, today: &str, note: &str) -> Notable {
    try_mark(c, mark_request(item, today, note))
        .await
        .expect("MarkNotable succeeds")
}

async fn list(c: &mut Clients, year: Option<i32>) -> Vec<Notable> {
    c.knowledge
        .list_notables(ListNotablesRequest { year })
        .await
        .expect("ListNotables succeeds")
        .into_inner()
        .notables
}

async fn unmark(c: &mut Clients, id: &str) {
    c.knowledge
        .unmark_notable(UnmarkNotableRequest { id: id.into() })
        .await
        .expect("UnmarkNotable succeeds");
}

fn titles(notables: &[Notable]) -> Vec<&str> {
    notables.iter().map(|n| n.item_title.as_str()).collect()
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
async fn one_item_of_each_kind_lists_in_its_year_newest_first_with_titles() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let items = seed_items(&mut c).await;

    let action = mark(
        &mut c,
        &items.action,
        "2027-01-10",
        " First real running shoes ",
    )
    .await;
    mark(&mut c, &items.goal, "2027-02-01", "").await;
    mark(&mut c, &items.project, "2027-03-05", "").await;
    mark(&mut c, &items.neurobit, "2027-03-05", "").await;
    mark(&mut c, &items.person, "2027-04-01", "").await;

    assert_eq!(
        action,
        Notable {
            id: action.id.clone(),
            item: Some(items.action.clone()),
            item_title: "Order running shoes".into(),
            marked_on: "2027-01-10".into(),
            note: "First real running shoes".into(),
        }
    );
    let listed = list(&mut c, Some(2027)).await;
    // The NeuroBit and the Project share a day, so the later mark comes first.
    assert_eq!(
        titles(&listed),
        [
            "Coach Maya",
            "Born to Run",
            "Build a base",
            "Run a 10K",
            "Order running shoes"
        ]
    );
    let kinds: Vec<_> = listed
        .iter()
        .map(|n| n.item.as_ref().unwrap().kind())
        .collect();
    assert_eq!(
        kinds,
        [
            NotableKind::Person,
            NotableKind::NeuroBit,
            NotableKind::Project,
            NotableKind::Goal,
            NotableKind::Action
        ]
    );
    assert_eq!(listed.last(), Some(&action));
    assert_eq!(list(&mut c, None).await, listed);
    assert_eq!(list(&mut c, Some(2026)).await, []);
}

#[tokio::test]
async fn marking_a_notable_item_again_is_already_exists_and_a_repeat_returns_it() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let items = seed_items(&mut c).await;
    let req = mark_request(&items.goal, "2027-02-01", "The year's big one");

    let first = try_mark(&mut c, req.clone()).await.unwrap();
    let repeat = try_mark(&mut c, req.clone()).await.unwrap();
    let late_repeat = MarkNotableRequest {
        today: "2027-02-02".into(),
        note: "Changed my mind".into(),
        ..req.clone()
    };

    assert_eq!(repeat, first);
    assert_eq!(try_mark(&mut c, late_repeat).await.unwrap(), first);
    assert_status(
        try_mark(&mut c, mark_request(&items.goal, "2027-02-03", "")).await,
        Code::AlreadyExists,
        "item",
    );
    let same_id_other_item = MarkNotableRequest {
        item: Some(items.person.clone()),
        ..req
    };
    assert_status(
        try_mark(&mut c, same_id_other_item).await,
        Code::AlreadyExists,
        "id",
    );
    assert_eq!(list(&mut c, None).await, [first]);
}

#[tokio::test]
async fn concurrent_marks_of_one_item_store_exactly_one() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let items = seed_items(&mut c).await;

    let marks: Vec<_> = (0..16)
        .map(|_| {
            let mut knowledge = c.knowledge.clone();
            let req = mark_request(&items.person, "2027-03-01", "");
            tokio::spawn(async move { knowledge.mark_notable(req).await })
        })
        .collect();
    let mut results = Vec::new();
    for mark in marks {
        results.push(mark.await.unwrap());
    }

    let stored: Vec<_> = results.iter().filter(|r| r.is_ok()).collect();
    assert_eq!(stored.len(), 1, "{results:?}");
    for refused in results.into_iter().filter_map(Result::err) {
        assert_eq!(refused.code(), Code::AlreadyExists, "{refused:?}");
        assert!(refused.message().starts_with("item: "), "{refused:?}");
    }
    assert_eq!(list(&mut c, None).await.len(), 1);
}

#[tokio::test]
async fn an_unknown_item_is_not_found_and_a_bad_item_or_note_is_invalid() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let items = seed_items(&mut c).await;

    for kind in [
        NotableKind::Action,
        NotableKind::Goal,
        NotableKind::Project,
        NotableKind::NeuroBit,
        NotableKind::Person,
    ] {
        let unknown = item(kind, &Uuid::now_v7().to_string());
        assert_status(
            try_mark(&mut c, mark_request(&unknown, "2027-03-01", "")).await,
            Code::NotFound,
            "item",
        );
    }
    // A Person's id is no NeuroBit.
    let wrong_kind = item(NotableKind::NeuroBit, &items.person.id);
    assert_status(
        try_mark(&mut c, mark_request(&wrong_kind, "2027-03-01", "")).await,
        Code::NotFound,
        "item",
    );
    let unspecified = item(NotableKind::Unspecified, &items.person.id);
    assert_status(
        try_mark(&mut c, mark_request(&unspecified, "2027-03-01", "")).await,
        Code::InvalidArgument,
        "item",
    );
    let missing = MarkNotableRequest {
        item: None,
        ..mark_request(&items.person, "2027-03-01", "")
    };
    assert_status(
        try_mark(&mut c, missing).await,
        Code::InvalidArgument,
        "item",
    );
    for note in ["Two\nlines".to_owned(), "a".repeat(201)] {
        assert_status(
            try_mark(&mut c, mark_request(&items.person, "2027-03-01", &note)).await,
            Code::InvalidArgument,
            "note",
        );
    }
    assert_eq!(list(&mut c, None).await, []);
}

#[tokio::test]
async fn the_last_day_of_a_year_and_the_first_of_the_next_list_in_their_own_years() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let items = seed_items(&mut c).await;

    let december = mark(&mut c, &items.goal, "2026-12-31", "").await;
    let january = mark(&mut c, &items.person, "2027-01-01", "").await;

    assert_eq!(
        list(&mut c, Some(2026)).await,
        std::slice::from_ref(&december)
    );
    assert_eq!(
        list(&mut c, Some(2027)).await,
        std::slice::from_ref(&january)
    );
    assert_eq!(list(&mut c, None).await, [january, december]);
    assert_status(
        c.knowledge
            .list_notables(ListNotablesRequest {
                year: Some(i32::MAX),
            })
            .await,
        Code::InvalidArgument,
        "year",
    );
}

#[tokio::test]
async fn unmarking_then_marking_again_next_year_moves_the_item() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let items = seed_items(&mut c).await;
    let first = mark(&mut c, &items.neurobit, "2026-06-01", "Read it twice").await;

    unmark(&mut c, &first.id).await;
    unmark(&mut c, &first.id).await;
    unmark(&mut c, &Uuid::now_v7().to_string()).await;
    assert_eq!(list(&mut c, None).await, []);
    let again = mark(&mut c, &items.neurobit, "2027-02-01", "Read it again").await;

    assert_eq!(list(&mut c, Some(2026)).await, []);
    assert_eq!(list(&mut c, Some(2027)).await, [again]);
}

#[tokio::test]
async fn the_last_edit_wins_and_keeps_the_day() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let items = seed_items(&mut c).await;
    let marked = mark(&mut c, &items.action, "2027-01-10", "Shoes").await;

    let edit = |note: &str| EditNotableRequest {
        id: marked.id.clone(),
        note: note.into(),
    };
    c.knowledge
        .edit_notable(edit("First real running shoes"))
        .await
        .expect("EditNotable succeeds");
    let edited = c
        .knowledge
        .edit_notable(edit(""))
        .await
        .expect("EditNotable succeeds")
        .into_inner()
        .notable
        .unwrap();

    assert_eq!(
        edited,
        Notable {
            note: String::new(),
            ..marked.clone()
        }
    );
    assert_eq!(list(&mut c, None).await, [edited]);
    assert_status(
        c.knowledge
            .edit_notable(EditNotableRequest {
                id: Uuid::now_v7().to_string(),
                note: String::new(),
            })
            .await,
        Code::NotFound,
        "id",
    );
    assert_status(
        c.knowledge
            .edit_notable(EditNotableRequest {
                id: marked.id.clone(),
                note: "Two\nlines".into(),
            })
            .await,
        Code::InvalidArgument,
        "note",
    );
}

/// No RPC can store a Notable of two items: `NotableItem` holds one. So
/// this test writes SQL to prove the CHECK refuses a row with two.
#[tokio::test]
async fn the_database_refuses_a_notable_with_two_items() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let items = seed_items(&mut c).await;
    let marked = mark(&mut c, &items.goal, "2027-02-01", "").await;

    let mut sql = PgConnection::connect(&db.url()).await.unwrap();
    let refused = sqlx::query("UPDATE notables SET person_id = $1 WHERE id = $2")
        .bind(Uuid::parse_str(&items.person.id).unwrap())
        .bind(Uuid::parse_str(&marked.id).unwrap())
        .execute(&mut sql)
        .await
        .unwrap_err();
    sql.close().await.unwrap();

    let refused = refused.into_database_error().expect("a database error");
    assert!(refused.is_check_violation(), "{refused:?}");
    assert_eq!(refused.constraint(), Some("notables_one_item"));
    assert_eq!(list(&mut c, None).await, [marked]);
}

#[tokio::test]
async fn notables_survive_a_restart() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let items = seed_items(&mut c).await;
    mark(&mut c, &items.action, "2026-12-31", "Shoes").await;
    mark(&mut c, &items.person, "2027-01-01", "Coach").await;
    let listed = list(&mut c, None).await;
    drop(server);

    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    assert_eq!(listed.len(), 2);
    assert_eq!(list(&mut c, None).await, listed);
}
