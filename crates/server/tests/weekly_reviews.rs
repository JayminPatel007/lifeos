//! Weekly reviews and their roll-ups through the real `server` binary and
//! the gRPC client only.

mod common;

use std::net::SocketAddr;

use common::{ServerProcess, TestDatabase, archive_tracker, define_tracker, record_value};
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::cycle_service_client::CycleServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::tracked_value::Value;
use proto::lifeos::v1::tracker_kind::Kind;
use proto::lifeos::v1::{
    CompleteActionRequest, CreateActionRequest, CreateAspirationRequest, CreateDuoCycleRequest,
    CreateGoalRequest, CreateProjectRequest, DayRollup, DuoPriority, GetWeeklyReviewRequest,
    GoalStatus, NumberKind, Priority, ProjectStatus, ReviewStep, RollupItem, SaveDailyEntryRequest,
    SaveWeeklyReviewRequest, ScaleKind, SetGoalStatusRequest, SetProjectStatusRequest,
    StarredAction, Tracker, TrackerSummary, WeekRollup, WeeklyReview, YesNoKind,
};
use tonic::Code;
use tonic::transport::Channel;
use uuid::Uuid;

/// The reviewed week, Monday 2027-01-11 to Sunday 2027-01-17.
const WEEK: &str = "2027-01-11";
const MON: &str = "2027-01-11";
const TUE: &str = "2027-01-12";
const WED: &str = "2027-01-13";
const THU: &str = "2027-01-14";
const FRI: &str = "2027-01-15";
const SAT: &str = "2027-01-16";
const SUN: &str = "2027-01-17";
const SUNDAY_BEFORE: &str = "2027-01-10";
const MONDAY_AFTER: &str = "2027-01-18";
/// Two weeks before `WEEK`, so `WEEK` is the DuoCycle's week 3.
const DUO_START: &str = "2026-12-28";
/// Every step, in checklist order.
const ALL_STEPS: [ReviewStep; 5] = [
    ReviewStep::Pillars,
    ReviewStep::AspirationsWithoutGoal,
    ReviewStep::StalledProjects,
    ReviewStep::DuoCyclePriorities,
    ReviewStep::PlanNextWeek,
];

type Cycles = CycleServiceClient<Channel>;
type Focus = FocusServiceClient<Channel>;
type Alignment = AlignmentServiceClient<Channel>;

struct Clients {
    cycles: Cycles,
    focus: Focus,
    alignment: Alignment,
}

/// What `seed_week` stored, by the names the tests use.
struct Seeded {
    spanish: String,
    train: String,
    recover: String,
    run: String,
    call: String,
    physio: String,
    duo_cycle: String,
}

/// Seeds one week:
/// - Monday: three Actions completed, one of them due Friday and one in the
///   Project "Train for the 10K".
/// - Wednesday: two completed, one of them due the Sunday before, and two
///   stars: "Run 5K" (done) and "Call mom" (open).
/// - Friday: a reflection.
/// - An Action due Monday completed the Monday after, which no day counts.
/// - "Learn Spanish": an Active aspiration with no Goal.
/// - "Health that lasts" with an Active Goal, whose Active Project "Train
///   for the 10K" has no open Action and whose Active Project "Recover" has
///   one, and a Planned Project with none.
/// - A DuoCycle whose week 3 is the reviewed week.
async fn seed_week(c: &mut Clients) -> Seeded {
    let health = create_aspiration(&mut c.alignment, "Health that lasts").await;
    let spanish = create_aspiration(&mut c.alignment, "Learn Spanish").await;
    let goal = create_goal(&mut c.alignment, &health, GoalStatus::Active).await;
    let train = create_project(&mut c.alignment, &goal, "Train for the 10K", true).await;
    let recover = create_project(&mut c.alignment, &goal, "Recover", true).await;
    create_project(&mut c.alignment, &goal, "Someday marathon", false).await;

    let plan = create(&mut c.focus, "Plan the week", MON, None).await;
    complete(&mut c.focus, &plan, MON).await;
    let rent = create(&mut c.focus, "Pay rent", FRI, None).await;
    complete(&mut c.focus, &rent, MON).await;
    let long_run = create(&mut c.focus, "Long run", MON, Some(&train)).await;
    complete(&mut c.focus, &long_run, MON).await;
    let run = create(&mut c.focus, "Run 5K", WED, None).await;
    complete(&mut c.focus, &run, WED).await;
    let report = create(&mut c.focus, "Write report", SUNDAY_BEFORE, None).await;
    complete(&mut c.focus, &report, WED).await;
    let call = create(&mut c.focus, "Call mom", WED, None).await;
    let physio = create(&mut c.focus, "Book physio", TUE, Some(&recover)).await;
    let late = create(&mut c.focus, "Tidy desk", MON, None).await;
    complete(&mut c.focus, &late, MONDAY_AFTER).await;

    save_entry(&mut c.cycles, WED, &[&run, &call], "").await;
    save_entry(&mut c.cycles, FRI, &[], "Good run, slow start.").await;
    let duo_cycle = Uuid::now_v7().to_string();
    c.cycles
        .create_duo_cycle(CreateDuoCycleRequest {
            id: duo_cycle.clone(),
            start: DUO_START.into(),
            priorities: vec![DuoPriority {
                title: "Ship LifeOS phase 4".into(),
                goal_id: None,
                achieved: false,
            }],
        })
        .await
        .expect("CreateDuoCycle");
    Seeded {
        spanish,
        train,
        recover,
        run,
        call,
        physio,
        duo_cycle,
    }
}

