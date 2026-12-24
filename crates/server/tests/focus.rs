//! FocusService through the real `server` binary and the gRPC client only.

mod common;

use std::net::SocketAddr;

use common::{ServerProcess, TestDatabase, create_projects};
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::{
    Action, CompleteActionRequest, CreateActionRequest, LinkActionRequest, ListFocusRequest,
    ListFocusResponse, Priority, ReopenActionRequest, RescheduleActionRequest,
    SetActionTimeRequest, Timing,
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
            dropped_on: None,
            passed_days: vec![],
            project_id: None,
            routine_id: None,
            topic_ids: vec![],
            time: None,
            neurobit_id: None,
            ..Action::default()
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
    let [shoes] = create_projects(server.addr, &["Buy running shoes"])
        .await
        .try_into()
        .unwrap();
    create(
        &mut focus,
        linked(request("Order shoes", TODAY, Priority::Urgent), &shoes),
    )
    .await;
    create(&mut focus, request("Book flights", TOMORROW, Priority::P3)).await;
    let before = list(&mut focus, TODAY).await;
    drop(server);

    let server = ServerProcess::start(&db.url());
    let after = list(&mut connect(server.addr).await, TODAY).await;

    assert_eq!(before.open.len(), 2);
    assert_eq!(before.project_titles.len(), 1);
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
        (
            CreateActionRequest {
                project_id: Some("not-a-uuid".into()),
                ..valid.clone()
            },
            "project_id: ",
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

#[tokio::test]
async fn a_rescheduled_action_leaves_today_and_shows_on_its_new_day() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let coffee = create(&mut focus, request("Buy coffee", TODAY, Priority::Quick)).await;
    create(&mut focus, request("Call bank", TODAY, Priority::Urgent)).await;

    let moved = reschedule(&mut focus, &coffee.id, TOMORROW).await;

    assert_eq!(
        moved,
        Action {
            do_date: TOMORROW.into(),
            ..coffee
        }
    );
    assert_eq!(
        open_rows(&list(&mut focus, TODAY).await),
        [("Call bank".to_owned(), Timing::Today)]
    );
    assert_eq!(
        open_rows(&list(&mut focus, TOMORROW).await),
        [
            ("Call bank".to_owned(), Timing::Backlog),
            ("Buy coffee".to_owned(), Timing::Today),
        ]
    );
}

#[tokio::test]
async fn rescheduling_a_backlog_action_to_today_clears_its_backlog_timing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let receipts = create(
        &mut focus,
        request("File receipts", YESTERDAY, Priority::P2),
    )
    .await;

    reschedule(&mut focus, &receipts.id, TODAY).await;

    assert_eq!(
        open_rows(&list(&mut focus, TODAY).await),
        [("File receipts".to_owned(), Timing::Today)]
    );
}

#[tokio::test]
async fn repeating_a_reschedule_succeeds_and_changes_nothing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let coffee = create(&mut focus, request("Buy coffee", TODAY, Priority::Quick)).await;

    let first = reschedule(&mut focus, &coffee.id, TOMORROW).await;
    let second = reschedule(&mut focus, &coffee.id, TOMORROW).await;

    assert_eq!(second, first);
    assert_eq!(
        open_rows(&list(&mut focus, TOMORROW).await),
        [("Buy coffee".to_owned(), Timing::Today)]
    );
}

#[tokio::test]
async fn rescheduling_an_unknown_id_is_not_found() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;

    let status = focus
        .reschedule_action(RescheduleActionRequest {
            id: Uuid::now_v7().to_string(),
            to: TOMORROW.into(),
            today: TODAY.into(),
        })
        .await
        .unwrap_err();

    assert_eq!(status.code(), Code::NotFound, "{status:?}");
}

