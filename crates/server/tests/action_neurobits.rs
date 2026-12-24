//! The NeuroBit that an Action puts to use, through the real `server` binary
//! and the gRPC client. The migration test alone writes SQL, because it needs
//! rows from before the migration.

mod common;

use common::{ServerProcess, TestDatabase, create_projects};
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::knowledge_service_client::KnowledgeServiceClient;
use proto::lifeos::v1::{
    Action, CompleteActionRequest, CreateActionRequest, CreateNeuroBitRequest, DropActionRequest,
    ListActionsRequest, ListNeuroBitSummariesRequest, NeuroBitKind, NeuroBitSummary, Priority,
    ReopenActionRequest, RescheduleActionRequest, SetActionNeuroBitRequest,
};
use sqlx::migrate::Migrate;
use sqlx::{Connection, PgConnection};
use tonic::transport::Channel;
use tonic::{Code, Status};
use uuid::Uuid;

const TODAY: &str = "2027-01-11";
const TOMORROW: &str = "2027-01-12";

type Focus = FocusServiceClient<Channel>;
type Knowledge = KnowledgeServiceClient<Channel>;

fn id() -> String {
    Uuid::now_v7().to_string()
}

async fn connect(server: &ServerProcess) -> (Focus, Knowledge) {
    let url = format!("http://{}", server.addr);
    (
        FocusServiceClient::connect(url.clone()).await.unwrap(),
        KnowledgeServiceClient::connect(url).await.unwrap(),
    )
}

async fn create_bit(knowledge: &mut Knowledge, title: &str, kind: NeuroBitKind) -> String {
    let request = CreateNeuroBitRequest {
        id: id(),
        title: title.into(),
        kind: kind.into(),
        url: String::new(),
        body: "A long text".into(),
        topic_ids: vec![],
        stage: None,
        rating: None,
    };
    let reply = knowledge.create_neuro_bit(request).await.unwrap();
    reply.into_inner().neurobit.unwrap().id
}

fn using(bit: &str) -> CreateActionRequest {
    CreateActionRequest {
        id: id(),
        title: "Write the pricing page".into(),
        do_date: TODAY.into(),
        priority: Priority::P2.into(),
        project_id: None,
        neurobit_id: Some(bit.into()),
        ..CreateActionRequest::default()
    }
}

async fn create(focus: &mut Focus, req: CreateActionRequest) -> Result<Action, Status> {
    let reply = focus.create_action(req).await?;
    Ok(reply.into_inner().action.unwrap())
}

async fn set(focus: &mut Focus, action: &str, bit: Option<&str>) -> Result<Action, Status> {
    let request = SetActionNeuroBitRequest {
        id: action.into(),
        neurobit_id: bit.map(Into::into),
    };
    let reply = focus.set_action_neuro_bit(request).await?;
    Ok(reply.into_inner().action.unwrap())
}

async fn listed(focus: &mut Focus) -> Vec<Action> {
    let request = ListActionsRequest {
        from: TODAY.into(),
        to: TOMORROW.into(),
    };
    let reply = focus.list_actions(request).await.unwrap();
    reply.into_inner().actions
}

fn refused(result: Result<Action, Status>) -> (Code, String) {
    let status = result.expect_err("the server refuses it");
    let field = status.message().split(':').next().unwrap_or_default();
    (status.code(), field.to_owned())
}

#[tokio::test]
async fn an_action_keeps_the_neurobit_it_puts_to_use_until_another_is_chosen() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut focus, mut knowledge) = connect(&server).await;
    let project = create_projects(server.addr, &["Pricing page"])
        .await
        .remove(0);
    let note = create_bit(&mut knowledge, "What good pages share", NeuroBitKind::Note).await;
    let book = create_bit(&mut knowledge, "Obviously Awesome", NeuroBitKind::Media).await;
    let request = CreateActionRequest {
        project_id: Some(project.clone()),
        ..using(&note)
    };

    let action = create(&mut focus, request.clone()).await.unwrap();

    assert_eq!(action.neurobit_id.as_ref(), Some(&note));
    assert_eq!(action.project_id, Some(project));
    let retry = create(&mut focus, request.clone()).await.unwrap();
    assert_eq!(retry, action);
    let another = CreateActionRequest {
        neurobit_id: Some(book.clone()),
        ..request
    };
    let taken = (Code::AlreadyExists, "id".to_owned());
    assert_eq!(refused(create(&mut focus, another).await), taken);

    let id = action.id.clone();
    let moved = RescheduleActionRequest {
        id: id.clone(),
        to: TOMORROW.into(),
        today: TODAY.into(),
    };
    focus.reschedule_action(moved).await.unwrap();
    let on = TODAY.to_owned();
    let request = DropActionRequest { id: id.clone(), on };
    let dropped = focus.drop_action(request).await.unwrap().into_inner();
    assert_eq!(dropped.action.unwrap().neurobit_id.as_ref(), Some(&note));
    let request = ReopenActionRequest { id: id.clone() };
    focus.reopen_action(request).await.unwrap();
    let on = TOMORROW.to_owned();
    let request = CompleteActionRequest { id: id.clone(), on };
    let done = focus.complete_action(request).await.unwrap().into_inner();
    assert_eq!(done.action.unwrap().neurobit_id.as_ref(), Some(&note));

    set(&mut focus, &id, Some(&book)).await.unwrap();
    assert_eq!(listed(&mut focus).await[0].neurobit_id, Some(book));
    let cleared = set(&mut focus, &id, None).await.unwrap();
    assert_eq!(cleared.neurobit_id, None);
    assert_eq!(cleared.project_id, action.project_id, "the Project stays");
    assert_eq!(listed(&mut focus).await, [cleared]);
}

