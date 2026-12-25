//! Annual reviews and their roll-ups through the real `server` binary and
//! the gRPC client only.

mod common;

use std::net::SocketAddr;

use common::{ServerProcess, TestDatabase, archive_tracker, define_tracker, record_value};
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::cycle_service_client::CycleServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::knowledge_service_client::KnowledgeServiceClient;
use proto::lifeos::v1::tracked_value::Value;
use proto::lifeos::v1::tracker_kind::Kind;
use proto::lifeos::v1::{
    AnnualReview, CompleteActionRequest, CompletedGoal, CreateActionRequest,
    CreateAspirationRequest, CreateDuoCycleRequest, CreateGoalRequest, CreateProjectRequest,
    DropActionRequest, DropGoalRequest, Dropped, DuoCycle, DuoPriority, GetAnnualReviewRequest,
    GoalStatus, MarkNotableRequest, MonthAverage, NotableCount, NotableItem, NotableKind,
    NumberKind, Priority, SaveAnnualReviewRequest, SaveDailyEntryRequest, SaveWeeklyReviewRequest,
    ScaleKind, SetGoalStatusRequest, TakeBackDropRequest, Tracker, TrackerSummary, TrackerYear,
    YearDroppedGoal, YearDuoCycle, YearRollup, YesNoKind,
};
use sqlx::{Connection, PgConnection};
use tonic::Code;
use tonic::transport::Channel;
use uuid::Uuid;

/// The reviewed year. It starts on a Friday and has 52 Mondays.
const YEAR: i32 = 2027;

type Cycles = CycleServiceClient<Channel>;

struct Clients {
    cycles: Cycles,
    focus: FocusServiceClient<Channel>,
    alignment: AlignmentServiceClient<Channel>,
    knowledge: KnowledgeServiceClient<Channel>,
}

/// What `seed_year` stored that the roll-up names.
struct Seeded {
    ten_k: String,
    duo_cycle: DuoCycle,
}

/// Seeds 2027 and its edges:
/// - Actions completed on 1 January, 15 June, and 31 December 2027, one on
///   31 December 2026, one on 1 January 2028, and one still open.
/// - "Run a 10K", Completed with its target in 2027. "Run a marathon",
///   Completed with its target in 2028. "Swim a mile", Active with its
///   target in 2027.
/// - A DuoCycle from 4 January 2027 with 2 of 3 priorities achieved, and
///   one from 9 November 2026, which runs to 3 January 2027.
/// - Complete weekly reviews of the weeks of 4 January, 1 March, and
///   27 December 2027, an open one of 1 February 2027, and a complete one
///   of 28 December 2026, whose week ends in 2027.
/// - Notables marked in 2027 on an Action, a Goal, and a Project, and one
///   on a Goal marked on 31 December 2026.
async fn seed_year(c: &mut Clients) -> Seeded {
    let mut actions = Vec::new();
    for on in [
        "2027-01-01",
        "2027-06-15",
        "2027-12-31",
        "2026-12-31",
        "2028-01-01",
    ] {
        let id = create_action(c, on).await;
        c.focus
            .complete_action(CompleteActionRequest {
                id: id.clone(),
                on: on.into(),
            })
            .await
            .expect("CompleteAction");
        actions.push(id);
    }
    create_action(c, "2027-03-01").await;

    let aspiration = Uuid::now_v7().to_string();
    c.alignment
        .create_aspiration(CreateAspirationRequest {
            id: aspiration.clone(),
            title: "Health that lasts".into(),
            why: String::new(),
        })
        .await
        .expect("CreateAspiration");
    let ten_k = create_goal(c, &aspiration, "Run a 10K", "2027-06-30").await;
    set_goal_status(c, &ten_k, GoalStatus::Active).await;
    set_goal_status(c, &ten_k, GoalStatus::Completed).await;
    let marathon = create_goal(c, &aspiration, "Run a marathon", "2028-03-31").await;
    set_goal_status(c, &marathon, GoalStatus::Active).await;
    set_goal_status(c, &marathon, GoalStatus::Completed).await;
    let swim = create_goal(c, &aspiration, "Swim a mile", "2027-09-30").await;
    set_goal_status(c, &swim, GoalStatus::Active).await;
    let project = Uuid::now_v7().to_string();
    c.alignment
        .create_project(CreateProjectRequest {
            id: project.clone(),
            goal_id: ten_k.clone(),
            title: "Build a base".into(),
            target: "2027-03-31".into(),
        })
        .await
        .expect("CreateProject");

    let duo_cycle = create_duo_cycle(c, "2027-01-04", &[true, false, true]).await;
    create_duo_cycle(c, "2026-11-09", &[true]).await;

    for (week, completed) in [
        ("2027-01-04", true),
        ("2027-03-01", true),
        ("2027-12-27", true),
        ("2027-02-01", false),
        ("2026-12-28", true),
    ] {
        c.cycles
            .save_weekly_review(SaveWeeklyReviewRequest {
                week: week.into(),
                done_steps: vec![],
                notes: "Seeded".into(),
                completed,
                expected_version: 0,
            })
            .await
            .expect("SaveWeeklyReview");
    }

    for (kind, id, today) in [
        (NotableKind::Action, &actions[0], "2027-01-01"),
        (NotableKind::Goal, &ten_k, "2027-07-01"),
        (NotableKind::Project, &project, "2027-12-31"),
        (NotableKind::Goal, &marathon, "2026-12-31"),
    ] {
        c.knowledge
            .mark_notable(MarkNotableRequest {
                id: Uuid::now_v7().to_string(),
                item: Some(NotableItem {
                    kind: kind.into(),
                    id: id.clone(),
                }),
                today: today.into(),
                note: String::new(),
            })
            .await
            .expect("MarkNotable");
    }

    Seeded { ten_k, duo_cycle }
}

