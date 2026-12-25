//! AlignmentService through the real `server` binary and the gRPC client only.

mod common;

use std::net::SocketAddr;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::{
    Activity, CompleteActionRequest, CreateActionRequest, CreateAspirationRequest,
    CreateGoalRequest, CreateProjectRequest, EditGoalRequest, EditProjectRequest,
    GetAspirationDashboardRequest, GetAspirationDashboardResponse, Goal, GoalStatus,
    LifeAspiration, ListActiveProjectsRequest, ListAlignmentRequest, ListAspirationsRequest,
    Priority, Project, ProjectStatus, SetGoalStatusRequest, SetProjectStatusRequest,
};
use tonic::Code;
use tonic::transport::Channel;
use uuid::Uuid;

type Client = AlignmentServiceClient<Channel>;

#[tokio::test]
async fn the_dashboard_shows_the_tree_in_target_order_and_asks_for_an_active_goal() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    let health = create_aspiration(&mut alignment, aspiration("Health that lasts")).await;
    let other = create_aspiration(&mut alignment, aspiration("Wealth")).await;

    // Created in an order that is neither target order nor its reverse.
    let run = create_goal(&mut alignment, goal(&health, "Run a 10K", "2027-06-30")).await;
    create_goal(&mut alignment, goal(&health, "Sleep 8 hours", "2027-03-31")).await;
    create_goal(&mut alignment, goal(&other, "Save 10%", "2027-01-31")).await;
    create_project(
        &mut alignment,
        project(&run, "Couch-to-10K plan", "2027-05-01"),
    )
    .await;
    create_project(
        &mut alignment,
        project(&run, "Buy running shoes", "2027-02-01"),
    )
    .await;

    let before = dashboard(&mut alignment, &health).await;

    assert_eq!(before.aspiration.as_ref(), Some(&health));
    assert_eq!(
        tree(&before),
        [
            ("Sleep 8 hours", GoalStatus::NotStarted, vec![]),
            (
                "Run a 10K",
                GoalStatus::NotStarted,
                vec!["Buy running shoes", "Couch-to-10K plan"]
            ),
        ]
    );
    assert!(before.needs_active_goal);

    let active = set_goal_status(&mut alignment, &run, GoalStatus::Active).await;
    assert_eq!(active.status(), GoalStatus::Active);
    let after = dashboard(&mut alignment, &health).await;

    assert_eq!(
        tree(&after),
        [
            ("Sleep 8 hours", GoalStatus::NotStarted, vec![]),
            (
                "Run a 10K",
                GoalStatus::Active,
                vec!["Buy running shoes", "Couch-to-10K plan"]
            ),
        ]
    );
    assert!(!after.needs_active_goal);
}

#[tokio::test]
async fn list_aspirations_returns_every_aspiration_oldest_first() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    let mut created = Vec::new();
    for title in ["Wealth", "Health that lasts", "Family first"] {
        created.push(create_aspiration(&mut alignment, aspiration(title)).await);
    }

    let listed = list_aspirations(&mut alignment).await;

    assert_eq!(listed, created);
    assert_eq!(
        created[1],
        LifeAspiration {
            id: created[1].id.clone(),
            title: "Health that lasts".into(),
            why: "To keep up with my kids".into(),
            activity: Activity::Active.into(),
        }
    );
}

#[tokio::test]
async fn a_parent_that_is_not_stored_is_not_found() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    let health = create_aspiration(&mut alignment, aspiration("Health that lasts")).await;
    let run = create_goal(&mut alignment, goal(&health, "Run a 10K", "2027-06-30")).await;
    let unknown = Uuid::now_v7().to_string();

    let status = alignment
        .create_goal(CreateGoalRequest {
            aspiration_id: unknown.clone(),
            ..goal(&health, "Swim a mile", "2027-06-30")
        })
        .await
        .unwrap_err();
    assert_eq!(status.code(), Code::NotFound, "{status:?}");
    assert!(
        status.message().starts_with("aspiration_id: "),
        "{status:?}"
    );

    let status = alignment
        .create_project(CreateProjectRequest {
            goal_id: unknown.clone(),
            ..project(&run, "Buy goggles", "2027-02-01")
        })
        .await
        .unwrap_err();
    assert_eq!(status.code(), Code::NotFound, "{status:?}");
    assert!(status.message().starts_with("goal_id: "), "{status:?}");

    let status = alignment
        .set_goal_status(SetGoalStatusRequest {
            goal_id: unknown.clone(),
            status: GoalStatus::Active.into(),
        })
        .await
        .unwrap_err();
    assert_eq!(status.code(), Code::NotFound, "{status:?}");

    let status = alignment
        .get_aspiration_dashboard(GetAspirationDashboardRequest {
            aspiration_id: unknown,
        })
        .await
        .unwrap_err();
    assert_eq!(status.code(), Code::NotFound, "{status:?}");

    assert_eq!(
        tree(&dashboard(&mut alignment, &health).await),
        [("Run a 10K", GoalStatus::NotStarted, vec![])]
    );
}

