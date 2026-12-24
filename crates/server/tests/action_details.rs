//! What an Action holds beside its plan, through the real `server` binary and
//! the gRPC client.

mod common;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::knowledge_service_client::KnowledgeServiceClient;
use proto::lifeos::v1::{
    Action, CompleteActionRequest, CreateActionRequest, CreatePersonRequest, DropActionRequest,
    ListActionsRequest, Priority, ReopenActionRequest, RescheduleActionRequest,
    SetActionNoteRequest, SetActionPersonRequest,
};
use tonic::transport::Channel;
use tonic::{Code, Status};
use uuid::Uuid;

const TODAY: &str = "2027-01-11";
const TOMORROW: &str = "2027-01-12";

type Focus = FocusServiceClient<Channel>;

fn id() -> String {
    Uuid::now_v7().to_string()
}

async fn connect(server: &ServerProcess) -> Focus {
    let url = format!("http://{}", server.addr);
    FocusServiceClient::connect(url).await.unwrap()
}

async fn create(focus: &mut Focus, title: &str) -> Action {
    let request = CreateActionRequest {
        id: id(),
        title: title.into(),
        do_date: TODAY.into(),
        priority: Priority::P2.into(),
        ..CreateActionRequest::default()
    };
    let reply = focus.create_action(request).await.unwrap();
    reply.into_inner().action.unwrap()
}

async fn set_note(focus: &mut Focus, id: &str, note: &str) -> Result<Action, Status> {
    let request = SetActionNoteRequest {
        id: id.into(),
        note: note.into(),
    };
    let reply = focus.set_action_note(request).await?;
    Ok(reply.into_inner().action.unwrap())
}

async fn create_person(server: &ServerProcess, name: &str) -> String {
    let url = format!("http://{}", server.addr);
    let mut knowledge = KnowledgeServiceClient::connect(url).await.unwrap();
    let request = CreatePersonRequest {
        id: id(),
        name: name.into(),
        ..CreatePersonRequest::default()
    };
    let reply = knowledge.create_person(request).await.unwrap();
    reply.into_inner().person.unwrap().id
}

async fn set_person(focus: &mut Focus, id: &str, who: Option<&str>) -> Result<Action, Status> {
    let request = SetActionPersonRequest {
        id: id.into(),
        person_id: who.map(Into::into),
    };
    let reply = focus.set_action_person(request).await?;
    Ok(reply.into_inner().action.unwrap())
}

fn refused(result: Result<Action, Status>) -> (Code, String) {
    let status = result.expect_err("the server refuses it");
    let field = status.message().split(':').next().unwrap_or_default();
    (status.code(), field.to_owned())
}

async fn listed(focus: &mut Focus) -> Vec<Action> {
    let request = ListActionsRequest {
        from: TODAY.into(),
        to: TOMORROW.into(),
    };
    let reply = focus.list_actions(request).await.unwrap();
    reply.into_inner().actions
}

/// Moves, drops, reopens, and completes `action`, and returns it after each.
async fn through_every_state(focus: &mut Focus, action: &Action) -> Vec<Action> {
    let id = || action.id.clone();
    let to_tomorrow = RescheduleActionRequest {
        id: id(),
        to: TOMORROW.into(),
        today: TODAY.into(),
    };
    let on = || TODAY.to_owned();
    let moved = focus.reschedule_action(to_tomorrow).await.unwrap();
    let request = DropActionRequest { id: id(), on: on() };
    let dropped = focus.drop_action(request).await.unwrap();
    let request = ReopenActionRequest { id: id() };
    let reopened = focus.reopen_action(request).await.unwrap();
    let request = CompleteActionRequest { id: id(), on: on() };
    let done = focus.complete_action(request).await.unwrap();
    vec![
        moved.into_inner().action.unwrap(),
        dropped.into_inner().action.unwrap(),
        reopened.into_inner().action.unwrap(),
        done.into_inner().action.unwrap(),
    ]
}

#[tokio::test]
async fn an_action_keeps_its_note_until_it_is_cleared() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(&server).await;
    let call = create(&mut focus, "Call Priya").await;
    assert_eq!(call.note, "");

    let noted = set_note(&mut focus, &call.id, "  Ask about:\n- pricing\n- dates \n").await;

    let expected = Action {
        note: "Ask about:\n- pricing\n- dates".into(),
        ..call.clone()
    };
    assert_eq!(noted.unwrap(), expected);
    for action in through_every_state(&mut focus, &call).await {
        assert_eq!(action.note, expected.note, "{action:?}");
    }
    let done = listed(&mut focus).await.remove(0);
    assert_eq!(done.note, expected.note);
    let cleared = set_note(&mut focus, &call.id, " \n").await.unwrap();
    assert_eq!(cleared.note, "", "also when it is done");

    for (id, code) in [("nope", Code::InvalidArgument), (&id(), Code::NotFound)] {
        let status = set_note(&mut focus, id, "x").await.unwrap_err();
        assert_eq!(status.code(), code);
        assert!(status.message().starts_with("id: "), "{status:?}");
    }
}

#[tokio::test]
async fn an_action_keeps_the_person_it_is_about_until_another_is_chosen() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(&server).await;
    let priya = create_person(&server, "Priya Nair").await;
    let omar = create_person(&server, "Omar").await;
    let request = CreateActionRequest {
        id: id(),
        title: "Write about pricing".into(),
        do_date: TODAY.into(),
        priority: Priority::P2.into(),
        person_id: Some(priya.clone()),
        ..CreateActionRequest::default()
    };

    let created = focus.create_action(request.clone()).await.unwrap();

    let write = created.into_inner().action.unwrap();
    assert_eq!(write.person_id.as_ref(), Some(&priya));
    let retry = focus.create_action(request.clone()).await.unwrap();
    assert_eq!(retry.into_inner().action.as_ref(), Some(&write));
    let other = CreateActionRequest {
        person_id: Some(omar.clone()),
        ..request.clone()
    };
    let taken = focus.create_action(other).await.unwrap_err();
    assert_eq!(taken.code(), Code::AlreadyExists);
    for action in through_every_state(&mut focus, &write).await {
        assert_eq!(action.person_id.as_ref(), Some(&priya), "{action:?}");
    }
    let changed = set_person(&mut focus, &write.id, Some(&omar)).await;
    assert_eq!(changed.unwrap().person_id, Some(omar));

    let unknown = CreateActionRequest {
        id: id(),
        person_id: Some(id()),
        ..request
    };
    let status = focus.create_action(unknown).await.unwrap_err();
    assert_eq!(status.code(), Code::NotFound);
    assert!(status.message().starts_with("person_id: "), "{status:?}");
    let not_found = |field: &str| (Code::NotFound, field.to_owned());
    let result = set_person(&mut focus, &write.id, Some(&id())).await;
    assert_eq!(refused(result), not_found("person_id"));
    let result = set_person(&mut focus, &id(), Some(&priya)).await;
    assert_eq!(refused(result), not_found("id"));

    let cleared = set_person(&mut focus, &write.id, None).await.unwrap();
    assert_eq!(cleared.person_id, None);
    assert_eq!(listed(&mut focus).await, [cleared]);
}