fn item(id: &str, title: &str) -> RollupItem {
    RollupItem {
        id: id.into(),
        title: title.into(),
    }
}

#[tokio::test]
async fn the_roll_up_of_a_seeded_week_matches_each_day_and_count() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let seeded = seed_week(&mut c).await;

    let (review, rollup) = get(&mut c.cycles, WEEK).await;

    assert_eq!(review, empty(WEEK));
    assert_eq!(
        rollup,
        WeekRollup {
            days: vec![
                day(MON, 3, vec![], ""),
                day(TUE, 0, vec![], ""),
                day(
                    WED,
                    2,
                    vec![
                        starred(&seeded.run, "Run 5K", true),
                        starred(&seeded.call, "Call mom", false),
                    ],
                    "",
                ),
                day(THU, 0, vec![], ""),
                day(FRI, 0, vec![], "Good run, slow start."),
                day(SAT, 0, vec![], ""),
                day(SUN, 0, vec![], ""),
            ],
            aspirations_without_goal: 1,
            stalled_projects: 1,
            duo_cycle_id: Some(seeded.duo_cycle),
            duo_cycle_week: 3,
            trackers: vec![],
            unserved_aspirations: vec![item(&seeded.spanish, "Learn Spanish")],
            projects_without_action: vec![item(&seeded.train, "Train for the 10K")],
        }
    );
}

/// Seeds four Trackers' values around the week and reads its roll-up:
/// - Sleep, 1 decimal: 7.5, 6.0, and 8 in the week, and 9 the Monday after.
/// - Energy, a Scale: 4 and 5.
/// - Ran, a Yes/No: yes, no, yes.
/// - Read, archived after a yes on Wednesday, and Swam, archived after a yes
///   the Sunday before, so only Read has a value in the week.
/// - Stretch, active with no value.
#[tokio::test]
async fn the_roll_up_of_a_seeded_week_shows_each_trackers_values_and_summary() {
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
    let stretch = define_tracker(cycles, "Stretch", Kind::YesNo(YesNoKind {})).await;
    let number = |text: &str| Value::Number(text.into());

    let sleep_mon = record_value(cycles, &sleep, MON, number("7.5")).await;
    let sleep_tue = record_value(cycles, &sleep, TUE, number("6.0")).await;
    let sleep_wed = record_value(cycles, &sleep, WED, number("8")).await;
    record_value(cycles, &sleep, MONDAY_AFTER, number("9")).await;
    let energy_mon = record_value(cycles, &energy, MON, Value::Scale(4)).await;
    let energy_thu = record_value(cycles, &energy, THU, Value::Scale(5)).await;
    let ran_mon = record_value(cycles, &ran, MON, Value::YesNo(true)).await;
    let ran_tue = record_value(cycles, &ran, TUE, Value::YesNo(false)).await;
    let ran_sun = record_value(cycles, &ran, SUN, Value::YesNo(true)).await;
    let read_wed = record_value(cycles, &read, WED, Value::YesNo(true)).await;
    record_value(cycles, &swam, SUNDAY_BEFORE, Value::YesNo(true)).await;
    // Swam first: archiving Read moves the Trackers after it up a version.
    archive_tracker(cycles, &swam).await;
    archive_tracker(cycles, &read).await;

    let (_, rollup) = get(cycles, WEEK).await;

    let summary = |t: &Tracker, days, average: Option<&str>, yes_days| TrackerSummary {
        tracker_id: t.id.clone(),
        days_recorded: days,
        average: average.map(Into::into),
        yes_days,
    };
    assert_eq!(
        rollup.trackers,
        [
            summary(&sleep, 3, Some("7.2"), None),
            summary(&energy, 2, Some("4.5"), None),
            summary(&ran, 3, None, Some(2)),
            // Stretch moved up to position 3 when Read was archived.
            summary(&stretch, 0, None, Some(0)),
            summary(&read, 1, None, Some(1)),
        ]
    );
    let values: Vec<_> = rollup.days.into_iter().map(|d| d.values).collect();
    assert_eq!(
        values,
        [
            vec![sleep_mon, energy_mon, ran_mon],
            vec![sleep_tue, ran_tue],
            vec![sleep_wed, read_wed],
            vec![energy_thu],
            vec![],
            vec![],
            vec![ran_sun],
        ]
    );
}