#[tokio::test]
async fn the_roll_up_of_a_seeded_year_matches_every_count() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let seeded = seed_year(&mut c).await;

    let (review, rollup) = get(&mut c.cycles, YEAR).await;

    assert_eq!(review, empty(YEAR));
    assert_eq!(
        rollup,
        YearRollup {
            actions_completed: 3,
            goals_completed: vec![CompletedGoal {
                id: seeded.ten_k,
                title: "Run a 10K".into(),
                target: "2027-06-30".into(),
            }],
            goals_dropped: vec![],
            duo_cycles: vec![YearDuoCycle {
                duo_cycle: Some(seeded.duo_cycle),
                achieved: 2,
                review: None,
            }],
            weekly_reviews_completed: 3,
            weeks: 52,
            weeks_since: None,
            notables_by_kind: notables([1, 1, 1, 0, 0]),
            trackers: vec![],
        }
    );
}

/// Seeds Tracker values in 2027 and on the days around it:
/// - Sleep, 1 decimal: 7.5, 6.0, and 8 in January, 9 on 31 December, 5 on
///   31 December 2026, and 4 on 1 January 2028.
/// - Energy, a Scale: 3 and 4 in March, 5 in June.
/// - Ran, a Yes/No: yes, no, yes in February.
/// - Read, archived after a yes in May 2027, and Swam, archived after a
///   yes in 2026, so only Read has a value in the year.
#[tokio::test]
async fn the_roll_up_of_a_seeded_year_matches_every_tracker_summary_and_month() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let cycles = &mut c.cycles;
    let hours = Kind::Number(NumberKind {
        unit: "h".into(),
        decimals: 1,
    });
    let sleep = define_tracker(cycles, "Sleep", hours).await;
    let energy = define_tracker(cycles, "Energy", Kind::Scale(ScaleKind {})).await;
    let ran = define_tracker(cycles, "Ran", Kind::YesNo(YesNoKind {})).await;
    let read = define_tracker(cycles, "Read", Kind::YesNo(YesNoKind {})).await;
    let swam = define_tracker(cycles, "Swam", Kind::YesNo(YesNoKind {})).await;
    let number = |text: &str| Value::Number(text.into());
    for (on, hours) in [
        ("2026-12-31", "5"),
        ("2027-01-04", "7.5"),
        ("2027-01-05", "6.0"),
        ("2027-01-06", "8"),
        ("2027-12-31", "9"),
        ("2028-01-01", "4"),
    ] {
        record_value(cycles, &sleep, on, number(hours)).await;
    }
    for (on, point) in [("2027-03-01", 3), ("2027-03-02", 4), ("2027-06-01", 5)] {
        record_value(cycles, &energy, on, Value::Scale(point)).await;
    }
    for (on, yes) in [
        ("2027-02-01", true),
        ("2027-02-02", false),
        ("2027-02-03", true),
    ] {
        record_value(cycles, &ran, on, Value::YesNo(yes)).await;
    }
    record_value(cycles, &read, "2027-05-05", Value::YesNo(true)).await;
    record_value(cycles, &swam, "2026-05-05", Value::YesNo(true)).await;
    // Swam first: archiving Read moves the Trackers after it up a version.
    archive_tracker(cycles, &swam).await;
    archive_tracker(cycles, &read).await;

    let (_, rollup) = get(cycles, YEAR).await;

    type Month<'a> = (usize, &'a str, u32, u32);
    let year =
        |t: &Tracker, days, average: Option<&str>, yes_days: Option<u32>, months: &[Month]| {
            let empty = MonthAverage {
                average: None,
                days_recorded: 0,
                yes_days: yes_days.map(|_| 0),
            };
            let mut by_month = vec![empty; 12];
            for (month, average, days_recorded, yes) in months {
                by_month[month - 1] = MonthAverage {
                    average: Some((*average).into()),
                    days_recorded: *days_recorded,
                    yes_days: yes_days.map(|_| *yes),
                };
            }
            TrackerYear {
                summary: Some(TrackerSummary {
                    tracker_id: t.id.clone(),
                    days_recorded: days,
                    average: average.map(Into::into),
                    yes_days,
                }),
                months: by_month,
            }
        };
    assert_eq!(
        rollup.trackers,
        [
            // 30.5 over 4 days is 7.625.
            year(
                &sleep,
                4,
                Some("7.6"),
                None,
                &[(1, "7.2", 3, 0), (12, "9", 1, 0)]
            ),
            year(
                &energy,
                3,
                Some("4"),
                None,
                &[(3, "3.5", 2, 0), (6, "5", 1, 0)]
            ),
            year(&ran, 3, None, Some(2), &[(2, "0.67", 3, 2)]),
            year(&read, 1, None, Some(1), &[(5, "1", 1, 1)]),
        ]
    );
}

