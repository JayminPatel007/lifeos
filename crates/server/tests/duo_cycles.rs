//! DuoCycles through the real `server` binary and the gRPC client only.

mod common;

use std::net::SocketAddr;

use common::{ServerProcess, TestDatabase};
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::cycle_service_client::CycleServiceClient;
use proto::lifeos::v1::search_service_client::SearchServiceClient;
use proto::lifeos::v1::{
    CreateAspirationRequest, CreateDuoCycleRequest, CreateGoalRequest, CurrentDuoCycleRequest,
    CurrentDuoCycleResponse, DuoCycle, DuoCycleReview, DuoPriority, FoundDuoCycleReview,
    GetAnnualReviewRequest, ListDuoCyclesRequest, RemoveDuoCycleRequest, SaveDuoCycleRequest,
    SaveDuoCycleReviewRequest, SearchRequest, search_hit::Item,
};
use tonic::transport::Channel;
use tonic::{Code, Status};
use uuid::Uuid;

type Cycles = CycleServiceClient<Channel>;

/// A Monday. Week 1 ends on 2027-01-10 and week 8 on 2027-02-28.
const START: &str = "2027-01-04";
const LAST_DAY_OF_WEEK_1: &str = "2027-01-10";
const FIRST_DAY_OF_WEEK_2: &str = "2027-01-11";

#[tokio::test]
async fn a_create_returns_the_cycle_at_version_1_with_its_priorities() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let goal = seed_goal(server.addr).await;
    let id = new_id();
    let priorities = vec![
        linked("Run a 10K under 60 minutes", &goal),
        priority("Ship LifeOS phase 4"),
    ];

    let created = create(&mut c, request(&id, START, priorities.clone())).await;

    assert_eq!(
        created,
        DuoCycle {
            id,
            start: START.into(),
            priorities,
            version: 1,
        }
    );
}

#[tokio::test]
async fn current_counts_weeks_1_to_8_and_is_empty_outside_the_cycle() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let created = create(&mut c, request(&new_id(), START, vec![priority("A")])).await;

    for (today, week) in [
        ("2027-01-03", None),
        (START, Some(1)),
        (LAST_DAY_OF_WEEK_1, Some(1)),
        (FIRST_DAY_OF_WEEK_2, Some(2)),
        ("2027-02-28", Some(8)),
        ("2027-03-01", None),
    ] {
        let expected = match week {
            Some(week) => CurrentDuoCycleResponse {
                duo_cycle: Some(created.clone()),
                week,
            },
            None => CurrentDuoCycleResponse::default(),
        };
        assert_eq!(current(&mut c, today).await, expected, "{today}");
    }
}

#[tokio::test]
async fn a_list_has_every_cycle_by_start_with_its_priorities_in_order() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    assert_eq!(list(&mut c).await, []);

    let mut stored = Vec::new();
    // More than the next one can be planned, also over the end of the year.
    for start in ["2027-12-13", START, "2027-03-08", "2026-10-26"] {
        let priorities = vec![priority(start), priority("B")];
        stored.push(create(&mut c, request(&new_id(), start, priorities)).await);
    }

    stored.sort_by(|a, b| a.start.cmp(&b.start));
    assert_eq!(list(&mut c).await, stored);
}

#[tokio::test]
async fn a_start_that_is_not_a_monday_is_invalid_argument() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    for start in ["2027-01-05", "2027-01-10", "Monday"] {
        let status = c
            .create_duo_cycle(request(&new_id(), start, vec![priority("A")]))
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::InvalidArgument, "{start}: {status:?}");
        assert!(status.message().starts_with("start: "), "{status:?}");
    }

    assert_eq!(current(&mut c, "2027-01-06").await, Default::default());
}

