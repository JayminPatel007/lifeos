//! The end-to-end rig. A scenario boots the real stack with [`Stack`], drives
//! the client's real `App` in an `egui_kittest` harness, and saves screenshots
//! with [`shot`].

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::cycle_service_client::CycleServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::knowledge_service_client::KnowledgeServiceClient;
use proto::lifeos::v1::{
    Action, AddInteractionRequest, AddRoutineTodayRequest, CompleteActionRequest,
    CreateActionRequest, CreateAspirationRequest, CreateDuoCycleRequest, CreateGoalRequest,
    CreateNeuroBitRequest, CreatePersonRequest, CreateProjectRequest, CreateRoutineRequest,
    CreateTopicRequest, CurrentDuoCycleRequest, CurrentDuoCycleResponse, DailyEntry,
    DefineTrackerRequest, DuoCycle, DuoPriority, GetAnnualReviewRequest, GetAnnualReviewResponse,
    GetAspirationDashboardRequest, GetAspirationDashboardResponse, GetDailyEntryRequest,
    GetPersonRequest, GetPersonResponse, GetPillarsRequest, GetTopicPageRequest,
    GetTopicPageResponse, GetWeeklyReviewRequest, GetWeeklyReviewResponse, GoalStatus,
    LifeAspiration, ListAspirationsRequest, ListFocusRequest, ListFocusResponse,
    ListNeuroBitsRequest, ListNotablesRequest, ListPeopleRequest, ListTopicsRequest,
    ListTrackersRequest, ListValuesRequest, MarkNotableRequest, NeuroBit, NeuroBitKind, Notable,
    NotableItem, NotableKind, Person, PersonSummary, PillarsAndPurpose, Priority, ProjectStatus,
    RecordValueRequest, ReviewStep, RoutineStatus, SaveAnnualReviewRequest, SaveDailyEntryRequest,
    SaveNeuroBitRequest, SaveWeeklyReviewRequest, SetActionTopicsRequest, SetGoalStatusRequest,
    SetGoalTopicsRequest, SetPillarsRequest, SetProjectStatusRequest, SetRoutineStatusRequest,
    TopicSummary, TrackedValue, Tracker, TrackerEntry, TrackerKind,
};
use proto::lifeos::v1::{tracked_value, tracker_kind};
use sqlx::{AssertSqlSafe, Connection, Executor, PgConnection};
use tonic::transport::Channel;
use uuid::Uuid;

const POSTGRES: &str = "postgres://lifeos:lifeos@127.0.0.1:55432";
const POSTGRES_TIMEOUT: Duration = Duration::from_secs(30);
const SERVER_STARTUP_TIMEOUT: Duration = Duration::from_secs(30);
/// Overrides where the rig looks for the `server` binary.
const SERVER_BIN_ENV: &str = "LIFEOS_SERVER_BIN";

/// The `server` binary as its own process, on a fresh database in the compose
/// Postgres. Dropping it, also during a panic, kills the server and then drops
/// the database.
pub struct Stack {
    // Fields drop in order: the server goes before its database.
    server: Option<KillOnDrop>,
    addr: SocketAddr,
    db: TestDatabase,
}

impl Stack {
    /// Waits for Postgres, creates `lifeos_e2e_<uuid>`, and starts the server
    /// on a free port.
    pub fn start() -> Stack {
        let db = TestDatabase::create();
        let (server, addr) = spawn_server(&db.url(), "127.0.0.1:0");
        Stack {
            server: Some(server),
            addr,
            db,
        }
    }

    /// The address the server bound.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Kills the server and waits for it to exit. The database stays.
    pub fn stop_server(&mut self) {
        self.server = None;
    }

    /// Kills the server and starts a new server process on the same address
    /// and database, as a restart after a crash or an upgrade would. Returns
    /// once the new process listens.
    pub fn restart_server(&mut self) {
        self.stop_server();
        let (server, addr) = spawn_server(&self.db.url(), &self.addr.to_string());
        assert_eq!(
            addr, self.addr,
            "the restarted server is on the same address"
        );
        self.server = Some(server);
    }

    /// A gRPC client for seeding and checking data behind the UI's back.
    pub fn focus_api(&self) -> FocusApi {
        let runtime = blocking_runtime();
        let client = runtime
            .block_on(FocusServiceClient::connect(self.url()))
            .expect("connect to the server");
        FocusApi { runtime, client }
    }