#[tokio::test]
async fn a_dropped_goal_is_in_the_year_that_it_was_dropped_in() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let aspiration = Uuid::now_v7().to_string();
    c.alignment
        .create_aspiration(CreateAspirationRequest {
            id: aspiration.clone(),
            title: "Work".into(),
            why: String::new(),
        })
        .await
        .expect("CreateAspiration");
    let newsletter = create_goal(&mut c, &aspiration, "Newsletter", "2028-06-30").await;
    let older = create_goal(&mut c, &aspiration, "Podcast", "2028-05-31").await;
    let let_go = |id: &str, title: &str, target: &str, dropped_on: Option<&str>| YearDroppedGoal {
        id: id.into(),
        title: title.into(),
        target: target.into(),
        dropped_on: dropped_on.map(Into::into),
    };
    let newsletter_on = |day| let_go(&newsletter, "Newsletter", "2028-06-30", Some(day));

    let dropped = drop_goal(&mut c, &newsletter, "2027-09-01").await;
    // A second drop is a retry, and the day stays.
    drop_goal(&mut c, &newsletter, "2027-10-01").await;
    assert_eq!(
        goals_dropped(&mut c, YEAR).await,
        [newsletter_on("2027-09-01")]
    );
    assert_eq!(goals_dropped(&mut c, 2028).await, []);

    let undo = TakeBackDropRequest { dropped };
    c.alignment
        .take_back_drop(undo)
        .await
        .expect("TakeBackDrop");
    assert_eq!(goals_dropped(&mut c, YEAR).await, []);

    drop_goal(&mut c, &newsletter, "2027-11-01").await;
    set_goal_status(&mut c, &newsletter, GoalStatus::Active).await;
    assert_eq!(goals_dropped(&mut c, YEAR).await, []);
    drop_goal(&mut c, &newsletter, "2027-12-01").await;
    assert_eq!(
        goals_dropped(&mut c, YEAR).await,
        [newsletter_on("2027-12-01")]
    );

    // As one that was dropped before LifeOS kept the day.
    drop_goal(&mut c, &older, "2027-12-02").await;
    let mut sql = PgConnection::connect(&db.url()).await.unwrap();
    sqlx::query("UPDATE goals SET dropped_on = NULL WHERE title = 'Podcast'")
        .execute(&mut sql)
        .await
        .unwrap();
    assert_eq!(goals_dropped(&mut c, YEAR).await.len(), 1);
    assert_eq!(
        goals_dropped(&mut c, 2028).await,
        [let_go(&older, "Podcast", "2028-05-31", None)]
    );
}