#[tokio::test]
async fn an_overlapping_cycle_is_failed_precondition_and_an_adjacent_one_is_stored() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let first = create(&mut c, request(&new_id(), START, vec![priority("A")])).await;

    // Seven weeks before, the same day, and the cycle's last week.
    for start in ["2026-11-16", START, "2027-02-22"] {
        let status = c
            .create_duo_cycle(request(&new_id(), start, vec![priority("B")]))
            .await
            .unwrap_err();
        assert_eq!(
            status.code(),
            Code::FailedPrecondition,
            "{start}: {status:?}"
        );
        assert!(status.message().starts_with("start: "), "{status:?}");
    }
    let before = create(
        &mut c,
        request(&new_id(), "2026-11-09", vec![priority("B")]),
    )
    .await;
    let after = create(
        &mut c,
        request(&new_id(), "2027-03-01", vec![priority("C")]),
    )
    .await;

    assert_eq!(current(&mut c, "2027-01-03").await.duo_cycle, Some(before));
    assert_eq!(current(&mut c, START).await.duo_cycle, Some(first));
    assert_eq!(current(&mut c, "2027-03-01").await.duo_cycle, Some(after));
}

#[tokio::test]
async fn of_concurrent_overlapping_creates_exactly_one_lands() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let mut creates = tokio::task::JoinSet::new();
    // Four Mondays three weeks apart at most, so every pair shares days.
    let starts = [START, "2027-01-11", "2027-01-18", "2027-01-25"];
    for n in 0..64 {
        let mut client = connect(server.addr).await;
        let start = starts[n % starts.len()];
        creates.spawn(async move {
            client
                .create_duo_cycle(request(&new_id(), start, vec![priority("A")]))
                .await
                .map(|r| r.into_inner().duo_cycle.unwrap())
        });
    }

    let mut landed = Vec::new();
    while let Some(result) = creates.join_next().await {
        match result.unwrap() {
            Ok(cycle) => landed.push(cycle),
            Err(status) => assert_eq!(status.code(), Code::FailedPrecondition, "{status:?}"),
        }
    }

    assert_eq!(landed.len(), 1, "{landed:?}");
    let current = current(&mut c, "2027-01-31").await;
    assert_eq!(current.duo_cycle, Some(landed[0].clone()));
}

#[tokio::test]
async fn concurrent_retries_of_one_create_all_return_the_stored_cycle() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let id = new_id();
    let mut creates = tokio::task::JoinSet::new();
    for _ in 0..64 {
        let mut client = connect(server.addr).await;
        let id = id.clone();
        creates.spawn(async move {
            create(&mut client, request(&id, START, vec![priority("A")])).await
        });
    }

    let returned = creates.join_all().await;

    let stored = current(&mut c, START).await.duo_cycle.unwrap();
    assert_eq!(stored.id, id);
    assert!(returned.iter().all(|r| *r == stored), "{returned:?}");
}

#[tokio::test]
async fn repeating_a_create_is_idempotent_and_another_start_is_already_exists() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let id = new_id();
    let first = create(&mut c, request(&id, START, vec![priority("A")])).await;

    let again = create(&mut c, request(&id, START, vec![priority("A")])).await;
    assert_eq!(again, first);

    let saved = save(&mut c, &id, vec![priority("B")], START, 1)
        .await
        .unwrap();
    let retried = create(&mut c, request(&id, START, vec![priority("A")])).await;
    assert_eq!(retried, saved);

    let status = c
        .create_duo_cycle(request(&id, "2027-03-01", vec![priority("A")]))
        .await
        .unwrap_err();
    assert_eq!(status.code(), Code::AlreadyExists, "{status:?}");
    assert!(status.message().starts_with("id: "), "{status:?}");
    assert_eq!(current(&mut c, "2027-03-01").await, Default::default());
}

#[tokio::test]
async fn zero_or_four_priorities_or_a_bad_title_are_invalid_argument() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let id = new_id();
    let first = create(&mut c, request(&id, START, vec![priority("A")])).await;
    let four = ["A", "B", "C", "D"].map(priority).to_vec();

    for priorities in [vec![], four, vec![priority("  ")]] {
        let status = c
            .create_duo_cycle(request(&new_id(), "2027-03-01", priorities.clone()))
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::InvalidArgument, "{status:?}");
        assert!(status.message().starts_with("priorities: "), "{status:?}");

        let status = save(&mut c, &id, priorities, START, 1).await.unwrap_err();
        assert_eq!(status.code(), Code::InvalidArgument, "{status:?}");
        assert!(status.message().starts_with("priorities: "), "{status:?}");
    }

    assert_eq!(current(&mut c, START).await.duo_cycle, Some(first));
    assert_eq!(current(&mut c, "2027-03-01").await, Default::default());
}