    /// A gRPC client for seeding and checking the Alignment Zone behind the
    /// UI's back.
    pub fn alignment_api(&self) -> AlignmentApi {
        let runtime = blocking_runtime();
        let client = runtime
            .block_on(AlignmentServiceClient::connect(self.url()))
            .expect("connect to the server");
        AlignmentApi { runtime, client }
    }

    /// A gRPC client for seeding and checking daily entries behind the
    /// UI's back.
    pub fn cycle_api(&self) -> CycleApi {
        let runtime = blocking_runtime();
        let client = runtime
            .block_on(CycleServiceClient::connect(self.url()))
            .expect("connect to the server");
        CycleApi { runtime, client }
    }

    /// A gRPC client for seeding and checking the Knowledge Zone behind the
    /// UI's back.
    pub fn knowledge_api(&self) -> KnowledgeApi {
        let runtime = blocking_runtime();
        let client = runtime
            .block_on(KnowledgeServiceClient::connect(self.url()))
            .expect("connect to the server");
        KnowledgeApi { runtime, client }
    }

    fn url(&self) -> String {
        format!("http://{}", self.addr)
    }
}

fn blocking_runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build a runtime for a blocking gRPC client")
}

/// A blocking `FocusService` client, so the sync scenario code can call it.
/// Dates are `YYYY-MM-DD` strings, as on the wire.
pub struct FocusApi {
    runtime: tokio::runtime::Runtime,
    client: FocusServiceClient<Channel>,
}

impl FocusApi {
    /// Returns the new Action's id.
    pub fn create_action(&mut self, title: &str, do_date: &str, priority: Priority) -> String {
        self.create_linked_action(title, do_date, priority, None)
    }

    /// Creates an Action that belongs to the Project `project_id`, if any.
    /// Returns its id.
    pub fn create_linked_action(
        &mut self,
        title: &str,
        do_date: &str,
        priority: Priority,
        project_id: Option<&str>,
    ) -> String {
        let id = Uuid::now_v7().to_string();
        let request = CreateActionRequest {
            id: id.clone(),
            title: title.to_owned(),
            do_date: do_date.to_owned(),
            priority: priority.into(),
            project_id: project_id.map(str::to_owned),
            ..CreateActionRequest::default()
        };
        self.runtime
            .block_on(self.client.create_action(request))
            .unwrap_or_else(|e| panic!("create {title:?}: {e}"));
        id
    }

    /// Completes the Action and returns it as the server stored it.
    pub fn complete_action(&mut self, id: &str, on: &str) -> Action {
        let request = CompleteActionRequest {
            id: id.to_owned(),
            on: on.to_owned(),
        };
        self.runtime
            .block_on(self.client.complete_action(request))
            .unwrap_or_else(|e| panic!("complete {id} on {on}: {e}"))
            .into_inner()
            .action
            .expect("CompleteAction returns the Action")
    }

    /// Asks for today's Action of the Routine with a new action id, as a
    /// retry from another client would, and returns the Action the server
    /// holds for that day.
    pub fn add_routine_today(
        &mut self,
        routine_id: &str,
        today: &str,
        priority: Priority,
    ) -> Action {
        let request = AddRoutineTodayRequest {
            routine_id: routine_id.to_owned(),
            action_id: Uuid::now_v7().to_string(),
            today: today.to_owned(),
            priority: priority.into(),
        };
        self.runtime
            .block_on(self.client.add_routine_today(request))
            .unwrap_or_else(|e| panic!("add Routine {routine_id} on {today}: {e}"))
            .into_inner()
            .action
            .expect("AddRoutineToday returns the Action")
    }

    pub fn list_focus(&mut self, today: &str) -> ListFocusResponse {
        let request = ListFocusRequest {
            today: today.to_owned(),
        };
        self.runtime
            .block_on(self.client.list_focus(request))
            .unwrap_or_else(|e| panic!("list focus for {today}: {e}"))
            .into_inner()
    }

    /// The titles of the open Actions in `ListFocus(today)`, in its order.
    pub fn open_titles(&mut self, today: &str) -> Vec<String> {
        self.list_focus(today)
            .open
            .into_iter()
            .map(|row| row.action.expect("an open row has an Action").title)
            .collect()
    }
}

/// A blocking `CycleService` client. Dates are `YYYY-MM-DD` strings and ids
/// are UUID strings, as on the wire.
pub struct CycleApi {
    runtime: tokio::runtime::Runtime,
    client: CycleServiceClient<Channel>,
}