async fn drop_goal(c: &mut Clients, id: &str, today: &str) -> Option<Dropped> {
    let request = DropGoalRequest {
        goal_id: id.into(),
        today: today.into(),
    };
    let reply = c.alignment.drop_goal(request).await.expect("DropGoal");
    reply.into_inner().dropped
}

async fn goals_dropped(c: &mut Clients, year: i32) -> Vec<YearDroppedGoal> {
    get(&mut c.cycles, year).await.1.goals_dropped
}

#[tokio::test]
async fn an_empty_year_reads_at_version_0_with_an_empty_roll_up() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    let (review, rollup) = get(&mut c.cycles, 2029).await;

    assert_eq!(review, empty(2029));
    assert_eq!(
        rollup,
        YearRollup {
            actions_completed: 0,
            goals_completed: vec![],
            goals_dropped: vec![],
            duo_cycles: vec![],
            weekly_reviews_completed: 0,
            weeks: 53,
            weeks_since: None,
            notables_by_kind: notables([0; 5]),
            trackers: vec![],
        }
    );
}

#[tokio::test]
async fn the_weeks_of_the_first_year_count_from_the_first_one_with_anything_in_it() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let weeks = async |c: &mut Clients, year| {
        let (_, rollup) = get(&mut c.cycles, year).await;
        (rollup.weeks, rollup.weeks_since)
    };
    let since = |weeks, monday: &str| (weeks, Some(monday.to_owned()));

    // A dropped Action is not a start.
    let dropped = create_action(&mut c, "2027-02-02").await;
    c.focus
        .drop_action(DropActionRequest {
            id: dropped,
            on: "2027-02-02".into(),
        })
        .await
        .expect("DropAction");
    assert_eq!(weeks(&mut c, YEAR).await, (52, None));

    // Each one is on an earlier day than the ones before it.
    let action = create_action(&mut c, "2027-12-14").await;
    assert_eq!(weeks(&mut c, YEAR).await, since(3, "2027-12-13"));
    c.focus
        .complete_action(CompleteActionRequest {
            id: action,
            on: "2027-12-08".into(),
        })
        .await
        .expect("CompleteAction");
    assert_eq!(weeks(&mut c, YEAR).await, since(4, "2027-12-06"));
    c.cycles
        .save_daily_entry(SaveDailyEntryRequest {
            date: "2027-11-30".into(),
            success_ids: vec![],
            reflection: "A start.".into(),
            expected_version: 0,
        })
        .await
        .expect("SaveDailyEntry");
    assert_eq!(weeks(&mut c, YEAR).await, since(5, "2027-11-29"));
    let ran = define_tracker(&mut c.cycles, "Ran", Kind::YesNo(YesNoKind {})).await;
    record_value(&mut c.cycles, &ran, "2027-11-28", Value::YesNo(true)).await;
    assert_eq!(weeks(&mut c, YEAR).await, since(6, "2027-11-22"));
    c.cycles
        .save_weekly_review(SaveWeeklyReviewRequest {
            week: "2027-11-15".into(),
            done_steps: vec![],
            notes: String::new(),
            completed: true,
            expected_version: 0,
        })
        .await
        .expect("SaveWeeklyReview");
    assert_eq!(weeks(&mut c, YEAR).await, since(7, "2027-11-15"));

    assert_eq!(weeks(&mut c, YEAR + 1).await, (52, None));
    assert_eq!(weeks(&mut c, YEAR - 1).await, (0, None));
}

#[tokio::test]
async fn a_save_trims_the_fields_and_adds_one_to_the_version() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    let saved = save(
        &mut c.cycles,
        request(" Ran a 10K\nMoved house \n", "", "", false, 0),
    )
    .await;
    assert_eq!(saved, review("Ran a 10K\nMoved house", "", "", false, 1));

    // A save equal to the stored review keeps the version.
    let same = save(
        &mut c.cycles,
        request("Ran a 10K\nMoved house", "", "", false, 1),
    )
    .await;
    assert_eq!(same, saved);
    assert_eq!(get(&mut c.cycles, YEAR).await.0, saved);
}