#[tokio::test]
async fn completing_an_action_changes_the_next_read_of_the_roll_up() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let seeded = seed_week(&mut c).await;
    let (_, before) = get(&mut c.cycles, WEEK).await;

    // The starred Action due Wednesday is done on Thursday, so Wednesday
    // still counts it as not done. The only open Action of "Recover" is done
    // on Tuesday, which stalls it.
    complete(&mut c.focus, &seeded.call, THU).await;
    complete(&mut c.focus, &seeded.physio, TUE).await;

    let (_, after) = get(&mut c.cycles, WEEK).await;
    let completed = |r: &WeekRollup| r.days.iter().map(|d| d.completed).collect::<Vec<_>>();
    assert_eq!(completed(&before), [3, 0, 2, 0, 0, 0, 0]);
    assert_eq!(completed(&after), [3, 1, 2, 1, 0, 0, 0]);
    assert_eq!(
        after.days[2].success,
        [
            starred(&seeded.run, "Run 5K", true),
            starred(&seeded.call, "Call mom", false),
        ]
    );
    assert_eq!(after.stalled_projects, 2);
    assert_eq!(
        after.projects_without_action,
        [
            item(&seeded.recover, "Recover"),
            item(&seeded.train, "Train for the 10K"),
        ]
    );
    assert_eq!(after.aspirations_without_goal, 1);
}

#[tokio::test]
async fn an_empty_week_reads_at_version_0_with_seven_empty_days() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    let (review, rollup) = get(&mut c.cycles, WEEK).await;

    assert_eq!(review, empty(WEEK));
    assert_eq!(
        rollup,
        WeekRollup {
            days: [MON, TUE, WED, THU, FRI, SAT, SUN]
                .map(|d| day(d, 0, vec![], ""))
                .to_vec(),
            aspirations_without_goal: 0,
            stalled_projects: 0,
            duo_cycle_id: None,
            duo_cycle_week: 0,
            trackers: vec![],
            unserved_aspirations: vec![],
            projects_without_action: vec![],
        }
    );
}

#[tokio::test]
async fn a_completed_review_refuses_changes_until_reopened() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let two = [ReviewStep::Pillars, ReviewStep::StalledProjects];
    save(&mut c.cycles, request(&two, "Calm week", false, 0)).await;

    let completed = save(&mut c.cycles, request(&two, "Calm week", true, 1)).await;
    assert_eq!(completed, review(&two, "Calm week", true, 2));

    let three = [
        ReviewStep::Pillars,
        ReviewStep::StalledProjects,
        ReviewStep::PlanNextWeek,
    ];
    for change in [
        request(&three, "Calm week", true, 2),
        request(&two, "Busy week", true, 2),
        request(&[], "Calm week", true, 2),
    ] {
        let status = c.cycles.save_weekly_review(change).await.unwrap_err();
        assert_eq!(status.code(), Code::FailedPrecondition, "{status:?}");
    }
    assert_eq!(get(&mut c.cycles, WEEK).await.0, completed);
    // Completing again is idempotent.
    let again = save(&mut c.cycles, request(&two, " Calm week ", true, 2)).await;
    assert_eq!(again, completed);

    let reopened = save(&mut c.cycles, request(&two, "Calm week", false, 2)).await;
    assert_eq!(reopened, review(&two, "Calm week", false, 3));
    let changed = save(&mut c.cycles, request(&three, "Busy week", false, 3)).await;
    assert_eq!(changed, review(&three, "Busy week", false, 4));
    assert_eq!(get(&mut c.cycles, WEEK).await.0, changed);
}

#[tokio::test]
async fn a_stale_save_is_aborted_and_changes_nothing() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let first = save(
        &mut c.cycles,
        request(&[ReviewStep::Pillars], "First", false, 0),
    )
    .await;

    for expected_version in [0, 2] {
        let status = c
            .cycles
            .save_weekly_review(request(&[], "Second", false, expected_version))
            .await
            .unwrap_err();
        assert_eq!(status.code(), Code::Aborted, "{status:?}");
        assert!(
            status.message().starts_with("expected_version: "),
            "{status:?}"
        );
    }

    assert_eq!(get(&mut c.cycles, WEEK).await.0, first);
}