impl CycleApi {
    pub fn daily_entry(&mut self, date: &str) -> DailyEntry {
        let request = GetDailyEntryRequest {
            date: date.to_owned(),
        };
        self.runtime
            .block_on(self.client.get_daily_entry(request))
            .unwrap_or_else(|e| panic!("get the daily entry of {date}: {e}"))
            .into_inner()
            .daily_entry
            .expect("GetDailyEntry returns the entry")
    }

    /// Saves over whatever the server holds now, as another client would.
    /// Returns the stored entry.
    pub fn save_daily_entry(
        &mut self,
        date: &str,
        success_ids: &[String],
        reflection: &str,
    ) -> DailyEntry {
        let request = SaveDailyEntryRequest {
            date: date.to_owned(),
            success_ids: success_ids.to_vec(),
            reflection: reflection.to_owned(),
            expected_version: self.daily_entry(date).version,
        };
        self.runtime
            .block_on(self.client.save_daily_entry(request))
            .unwrap_or_else(|e| panic!("save the daily entry of {date}: {e}"))
            .into_inner()
            .daily_entry
            .expect("SaveDailyEntry returns the entry")
    }

    /// Stores a DuoCycle from the Monday `start` with one priority per
    /// title, each toward the Goal whose id is beside it, if any.
    pub fn create_duo_cycle(
        &mut self,
        start: &str,
        priorities: &[(&str, Option<&str>)],
    ) -> DuoCycle {
        let priorities: Vec<(&str, Option<&str>, bool)> = priorities
            .iter()
            .map(|(title, goal)| (*title, *goal, false))
            .collect();
        self.create_duo_cycle_achieved(start, &priorities)
    }

    /// `create_duo_cycle` with each priority achieved or not.
    pub fn create_duo_cycle_achieved(
        &mut self,
        start: &str,
        priorities: &[(&str, Option<&str>, bool)],
    ) -> DuoCycle {
        let request = CreateDuoCycleRequest {
            id: Uuid::now_v7().to_string(),
            start: start.to_owned(),
            priorities: priorities
                .iter()
                .map(|(title, goal, achieved)| DuoPriority {
                    title: (*title).to_owned(),
                    goal_id: goal.map(str::to_owned),
                    achieved: *achieved,
                })
                .collect(),
        };
        self.runtime
            .block_on(self.client.create_duo_cycle(request))
            .unwrap_or_else(|e| panic!("create the DuoCycle of {start}: {e}"))
            .into_inner()
            .duo_cycle
            .expect("CreateDuoCycle returns the cycle")
    }

    pub fn current_duo_cycle(&mut self, today: &str) -> CurrentDuoCycleResponse {
        let request = CurrentDuoCycleRequest {
            today: today.to_owned(),
        };
        self.runtime
            .block_on(self.client.current_duo_cycle(request))
            .unwrap_or_else(|e| panic!("the DuoCycle of {today}: {e}"))
            .into_inner()
    }

    /// Checks every step of the week that starts on the Monday `week` and
    /// completes its review, over whatever the server holds now.
    pub fn complete_weekly_review(&mut self, week: &str) {
        let stored = self.weekly_review(week).weekly_review;
        let request = SaveWeeklyReviewRequest {
            week: week.to_owned(),
            done_steps: [
                ReviewStep::Pillars,
                ReviewStep::AspirationsWithoutGoal,
                ReviewStep::StalledProjects,
                ReviewStep::DuoCyclePriorities,
                ReviewStep::PlanNextWeek,
            ]
            .map(i32::from)
            .to_vec(),
            notes: String::new(),
            completed: true,
            expected_version: stored.map_or(0, |r| r.version),
        };
        self.runtime
            .block_on(self.client.save_weekly_review(request))
            .unwrap_or_else(|e| panic!("complete the weekly review of {week}: {e}"));
    }

    /// The year's annual review with its roll-up.
    pub fn annual_review(&mut self, year: i32) -> GetAnnualReviewResponse {
        self.runtime
            .block_on(
                self.client
                    .get_annual_review(GetAnnualReviewRequest { year }),
            )
            .unwrap_or_else(|e| panic!("the annual review of {year}: {e}"))
            .into_inner()
    }

    /// Writes the year's highlights, lessons, and next year's focus, open,
    /// over whatever the server holds now.
    pub fn write_annual_review(&mut self, year: i32, [highlights, lessons, next_focus]: [&str; 3]) {
        let stored = self.annual_review(year).annual_review;
        let request = SaveAnnualReviewRequest {
            year,
            highlights: highlights.to_owned(),
            lessons: lessons.to_owned(),
            next_focus: next_focus.to_owned(),
            completed: false,
            expected_version: stored.map_or(0, |r| r.version),
        };
        self.runtime
            .block_on(self.client.save_annual_review(request))
            .unwrap_or_else(|e| panic!("write the annual review of {year}: {e}"));
    }