#[tokio::test]
async fn a_status_change_the_goal_does_not_allow_is_failed_precondition() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    let health = create_aspiration(&mut alignment, aspiration("Health that lasts")).await;
    let run = create_goal(&mut alignment, goal(&health, "Run a 10K", "2027-06-30")).await;

    let status = alignment
        .set_goal_status(SetGoalStatusRequest {
            goal_id: run.id.clone(),
            status: GoalStatus::Completed.into(),
        })
        .await
        .unwrap_err();
    assert_eq!(status.code(), Code::FailedPrecondition, "{status:?}");

    set_goal_status(&mut alignment, &run, GoalStatus::Active).await;
    set_goal_status(&mut alignment, &run, GoalStatus::Completed).await;
    let status = alignment
        .set_goal_status(SetGoalStatusRequest {
            goal_id: run.id.clone(),
            status: GoalStatus::NotStarted.into(),
        })
        .await
        .unwrap_err();
    assert_eq!(status.code(), Code::FailedPrecondition, "{status:?}");

    assert_eq!(
        tree(&dashboard(&mut alignment, &health).await),
        [("Run a 10K", GoalStatus::Completed, vec![])]
    );
}

#[tokio::test]
async fn retried_creates_and_status_changes_land_once() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    let health_req = aspiration("Health that lasts");
    let health = create_aspiration(&mut alignment, health_req.clone()).await;
    let run_req = goal(&health, "Run a 10K", "2027-06-30");
    let run = create_goal(&mut alignment, run_req.clone()).await;
    let shoes_req = project(&run, "Buy running shoes", "2027-02-01");
    let shoes = create_project(&mut alignment, shoes_req.clone()).await;
    let active = set_goal_status(&mut alignment, &run, GoalStatus::Active).await;

    assert_eq!(create_aspiration(&mut alignment, health_req).await, health);
    // A retry after the status change returns the stored, Active Goal.
    assert_eq!(create_goal(&mut alignment, run_req).await, active);
    assert_eq!(create_project(&mut alignment, shoes_req).await, shoes);
    assert_eq!(
        set_goal_status(&mut alignment, &run, GoalStatus::Active).await,
        active
    );

    assert_eq!(
        list_aspirations(&mut alignment).await,
        std::slice::from_ref(&health)
    );
    assert_eq!(
        tree(&dashboard(&mut alignment, &health).await),
        [("Run a 10K", GoalStatus::Active, vec!["Buy running shoes"])]
    );
}