#[tokio::test]
async fn bad_reschedule_fields_are_invalid_argument_naming_the_field() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let coffee = create(&mut focus, request("Buy coffee", TODAY, Priority::Quick)).await;

    let cases = [
        (coffee.id.as_str(), "2027-13-40", "to: "),
        (coffee.id.as_str(), "", "to: "),
        (coffee.id.as_str(), "2027-1-12", "to: "),
        ("not-a-uuid", TOMORROW, "id: "),
    ];
    for (id, to, message_start) in cases {
        let status = focus
            .reschedule_action(RescheduleActionRequest {
                id: id.into(),
                to: to.into(),
                today: TODAY.into(),
            })
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::InvalidArgument, "{id:?} {to:?}");
        assert!(
            status.message().starts_with(message_start),
            "{:?} does not start with {message_start:?}",
            status.message()
        );
    }

    let without_today = RescheduleActionRequest {
        id: coffee.id.clone(),
        to: TOMORROW.into(),
        today: String::new(),
    };
    let status = focus.reschedule_action(without_today).await.unwrap_err();
    assert_eq!(status.code(), Code::InvalidArgument);
    assert!(status.message().starts_with("today: "), "{status:?}");

    assert_eq!(
        open_rows(&list(&mut focus, TODAY).await),
        [("Buy coffee".to_owned(), Timing::Today)]
    );
}

#[tokio::test]
async fn rescheduling_a_done_action_is_failed_precondition_and_keeps_it_done() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let bank = create(&mut focus, request("Call bank", TODAY, Priority::Urgent)).await;
    let done = complete(&mut focus, &bank.id, TODAY).await;

    let status = focus
        .reschedule_action(RescheduleActionRequest {
            id: bank.id.clone(),
            to: TOMORROW.into(),
            today: TODAY.into(),
        })
        .await
        .unwrap_err();

    assert_eq!(status.code(), Code::FailedPrecondition, "{status:?}");
    assert_eq!(list(&mut focus, TODAY).await.completed_today, [done]);
}

#[tokio::test]
async fn a_completed_action_leaves_the_open_list_for_completed_today() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let bank = create(&mut focus, request("Call bank", TODAY, Priority::Urgent)).await;
    create(&mut focus, request("Buy coffee", TODAY, Priority::Quick)).await;

    let done = complete(&mut focus, &bank.id, TODAY).await;

    assert_eq!(
        done,
        Action {
            completed_on: Some(TODAY.into()),
            ..bank
        }
    );
    let view = list(&mut focus, TODAY).await;
    assert_eq!(open_rows(&view), [("Buy coffee".to_owned(), Timing::Today)]);
    assert_eq!(view.completed_today, [done]);
}

#[tokio::test]
async fn completing_twice_stores_one_completion_with_the_first_date() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let bank = create(&mut focus, request("Call bank", TODAY, Priority::Urgent)).await;

    let first = complete(&mut focus, &bank.id, TODAY).await;
    let second = complete(&mut focus, &bank.id, TOMORROW).await;

    assert_eq!(first.completed_on.as_deref(), Some(TODAY));
    assert_eq!(second, first);
    assert_eq!(list(&mut focus, TODAY).await.completed_today, [first]);
    let tomorrow = list(&mut focus, TOMORROW).await;
    assert!(tomorrow.open.is_empty(), "{tomorrow:?}");
    assert!(tomorrow.completed_today.is_empty(), "{tomorrow:?}");
}

#[tokio::test]
async fn an_action_completed_on_another_day_is_not_in_todays_completed_list() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let receipts = create(
        &mut focus,
        request("File receipts", YESTERDAY, Priority::P2),
    )
    .await;

    let done = complete(&mut focus, &receipts.id, YESTERDAY).await;

    let today = list(&mut focus, TODAY).await;
    assert!(today.open.is_empty(), "{today:?}");
    assert!(today.completed_today.is_empty(), "{today:?}");
    assert_eq!(list(&mut focus, YESTERDAY).await.completed_today, [done]);
}

#[tokio::test]
async fn a_reopened_action_is_open_again_on_its_do_date() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let receipts = create(
        &mut focus,
        request("File receipts", YESTERDAY, Priority::P2),
    )
    .await;
    complete(&mut focus, &receipts.id, TODAY).await;

    let reopened = reopen(&mut focus, &receipts.id).await;

    assert_eq!(reopened, receipts);
    let view = list(&mut focus, TODAY).await;
    assert_eq!(
        open_rows(&view),
        [("File receipts".to_owned(), Timing::Backlog)]
    );
    assert!(view.completed_today.is_empty(), "{view:?}");
}

