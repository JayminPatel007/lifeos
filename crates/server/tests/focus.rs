//! FocusService through the real `server` binary and the gRPC client only.

mod common;

use std::net::SocketAddr;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::{
    Action, CreateActionRequest, ListFocusRequest, ListFocusResponse, Priority, Timing,
};
use tonic::Code;
use tonic::transport::Channel;
use uuid::Uuid;

const YESTERDAY: &str = "2027-01-10";
const TODAY: &str = "2027-01-11";
const TOMORROW: &str = "2027-01-12";

#[tokio::test]
async fn list_focus_puts_backlog_before_today_and_leaves_out_tomorrow() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;

    // Created in an order that is neither the expected order nor its reverse.
    create(&mut focus, request("Plan the week", TODAY, Priority::P2)).await;
    create(&mut focus, request("Book flights", TOMORROW, Priority::P2)).await;
    create(
        &mut focus,
        request("File receipts", YESTERDAY, Priority::P2),
    )
    .await;

    let view = list(&mut focus, TODAY).await;

    assert_eq!(
        open_rows(&view),
        [
            ("File receipts".to_owned(), Timing::Backlog),
            ("Plan the week".to_owned(), Timing::Today),
        ]
    );
    assert!(view.completed_today.is_empty());
}

#[tokio::test]
async fn a_retried_create_returns_the_stored_action_and_stores_it_once() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let req = request("Call bank", TODAY, Priority::Urgent);

    let first = create(&mut focus, req.clone()).await;
    let second = create(&mut focus, req.clone()).await;

    assert_eq!(second, first);
    assert_eq!(
        first,
        Action {
            id: req.id.clone(),
            title: "Call bank".into(),
            do_date: TODAY.into(),
            priority: Priority::Urgent.into(),
            completed_on: None,
        }
    );
    let view = list(&mut focus, TODAY).await;
    assert_eq!(view.open.len(), 1);
    assert_eq!(view.open[0].action.as_ref(), Some(&first));
}

#[tokio::test]
async fn a_create_with_a_stored_id_and_different_fields_is_already_exists() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let original = request("Call bank", TODAY, Priority::Urgent);
    create(&mut focus, original.clone()).await;

    for conflicting in [
        CreateActionRequest {
            title: "Call the bank".into(),
            ..original.clone()
        },
        CreateActionRequest {
            do_date: TOMORROW.into(),
            ..original.clone()
        },
        CreateActionRequest {
            priority: Priority::P1.into(),
            ..original.clone()
        },
    ] {
        let status = focus.create_action(conflicting.clone()).await.unwrap_err();
        assert_eq!(status.code(), Code::AlreadyExists, "{conflicting:?}");
    }

    assert_eq!(
        open_rows(&list(&mut focus, TODAY).await),
        [("Call bank".to_owned(), Timing::Today)]
    );
}

#[tokio::test]
async fn actions_survive_a_server_restart() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    create(
        &mut focus,
        request("File receipts", YESTERDAY, Priority::P1),
    )
    .await;
    create(&mut focus, request("Call bank", TODAY, Priority::Urgent)).await;
    create(&mut focus, request("Book flights", TOMORROW, Priority::P3)).await;
    let before = list(&mut focus, TODAY).await;
    drop(server);

    let server = ServerProcess::start(&db.url());
    let after = list(&mut connect(server.addr).await, TODAY).await;

    assert_eq!(before.open.len(), 2);
    assert_eq!(after, before);
}

#[tokio::test]
async fn bad_create_fields_are_invalid_argument_naming_the_field() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let valid = request("Call bank", TODAY, Priority::Urgent);

    let cases = [
        (
            CreateActionRequest {
                title: "   ".into(),
                ..valid.clone()
            },
            "title: Title is required",
        ),
        (
            CreateActionRequest {
                title: "x".repeat(201),
                ..valid.clone()
            },
            "title: ",
        ),
        (
            CreateActionRequest {
                id: "not-a-uuid".into(),
                ..valid.clone()
            },
            "id: ",
        ),
        (
            CreateActionRequest {
                do_date: "2027-13-40".into(),
                ..valid.clone()
            },
            "do_date: ",
        ),
        (
            CreateActionRequest {
                do_date: "2027-1-11".into(),
                ..valid.clone()
            },
            "do_date: ",
        ),
        (
            CreateActionRequest {
                priority: Priority::Unspecified.into(),
                ..valid.clone()
            },
            "priority: ",
        ),
        (
            CreateActionRequest {
                priority: 99,
                ..valid.clone()
            },
            "priority: ",
        ),
    ];
    for (req, message_start) in cases {
        let status = focus.create_action(req.clone()).await.unwrap_err();
        assert_eq!(status.code(), Code::InvalidArgument, "{req:?}");
        assert!(
            status.message().starts_with(message_start),
            "{:?} does not start with {message_start:?}",
            status.message()
        );
    }

    assert!(list(&mut focus, TODAY).await.open.is_empty());
}

#[tokio::test]
async fn a_bad_today_is_invalid_argument_naming_the_field() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;

    for today in ["", "tomorrow", "2027-02-30"] {
        let status = focus
            .list_focus(ListFocusRequest {
                today: today.into(),
            })
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::InvalidArgument, "{today:?}");
        assert!(status.message().starts_with("today: "), "{status:?}");
    }
}

fn request(title: &str, do_date: &str, priority: Priority) -> CreateActionRequest {
    CreateActionRequest {
        id: Uuid::now_v7().to_string(),
        title: title.into(),
        do_date: do_date.into(),
        priority: priority.into(),
    }
}

async fn connect(addr: SocketAddr) -> FocusServiceClient<Channel> {
    FocusServiceClient::connect(format!("http://{addr}"))
        .await
        .expect("connect to server")
}

async fn create(focus: &mut FocusServiceClient<Channel>, req: CreateActionRequest) -> Action {
    focus
        .create_action(req)
        .await
        .expect("CreateAction succeeds")
        .into_inner()
        .action
        .expect("CreateAction returns the Action")
}

async fn list(focus: &mut FocusServiceClient<Channel>, today: &str) -> ListFocusResponse {
    focus
        .list_focus(ListFocusRequest {
            today: today.into(),
        })
        .await
        .expect("ListFocus succeeds")
        .into_inner()
}

fn open_rows(view: &ListFocusResponse) -> Vec<(String, Timing)> {
    view.open
        .iter()
        .map(|row| {
            let action = row.action.as_ref().expect("each open row has an Action");
            (action.title.clone(), row.timing())
        })
        .collect()
}