#[tokio::test]
async fn a_goal_that_is_not_stored_is_not_found_and_stores_nothing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let id = new_id();
    let first = create(&mut c, request(&id, START, vec![priority("A")])).await;
    let unknown = vec![priority("A"), linked("B", &new_id())];

    let status = c
        .create_duo_cycle(request(&new_id(), "2027-03-01", unknown.clone()))
        .await
        .unwrap_err();
    assert_eq!(status.code(), Code::NotFound, "{status:?}");
    assert!(status.message().starts_with("priorities: "), "{status:?}");

    let status = save(&mut c, &id, unknown, START, 1).await.unwrap_err();
    assert_eq!(status.code(), Code::NotFound, "{status:?}");
    assert!(status.message().starts_with("priorities: "), "{status:?}");

    assert_eq!(current(&mut c, START).await.duo_cycle, Some(first));
    assert_eq!(current(&mut c, "2027-03-01").await, Default::default());
}

#[tokio::test]
async fn a_save_of_an_unknown_cycle_is_not_found() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    let status = save(&mut c, &new_id(), vec![priority("A")], START, 1)
        .await
        .unwrap_err();

    assert_eq!(status.code(), Code::NotFound, "{status:?}");
    assert!(status.message().starts_with("id: "), "{status:?}");
}

#[tokio::test]
async fn a_save_at_a_stale_version_is_aborted_and_changes_nothing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let id = new_id();
    create(&mut c, request(&id, START, vec![priority("A")])).await;
    let saved = save(&mut c, &id, vec![priority("B")], START, 1)
        .await
        .unwrap();
    assert_eq!(saved.version, 2);

    for expected_version in [1, 3] {
        let status = save(&mut c, &id, vec![priority("C")], START, expected_version)
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::Aborted, "{status:?}");
        assert!(
            status.message().starts_with("expected_version: "),
            "{status:?}"
        );
    }

    assert_eq!(current(&mut c, START).await.duo_cycle, Some(saved));
}

#[tokio::test]
async fn priorities_change_until_the_last_day_of_week_1_and_then_lock() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let goal = seed_goal(server.addr).await;
    let id = new_id();
    create(&mut c, request(&id, START, vec![priority("A")])).await;
    let settled = vec![linked("Run a 10K", &goal), priority("Ship phase 4")];
    let saved = save(&mut c, &id, settled.clone(), LAST_DAY_OF_WEEK_1, 1)
        .await
        .unwrap();
    assert_eq!(saved.priorities, settled);
    assert_eq!(saved.version, 2);

    let reordered = vec![settled[1].clone(), settled[0].clone()];
    let unlinked = vec![priority("Run a 10K"), settled[1].clone()];
    let added = vec![
        settled[0].clone(),
        settled[1].clone(),
        priority("Read 4 books"),
    ];
    for changed in [reordered, unlinked, added] {
        let status = save(&mut c, &id, changed, FIRST_DAY_OF_WEEK_2, 2)
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::FailedPrecondition, "{status:?}");
        assert!(status.message().starts_with("priorities: "), "{status:?}");
    }

    assert_eq!(current(&mut c, START).await.duo_cycle, Some(saved));
}

#[tokio::test]
async fn a_locked_cycle_saves_achieved_flags_and_a_repeat_keeps_the_version() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let id = new_id();
    create(
        &mut c,
        request(&id, START, vec![priority("A"), priority("B")]),
    )
    .await;
    let mut marked = vec![priority("A"), priority("B")];
    marked[0].achieved = true;

    let saved = save(&mut c, &id, marked.clone(), "2027-02-28", 1)
        .await
        .unwrap();
    let repeated = save(&mut c, &id, marked.clone(), "2027-02-28", 2)
        .await
        .unwrap();

    assert_eq!(saved.priorities, marked);
    assert_eq!(saved.version, 2);
    assert_eq!(repeated, saved);
    assert_eq!(current(&mut c, "2027-02-28").await.duo_cycle, Some(saved));
}