#[tokio::test]
async fn an_unknown_neurobit_is_told_apart_from_an_unknown_action() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (mut focus, mut knowledge) = connect(&server).await;
    let note = create_bit(&mut knowledge, "A note", NeuroBitKind::Note).await;
    let not_found = |field: &str| (Code::NotFound, field.to_owned());

    assert_eq!(
        refused(create(&mut focus, using(&id())).await),
        not_found("neurobit_id")
    );
    assert_eq!(listed(&mut focus).await, []);
    let action = create(&mut focus, using(&note)).await.unwrap();
    assert_eq!(
        refused(set(&mut focus, &action.id, Some(&id())).await),
        not_found("neurobit_id")
    );
    assert_eq!(
        refused(set(&mut focus, &id(), Some(&note)).await),
        not_found("id")
    );
    assert_eq!(
        refused(set(&mut focus, &action.id, Some("note")).await),
        (Code::InvalidArgument, "neurobit_id".to_owned())
    );
    assert_eq!(listed(&mut focus).await, [action]);
}

#[tokio::test]
async fn the_summaries_name_every_neurobit_by_title() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let (_, mut knowledge) = connect(&server).await;
    let note = create_bit(&mut knowledge, "pricing notes", NeuroBitKind::Note).await;
    create_bit(&mut knowledge, "Obviously Awesome", NeuroBitKind::Media).await;

    let request = ListNeuroBitSummariesRequest {};
    let reply = knowledge.list_neuro_bit_summaries(request).await.unwrap();
    let bits = reply.into_inner().neurobits;

    let titles: Vec<_> = bits.iter().map(|b| &*b.title).collect();
    assert_eq!(titles, ["Obviously Awesome", "pricing notes"]);
    let expected = NeuroBitSummary {
        id: note,
        title: "pricing notes".into(),
        kind: NeuroBitKind::Note.into(),
        stage: None,
        rating: None,
        url: String::new(),
    };
    assert_eq!(bits[1], expected);
}

/// Actions and NeuroBits from before the migration keep what they had, and no
/// Action has a NeuroBit until one is chosen. An install comes from release
/// 1.1.0, which ended at migration 18.
#[tokio::test]
async fn the_action_neurobit_migration_keeps_what_was_stored_before_it() {
    for last in [18, 21] {
        actions_are_kept_from(last).await;
    }
}

async fn actions_are_kept_from(last: i64) {
    static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!();
    let db = TestDatabase::create().await;
    let mut sql = PgConnection::connect(&db.url()).await.unwrap();
    let table = &MIGRATOR.table_name;
    sql.ensure_migrations_table(table).await.unwrap();
    for migration in MIGRATOR.iter().filter(|m| m.version <= last) {
        sql.apply(table, migration).await.unwrap();
    }
    let (note, topic) = (Uuid::now_v7(), Uuid::now_v7());
    let (open, done) = (Uuid::now_v7(), Uuid::now_v7());
    for (statement, ids) in [
        (
            "INSERT INTO topics VALUES ($1, 'Pricing', 'pricing', '')",
            vec![topic],
        ),
        (
            "INSERT INTO neurobits (id, title, kind, url, body, version) \
             VALUES ($1, 'A note', 'note', '', 'Say who it is for', 3)",
            vec![note],
        ),
        (
            "INSERT INTO actions (id, title, do_date, priority, do_time) \
             VALUES ($1, 'Open', '2027-01-11', 'p1', '15:30')",
            vec![open],
        ),
        (
            "INSERT INTO actions (id, title, do_date, priority, completed_on) \
             VALUES ($1, 'Done', '2027-01-12', 'p3', '2027-01-11')",
            vec![done],
        ),
        (
            "INSERT INTO action_topics (action_id, topic_id) VALUES ($1, $2)",
            vec![open, topic],
        ),
    ] {
        let query = ids
            .into_iter()
            .fold(sqlx::query(statement), |q, id| q.bind(id));
        query.execute(&mut sql).await.unwrap();
    }
    sql.close().await.unwrap();

    let server = ServerProcess::start(&db.url());
    let (mut focus, _) = connect(&server).await;

    let actions = listed(&mut focus).await;
    let kept: Vec<_> = actions
        .iter()
        .map(|a| (&*a.title, a.time.as_deref(), a.completed_on.as_deref()))
        .collect();
    assert_eq!(
        kept,
        [("Open", Some("15:30"), None), ("Done", None, Some(TODAY))]
    );
    assert_eq!(actions[0].topic_ids, [topic.to_string()]);
    assert!(actions.iter().all(|a| a.neurobit_id.is_none()));
    let linked = set(&mut focus, &open.to_string(), Some(&note.to_string())).await;
    let linked = linked.unwrap();
    assert_eq!(linked.neurobit_id, Some(note.to_string()));
    assert_eq!(linked.topic_ids, [topic.to_string()]);
}