#[tokio::test]
async fn a_stale_save_is_aborted_and_changes_nothing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let first = save(&mut c.cycles, request("First", "", "", false, 0)).await;

    for expected_version in [0, 2] {
        let status = c
            .cycles
            .save_annual_review(request("Second", "", "", false, expected_version))
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::Aborted, "{status:?}");
        assert!(
            status.message().starts_with("expected_version: "),
            "{status:?}"
        );
    }

    assert_eq!(get(&mut c.cycles, YEAR).await.0, first);
}

#[tokio::test]
async fn complete_locks_the_review_and_reopen_unlocks_it() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    save(&mut c.cycles, request("10K", "Rest", "Marathon", false, 0)).await;

    let completed = save(&mut c.cycles, request("10K", "Rest", "Marathon", true, 1)).await;
    assert_eq!(completed, review("10K", "Rest", "Marathon", true, 2));

    for change in [
        request("Half", "Rest", "Marathon", true, 2),
        request("10K", "", "Marathon", true, 2),
        request("10K", "Rest", "Swim", true, 2),
    ] {
        let status = c.cycles.save_annual_review(change).await.unwrap_err();
        assert_eq!(status.code(), Code::FailedPrecondition, "{status:?}");
    }
    assert_eq!(get(&mut c.cycles, YEAR).await.0, completed);
    // Sending the complete review again changes nothing.
    let again = save(&mut c.cycles, request(" 10K ", "Rest", "Marathon", true, 2)).await;
    assert_eq!(again, completed);

    let reopened = save(&mut c.cycles, request("10K", "Rest", "Swim", false, 2)).await;
    assert_eq!(reopened, review("10K", "Rest", "Swim", false, 3));
    let changed = save(&mut c.cycles, request("Half", "Rest", "Swim", false, 3)).await;
    assert_eq!(changed, review("Half", "Rest", "Swim", false, 4));
    assert_eq!(get(&mut c.cycles, YEAR).await.0, changed);
}

#[tokio::test]
async fn of_concurrent_first_saves_exactly_one_lands() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    let mut saves = tokio::task::JoinSet::new();
    for n in 0..16 {
        let mut client = connect(server.addr).await.cycles;
        let req = request(&format!("Highlights {n}"), "", "", false, 0);
        saves.spawn(async move {
            client
                .save_annual_review(req)
                .await
                .map(|r| r.into_inner().annual_review.unwrap())
        });
    }
    let mut landed = Vec::new();
    while let Some(result) = saves.join_next().await {
        match result.unwrap() {
            Ok(review) => landed.push(review),
            Err(status) => assert_eq!(status.code(), Code::Aborted, "{status:?}"),
        }
    }

    assert_eq!(landed.len(), 1, "{landed:?}");
    assert_eq!(landed[0].version, 1);
    assert_eq!(get(&mut c.cycles, YEAR).await.0, landed[0]);
}

#[tokio::test]
async fn a_bad_year_or_a_long_field_is_invalid_argument() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    for year in [0, -1, 10_000, i32::MAX] {
        let status = c
            .cycles
            .get_annual_review(GetAnnualReviewRequest { year })
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::InvalidArgument, "{status:?}");
        assert!(status.message().starts_with("year: "), "{status:?}");
    }

    let long = "x".repeat(10_001);
    let mut bad_year = request("Notes", "", "", false, 0);
    bad_year.year = 10_000;
    for (bad, field) in [
        (bad_year, "year: "),
        (request(&long, "", "", false, 0), "highlights: "),
        (request("", &long, "", false, 0), "lessons: "),
        (request("", "", &long, false, 0), "next_focus: "),
    ] {
        let status = c.cycles.save_annual_review(bad).await.unwrap_err();
        assert_eq!(status.code(), Code::InvalidArgument, "{status:?}");
        assert!(status.message().starts_with(field), "{status:?}");
    }

    // The longest text fits.
    let longest = "x".repeat(10_000);
    let saved = save(&mut c.cycles, request(&longest, "", "", false, 0)).await;
    assert_eq!(saved.highlights, longest);
}

#[tokio::test]
async fn the_review_survives_a_server_restart() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    seed_year(&mut c).await;
    save(&mut c.cycles, request("10K", "Rest", "Marathon", false, 0)).await;
    let saved = save(&mut c.cycles, request("10K", "Rest", "Marathon", true, 1)).await;
    let before = get(&mut c.cycles, YEAR).await;
    drop(server);

    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    let after = get(&mut c.cycles, YEAR).await;
    assert_eq!(after, before);
    assert_eq!(after.0, saved);
}