    /// Stores a new Tracker of `kind` after the active ones. Returns its id.
    pub fn define_tracker(&mut self, name: &str, kind: tracker_kind::Kind) -> String {
        let request = DefineTrackerRequest {
            id: Uuid::now_v7().to_string(),
            name: name.to_owned(),
            kind: Some(TrackerKind { kind: Some(kind) }),
        };
        self.runtime
            .block_on(self.client.define_tracker(request))
            .unwrap_or_else(|e| panic!("define the Tracker {name:?}: {e}"))
            .into_inner()
            .tracker
            .expect("DefineTracker returns the Tracker")
            .id
    }

    /// Every Tracker: the active ones in order, then the archived ones.
    pub fn list_trackers(&mut self) -> Vec<Tracker> {
        self.runtime
            .block_on(self.client.list_trackers(ListTrackersRequest {}))
            .unwrap_or_else(|e| panic!("list the Trackers: {e}"))
            .into_inner()
            .trackers
    }

    pub fn record_value(&mut self, tracker_id: &str, on: &str, value: tracked_value::Value) {
        let request = RecordValueRequest {
            tracker_id: tracker_id.to_owned(),
            on: on.to_owned(),
            value: Some(TrackedValue { value: Some(value) }),
            today: on.to_owned(),
        };
        self.runtime
            .block_on(self.client.record_value(request))
            .unwrap_or_else(|e| panic!("record a value of {tracker_id} on {on}: {e}"));
    }

    /// Every value from `from` to `to`, both included, by day, then
    /// Tracker id.
    pub fn list_values(&mut self, from: &str, to: &str) -> Vec<TrackerEntry> {
        let request = ListValuesRequest {
            from: from.to_owned(),
            to: to.to_owned(),
        };
        self.runtime
            .block_on(self.client.list_values(request))
            .unwrap_or_else(|e| panic!("list the values from {from} to {to}: {e}"))
            .into_inner()
            .entries
    }

    /// The review of the week that starts on the Monday `week`, with its roll-up.
    pub fn weekly_review(&mut self, week: &str) -> GetWeeklyReviewResponse {
        let request = GetWeeklyReviewRequest {
            week: week.to_owned(),
        };
        self.runtime
            .block_on(self.client.get_weekly_review(request))
            .unwrap_or_else(|e| panic!("the weekly review of {week}: {e}"))
            .into_inner()
    }
}

/// A blocking `AlignmentService` client. Dates are `YYYY-MM-DD` strings and
/// ids are UUID strings, as on the wire.
pub struct AlignmentApi {
    runtime: tokio::runtime::Runtime,
    client: AlignmentServiceClient<Channel>,
}

impl AlignmentApi {
    /// Returns the new aspiration's id.
    pub fn create_aspiration(&mut self, title: &str, why: &str) -> String {
        let request = CreateAspirationRequest {
            id: Uuid::now_v7().to_string(),
            title: title.to_owned(),
            why: why.to_owned(),
        };
        self.runtime
            .block_on(self.client.create_aspiration(request))
            .unwrap_or_else(|e| panic!("create aspiration {title:?}: {e}"))
            .into_inner()
            .aspiration
            .expect("CreateAspiration returns the aspiration")
            .id
    }

    /// Returns the new Goal's id.
    pub fn create_goal(&mut self, aspiration_id: &str, title: &str, target: &str) -> String {
        let request = CreateGoalRequest {
            id: Uuid::now_v7().to_string(),
            aspiration_id: aspiration_id.to_owned(),
            title: title.to_owned(),
            target: target.to_owned(),
            created_on: "2027-01-04".into(),
            starts_on: None,
        };
        self.runtime
            .block_on(self.client.create_goal(request))
            .unwrap_or_else(|e| panic!("create Goal {title:?}: {e}"))
            .into_inner()
            .goal
            .expect("CreateGoal returns the Goal")
            .id
    }

    /// Returns the new Project's id.
    pub fn create_project(&mut self, goal_id: &str, title: &str, target: &str) -> String {
        let request = CreateProjectRequest {
            id: Uuid::now_v7().to_string(),
            goal_id: goal_id.to_owned(),
            title: title.to_owned(),
            target: target.to_owned(),
        };
        self.runtime
            .block_on(self.client.create_project(request))
            .unwrap_or_else(|e| panic!("create Project {title:?}: {e}"))
            .into_inner()
            .project
            .expect("CreateProject returns the Project")
            .id
    }