#[tokio::test]
async fn a_create_with_a_stored_id_and_different_fields_is_already_exists() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    let health_req = aspiration("Health that lasts");
    let health = create_aspiration(&mut alignment, health_req.clone()).await;
    let wealth = create_aspiration(&mut alignment, aspiration("Wealth")).await;
    let run_req = goal(&health, "Run a 10K", "2027-06-30");
    let run = create_goal(&mut alignment, run_req.clone()).await;
    let save = create_goal(&mut alignment, goal(&wealth, "Save 10%", "2027-01-31")).await;
    let shoes_req = project(&run, "Buy running shoes", "2027-02-01");
    create_project(&mut alignment, shoes_req.clone()).await;

    for conflicting in [
        CreateAspirationRequest {
            title: "Health".into(),
            ..health_req.clone()
        },
        CreateAspirationRequest {
            why: "To feel good".into(),
            ..health_req.clone()
        },
    ] {
        let status = alignment
            .create_aspiration(conflicting.clone())
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::AlreadyExists, "{conflicting:?}");
    }
    for conflicting in [
        CreateGoalRequest {
            title: "Run a 5K".into(),
            ..run_req.clone()
        },
        CreateGoalRequest {
            target: "2027-07-01".into(),
            ..run_req.clone()
        },
        CreateGoalRequest {
            aspiration_id: wealth.id.clone(),
            ..run_req.clone()
        },
        // The taken id decides before the missing aspiration does.
        CreateGoalRequest {
            aspiration_id: Uuid::now_v7().to_string(),
            ..run_req.clone()
        },
    ] {
        let status = alignment
            .create_goal(conflicting.clone())
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::AlreadyExists, "{conflicting:?}");
    }
    for conflicting in [
        CreateProjectRequest {
            title: "Buy trail shoes".into(),
            ..shoes_req.clone()
        },
        CreateProjectRequest {
            target: "2027-02-02".into(),
            ..shoes_req.clone()
        },
        CreateProjectRequest {
            goal_id: save.id.clone(),
            ..shoes_req.clone()
        },
    ] {
        let status = alignment
            .create_project(conflicting.clone())
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::AlreadyExists, "{conflicting:?}");
    }

    assert_eq!(
        list_aspirations(&mut alignment).await,
        [health.clone(), wealth.clone()]
    );
    assert_eq!(
        tree(&dashboard(&mut alignment, &health).await),
        [(
            "Run a 10K",
            GoalStatus::NotStarted,
            vec!["Buy running shoes"]
        )]
    );
    assert_eq!(
        tree(&dashboard(&mut alignment, &wealth).await),
        [("Save 10%", GoalStatus::NotStarted, vec![])]
    );
}

#[tokio::test]
async fn the_tree_survives_a_server_restart() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    let health = create_aspiration(&mut alignment, aspiration("Health that lasts")).await;
    let run = create_goal(&mut alignment, goal(&health, "Run a 10K", "2027-06-30")).await;
    create_goal(&mut alignment, goal(&health, "Sleep 8 hours", "2027-03-31")).await;
    create_project(
        &mut alignment,
        project(&run, "Couch-to-10K plan", "2027-05-01"),
    )
    .await;
    create_project(
        &mut alignment,
        project(&run, "Buy running shoes", "2027-02-01"),
    )
    .await;
    set_goal_status(&mut alignment, &run, GoalStatus::Active).await;
    let listed_before = list_aspirations(&mut alignment).await;
    let before = dashboard(&mut alignment, &health).await;
    drop(server);

    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;

    assert_eq!(before.goals.len(), 2);
    assert_eq!(dashboard(&mut alignment, &health).await, before);
    assert_eq!(list_aspirations(&mut alignment).await, listed_before);
}