fn empty(year: i32) -> AnnualReview {
    AnnualReview {
        year,
        highlights: String::new(),
        lessons: String::new(),
        next_focus: String::new(),
        completed: false,
        version: 0,
    }
}

fn review(
    highlights: &str,
    lessons: &str,
    next_focus: &str,
    completed: bool,
    version: i64,
) -> AnnualReview {
    AnnualReview {
        year: YEAR,
        highlights: highlights.into(),
        lessons: lessons.into(),
        next_focus: next_focus.into(),
        completed,
        version,
    }
}

fn request(
    highlights: &str,
    lessons: &str,
    next_focus: &str,
    completed: bool,
    expected_version: i64,
) -> SaveAnnualReviewRequest {
    SaveAnnualReviewRequest {
        year: YEAR,
        highlights: highlights.into(),
        lessons: lessons.into(),
        next_focus: next_focus.into(),
        completed,
        expected_version,
    }
}

/// The counts in kind order: Action, Goal, Project, NeuroBit, Person.
fn notables(counts: [u32; 5]) -> Vec<NotableCount> {
    [
        NotableKind::Action,
        NotableKind::Goal,
        NotableKind::Project,
        NotableKind::NeuroBit,
        NotableKind::Person,
    ]
    .into_iter()
    .zip(counts)
    .map(|(kind, count)| NotableCount {
        kind: kind.into(),
        count,
    })
    .collect()
}

async fn connect(addr: SocketAddr) -> Clients {
    let url = format!("http://{addr}");
    Clients {
        cycles: CycleServiceClient::connect(url.clone()).await.unwrap(),
        focus: FocusServiceClient::connect(url.clone()).await.unwrap(),
        alignment: AlignmentServiceClient::connect(url.clone()).await.unwrap(),
        knowledge: KnowledgeServiceClient::connect(url).await.unwrap(),
    }
}

async fn get(cycles: &mut Cycles, year: i32) -> (AnnualReview, YearRollup) {
    let response = cycles
        .get_annual_review(GetAnnualReviewRequest { year })
        .await
        .expect("GetAnnualReview")
        .into_inner();
    (
        response.annual_review.expect("the review"),
        response.rollup.expect("the roll-up"),
    )
}

async fn save(cycles: &mut Cycles, request: SaveAnnualReviewRequest) -> AnnualReview {
    cycles
        .save_annual_review(request)
        .await
        .expect("SaveAnnualReview")
        .into_inner()
        .annual_review
        .expect("SaveAnnualReview returns the review")
}

/// Stores an open Action due on `do_date` and returns its id.
async fn create_action(c: &mut Clients, do_date: &str) -> String {
    let id = Uuid::now_v7().to_string();
    c.focus
        .create_action(CreateActionRequest {
            id: id.clone(),
            title: format!("Done on {do_date}"),
            do_date: do_date.into(),
            priority: Priority::P2.into(),
            project_id: None,
            ..CreateActionRequest::default()
        })
        .await
        .expect("CreateAction");
    id
}

async fn create_goal(c: &mut Clients, aspiration: &str, title: &str, target: &str) -> String {
    let id = Uuid::now_v7().to_string();
    c.alignment
        .create_goal(CreateGoalRequest {
            id: id.clone(),
            aspiration_id: aspiration.into(),
            title: title.into(),
            target: target.into(),
            created_on: "2027-01-04".into(),
            starts_on: None,
        })
        .await
        .expect("CreateGoal");
    id
}

async fn set_goal_status(c: &mut Clients, goal: &str, status: GoalStatus) {
    c.alignment
        .set_goal_status(SetGoalStatusRequest {
            goal_id: goal.into(),
            status: status.into(),
        })
        .await
        .expect("SetGoalStatus");
}

async fn create_duo_cycle(c: &mut Clients, start: &str, achieved: &[bool]) -> DuoCycle {
    c.cycles
        .create_duo_cycle(CreateDuoCycleRequest {
            id: Uuid::now_v7().to_string(),
            start: start.into(),
            priorities: achieved
                .iter()
                .enumerate()
                .map(|(i, achieved)| DuoPriority {
                    title: format!("Priority {i}"),
                    goal_id: None,
                    achieved: *achieved,
                })
                .collect(),
        })
        .await
        .expect("CreateDuoCycle")
        .into_inner()
        .duo_cycle
        .expect("CreateDuoCycle returns the cycle")
}