    pub fn set_project_status(&mut self, project_id: &str, status: ProjectStatus) {
        let request = SetProjectStatusRequest {
            project_id: project_id.to_owned(),
            status: status.into(),
        };
        self.runtime
            .block_on(self.client.set_project_status(request))
            .unwrap_or_else(|e| panic!("set Project {project_id} to {status:?}: {e}"));
    }

    /// Returns the new Routine's id.
    pub fn create_routine(&mut self, goal_id: &str, title: &str) -> String {
        let request = CreateRoutineRequest {
            id: Uuid::now_v7().to_string(),
            goal_id: goal_id.to_owned(),
            title: title.to_owned(),
            weekdays: vec![],
            month_day: None,
            created_on: "2027-01-04".into(),
            starts_on: None,
        };
        self.runtime
            .block_on(self.client.create_routine(request))
            .unwrap_or_else(|e| panic!("create Routine {title:?}: {e}"))
            .into_inner()
            .routine
            .expect("CreateRoutine returns the Routine")
            .id
    }

    pub fn set_routine_status(&mut self, routine_id: &str, status: RoutineStatus) {
        let request = SetRoutineStatusRequest {
            routine_id: routine_id.to_owned(),
            status: status.into(),
        };
        self.runtime
            .block_on(self.client.set_routine_status(request))
            .unwrap_or_else(|e| panic!("set Routine {routine_id} to {status:?}: {e}"));
    }

    pub fn set_goal_status(&mut self, goal_id: &str, status: GoalStatus) {
        let request = SetGoalStatusRequest {
            goal_id: goal_id.to_owned(),
            status: status.into(),
        };
        self.runtime
            .block_on(self.client.set_goal_status(request))
            .unwrap_or_else(|e| panic!("set Goal {goal_id} to {status:?}: {e}"));
    }

    pub fn list_aspirations(&mut self) -> Vec<LifeAspiration> {
        self.runtime
            .block_on(self.client.list_aspirations(ListAspirationsRequest {}))
            .unwrap_or_else(|e| panic!("list aspirations: {e}"))
            .into_inner()
            .aspirations
    }

    pub fn pillars(&mut self) -> PillarsAndPurpose {
        self.runtime
            .block_on(self.client.get_pillars(GetPillarsRequest {}))
            .unwrap_or_else(|e| panic!("get Pillars: {e}"))
            .into_inner()
            .pillars_and_purpose
            .expect("GetPillars returns the set")
    }

    /// Saves over whatever the server holds now, as another client would.
    /// Returns the stored set.
    pub fn set_pillars(&mut self, purpose: &str, pillars: &[&str]) -> PillarsAndPurpose {
        let request = SetPillarsRequest {
            purpose: purpose.to_owned(),
            pillars: pillars.iter().map(|p| (*p).to_owned()).collect(),
            expected_version: self.pillars().version,
        };
        self.runtime
            .block_on(self.client.set_pillars(request))
            .unwrap_or_else(|e| panic!("set Pillars {pillars:?}: {e}"))
            .into_inner()
            .pillars_and_purpose
            .expect("SetPillars returns the set")
    }

    pub fn dashboard(&mut self, aspiration_id: &str) -> GetAspirationDashboardResponse {
        let request = GetAspirationDashboardRequest {
            aspiration_id: aspiration_id.to_owned(),
        };
        self.runtime
            .block_on(self.client.get_aspiration_dashboard(request))
            .unwrap_or_else(|e| panic!("dashboard of {aspiration_id}: {e}"))
            .into_inner()
    }
}

/// A blocking `KnowledgeService` client. Dates are `YYYY-MM-DD` strings and
/// ids are UUID strings, as on the wire.
pub struct KnowledgeApi {
    runtime: tokio::runtime::Runtime,
    client: KnowledgeServiceClient<Channel>,
}

impl KnowledgeApi {
    /// Returns the new Topic's id.
    pub fn create_topic(&mut self, title: &str, description: &str) -> String {
        let request = CreateTopicRequest {
            id: Uuid::now_v7().to_string(),
            title: title.to_owned(),
            description: description.to_owned(),
        };
        self.runtime
            .block_on(self.client.create_topic(request))
            .unwrap_or_else(|e| panic!("create Topic {title:?}: {e}"))
            .into_inner()
            .topic
            .expect("CreateTopic returns the Topic")
            .id
    }