#[tokio::test]
async fn bad_fields_are_invalid_argument_naming_the_field() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    let health_req = aspiration("Health that lasts");
    let health = create_aspiration(&mut alignment, health_req.clone()).await;
    let run_req = goal(&health, "Run a 10K", "2027-06-30");
    let run = create_goal(&mut alignment, run_req.clone()).await;
    let shoes_req = project(&run, "Buy running shoes", "2027-02-01");
    let fresh = || Uuid::now_v7().to_string();

    let mut results = vec![
        (
            "title: Title is required",
            alignment
                .create_aspiration(CreateAspirationRequest {
                    id: fresh(),
                    title: "  ".into(),
                    ..health_req.clone()
                })
                .await
                .map(drop),
        ),
        (
            "id: ",
            alignment
                .create_aspiration(CreateAspirationRequest {
                    id: "not-a-uuid".into(),
                    ..health_req.clone()
                })
                .await
                .map(drop),
        ),
    ];
    for (start, req) in [
        (
            "id: ",
            CreateGoalRequest {
                id: "".into(),
                ..run_req.clone()
            },
        ),
        (
            "aspiration_id: ",
            CreateGoalRequest {
                id: fresh(),
                aspiration_id: "nope".into(),
                ..run_req.clone()
            },
        ),
        (
            "title: ",
            CreateGoalRequest {
                id: fresh(),
                title: "x".repeat(201),
                ..run_req.clone()
            },
        ),
        (
            "target: ",
            CreateGoalRequest {
                id: fresh(),
                target: "2027-02-30".into(),
                ..run_req.clone()
            },
        ),
    ] {
        results.push((start, alignment.create_goal(req).await.map(drop)));
    }
    for (start, req) in [
        (
            "goal_id: ",
            CreateProjectRequest {
                id: fresh(),
                goal_id: "nope".into(),
                ..shoes_req.clone()
            },
        ),
        (
            "target: ",
            CreateProjectRequest {
                id: fresh(),
                target: "2027-2-1".into(),
                ..shoes_req.clone()
            },
        ),
    ] {
        results.push((start, alignment.create_project(req).await.map(drop)));
    }
    for (start, req) in [
        (
            "status: ",
            SetGoalStatusRequest {
                goal_id: run.id.clone(),
                status: GoalStatus::Unspecified.into(),
            },
        ),
        (
            "status: ",
            SetGoalStatusRequest {
                goal_id: run.id.clone(),
                status: 99,
            },
        ),
        (
            "goal_id: ",
            SetGoalStatusRequest {
                goal_id: "nope".into(),
                status: GoalStatus::Active.into(),
            },
        ),
    ] {
        results.push((start, alignment.set_goal_status(req).await.map(drop)));
    }
    results.push((
        "aspiration_id: ",
        alignment
            .get_aspiration_dashboard(GetAspirationDashboardRequest {
                aspiration_id: "nope".into(),
            })
            .await
            .map(drop),
    ));

    for (message_start, result) in results {
        let status = result.expect_err(message_start);
        assert_eq!(status.code(), Code::InvalidArgument, "{status:?}");
        assert!(
            status.message().starts_with(message_start),
            "{:?} does not start with {message_start:?}",
            status.message()
        );
    }
    assert_eq!(
        list_aspirations(&mut alignment).await,
        std::slice::from_ref(&health)
    );
    assert_eq!(
        tree(&dashboard(&mut alignment, &health).await),
        [("Run a 10K", GoalStatus::NotStarted, vec![])]
    );
}

#[tokio::test]
async fn an_active_project_counts_its_open_actions_and_shows_when_it_has_none() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    let mut focus = FocusServiceClient::connect(format!("http://{}", server.addr))
        .await
        .expect("connect to server");
    let health = create_aspiration(&mut alignment, aspiration("Health that lasts")).await;
    let wealth = create_aspiration(&mut alignment, aspiration("Wealth")).await;
    let run = create_goal(&mut alignment, goal(&health, "Run a 10K", "2027-06-30")).await;
    let save = create_goal(&mut alignment, goal(&wealth, "Save 10%", "2027-01-31")).await;
    let shoes = create_project(
        &mut alignment,
        project(&run, "Buy running shoes", "2027-02-01"),
    )
    .await;
    let plan = create_project(
        &mut alignment,
        project(&run, "Couch-to-10K plan", "2027-05-01"),
    )
    .await;
    let watch = create_project(&mut alignment, project(&run, "Buy a watch", "2027-06-01")).await;
    let budget = create_project(&mut alignment, project(&save, "Budget", "2027-01-15")).await;
    for p in [&shoes, &plan, &budget] {
        set_project_status(&mut alignment, p, ProjectStatus::Active).await;
    }

    let order = create_action(&mut focus, "Order running shoes", Some(&shoes)).await;
    create_action(&mut focus, "Try them on", Some(&shoes)).await;
    let done = create_action(&mut focus, "Print the plan", Some(&plan)).await;
    complete_action(&mut focus, &done).await;
    create_action(&mut focus, "Compare watches", Some(&watch)).await;
    create_action(&mut focus, "List expenses", Some(&budget)).await;
    create_action(&mut focus, "Stretch", None).await;

    let view = dashboard(&mut alignment, &health).await;
    assert_eq!(
        project_health(&view),
        [("Buy running shoes", 2), ("Couch-to-10K plan", 0)],
        "only Active Projects have a health, done Actions do not count, \
         and other aspirations' Actions are left out"
    );

    complete_action(&mut focus, &order).await;
    let view = dashboard(&mut alignment, &health).await;
    assert_eq!(
        project_health(&view),
        [("Buy running shoes", 1), ("Couch-to-10K plan", 0)]
    );
}