#[tokio::test]
async fn of_concurrent_first_saves_exactly_one_lands() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    let landed = race_saves(server.addr, 0).await;

    assert_eq!(landed.version, 1);
    assert_eq!(get(&mut c.cycles, WEEK).await.0, landed);
}

#[tokio::test]
async fn of_concurrent_later_saves_exactly_one_lands() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    save(&mut c.cycles, request(&[], "First", false, 0)).await;

    let landed = race_saves(server.addr, 1).await;

    assert_eq!(landed.version, 2);
    assert_eq!(get(&mut c.cycles, WEEK).await.0, landed);
}

#[tokio::test]
async fn a_week_that_is_not_a_monday_and_an_unknown_step_are_invalid_argument() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    let status = c
        .cycles
        .get_weekly_review(GetWeeklyReviewRequest { week: TUE.into() })
        .await
        .unwrap_err();
    assert_eq!(status.code(), Code::InvalidArgument, "{status:?}");
    assert!(status.message().starts_with("week: "), "{status:?}");

    let mut tuesday = request(&[], "Notes", false, 0);
    tuesday.week = TUE.into();
    let mut unspecified = request(&[], "Notes", false, 0);
    unspecified.done_steps = vec![ReviewStep::Unspecified.into()];
    let mut unknown = request(&[], "Notes", false, 0);
    unknown.done_steps = vec![99];
    for (bad, field) in [
        (tuesday, "week: "),
        (unspecified, "done_steps: "),
        (unknown, "done_steps: "),
    ] {
        let status = c.cycles.save_weekly_review(bad).await.unwrap_err();
        assert_eq!(status.code(), Code::InvalidArgument, "{status:?}");
        assert!(status.message().starts_with(field), "{status:?}");
    }

    assert_eq!(get(&mut c.cycles, WEEK).await.0, empty(WEEK));
}

#[tokio::test]
async fn repeated_steps_count_once_and_come_back_in_checklist_order() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    let saved = save(
        &mut c.cycles,
        request(
            &[
                ReviewStep::PlanNextWeek,
                ReviewStep::Pillars,
                ReviewStep::PlanNextWeek,
            ],
            "",
            false,
            0,
        ),
    )
    .await;

    assert_eq!(
        saved,
        review(
            &[ReviewStep::Pillars, ReviewStep::PlanNextWeek],
            "",
            false,
            1
        )
    );
    assert_eq!(get(&mut c.cycles, WEEK).await.0, saved);
}

#[tokio::test]
async fn the_review_survives_a_server_restart() {
    let db = TestDatabase::create().await;
    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;
    let seeded = seed_week(&mut c).await;
    save(&mut c.cycles, request(&ALL_STEPS, "All done", false, 0)).await;
    let saved = save(&mut c.cycles, request(&ALL_STEPS, "All done", true, 1)).await;
    let before = get(&mut c.cycles, WEEK).await;
    drop(server);

    let server = ServerProcess::start(&db.url());
    let mut c = connect(server.addr).await;

    let after = get(&mut c.cycles, WEEK).await;
    assert_eq!(after, before);
    assert_eq!(after.0, saved);
    assert_eq!(after.1.duo_cycle_id, Some(seeded.duo_cycle));
}