    pub fn list_topics(&mut self) -> Vec<TopicSummary> {
        self.runtime
            .block_on(self.client.list_topics(ListTopicsRequest {}))
            .unwrap_or_else(|e| panic!("list Topics: {e}"))
            .into_inner()
            .topics
    }

    pub fn topic_page(&mut self, topic_id: &str, today: &str) -> GetTopicPageResponse {
        let request = GetTopicPageRequest {
            id: topic_id.to_owned(),
            today: today.to_owned(),
        };
        self.runtime
            .block_on(self.client.get_topic_page(request))
            .unwrap_or_else(|e| panic!("the page of Topic {topic_id}: {e}"))
            .into_inner()
    }

    pub fn set_goal_topics(&mut self, goal_id: &str, topic_ids: &[&str]) {
        let request = SetGoalTopicsRequest {
            goal_id: goal_id.to_owned(),
            topic_ids: topic_ids.iter().map(|id| (*id).to_owned()).collect(),
        };
        self.runtime
            .block_on(self.client.set_goal_topics(request))
            .unwrap_or_else(|e| panic!("set the Topics of Goal {goal_id}: {e}"));
    }

    pub fn set_action_topics(&mut self, action_id: &str, topic_ids: &[&str]) {
        let request = SetActionTopicsRequest {
            action_id: action_id.to_owned(),
            topic_ids: topic_ids.iter().map(|id| (*id).to_owned()).collect(),
        };
        self.runtime
            .block_on(self.client.set_action_topics(request))
            .unwrap_or_else(|e| panic!("set the Topics of Action {action_id}: {e}"));
    }

    /// Stores a new NeuroBit of `kind`, with a URL or a body, linked to
    /// `topic_ids`. New Media is in Plan.
    pub fn create_neurobit(
        &mut self,
        title: &str,
        kind: NeuroBitKind,
        url_or_body: (&str, &str),
        topic_ids: &[&str],
    ) -> NeuroBit {
        let (url, body) = url_or_body;
        let request = CreateNeuroBitRequest {
            id: Uuid::now_v7().to_string(),
            title: title.to_owned(),
            kind: kind.into(),
            url: url.to_owned(),
            body: body.to_owned(),
            topic_ids: topic_ids.iter().map(|id| (*id).to_owned()).collect(),
            stage: None,
            rating: None,
        };
        self.runtime
            .block_on(self.client.create_neuro_bit(request))
            .unwrap_or_else(|e| panic!("create NeuroBit {title:?}: {e}"))
            .into_inner()
            .neurobit
            .expect("CreateNeuroBit returns the NeuroBit")
    }

    /// Every NeuroBit, by title.
    pub fn list_neurobits(&mut self) -> Vec<NeuroBit> {
        let request = ListNeuroBitsRequest {
            kind: None,
            stage: None,
        };
        self.runtime
            .block_on(self.client.list_neuro_bits(request))
            .unwrap_or_else(|e| panic!("list NeuroBits: {e}"))
            .into_inner()
            .neurobits
    }

    /// The stored NeuroBit titled `title`.
    pub fn neurobit(&mut self, title: &str) -> NeuroBit {
        self.list_neurobits()
            .into_iter()
            .find(|b| b.title == title)
            .unwrap_or_else(|| panic!("a NeuroBit titled {title:?} is stored"))
    }

    /// Saves the NeuroBit titled `title` with `change` applied to what the
    /// server holds now, as another client would. Returns the stored
    /// NeuroBit.
    pub fn revise_neurobit(
        &mut self,
        title: &str,
        change: impl FnOnce(&mut SaveNeuroBitRequest),
    ) -> NeuroBit {
        let bit = self.neurobit(title);
        let mut request = SaveNeuroBitRequest {
            id: bit.id,
            title: bit.title,
            url: bit.url,
            body: bit.body,
            topic_ids: bit.topic_ids,
            stage: bit.stage,
            rating: bit.rating,
            expected_version: bit.version,
        };
        change(&mut request);
        self.runtime
            .block_on(self.client.save_neuro_bit(request))
            .unwrap_or_else(|e| panic!("save NeuroBit {title:?}: {e}"))
            .into_inner()
            .neurobit
            .expect("SaveNeuroBit returns the NeuroBit")
    }

    /// Stores a new Person linked to `topic_ids`.
    pub fn create_person(&mut self, name: &str, note: &str, topic_ids: &[&str]) -> Person {
        let request = CreatePersonRequest {
            id: Uuid::now_v7().to_string(),
            name: name.to_owned(),
            note: note.to_owned(),
            topic_ids: topic_ids.iter().map(|id| (*id).to_owned()).collect(),
        };
        self.runtime
            .block_on(self.client.create_person(request))
            .unwrap_or_else(|e| panic!("create Person {name:?}: {e}"))
            .into_inner()
            .person
            .expect("CreatePerson returns the Person")
    }