#[tokio::test]
async fn a_project_status_change_follows_the_allowed_changes_and_lands_once() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    let health = create_aspiration(&mut alignment, aspiration("Health that lasts")).await;
    let run = create_goal(&mut alignment, goal(&health, "Run a 10K", "2027-06-30")).await;
    let shoes = create_project(
        &mut alignment,
        project(&run, "Buy running shoes", "2027-02-01"),
    )
    .await;
    let request = |status: ProjectStatus| SetProjectStatusRequest {
        project_id: shoes.id.clone(),
        status: status.into(),
    };

    let status = alignment
        .set_project_status(request(ProjectStatus::Completed))
        .await
        .unwrap_err();
    assert_eq!(status.code(), Code::FailedPrecondition, "{status:?}");

    let active = set_project_status(&mut alignment, &shoes, ProjectStatus::Active).await;
    let again = set_project_status(&mut alignment, &shoes, ProjectStatus::Active).await;
    assert_eq!(active.status(), ProjectStatus::Active);
    assert_eq!(again, active, "repeating the change changes nothing");

    let status = alignment
        .set_project_status(request(ProjectStatus::Unspecified))
        .await
        .unwrap_err();
    assert_eq!(status.code(), Code::InvalidArgument, "{status:?}");
    assert!(status.message().starts_with("status: "), "{status:?}");

    let status = alignment
        .set_project_status(SetProjectStatusRequest {
            project_id: Uuid::now_v7().to_string(),
            ..request(ProjectStatus::Active)
        })
        .await
        .unwrap_err();
    assert_eq!(status.code(), Code::NotFound, "{status:?}");
    assert!(status.message().starts_with("project_id: "), "{status:?}");
}

#[tokio::test]
async fn list_active_projects_returns_the_active_projects_of_every_aspiration_by_title() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    let health = create_aspiration(&mut alignment, aspiration("Health that lasts")).await;
    let wealth = create_aspiration(&mut alignment, aspiration("Wealth")).await;
    let run = create_goal(&mut alignment, goal(&health, "Run a 10K", "2027-06-30")).await;
    let save = create_goal(&mut alignment, goal(&wealth, "Save 10%", "2027-01-31")).await;
    let shoes = create_project(
        &mut alignment,
        project(&run, "buy running shoes", "2027-02-01"),
    )
    .await;
    let plan = create_project(
        &mut alignment,
        project(&run, "Couch-to-10K plan", "2027-05-01"),
    )
    .await;
    let budget = create_project(&mut alignment, project(&save, "Budget", "2027-01-15")).await;
    let paused = create_project(&mut alignment, project(&save, "Audit", "2027-01-15")).await;
    create_project(
        &mut alignment,
        project(&save, "Annual review", "2027-12-31"),
    )
    .await;
    let mut active = Vec::new();
    for p in [&plan, &shoes, &budget, &paused] {
        active.push(set_project_status(&mut alignment, p, ProjectStatus::Active).await);
    }
    set_project_status(&mut alignment, &paused, ProjectStatus::OnHold).await;

    let listed = alignment
        .list_active_projects(ListActiveProjectsRequest {})
        .await
        .expect("ListActiveProjects succeeds")
        .into_inner()
        .projects;

    assert_eq!(
        listed,
        [active[2].clone(), active[1].clone(), active[0].clone()],
        "Budget, buy running shoes, Couch-to-10K plan: by title, case ignored"
    );
}

fn aspiration(title: &str) -> CreateAspirationRequest {
    CreateAspirationRequest {
        id: Uuid::now_v7().to_string(),
        title: title.into(),
        why: "To keep up with my kids".into(),
    }
}

fn goal(of: &LifeAspiration, title: &str, target: &str) -> CreateGoalRequest {
    CreateGoalRequest {
        id: Uuid::now_v7().to_string(),
        aspiration_id: of.id.clone(),
        title: title.into(),
        target: target.into(),
        created_on: "2027-01-04".into(),
        starts_on: None,
    }
}