#[tokio::test]
async fn reopening_an_open_action_succeeds_and_changes_nothing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let coffee = create(&mut focus, request("Buy coffee", TODAY, Priority::Quick)).await;
    let before = list(&mut focus, TODAY).await;

    let reopened = reopen(&mut focus, &coffee.id).await;

    assert_eq!(reopened, coffee);
    assert_eq!(list(&mut focus, TODAY).await, before);
}

#[tokio::test]
async fn completing_or_reopening_an_unknown_id_is_not_found() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let id = Uuid::now_v7().to_string();

    let completed = focus
        .complete_action(CompleteActionRequest {
            id: id.clone(),
            on: TODAY.into(),
        })
        .await
        .unwrap_err();
    let reopened = focus
        .reopen_action(ReopenActionRequest { id })
        .await
        .unwrap_err();

    assert_eq!(completed.code(), Code::NotFound, "{completed:?}");
    assert_eq!(reopened.code(), Code::NotFound, "{reopened:?}");
}

#[tokio::test]
async fn bad_complete_and_reopen_fields_are_invalid_argument_naming_the_field() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let coffee = create(&mut focus, request("Buy coffee", TODAY, Priority::Quick)).await;

    let completes = [
        (coffee.id.as_str(), "2027-13-40", "on: "),
        (coffee.id.as_str(), "", "on: "),
        (coffee.id.as_str(), "2027-1-11", "on: "),
        ("not-a-uuid", TODAY, "id: "),
    ];
    for (id, on, message_start) in completes {
        let status = focus
            .complete_action(CompleteActionRequest {
                id: id.into(),
                on: on.into(),
            })
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::InvalidArgument, "{id:?} {on:?}");
        assert!(
            status.message().starts_with(message_start),
            "{:?} does not start with {message_start:?}",
            status.message()
        );
    }
    let status = focus
        .reopen_action(ReopenActionRequest {
            id: "not-a-uuid".into(),
        })
        .await
        .unwrap_err();
    assert_eq!(status.code(), Code::InvalidArgument, "{status:?}");
    assert!(status.message().starts_with("id: "), "{status:?}");

    let view = list(&mut focus, TODAY).await;
    assert_eq!(open_rows(&view), [("Buy coffee".to_owned(), Timing::Today)]);
    assert!(view.completed_today.is_empty(), "{view:?}");
}

#[tokio::test]
async fn a_create_with_an_unknown_project_is_not_found_and_stores_nothing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let unknown = Uuid::now_v7().to_string();

    let status = focus
        .create_action(linked(
            request("Order shoes", TODAY, Priority::P1),
            &unknown,
        ))
        .await
        .unwrap_err();

    assert_eq!(status.code(), Code::NotFound, "{status:?}");
    assert!(status.message().starts_with("project_id: "), "{status:?}");
    assert!(list(&mut focus, TODAY).await.open.is_empty());
}

#[tokio::test]
async fn linked_actions_list_with_their_project_titles() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let [shoes, plan] = create_projects(server.addr, &["Buy running shoes", "Couch-to-10K plan"])
        .await
        .try_into()
        .unwrap();
    let order = create(
        &mut focus,
        linked(request("Order shoes", TODAY, Priority::P1), &shoes),
    )
    .await;
    let week = create(
        &mut focus,
        linked(request("Plan week one", YESTERDAY, Priority::P2), &plan),
    )
    .await;
    create(&mut focus, request("Call bank", TODAY, Priority::Urgent)).await;
    complete(&mut focus, &week.id, TODAY).await;

    let view = list(&mut focus, TODAY).await;

    assert_eq!(order.project_id.as_deref(), Some(shoes.as_str()));
    assert_eq!(
        project_rows(&view),
        [
            ("Call bank".to_owned(), None),
            (
                "Order shoes".to_owned(),
                Some("Buy running shoes".to_owned())
            ),
            (
                "Plan week one".to_owned(),
                Some("Couch-to-10K plan".to_owned())
            ),
        ]
    );
    assert_eq!(view.project_titles.len(), 2, "{view:?}");
}