    pub fn add_interaction(&mut self, person_id: &str, on: &str, note: &str) {
        let request = AddInteractionRequest {
            topic_ids: vec![],
            id: Uuid::now_v7().to_string(),
            person_id: person_id.to_owned(),
            on: on.to_owned(),
            note: note.to_owned(),
        };
        self.runtime
            .block_on(self.client.add_interaction(request))
            .unwrap_or_else(|e| panic!("add an interaction with {person_id} on {on}: {e}"));
    }

    /// Everyone, by name, each with their last interaction.
    pub fn list_people(&mut self) -> Vec<PersonSummary> {
        self.runtime
            .block_on(self.client.list_people(ListPeopleRequest {}))
            .unwrap_or_else(|e| panic!("list People: {e}"))
            .into_inner()
            .people
    }

    /// Marks the item of `kind` with id `item_id` Notable on `today`, as
    /// another client would, and returns the stored Notable.
    pub fn mark_notable(
        &mut self,
        kind: NotableKind,
        item_id: &str,
        today: &str,
        note: &str,
    ) -> Notable {
        let request = MarkNotableRequest {
            id: Uuid::now_v7().to_string(),
            item: Some(NotableItem {
                kind: kind.into(),
                id: item_id.to_owned(),
            }),
            today: today.to_owned(),
            note: note.to_owned(),
        };
        self.runtime
            .block_on(self.client.mark_notable(request))
            .unwrap_or_else(|e| panic!("mark {kind:?} {item_id} Notable: {e}"))
            .into_inner()
            .notable
            .expect("MarkNotable returns the Notable")
    }

    /// The Notables of `year`, or of every year, newest first.
    pub fn list_notables(&mut self, year: Option<i32>) -> Vec<Notable> {
        self.runtime
            .block_on(self.client.list_notables(ListNotablesRequest { year }))
            .unwrap_or_else(|e| panic!("list the Notables of {year:?}: {e}"))
            .into_inner()
            .notables
    }

    /// The stored Person named `name` with their interactions, newest first.
    pub fn person(&mut self, name: &str) -> GetPersonResponse {
        let id = self
            .list_people()
            .into_iter()
            .filter_map(|s| s.person)
            .find(|p| p.name == name)
            .unwrap_or_else(|| panic!("a Person named {name:?} is stored"))
            .id;
        self.runtime
            .block_on(self.client.get_person(GetPersonRequest { id }))
            .unwrap_or_else(|e| panic!("get Person {name:?}: {e}"))
            .into_inner()
    }
}

/// Moves the pointer off the window so no cursor or hover shows, steps until
/// the hover fades, and saves the frame as `artifacts/e2e/<scenario>/<nn>-<name>.png`. Returns
/// the path. The first shot of a scenario in this process empties the
/// scenario's directory, and `nn` counts up from 01.
pub fn shot<State>(harness: &mut Harness<'_, State>, scenario: &str, name: &str) -> PathBuf {
    // egui fades hover over a tenth of a second, and kittest steps 1/60 s.
    const SETTLE_FRAMES: usize = 10;
    harness.remove_cursor();
    harness.run_steps(SETTLE_FRAMES);
    static TAKEN: Mutex<Option<HashMap<String, u32>>> = Mutex::new(None);
    let dir = workspace_root().join("artifacts/e2e").join(scenario);
    let number = {
        let mut taken = TAKEN.lock().unwrap_or_else(|e| e.into_inner());
        let count = taken
            .get_or_insert_with(HashMap::new)
            .entry(scenario.to_owned())
            .or_insert(0);
        if *count == 0 {
            match fs::remove_dir_all(&dir) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => panic!("clear {}: {e}", dir.display()),
            }
        }
        *count += 1;
        *count
    };
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("create {}: {e}", dir.display()));
    let path = dir.join(format!("{number:02}-{name}.png"));
    harness
        .render()
        .unwrap_or_else(|e| panic!("render {name}: {e}"))
        .save(&path)
        .unwrap_or_else(|e| panic!("save {}: {e}", path.display()));
    path
}

/// Steps the harness until a widget whose label contains `text` appears.
/// More than one may match, such as a title and the row buttons named after
/// it. Panics with the accessibility tree if none appears within `timeout`.
pub fn wait_for_label<State>(harness: &mut Harness<'_, State>, text: &str, timeout: Duration) {
    wait_until(
        harness,
        &format!("a label containing {text:?}"),
        timeout,
        |h| h.query_all_by_label_contains(text).next().is_some(),
    );
}