fn project(of: &Goal, title: &str, target: &str) -> CreateProjectRequest {
    CreateProjectRequest {
        id: Uuid::now_v7().to_string(),
        goal_id: of.id.clone(),
        title: title.into(),
        target: target.into(),
    }
}

async fn connect(addr: SocketAddr) -> Client {
    AlignmentServiceClient::connect(format!("http://{addr}"))
        .await
        .expect("connect to server")
}

async fn create_aspiration(alignment: &mut Client, req: CreateAspirationRequest) -> LifeAspiration {
    alignment
        .create_aspiration(req)
        .await
        .expect("CreateAspiration succeeds")
        .into_inner()
        .aspiration
        .expect("CreateAspiration returns the aspiration")
}

async fn create_goal(alignment: &mut Client, req: CreateGoalRequest) -> Goal {
    alignment
        .create_goal(req)
        .await
        .expect("CreateGoal succeeds")
        .into_inner()
        .goal
        .expect("CreateGoal returns the Goal")
}

async fn create_project(alignment: &mut Client, req: CreateProjectRequest) -> Project {
    let project = alignment
        .create_project(req)
        .await
        .expect("CreateProject succeeds")
        .into_inner()
        .project
        .expect("CreateProject returns the Project");
    assert_eq!(project.status(), ProjectStatus::Planned);
    project
}

async fn set_goal_status(alignment: &mut Client, goal: &Goal, to: GoalStatus) -> Goal {
    alignment
        .set_goal_status(SetGoalStatusRequest {
            goal_id: goal.id.clone(),
            status: to.into(),
        })
        .await
        .expect("SetGoalStatus succeeds")
        .into_inner()
        .goal
        .expect("SetGoalStatus returns the Goal")
}

async fn set_project_status(
    alignment: &mut Client,
    project: &Project,
    to: ProjectStatus,
) -> Project {
    alignment
        .set_project_status(SetProjectStatusRequest {
            project_id: project.id.clone(),
            status: to.into(),
        })
        .await
        .expect("SetProjectStatus succeeds")
        .into_inner()
        .project
        .expect("SetProjectStatus returns the Project")
}

/// Creates an Action for 2027-01-11 and returns its id.
async fn create_action(
    focus: &mut FocusServiceClient<Channel>,
    title: &str,
    project: Option<&Project>,
) -> String {
    let id = Uuid::now_v7().to_string();
    focus
        .create_action(CreateActionRequest {
            id: id.clone(),
            title: title.into(),
            do_date: "2027-01-11".into(),
            priority: Priority::P2.into(),
            project_id: project.map(|p| p.id.clone()),
            ..CreateActionRequest::default()
        })
        .await
        .expect("CreateAction succeeds");
    id
}

async fn complete_action(focus: &mut FocusServiceClient<Channel>, id: &str) {
    focus
        .complete_action(CompleteActionRequest {
            id: id.into(),
            on: "2027-01-11".into(),
        })
        .await
        .expect("CompleteAction succeeds");
}

/// Each Project that has a health, by title, with its open-Action count,
/// in dashboard order.
fn project_health(view: &GetAspirationDashboardResponse) -> Vec<(&str, u32)> {
    view.goals
        .iter()
        .flat_map(|row| {
            row.project_health.iter().map(|h| {
                let project = row
                    .projects
                    .iter()
                    .find(|p| p.id == h.project_id)
                    .expect("each health names a Project of its Goal");
                (project.title.as_str(), h.open_actions)
            })
        })
        .collect()
}

async fn list_aspirations(alignment: &mut Client) -> Vec<LifeAspiration> {
    alignment
        .list_aspirations(ListAspirationsRequest {})
        .await
        .expect("ListAspirations succeeds")
        .into_inner()
        .aspirations
}

async fn dashboard(
    alignment: &mut Client,
    aspiration: &LifeAspiration,
) -> GetAspirationDashboardResponse {
    alignment
        .get_aspiration_dashboard(GetAspirationDashboardRequest {
            aspiration_id: aspiration.id.clone(),
        })
        .await
        .expect("GetAspirationDashboard succeeds")
        .into_inner()
}