#[tokio::test]
async fn a_planned_cycle_moves_and_one_that_has_begun_stays() {
    const DAY_BEFORE: &str = "2027-01-03";
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let id = new_id();
    create(&mut c, request(&id, START, vec![priority("A")])).await;
    let other = create(
        &mut c,
        request(&new_id(), "2027-05-03", vec![priority("Other")]),
    )
    .await;

    // One day before it begins, and by a week, so that it overlaps itself.
    let b = vec![priority("B")];
    let moved = replan(&mut c, &id, Some("2027-01-11"), b.clone(), DAY_BEFORE, 1)
        .await
        .unwrap();
    let expected = DuoCycle {
        id: id.clone(),
        start: "2027-01-11".into(),
        priorities: b.clone(),
        version: 2,
    };
    assert_eq!(moved, expected);

    for (start, today, code, says) in [
        (
            "2027-05-10",
            DAY_BEFORE,
            Code::FailedPrecondition,
            "shares days with another",
        ),
        (
            "2027-01-12",
            DAY_BEFORE,
            Code::InvalidArgument,
            "starts on a Monday",
        ),
        (
            "2027-01-18",
            "2027-01-11",
            Code::FailedPrecondition,
            "has begun",
        ),
    ] {
        let status = replan(&mut c, &id, Some(start), b.clone(), today, 2)
            .await
            .unwrap_err();
        assert_eq!(status.code(), code, "{status:?}");
        assert!(status.message().starts_with("start: "), "{status:?}");
        assert!(status.message().contains(says), "{status:?}");
    }
    // Its own start is no move.
    let same = replan(
        &mut c,
        &id,
        Some("2027-01-11"),
        vec![priority("C")],
        "2027-01-12",
        2,
    );
    let same = same.await.unwrap();
    assert_eq!((same.start.as_str(), same.version), ("2027-01-11", 3));
    assert_eq!(list(&mut c).await, [same, other]);
}

#[tokio::test]
async fn a_planned_cycle_can_be_removed_and_brought_back() {
    const DAY_BEFORE: &str = "2027-01-03";
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let id = new_id();
    let priorities = vec![priority("A"), priority("B")];
    let created = create(&mut c, request(&id, START, priorities.clone())).await;

    for (today, version, code) in [
        (START, 1, Code::FailedPrecondition),
        (DAY_BEFORE, 2, Code::Aborted),
    ] {
        let status = remove(&mut c, &id, today, version).await.unwrap_err();
        assert_eq!(status.code(), code, "{status:?}");
        assert_eq!(list(&mut c).await, std::slice::from_ref(&created));
    }

    remove(&mut c, &id, DAY_BEFORE, 1).await.unwrap();
    assert_eq!(list(&mut c).await, []);
    remove(&mut c, &id, DAY_BEFORE, 1)
        .await
        .expect("a retry of a removal that landed succeeds");

    let back = create(&mut c, request(&id, START, priorities)).await;
    assert_eq!(back, created);
}

#[tokio::test]
async fn a_cycle_survives_a_server_restart() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let goal = seed_goal(server.addr).await;
    let id = new_id();
    create(&mut c, request(&id, START, vec![priority("A")])).await;
    let mut priorities = vec![linked("Run a 10K", &goal), priority("Ship phase 4")];
    priorities[1].achieved = true;
    save(&mut c, &id, priorities, START, 1).await.unwrap();
    let before = current(&mut c, "2027-01-20").await;
    drop(server);

    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    assert_eq!(before.week, 3);
    assert_eq!(before.duo_cycle.as_ref().unwrap().version, 2);
    assert_eq!(current(&mut c, "2027-01-20").await, before);
}