/// Sends 16 different saves at `version` at once. Exactly one may land, and
/// the rest must be ABORTED. Returns the one that landed.
async fn race_saves(addr: SocketAddr, version: i64) -> WeeklyReview {
    let mut saves = tokio::task::JoinSet::new();
    for n in 0..16 {
        let mut client = connect(addr).await.cycles;
        let req = request(
            &[ReviewStep::Pillars],
            &format!("Notes {n}"),
            false,
            version,
        );
        saves.spawn(async move {
            client
                .save_weekly_review(req)
                .await
                .map(|r| r.into_inner().weekly_review.unwrap())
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
    landed.remove(0)
}

fn empty(week: &str) -> WeeklyReview {
    WeeklyReview {
        week: week.into(),
        done_steps: vec![],
        notes: "".into(),
        completed: false,
        version: 0,
    }
}

fn review(steps: &[ReviewStep], notes: &str, completed: bool, version: i64) -> WeeklyReview {
    WeeklyReview {
        week: WEEK.into(),
        done_steps: steps.iter().map(|s| (*s).into()).collect(),
        notes: notes.into(),
        completed,
        version,
    }
}

fn request(
    steps: &[ReviewStep],
    notes: &str,
    completed: bool,
    expected_version: i64,
) -> SaveWeeklyReviewRequest {
    SaveWeeklyReviewRequest {
        week: WEEK.into(),
        done_steps: steps.iter().map(|s| (*s).into()).collect(),
        notes: notes.into(),
        completed,
        expected_version,
    }
}

fn day(date: &str, completed: u32, success: Vec<StarredAction>, reflection: &str) -> DayRollup {
    DayRollup {
        date: date.into(),
        completed,
        success,
        reflection: reflection.into(),
        values: vec![],
    }
}

fn starred(id: &str, title: &str, done: bool) -> StarredAction {
    StarredAction {
        id: id.into(),
        title: title.into(),
        done,
    }
}

async fn connect(addr: SocketAddr) -> Clients {
    let url = format!("http://{addr}");
    Clients {
        cycles: CycleServiceClient::connect(url.clone()).await.unwrap(),
        focus: FocusServiceClient::connect(url.clone()).await.unwrap(),
        alignment: AlignmentServiceClient::connect(url).await.unwrap(),
    }
}

async fn get(cycles: &mut Cycles, week: &str) -> (WeeklyReview, WeekRollup) {
    let response = cycles
        .get_weekly_review(GetWeeklyReviewRequest { week: week.into() })
        .await
        .expect("GetWeeklyReview")
        .into_inner();
    (
        response.weekly_review.expect("the review"),
        response.rollup.expect("the roll-up"),
    )
}

async fn save(cycles: &mut Cycles, request: SaveWeeklyReviewRequest) -> WeeklyReview {
    cycles
        .save_weekly_review(request)
        .await
        .expect("SaveWeeklyReview")
        .into_inner()
        .weekly_review
        .expect("SaveWeeklyReview returns the review")
}

async fn save_entry(cycles: &mut Cycles, date: &str, success: &[&String], reflection: &str) {
    cycles
        .save_daily_entry(SaveDailyEntryRequest {
            date: date.into(),
            success_ids: success.iter().map(|id| id.to_string()).collect(),
            reflection: reflection.into(),
            expected_version: 0,
        })
        .await
        .expect("SaveDailyEntry");
}

async fn create_aspiration(alignment: &mut Alignment, title: &str) -> String {
    let id = Uuid::now_v7().to_string();
    alignment
        .create_aspiration(CreateAspirationRequest {
            id: id.clone(),
            title: title.into(),
            why: String::new(),
        })
        .await
        .expect("CreateAspiration");
    id
}

async fn create_goal(alignment: &mut Alignment, aspiration: &str, status: GoalStatus) -> String {
    let id = Uuid::now_v7().to_string();
    alignment
        .create_goal(CreateGoalRequest {
            id: id.clone(),
            aspiration_id: aspiration.into(),
            title: "Run a 10K".into(),
            target: "2027-06-30".into(),
            created_on: "2027-01-04".into(),
            starts_on: None,
        })
        .await
        .expect("CreateGoal");
    alignment
        .set_goal_status(SetGoalStatusRequest {
            goal_id: id.clone(),
            status: status.into(),
        })
        .await
        .expect("SetGoalStatus");
    id
}

async fn create_project(
    alignment: &mut Alignment,
    goal: &str,
    title: &str,
    active: bool,
) -> String {
    let id = Uuid::now_v7().to_string();
    alignment
        .create_project(CreateProjectRequest {
            id: id.clone(),
            goal_id: goal.into(),
            title: title.into(),
            target: "2027-03-31".into(),
        })
        .await
        .expect("CreateProject");
    if active {
        alignment
            .set_project_status(SetProjectStatusRequest {
                project_id: id.clone(),
                status: ProjectStatus::Active.into(),
            })
            .await
            .expect("SetProjectStatus");
    }
    id
}

/// Stores an open P1 Action and returns its id.
async fn create(focus: &mut Focus, title: &str, do_date: &str, project: Option<&str>) -> String {
    let id = Uuid::now_v7().to_string();
    focus
        .create_action(CreateActionRequest {
            id: id.clone(),
            title: title.into(),
            do_date: do_date.into(),
            priority: Priority::P1.into(),
            project_id: project.map(str::to_owned),
            ..CreateActionRequest::default()
        })
        .await
        .expect("CreateAction");
    id
}

async fn complete(focus: &mut Focus, id: &str, on: &str) {
    focus
        .complete_action(CompleteActionRequest {
            id: id.into(),
            on: on.into(),
        })
        .await
        .expect("CompleteAction");
}