/// Each Goal's title and status with its Projects' titles, in dashboard order.
fn tree(view: &GetAspirationDashboardResponse) -> Vec<(&str, GoalStatus, Vec<&str>)> {
    view.goals
        .iter()
        .map(|row| {
            let goal = row.goal.as_ref().expect("each dashboard row has a Goal");
            let projects = row.projects.iter().map(|p| p.title.as_str()).collect();
            (goal.title.as_str(), goal.status(), projects)
        })
        .collect()
}

#[tokio::test]
async fn an_edited_goal_moves_with_its_projects() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    let health = create_aspiration(&mut alignment, aspiration("Health that lasts")).await;
    let work = create_aspiration(&mut alignment, aspiration("Work")).await;
    let run = create_goal(&mut alignment, goal(&health, "Run a 10K", "2027-06-30")).await;
    create_project(&mut alignment, project(&run, "Buy shoes", "2027-02-01")).await;
    let edit = EditGoalRequest {
        goal_id: run.id.clone(),
        aspiration_id: work.id.clone(),
        title: " Run a half ".into(),
        target: "2027-09-30".into(),
        starts_on: None,
    };

    let edited = alignment
        .edit_goal(edit.clone())
        .await
        .expect("EditGoal succeeds")
        .into_inner()
        .goal
        .unwrap();
    assert_eq!(edited.title, "Run a half");
    assert_eq!(edited.target, "2027-09-30");
    assert_eq!(edited.aspiration_id, work.id);
    assert_eq!(
        (edited.status, &edited.created_on),
        (run.status, &run.created_on)
    );

    let all = alignment
        .list_alignment(ListAlignmentRequest {})
        .await
        .unwrap()
        .into_inner();
    assert_eq!(all.goals, [edited]);
    assert_eq!(all.projects[0].goal_id, run.id);

    let unknown = Uuid::now_v7().to_string();
    for (request, field) in [
        (
            EditGoalRequest {
                goal_id: unknown.clone(),
                ..edit.clone()
            },
            "goal_id: ",
        ),
        (
            EditGoalRequest {
                aspiration_id: unknown,
                ..edit
            },
            "aspiration_id: ",
        ),
    ] {
        let status = alignment.edit_goal(request).await.unwrap_err();
        assert_eq!(status.code(), Code::NotFound, "{status:?}");
        assert!(status.message().starts_with(field), "{status:?}");
    }
}

#[tokio::test]
async fn an_edited_project_keeps_its_goal_status_and_actions() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut alignment = connect(server.addr).await;
    let health = create_aspiration(&mut alignment, aspiration("Health that lasts")).await;
    let run = create_goal(&mut alignment, goal(&health, "Run a 10K", "2027-06-30")).await;
    let shoes = create_project(&mut alignment, project(&run, "Buy shoes", "2027-02-01")).await;
    let shoes = set_project_status(&mut alignment, &shoes, ProjectStatus::Active).await;
    let edit = EditProjectRequest {
        project_id: shoes.id.clone(),
        title: " Buy trail shoes ".into(),
        target: "2027-03-01".into(),
    };

    let edited = alignment
        .edit_project(edit.clone())
        .await
        .expect("EditProject succeeds")
        .into_inner()
        .project
        .unwrap();

    let expected = Project {
        title: "Buy trail shoes".into(),
        target: "2027-03-01".into(),
        ..shoes
    };
    assert_eq!(edited, expected);
    let all = alignment
        .list_alignment(ListAlignmentRequest {})
        .await
        .unwrap()
        .into_inner();
    assert_eq!(all.projects, [expected]);

    for (request, code, field) in [
        (
            EditProjectRequest {
                project_id: Uuid::now_v7().to_string(),
                ..edit.clone()
            },
            Code::NotFound,
            "project_id: ",
        ),
        (
            EditProjectRequest {
                title: " ".into(),
                ..edit.clone()
            },
            Code::InvalidArgument,
            "title: ",
        ),
        (
            EditProjectRequest {
                target: "soon".into(),
                ..edit
            },
            Code::InvalidArgument,
            "target: ",
        ),
    ] {
        let status = alignment.edit_project(request).await.unwrap_err();
        assert_eq!(status.code(), code, "{status:?}");
        assert!(status.message().starts_with(field), "{status:?}");
    }
}