/// The first day after the DuoCycle that starts at `START`.
const OVER: &str = "2027-03-01";

fn written(cycle: &DuoCycle, notes: &str, completed: bool, version: i64) -> DuoCycleReview {
    DuoCycleReview {
        duo_cycle_id: cycle.id.clone(),
        notes: notes.into(),
        completed,
        version,
    }
}

/// Saves `review` over the version before its own.
async fn save_review(
    c: &mut Cycles,
    review: &DuoCycleReview,
    today: &str,
) -> Result<DuoCycleReview, Status> {
    let request = SaveDuoCycleReviewRequest {
        duo_cycle_id: review.duo_cycle_id.clone(),
        notes: review.notes.clone(),
        completed: review.completed,
        today: today.into(),
        expected_version: review.version - 1,
    };
    let reply = c.save_duo_cycle_review(request).await?;
    Ok(reply.into_inner().review.expect("the review"))
}

async fn reviews(c: &mut Cycles) -> Vec<DuoCycleReview> {
    let reply = c.list_duo_cycles(ListDuoCyclesRequest {}).await;
    reply.expect("ListDuoCycles").into_inner().reviews
}

#[tokio::test]
async fn a_duo_cycle_that_is_over_has_a_review_that_locks_when_complete() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let cycle = create(&mut c, request(&new_id(), START, vec![priority("Run")])).await;
    let first = written(&cycle, "Ran most weeks.", false, 1);

    let early = save_review(&mut c, &first, "2027-02-28").await.unwrap_err();
    assert_eq!(early.code(), Code::FailedPrecondition, "{early:?}");
    assert_eq!(reviews(&mut c).await, []);

    assert_eq!(save_review(&mut c, &first, OVER).await.unwrap(), first);
    let again = save_review(&mut c, &first, OVER).await.unwrap_err();
    assert_eq!(again.code(), Code::Aborted, "{again:?}");
    assert!(again.message().starts_with("expected_version: "));

    let complete = written(&cycle, "Ran most weeks.", true, 2);
    assert_eq!(
        save_review(&mut c, &complete, OVER).await.unwrap(),
        complete
    );
    let changed = written(&cycle, "Other", true, 3);
    let locked = save_review(&mut c, &changed, OVER).await.unwrap_err();
    assert_eq!(locked.code(), Code::FailedPrecondition, "{locked:?}");
    let reopened = written(&cycle, "Other", false, 3);
    assert_eq!(
        save_review(&mut c, &reopened, OVER).await.unwrap(),
        reopened
    );

    let long = written(&cycle, &"a".repeat(10_001), false, 4);
    let refused = save_review(&mut c, &long, OVER).await.unwrap_err();
    assert_eq!(refused.code(), Code::InvalidArgument, "{refused:?}");
    let gone = DuoCycleReview {
        duo_cycle_id: new_id(),
        ..first
    };
    let unknown = save_review(&mut c, &gone, OVER).await.unwrap_err();
    assert_eq!(unknown.code(), Code::NotFound, "{unknown:?}");
    assert_eq!(reviews(&mut c).await, [reopened]);
    assert_eq!(list(&mut c).await, [cycle]);
}

#[tokio::test]
async fn a_duo_cycle_review_is_in_its_year_and_in_search() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let cycle = create(&mut c, request(&new_id(), START, vec![priority("Run")])).await;
    create(&mut c, request(&new_id(), OVER, vec![priority("Rest")])).await;
    let review = written(&cycle, "Too much at once", true, 1);
    save_review(&mut c, &review, OVER).await.unwrap();

    let year = GetAnnualReviewRequest { year: 2027 };
    let reply = c.get_annual_review(year).await.unwrap().into_inner();
    let of_year = reply.rollup.unwrap().duo_cycles;
    let reviews: Vec<_> = of_year.into_iter().map(|cycle| cycle.review).collect();
    assert_eq!(reviews, [Some(review), None]);

    let mut search = SearchServiceClient::connect(format!("http://{}", server.addr))
        .await
        .unwrap();
    let request = SearchRequest {
        query: "at once".into(),
        kinds: vec![],
    };
    let hits = search.search(request).await.unwrap().into_inner().hits;
    assert_eq!(
        (hits.len(), hits[0].excerpt.as_str()),
        (1, "Too much at once")
    );
    let found = FoundDuoCycleReview {
        duo_cycle_id: cycle.id,
        start: START.into(),
    };
    assert_eq!(hits[0].item, Some(Item::DuoCycleReview(found)));
}