/// Steps the harness until `done` holds. Panics with `what` and the
/// accessibility tree if it does not hold within `timeout`.
pub fn wait_until<State>(
    harness: &mut Harness<'_, State>,
    what: &str,
    timeout: Duration,
    done: impl Fn(&Harness<'_, State>) -> bool,
) {
    let deadline = Instant::now() + timeout;
    loop {
        harness.step();
        if done(harness) {
            return;
        }
        if Instant::now() >= deadline {
            panic!("no {what} within {timeout:?}:\n{:#?}", harness.root());
        }
        thread::sleep(Duration::from_millis(20));
    }
}

/// Opens the drop-down menu labelled `menu` and clicks its `option`.
pub fn choose<State>(harness: &mut Harness<'_, State>, menu: &str, option: &str) {
    const MENU_TIMEOUT: Duration = Duration::from_secs(2);
    let is_open = |h: &Harness<'_, State>| h.query_by_role(Role::ListBox).is_some();
    harness.get_by_label(menu).click();
    wait_until(
        harness,
        &format!("open {menu:?} menu"),
        MENU_TIMEOUT,
        is_open,
    );
    harness.get_by_role_and_label(Role::Button, option).click();
    wait_until(
        harness,
        &format!("closed {menu:?} menu"),
        MENU_TIMEOUT,
        |h| !is_open(h),
    );
    let chosen = harness.get_by_label(menu).value();
    assert_eq!(
        chosen.as_deref(),
        Some(option),
        "{menu:?} menu shows the chosen option"
    );
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn server_bin() -> PathBuf {
    let bin = std::env::var_os(SERVER_BIN_ENV)
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace_root().join("target/debug/server"));
    assert!(
        bin.is_file(),
        "server binary not found at {}. Run `cargo build -p server` or \
         `scripts/e2e.sh <scenario>`, or set {SERVER_BIN_ENV}.",
        bin.display()
    );
    bin
}

fn spawn_server(database_url: &str, addr: &str) -> (KillOnDrop, SocketAddr) {
    let bin = server_bin();
    let mut child = Command::new(&bin)
        .args(["serve", "--addr", addr])
        .env("DATABASE_URL", database_url)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("spawn {}: {e}", bin.display()));
    let stdout = child.stdout.take().expect("server stdout is piped");
    let child = KillOnDrop(child);
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(addr) = line.strip_prefix("listening on ") {
                let _ = tx.send(addr.to_owned());
            }
        }
    });
    let addr = rx
        .recv_timeout(SERVER_STARTUP_TIMEOUT)
        .expect("server exited or did not print `listening on` in time")
        .parse()
        .expect("server printed a socket address");
    (child, addr)
}

struct KillOnDrop(Child);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A database of its own for one scenario. Dropping it drops the database.
struct TestDatabase {
    name: String,
}

impl TestDatabase {
    fn create() -> Self {
        let name = format!("lifeos_e2e_{}", Uuid::new_v4().simple());
        let deadline = Instant::now() + POSTGRES_TIMEOUT;
        let create = format!("CREATE DATABASE \"{name}\"");
        // Retry until Postgres accepts connections. CREATE DATABASE either
        // succeeds or fails before it creates anything, so a retry is safe.
        while let Err(e) = admin_execute(create.clone()) {
            assert!(
                Instant::now() < deadline,
                "create database {name}: {e}. Is `docker compose up -d --wait` running?"
            );
            thread::sleep(Duration::from_millis(250));
        }
        TestDatabase { name }
    }

    fn url(&self) -> String {
        format!("{POSTGRES}/{}", self.name)
    }
}

impl Drop for TestDatabase {
    fn drop(&mut self) {
        let sql = format!("DROP DATABASE IF EXISTS \"{}\" WITH (FORCE)", self.name);
        if let Err(e) = admin_execute(sql) {
            eprintln!("could not drop e2e database {}: {e}", self.name);
        }
    }
}

/// Runs one statement on the compose database, on a runtime of its own so
/// the sync scenario code can call it. Database names come from a UUID, so
/// the SQL built from them is safe.
fn admin_execute(sql: String) -> Result<(), sqlx::Error> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let mut admin = PgConnection::connect(&format!("{POSTGRES}/lifeos")).await?;
        admin.execute(AssertSqlSafe(sql)).await?;
        admin.close().await
    })
}
