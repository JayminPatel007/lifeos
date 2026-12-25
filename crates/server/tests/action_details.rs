//! What an Action holds beside its plan, through the real `server` binary and
//! the gRPC client.

mod common;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::knowledge_service_client::KnowledgeServiceClient;
use proto::lifeos::v1::{
    Action, CompleteActionRequest, CreateActionRequest, CreatePersonRequest, DropActionRequest,
    ListActionsRequest, ListFocusRequest, Priority, ReopenActionRequest, RescheduleActionRequest,
    SetActionDeadlineRequest, SetActionNoteRequest, SetActionPersonRequest,
    SetActionWaitingRequest,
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

async fn set_waiting(focus: &mut Focus, id: &str, since: Option<&str>) -> Result<Action, Status> {
    let request = SetActionWaitingRequest {
        id: id.into(),
        since: since.map(Into::into),
    };
    let reply = focus.set_action_waiting(request).await?;
    Ok(reply.into_inner().action.unwrap())
}

async fn set_deadline(focus: &mut Focus, id: &str, day: Option<&str>) -> Result<Action, Status> {
    let request = SetActionDeadlineRequest {
        id: id.into(),
        deadline: day.map(Into::into),
    };
    let reply = focus.set_action_deadline(request).await?;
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

#[tokio::test]
async fn an_action_that_waits_leaves_the_day_for_the_waiting_list() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(&server).await;
    let ask = create(&mut focus, "Hear from the landlord").await;
    let mine = create(&mut focus, "Buy milk").await;
    assert_eq!(ask.waiting_since, None);

    let waiting = set_waiting(&mut focus, &ask.id, Some(TOMORROW)).await;
    assert_eq!(waiting.unwrap().waiting_since.as_deref(), Some(TOMORROW));
    let waiting = set_waiting(&mut focus, &ask.id, Some(TODAY)).await.unwrap();
    assert_eq!(waiting.waiting_since.as_deref(), Some(TODAY));

    // A week later it is not overdue, and a week before its Do Date it is there.
    for day in ["2027-01-18", "2027-01-04"] {
        let request = ListFocusRequest { today: day.into() };
        let listed = focus.list_focus(request).await.unwrap().into_inner();
        assert_eq!(listed.waiting, std::slice::from_ref(&waiting), "{day}");
        let open = listed.open.into_iter().map(|item| item.action.unwrap().id);
        let expected = (day > TODAY).then(|| mine.id.clone());
        assert_eq!(open.collect::<Vec<_>>(), Vec::from_iter(expected), "{day}");
    }
    let states = through_every_state(&mut focus, &ask).await;
    let since: Vec<_> = states.iter().map(|a| a.waiting_since.as_deref()).collect();
    assert_eq!(since, [Some(TODAY), None, Some(TODAY), None]);

    let result = set_waiting(&mut focus, &ask.id, Some(TODAY)).await;
    assert_eq!(result.unwrap_err().code(), Code::FailedPrecondition);
    let result = set_waiting(&mut focus, &mine.id, Some("soon")).await;
    assert_eq!(refused(result), (Code::InvalidArgument, "since".into()));
    let result = set_waiting(&mut focus, &id(), None).await;
    assert_eq!(refused(result), (Code::NotFound, "id".into()));

    set_waiting(&mut focus, &mine.id, Some(TODAY))
        .await
        .unwrap();
    let ended = set_waiting(&mut focus, &mine.id, None).await.unwrap();
    assert_eq!(ended, mine);
}

#[tokio::test]
async fn an_action_can_be_created_with_its_time_and_deadline() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(&server).await;
    let request = CreateActionRequest {
        id: id(),
        title: "Call the bank".into(),
        do_date: TODAY.into(),
        priority: Priority::P2.into(),
        time: Some("15:30".into()),
        deadline: Some("2027-01-31".into()),
        ..CreateActionRequest::default()
    };
    for _ in ["the first", "a retry"] {
        let reply = focus.create_action(request.clone()).await.unwrap();
        let action = reply.into_inner().action.unwrap();
        assert_eq!(action.time.as_deref(), Some("15:30"));
        assert_eq!(action.deadline.as_deref(), Some("2027-01-31"));
    }
    let wrong_time = CreateActionRequest {
        id: id(),
        time: Some("25:00".into()),
        ..request.clone()
    };
    let wrong_deadline = CreateActionRequest {
        id: id(),
        deadline: Some("2027-02-29".into()),
        ..request
    };
    for (wrong, field) in [(wrong_time, "time"), (wrong_deadline, "deadline")] {
        let result = focus.create_action(wrong).await;
        let result = result.map(|reply| reply.into_inner().action.unwrap());
        assert_eq!(refused(result), (Code::InvalidArgument, field.into()));
    }
}

#[tokio::test]
async fn an_action_keeps_its_deadline_until_it_is_cleared() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(&server).await;
    let tax = create(&mut focus, "Send the tax return").await;
    assert_eq!(tax.deadline, None);

    let set = set_deadline(&mut focus, &tax.id, Some(TODAY))
        .await
        .unwrap();

    let expected = Action {
        deadline: Some(TODAY.into()),
        ..tax.clone()
    };
    assert_eq!(set, expected);
    // The first move takes it past its deadline.
    for action in through_every_state(&mut focus, &tax).await {
        assert_eq!(action.deadline, expected.deadline, "{action:?}");
    }
    let cleared = set_deadline(&mut focus, &tax.id, None).await.unwrap();
    assert_eq!(cleared.deadline, None);

    let result = set_deadline(&mut focus, &tax.id, Some("2027-02-29")).await;
    assert_eq!(refused(result), (Code::InvalidArgument, "deadline".into()));
    let result = set_deadline(&mut focus, &id(), Some(TODAY)).await;
    assert_eq!(refused(result), (Code::NotFound, "id".into()));
}