fn new_id() -> String {
    Uuid::now_v7().to_string()
}

fn priority(title: &str) -> DuoPriority {
    DuoPriority {
        title: title.into(),
        goal_id: None,
        achieved: false,
    }
}

fn linked(title: &str, goal_id: &str) -> DuoPriority {
    DuoPriority {
        goal_id: Some(goal_id.into()),
        ..priority(title)
    }
}

fn request(id: &str, start: &str, priorities: Vec<DuoPriority>) -> CreateDuoCycleRequest {
    CreateDuoCycleRequest {
        id: id.into(),
        start: start.into(),
        priorities,
    }
}

async fn connect(addr: SocketAddr) -> Cycles {
    CycleServiceClient::connect(format!("http://{addr}"))
        .await
        .expect("connect to the server")
}

async fn create(c: &mut Cycles, request: CreateDuoCycleRequest) -> DuoCycle {
    c.create_duo_cycle(request)
        .await
        .expect("CreateDuoCycle")
        .into_inner()
        .duo_cycle
        .expect("CreateDuoCycle returns the cycle")
}

async fn save(
    c: &mut Cycles,
    id: &str,
    priorities: Vec<DuoPriority>,
    today: &str,
    expected_version: i64,
) -> Result<DuoCycle, Status> {
    replan(c, id, None, priorities, today, expected_version).await
}

async fn replan(
    c: &mut Cycles,
    id: &str,
    start: Option<&str>,
    priorities: Vec<DuoPriority>,
    today: &str,
    expected_version: i64,
) -> Result<DuoCycle, Status> {
    let response = c
        .save_duo_cycle(SaveDuoCycleRequest {
            id: id.into(),
            priorities,
            today: today.into(),
            expected_version,
            start: start.map(str::to_owned),
        })
        .await?;
    Ok(response
        .into_inner()
        .duo_cycle
        .expect("SaveDuoCycle returns the cycle"))
}

async fn remove(
    c: &mut Cycles,
    id: &str,
    today: &str,
    expected_version: i64,
) -> Result<(), Status> {
    c.remove_duo_cycle(RemoveDuoCycleRequest {
        id: id.into(),
        today: today.into(),
        expected_version,
    })
    .await
    .map(|_| ())
}

async fn list(c: &mut Cycles) -> Vec<DuoCycle> {
    c.list_duo_cycles(ListDuoCyclesRequest {})
        .await
        .expect("ListDuoCycles succeeds")
        .into_inner()
        .duo_cycles
}

async fn current(c: &mut Cycles, today: &str) -> CurrentDuoCycleResponse {
    c.current_duo_cycle(CurrentDuoCycleRequest {
        today: today.into(),
    })
    .await
    .expect("CurrentDuoCycle")
    .into_inner()
}

/// Stores a Life Aspiration and a Goal under it. Returns the Goal's id.
async fn seed_goal(addr: SocketAddr) -> String {
    let mut alignment = AlignmentServiceClient::connect(format!("http://{addr}"))
        .await
        .expect("connect to the server");
    let aspiration_id = new_id();
    alignment
        .create_aspiration(CreateAspirationRequest {
            id: aspiration_id.clone(),
            title: "Health that lasts".into(),
            why: String::new(),
        })
        .await
        .expect("CreateAspiration");
    let goal_id = new_id();
    alignment
        .create_goal(CreateGoalRequest {
            id: goal_id.clone(),
            aspiration_id,
            title: "Run a 10K".into(),
            target: "2027-06-30".into(),
            created_on: "2027-01-04".into(),
            starts_on: None,
        })
        .await
        .expect("CreateGoal");
    goal_id
}