#[tokio::test]
async fn link_action_sets_changes_and_clears_the_project() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let [shoes, plan] = create_projects(server.addr, &["Buy running shoes", "Couch-to-10K plan"])
        .await
        .try_into()
        .unwrap();
    let order = create(&mut focus, request("Order shoes", TODAY, Priority::P1)).await;

    let first = link(&mut focus, &order.id, Some(&shoes)).await;
    let again = link(&mut focus, &order.id, Some(&shoes)).await;
    assert_eq!(
        first,
        Action {
            project_id: Some(shoes.clone()),
            ..order.clone()
        }
    );
    assert_eq!(again, first);
    assert_eq!(
        project_rows(&list(&mut focus, TODAY).await),
        [(
            "Order shoes".to_owned(),
            Some("Buy running shoes".to_owned())
        )]
    );

    link(&mut focus, &order.id, Some(&plan)).await;
    assert_eq!(
        project_rows(&list(&mut focus, TODAY).await),
        [(
            "Order shoes".to_owned(),
            Some("Couch-to-10K plan".to_owned())
        )]
    );

    let cleared = link(&mut focus, &order.id, None).await;
    assert_eq!(cleared, order);
    let view = list(&mut focus, TODAY).await;
    assert_eq!(project_rows(&view), [("Order shoes".to_owned(), None)]);
    assert!(view.project_titles.is_empty(), "{view:?}");
}

#[tokio::test]
async fn a_done_action_can_be_linked_and_stays_done() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let [shoes] = create_projects(server.addr, &["Buy running shoes"])
        .await
        .try_into()
        .unwrap();
    let order = create(&mut focus, request("Order shoes", TODAY, Priority::P1)).await;
    let done = complete(&mut focus, &order.id, TODAY).await;

    let linked = link(&mut focus, &order.id, Some(&shoes)).await;

    assert_eq!(
        linked,
        Action {
            project_id: Some(shoes),
            ..done
        }
    );
    assert_eq!(list(&mut focus, TODAY).await.completed_today, [linked]);
}

#[tokio::test]
async fn linking_an_unknown_action_or_project_is_not_found_and_changes_nothing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let [shoes] = create_projects(server.addr, &["Buy running shoes"])
        .await
        .try_into()
        .unwrap();
    let order = create(
        &mut focus,
        linked(request("Order shoes", TODAY, Priority::P1), &shoes),
    )
    .await;
    let before = list(&mut focus, TODAY).await;

    let unknown_project = focus
        .link_action(LinkActionRequest {
            id: order.id.clone(),
            project_id: Some(Uuid::now_v7().to_string()),
        })
        .await
        .unwrap_err();
    let unknown_action = focus
        .link_action(LinkActionRequest {
            id: Uuid::now_v7().to_string(),
            project_id: Some(shoes),
        })
        .await
        .unwrap_err();

    assert_eq!(
        unknown_project.code(),
        Code::NotFound,
        "{unknown_project:?}"
    );
    assert!(
        unknown_project.message().starts_with("project_id: "),
        "{unknown_project:?}"
    );
    assert_eq!(unknown_action.code(), Code::NotFound, "{unknown_action:?}");
    assert!(
        unknown_action.message().starts_with("id: "),
        "{unknown_action:?}"
    );
    assert_eq!(list(&mut focus, TODAY).await, before);
}

#[tokio::test]
async fn bad_link_fields_are_invalid_argument_naming_the_field() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let order = create(&mut focus, request("Order shoes", TODAY, Priority::P1)).await;

    for (req, message_start) in [
        (
            LinkActionRequest {
                id: "not-a-uuid".into(),
                project_id: None,
            },
            "id: ",
        ),
        (
            LinkActionRequest {
                id: order.id.clone(),
                project_id: Some(String::new()),
            },
            "project_id: ",
        ),
    ] {
        let status = focus.link_action(req.clone()).await.unwrap_err();
        assert_eq!(status.code(), Code::InvalidArgument, "{req:?}");
        assert!(status.message().starts_with(message_start), "{status:?}");
    }
}

