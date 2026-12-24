//! What an Action holds beside its plan, through the real `server` binary and
//! the gRPC client.

mod common;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::{
    Action, CompleteActionRequest, CreateActionRequest, DropActionRequest, ListActionsRequest,
    Priority, ReopenActionRequest, RescheduleActionRequest, SetActionNoteRequest,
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