#[tokio::test]
async fn a_retried_create_with_a_different_project_is_already_exists() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let [shoes, plan] = create_projects(server.addr, &["Buy running shoes", "Couch-to-10K plan"])
        .await
        .try_into()
        .unwrap();
    let original = linked(request("Order shoes", TODAY, Priority::P1), &shoes);
    let stored = create(&mut focus, original.clone()).await;

    assert_eq!(create(&mut focus, original.clone()).await, stored);
    for project_id in [Some(plan), None] {
        let retry = CreateActionRequest {
            project_id,
            ..original.clone()
        };
        let status = focus.create_action(retry.clone()).await.unwrap_err();
        assert_eq!(status.code(), Code::AlreadyExists, "{retry:?}");
    }
    assert_eq!(
        project_rows(&list(&mut focus, TODAY).await),
        [(
            "Order shoes".to_owned(),
            Some("Buy running shoes".to_owned())
        )]
    );
}

fn request(title: &str, do_date: &str, priority: Priority) -> CreateActionRequest {
    CreateActionRequest {
        id: Uuid::now_v7().to_string(),
        title: title.into(),
        do_date: do_date.into(),
        priority: priority.into(),
        project_id: None,
        ..CreateActionRequest::default()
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

async fn reschedule(focus: &mut FocusServiceClient<Channel>, id: &str, to: &str) -> Action {
    focus
        .reschedule_action(RescheduleActionRequest {
            id: id.into(),
            to: to.into(),
            today: TODAY.into(),
        })
        .await
        .expect("RescheduleAction succeeds")
        .into_inner()
        .action
        .expect("RescheduleAction returns the Action")
}

async fn complete(focus: &mut FocusServiceClient<Channel>, id: &str, on: &str) -> Action {
    focus
        .complete_action(CompleteActionRequest {
            id: id.into(),
            on: on.into(),
        })
        .await
        .expect("CompleteAction succeeds")
        .into_inner()
        .action
        .expect("CompleteAction returns the Action")
}

async fn reopen(focus: &mut FocusServiceClient<Channel>, id: &str) -> Action {
    focus
        .reopen_action(ReopenActionRequest { id: id.into() })
        .await
        .expect("ReopenAction succeeds")
        .into_inner()
        .action
        .expect("ReopenAction returns the Action")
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

fn linked(req: CreateActionRequest, project_id: &str) -> CreateActionRequest {
    CreateActionRequest {
        project_id: Some(project_id.into()),
        ..req
    }
}

async fn link(
    focus: &mut FocusServiceClient<Channel>,
    id: &str,
    project_id: Option<&str>,
) -> Action {
    focus
        .link_action(LinkActionRequest {
            id: id.into(),
            project_id: project_id.map(Into::into),
        })
        .await
        .expect("LinkAction succeeds")
        .into_inner()
        .action
        .expect("LinkAction returns the Action")
}

/// Each open, then each completed Action's title, with the title of the
/// Project it links to.
fn project_rows(view: &ListFocusResponse) -> Vec<(String, Option<String>)> {
    let open = view
        .open
        .iter()
        .map(|row| row.action.as_ref().expect("each open row has an Action"));
    open.chain(&view.completed_today)
        .map(|action| {
            let project = action.project_id.as_ref().map(|id| {
                view.project_titles
                    .get(id)
                    .expect("a linked Action has its project title")
                    .clone()
            });
            (action.title.clone(), project)
        })
        .collect()
}

#[tokio::test]
async fn an_action_keeps_its_time_through_a_move_until_it_is_cleared() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut focus = connect(server.addr).await;
    let dentist = create(&mut focus, request("Ring the dentist", TODAY, Priority::P2)).await;
    let set = |time: Option<&str>| SetActionTimeRequest {
        id: dentist.id.clone(),
        time: time.map(str::to_owned),
    };

    let timed = focus.set_action_time(set(Some("15:30"))).await.unwrap();
    assert_eq!(
        timed.into_inner().action.unwrap().time.as_deref(),
        Some("15:30")
    );
    let moved = reschedule(&mut focus, &dentist.id, TOMORROW).await;
    assert_eq!(moved.time.as_deref(), Some("15:30"));
    let listed = list(&mut focus, TOMORROW).await;
    assert_eq!(listed.open[0].action.as_ref(), Some(&moved));

    let status = focus
        .set_action_time(set(Some("3:30 pm")))
        .await
        .unwrap_err();
    assert_eq!(status.code(), Code::InvalidArgument);
    assert!(status.message().starts_with("time: "), "{status:?}");

    let cleared = focus.set_action_time(set(None)).await.unwrap();
    assert_eq!(cleared.into_inner().action.unwrap().time, None);
}
