use std::fmt;
use std::net::{AddrParseError, SocketAddr};
use std::str::FromStr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use chrono::NaiveDate;
use domain::{
    Action, ActionDetails, ActionId, ActionLink, ActionState, Activity, AnnualReflection,
    AnnualReview, AspirationDashboard, DailyEntry, DayRollup, Decimal, Decimals, DuoCycle,
    DuoCycleId, DuoPriority, FocusView, Goal, GoalId, GoalMeasure, GoalSection, GoalStatus,
    Interaction, InteractionId, LifeAspiration, LifeAspirationId, LinkTitles, MediaStage,
    MediaState, MonthDay, NeuroBit, NeuroBitId, NeuroBitKind, NeuroBitSegment, NeuroBitSummary,
    Notable, NotableEntry, NotableId, NotableItem, NotableKind, NotableNote, Person, PersonId,
    PersonName, PersonPage, PillarText, PillarsAndPurpose, Priority, Project, ProjectHealth,
    ProjectId, ProjectStatus, Rating, ReflectionText, ReviewStep, Routine, RoutineDays, RoutineId,
    RoutineStatus, ScaleValue, StarredAction, TimeOfDay, Timing, Title, Topic, TopicId,
    TopicLinkCounts, TopicPage, TopicSet, TopicTitle, TrackedValue, Tracker, TrackerEntry,
    TrackerId, TrackerKind, TrackerLineup, TrackerName, TrackerSummary, TrackerTally, TrackerYear,
    Unit, Url, WeekRollup, WeekStart, WeeklyReview, Year,
};
use proto::lifeos::v1 as pb;
use proto::lifeos::v1::alignment_service_client::AlignmentServiceClient;
use proto::lifeos::v1::cycle_service_client::CycleServiceClient;
use proto::lifeos::v1::focus_service_client::FocusServiceClient;
use proto::lifeos::v1::knowledge_service_client::KnowledgeServiceClient;
use proto::lifeos::v1::system_service_client::SystemServiceClient;
use tonic::transport::{Channel, Endpoint};
use tonic::{Code, Status};
use uuid::Uuid;

use crate::aspiration_dashboard::Item;
use crate::cycles_zone::WeekRollupView;
use crate::pillars::StoredPillars;
use crate::topic_page::TopicPageView;
use crate::year_review::{CompletedGoal, YearRollupView};

/// Bounds every call so a dead server reads as unreachable well inside two seconds.
const CALL_TIMEOUT: Duration = Duration::from_millis(500);

/// The address of the LifeOS server, such as `127.0.0.1:50051`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServerAddr(SocketAddr);

impl From<SocketAddr> for ServerAddr {
    fn from(addr: SocketAddr) -> Self {
        ServerAddr(addr)
    }
}

impl FromStr for ServerAddr {
    type Err = AddrParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse().map(ServerAddr)
    }
}

impl fmt::Display for ServerAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

pub enum Command {
    Ping,
    /// Stores a new open Action.
    CreateAction(Action),
    RescheduleAction {
        id: ActionId,
        to: NaiveDate,
        today: NaiveDate,
    },
    CompleteAction {
        id: ActionId,
        on: NaiveDate,
    },
    ReopenAction(ActionId),
    /// Links the Action to `project`, or unlinks it when `project` is `None`.
    LinkAction {
        id: ActionId,
        project: Option<ProjectId>,
    },
    ListFocus {
        today: NaiveDate,
    },
    /// Replaces the Action's Topics with `topics`.
    SetActionTopics {
        id: ActionId,
        topics: TopicSet,
    },
    /// Replaces the Goal's Topics with `topics`.
    SetGoalTopics {
        id: GoalId,
        topics: TopicSet,
    },
    /// Stores a new Active aspiration.
    CreateAspiration(LifeAspiration),
    /// Stores a new NotStarted Goal.
    CreateGoal(Goal),
    /// Stores a new Planned Project.
    CreateProject(Project),
    SetGoalStatus {
        id: GoalId,
        to: GoalStatus,
        today: NaiveDate,
    },
    SetProjectStatus {
        id: ProjectId,
        to: ProjectStatus,
    },
    /// Stores a new Active Routine.
    CreateRoutine(Routine),
    SetRoutineStatus {
        id: RoutineId,
        to: RoutineStatus,
    },
    /// Stores today's Action for the Routine, as `action` with `priority`,
    /// unless the Routine has one on `today` already.
    AddRoutineToday {
        routine: RoutineId,
        action: ActionId,
        today: NaiveDate,
        priority: Priority,
    },
    ListAspirations,
    GetAspirationDashboard(LifeAspirationId),
    ListActiveProjects,
    GetPillars,
    /// Replaces the stored Purpose and Pillars with `set`'s, if the stored
    /// version is still `expected_version`.
    SetPillars {
        set: PillarsAndPurpose,
        expected_version: i64,
    },
    GetDailyEntry {
        date: NaiveDate,
    },
    /// Replaces the stored success Actions and reflection of `entry`'s date
    /// with `entry`'s, if the stored version is still `expected_version`.
    SaveDailyEntry {
        entry: DailyEntry,
        expected_version: i64,
    },
    /// The week's review and its roll-up.
    GetWeeklyReview(WeekStart),
    /// Replaces the stored review of `review`'s week with `review`, if the
    /// stored version is still `expected_version`.
    SaveWeeklyReview {
        review: WeeklyReview,
        expected_version: i64,
    },
    /// The year's annual review and its roll-up.
    GetAnnualReview(Year),
    /// Replaces the stored review of `review`'s year with `review`, if the
    /// stored version is still `expected_version`.
    SaveAnnualReview {
        review: AnnualReview,
        expected_version: i64,
    },
    CurrentDuoCycle {
        today: NaiveDate,
    },
    CreateDuoCycle(DuoCycle),
    /// Replaces the stored priorities of `cycle` with its own, if the stored
    /// version is still `expected_version`.
    SaveDuoCycle {
        cycle: DuoCycle,
        today: NaiveDate,
        expected_version: i64,
    },
    /// Every Goal of every aspiration.
    ListGoals,
    /// Every Tracker: the active ones in order, then the archived ones.
    ListTrackers,
    /// Stores a new active Tracker after the active ones.
    DefineTracker {
        id: TrackerId,
        name: TrackerName,
        kind: TrackerKind,
    },
    /// Replaces the stored name, archived state, and position of
    /// `tracker` with its own, if the stored version is still
    /// `expected_version`.
    SaveTracker {
        tracker: Tracker,
        expected_version: i64,
    },
    /// Every Tracker's value on `on`.
    ListValues {
        on: NaiveDate,
    },
    /// Records `value` as the Tracker's value on `on`, or clears it when
    /// `value` is `None`.
    SetValue {
        tracker: TrackerId,
        on: NaiveDate,
        value: Option<TrackedValue>,
        today: NaiveDate,
    },
    /// Every Topic with its link counts.
    ListTopics,
    CreateTopic(Topic),
    GetTopicPage {
        id: TopicId,
        today: NaiveDate,
    },
    /// Every NeuroBit of every kind.
    ListNeuroBits,
    /// Stores a new NeuroBit. New Media is in Plan.
    CreateNeuroBit(NeuroBit),
    /// Replaces the stored NeuroBit with `bit`, if the stored version is
    /// still `expected_version`.
    SaveNeuroBit {
        bit: NeuroBit,
        expected_version: i64,
    },
    /// Every Person with the date of their last interaction.
    ListPeople,
    CreatePerson(Person),
    /// Replaces the stored Person with `person`, if the stored version is
    /// still `expected_version`.
    SavePerson {
        person: Person,
        expected_version: i64,
    },
    /// The Person and their interactions, newest first.
    GetPerson(PersonId),
    AddInteraction(Interaction),
    /// Replaces the stored interaction's date and note with `interaction`'s.
    EditInteraction(Interaction),
    /// Every Notable of every year, newest first.
    ListNotables,
    /// Marks `item` Notable on `today`, as the Notable `id`.
    MarkNotable {
        id: NotableId,
        item: NotableItem,
        today: NaiveDate,
        note: NotableNote,
    },
    /// Replaces the note of `item`'s Notable `id`.
    EditNotable {
        id: NotableId,
        item: NotableItem,
        note: NotableNote,
    },
    /// Removes `item`'s Notable `id`.
    UnmarkNotable {
        id: NotableId,
        item: NotableItem,
    },
}

/// Why a save that carries the version it read did not store.
pub enum SaveError {
    /// Someone saved since the version was read, so the server kept theirs.
    Stale,
    /// The server refused the save or could not be reached. A message for the user.
    Refused(String),
}

/// An `Err` holds a message to show the user.
pub enum Reply {
    /// The server's version, or `None` when the call failed.
    Ping(Option<String>),
    ActionCreated(ActionId, Result<(), String>),
    /// A reschedule, completion, reopen, or link of the Action.
    ActionChanged(ActionId, Result<(), String>),
    /// The Focus Zone and the title of each Project and Routine its Actions link to.
    Focus(Result<(FocusView, LinkTitles), String>),
    /// Every Active Project, by title.
    ActiveProjects(Result<Vec<Project>, String>),
    AspirationCreated(LifeAspirationId, Result<(), String>),
    GoalCreated(GoalId, Result<(), String>),
    ProjectCreated(ProjectId, Result<(), String>),
    RoutineCreated(RoutineId, Result<(), String>),
    /// A Goal's, Project's or Routine's status change, or a Goal's Topics.
    ItemChanged(Item, Result<(), String>),
    RoutineAddedToday(RoutineId, Result<(), String>),
    Aspirations(Result<Vec<LifeAspiration>, String>),
    Dashboard(LifeAspirationId, Result<AspirationDashboard, String>),
    Pillars(Result<StoredPillars, String>),
    PillarsSaved(Result<StoredPillars, SaveError>),
    DailyEntry(Result<DailyEntry, String>),
    DailyEntrySaved(Result<DailyEntry, SaveError>),
    /// The roll-up is boxed: its seven days would make every reply large.
    WeeklyReview(
        WeekStart,
        Result<(WeeklyReview, Box<WeekRollupView>), String>,
    ),
    WeeklyReviewSaved(WeekStart, Result<WeeklyReview, SaveError>),
    /// The roll-up is boxed, like the week's.
    AnnualReview(Year, Result<(AnnualReview, Box<YearRollupView>), String>),
    AnnualReviewSaved(Year, Result<AnnualReview, SaveError>),
    /// The DuoCycle that holds today and which of its weeks today is in.
    CurrentDuoCycle(Result<Option<(DuoCycle, u8)>, String>),
    DuoCycleCreated(Result<DuoCycle, String>),
    DuoCycleSaved(Result<DuoCycle, SaveError>),
    Goals(Result<Vec<Goal>, String>),
    Trackers(Result<TrackerLineup, String>),
    TrackerDefined(TrackerId, Result<Tracker, String>),
    TrackerSaved(TrackerId, Result<Tracker, SaveError>),
    /// Every Tracker's value on the day.
    TrackedValues(NaiveDate, Result<Vec<TrackerEntry>, String>),
    /// The Tracker's value on the day as stored, `None` once cleared.
    ValueSet(TrackerId, NaiveDate, Result<Option<TrackedValue>, String>),
    Topics(Result<Vec<(Topic, TopicLinkCounts)>, String>),
    TopicCreated(TopicId, Result<(), String>),
    /// Boxed: a page holds four lists, which would make every reply large.
    TopicPage(TopicId, Result<Box<TopicPageView>, String>),
    NeuroBits(Result<Vec<NeuroBit>, String>),
    NeuroBitCreated(NeuroBitId, Result<(), String>),
    NeuroBitSaved(NeuroBitId, Result<NeuroBit, SaveError>),
    People(Result<Vec<(Person, Option<NaiveDate>)>, String>),
    PersonCreated(PersonId, Result<(), String>),
    PersonSaved(PersonId, Result<Person, SaveError>),
    PersonPage(PersonId, Result<PersonPage, String>),
    /// An interaction added to or edited on the Person.
    InteractionSaved(PersonId, InteractionId, Result<(), String>),
    Notables(Result<Vec<NotableEntry>, String>),
    /// A mark, note edit, or unmark of the item's Notable.
    NotableChanged(NotableItem, Result<(), String>),
}

/// A thread that owns a tokio runtime and the gRPC client. The UI hands it
/// commands and polls for replies, so the UI thread never waits on the network.
/// The thread exits when the `Worker` is dropped.
pub struct Worker {
    commands: Sender<Command>,
    replies: Receiver<Reply>,
}

impl Worker {
    /// The worker asks `ctx` to repaint after each reply it queues.
    pub fn spawn(server: ServerAddr, ctx: egui::Context) -> Self {
        let (commands, command_rx) = mpsc::channel();
        let (reply_tx, replies) = mpsc::channel();
        thread::Builder::new()
            .name("grpc-worker".into())
            .spawn(move || run(server, command_rx, reply_tx, ctx))
            .expect("spawn the gRPC worker thread");
        Worker { commands, replies }
    }

    pub fn send(&self, command: Command) {
        // The worker thread lives as long as `self`, so the send only fails
        // if the thread panicked, and then there is nobody to tell.
        let _ = self.commands.send(command);
    }

    pub fn try_recv(&self) -> Option<Reply> {
        self.replies.try_recv().ok()
    }
}

fn run(
    server: ServerAddr,
    commands: Receiver<Command>,
    replies: Sender<Reply>,
    ctx: egui::Context,
) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build the worker's tokio runtime");
    // A lazy channel connects on the first call and reconnects after the
    // server goes away and comes back.
    let channel = runtime.block_on(async { connect_lazy(server) });
    let mut system = SystemServiceClient::new(channel.clone());
    let mut focus = FocusServiceClient::new(channel.clone());
    let mut alignment = AlignmentServiceClient::new(channel.clone());
    let mut cycles = CycleServiceClient::new(channel.clone());
    let mut knowledge = KnowledgeServiceClient::new(channel);
    for command in commands {
        let reply = match command {
            Command::Ping => Reply::Ping(runtime.block_on(async {
                let response = system.ping(pb::PingRequest {}).await.ok()?;
                Some(response.into_inner().server_version)
            })),
            Command::CreateAction(action) => {
                let result = runtime.block_on(focus.create_action(create_request(&action)));
                Reply::ActionCreated(action.id(), result.map(drop).map_err(user_message))
            }
            Command::RescheduleAction { id, to, today } => {
                let request = pb::RescheduleActionRequest {
                    id: Uuid::from(id).to_string(),
                    to: format_date(to),
                    today: format_date(today),
                };
                let result = runtime.block_on(focus.reschedule_action(request));
                Reply::ActionChanged(id, result.map(drop).map_err(user_message))
            }
            Command::CompleteAction { id, on } => {
                let request = pb::CompleteActionRequest {
                    id: Uuid::from(id).to_string(),
                    on: format_date(on),
                };
                let result = runtime.block_on(focus.complete_action(request));
                Reply::ActionChanged(id, result.map(drop).map_err(user_message))
            }
            Command::ReopenAction(id) => {
                let request = pb::ReopenActionRequest {
                    id: Uuid::from(id).to_string(),
                };
                let result = runtime.block_on(focus.reopen_action(request));
                Reply::ActionChanged(id, result.map(drop).map_err(user_message))
            }
            Command::LinkAction { id, project } => {
                let request = pb::LinkActionRequest {
                    id: Uuid::from(id).to_string(),
                    project_id: project.map(|p| Uuid::from(p).to_string()),
                };
                let result = runtime.block_on(focus.link_action(request));
                Reply::ActionChanged(id, result.map(drop).map_err(user_message))
            }
            Command::ListFocus { today } => {
                let request = pb::ListFocusRequest {
                    today: format_date(today),
                };
                let result = runtime.block_on(focus.list_focus(request));
                Reply::Focus(result.map_err(user_message).and_then(|response| {
                    parse_focus_view(response.into_inner()).map_err(|e| {
                        format!("The server sent a Focus Zone the client cannot read: {e}")
                    })
                }))
            }
            Command::SetActionTopics { id, topics } => {
                let request = pb::SetActionTopicsRequest {
                    action_id: Uuid::from(id).to_string(),
                    topic_ids: topic_ids(&topics),
                };
                let result = runtime.block_on(knowledge.set_action_topics(request));
                Reply::ActionChanged(id, result.map(drop).map_err(user_message))
            }
            Command::SetGoalTopics { id, topics } => {
                let request = pb::SetGoalTopicsRequest {
                    goal_id: Uuid::from(id).to_string(),
                    topic_ids: topic_ids(&topics),
                };
                let result = runtime.block_on(knowledge.set_goal_topics(request));
                Reply::ItemChanged(Item::Goal(id), result.map(drop).map_err(user_message))
            }
            Command::CreateAspiration(aspiration) => {
                let request = pb::CreateAspirationRequest {
                    id: Uuid::from(aspiration.id()).to_string(),
                    title: aspiration.title().as_str().to_owned(),
                    why: aspiration.why().to_owned(),
                };
                let result = runtime.block_on(alignment.create_aspiration(request));
                Reply::AspirationCreated(aspiration.id(), result.map(drop).map_err(user_message))
            }
            Command::CreateGoal(goal) => {
                let request = pb::CreateGoalRequest {
                    id: Uuid::from(goal.id()).to_string(),
                    aspiration_id: Uuid::from(goal.aspiration()).to_string(),
                    title: goal.title().as_str().to_owned(),
                    target: format_date(goal.target()),
                    created_on: format_date(goal.created_on()),
                    starts_on: goal.starts_on().map(format_date),
                };
                let result = runtime.block_on(alignment.create_goal(request));
                Reply::GoalCreated(goal.id(), result.map(drop).map_err(user_message))
            }
            Command::CreateProject(project) => {
                let request = pb::CreateProjectRequest {
                    id: Uuid::from(project.id()).to_string(),
                    goal_id: Uuid::from(project.goal()).to_string(),
                    title: project.title().as_str().to_owned(),
                    target: format_date(project.target()),
                };
                let result = runtime.block_on(alignment.create_project(request));
                Reply::ProjectCreated(project.id(), result.map(drop).map_err(user_message))
            }
            Command::SetGoalStatus {
                id,
                to: GoalStatus::Dropped,
                today,
            } => {
                let request = pb::DropGoalRequest {
                    goal_id: Uuid::from(id).to_string(),
                    today: format_date(today),
                };
                let result = runtime.block_on(alignment.drop_goal(request));
                Reply::ItemChanged(Item::Goal(id), result.map(drop).map_err(user_message))
            }
            Command::SetGoalStatus { id, to, .. } => {
                let request = pb::SetGoalStatusRequest {
                    goal_id: Uuid::from(id).to_string(),
                    status: goal_status_to_proto(to).into(),
                };
                let result = runtime.block_on(alignment.set_goal_status(request));
                Reply::ItemChanged(Item::Goal(id), result.map(drop).map_err(user_message))
            }
            Command::SetProjectStatus { id, to } => {
                let request = pb::SetProjectStatusRequest {
                    project_id: Uuid::from(id).to_string(),
                    status: project_status_to_proto(to).into(),
                };
                let result = runtime.block_on(alignment.set_project_status(request));
                Reply::ItemChanged(Item::Project(id), result.map(drop).map_err(user_message))
            }
            Command::CreateRoutine(routine) => {
                let request = pb::CreateRoutineRequest {
                    id: Uuid::from(routine.id()).to_string(),
                    goal_id: Uuid::from(routine.goal()).to_string(),
                    title: routine.title().as_str().to_owned(),
                    weekdays: routine.days().weekdays().iso_numbers().collect(),
                    month_day: routine.days().month_day().map(MonthDay::number),
                    created_on: format_date(routine.created_on()),
                    starts_on: routine.starts_on().map(format_date),
                };
                let result = runtime.block_on(alignment.create_routine(request));
                Reply::RoutineCreated(routine.id(), result.map(drop).map_err(user_message))
            }
            Command::SetRoutineStatus { id, to } => {
                let request = pb::SetRoutineStatusRequest {
                    routine_id: Uuid::from(id).to_string(),
                    status: routine_status_to_proto(to).into(),
                };
                let result = runtime.block_on(alignment.set_routine_status(request));
                Reply::ItemChanged(Item::Routine(id), result.map(drop).map_err(user_message))
            }
            Command::AddRoutineToday {
                routine,
                action,
                today,
                priority,
            } => {
                let request = pb::AddRoutineTodayRequest {
                    routine_id: Uuid::from(routine).to_string(),
                    action_id: Uuid::from(action).to_string(),
                    today: format_date(today),
                    priority: priority_to_proto(priority).into(),
                };
                let result = runtime.block_on(focus.add_routine_today(request));
                Reply::RoutineAddedToday(routine, result.map(drop).map_err(user_message))
            }
            Command::ListAspirations => {
                let result =
                    runtime.block_on(alignment.list_aspirations(pb::ListAspirationsRequest {}));
                Reply::Aspirations(result.map_err(user_message).and_then(|response| {
                    response
                        .into_inner()
                        .aspirations
                        .into_iter()
                        .map(parse_aspiration)
                        .collect::<Result<_, _>>()
                        .map_err(|e| {
                            format!("The server sent an aspiration the client cannot read: {e}")
                        })
                }))
            }
            Command::GetAspirationDashboard(id) => {
                let request = pb::GetAspirationDashboardRequest {
                    aspiration_id: Uuid::from(id).to_string(),
                };
                let result = runtime.block_on(alignment.get_aspiration_dashboard(request));
                Reply::Dashboard(
                    id,
                    result.map_err(user_message).and_then(|response| {
                        parse_dashboard(response.into_inner()).map_err(|e| {
                            format!("The server sent a dashboard the client cannot read: {e}")
                        })
                    }),
                )
            }
            Command::ListActiveProjects => {
                let request = pb::ListActiveProjectsRequest {};
                let result = runtime.block_on(alignment.list_active_projects(request));
                Reply::ActiveProjects(result.map_err(user_message).and_then(|response| {
                    response
                        .into_inner()
                        .projects
                        .into_iter()
                        .map(parse_project)
                        .collect::<Result<_, _>>()
                        .map_err(|e| {
                            format!("The server sent a Project the client cannot read: {e}")
                        })
                }))
            }
            Command::GetPillars => {
                let result = runtime.block_on(alignment.get_pillars(pb::GetPillarsRequest {}));
                Reply::Pillars(
                    result.map_err(user_message).and_then(|response| {
                        parse_pillars(response.into_inner().pillars_and_purpose)
                    }),
                )
            }
            Command::SetPillars {
                set,
                expected_version,
            } => {
                let request = pb::SetPillarsRequest {
                    purpose: set.purpose().to_owned(),
                    pillars: set
                        .pillars()
                        .iter()
                        .map(|p| p.as_str().to_owned())
                        .collect(),
                    expected_version,
                };
                let result = runtime.block_on(alignment.set_pillars(request));
                Reply::PillarsSaved(match result {
                    Err(status) if status.code() == Code::Aborted => Err(SaveError::Stale),
                    Err(status) => Err(SaveError::Refused(user_message(status))),
                    Ok(response) => parse_pillars(response.into_inner().pillars_and_purpose)
                        .map_err(SaveError::Refused),
                })
            }
            Command::GetDailyEntry { date } => {
                let request = pb::GetDailyEntryRequest {
                    date: format_date(date),
                };
                let result = runtime.block_on(cycles.get_daily_entry(request));
                Reply::DailyEntry(
                    result
                        .map_err(user_message)
                        .and_then(|response| parse_daily_entry(response.into_inner().daily_entry)),
                )
            }
            Command::SaveDailyEntry {
                entry,
                expected_version,
            } => {
                let request = pb::SaveDailyEntryRequest {
                    date: format_date(entry.date()),
                    success_ids: entry
                        .success()
                        .iter()
                        .map(|id| Uuid::from(*id).to_string())
                        .collect(),
                    reflection: entry.reflection().to_owned(),
                    expected_version,
                };
                let result = runtime.block_on(cycles.save_daily_entry(request));
                Reply::DailyEntrySaved(match result {
                    Err(status) if status.code() == Code::Aborted => Err(SaveError::Stale),
                    Err(status) => Err(SaveError::Refused(user_message(status))),
                    Ok(response) => parse_daily_entry(response.into_inner().daily_entry)
                        .map_err(SaveError::Refused),
                })
            }
            Command::GetWeeklyReview(week) => {
                let request = pb::GetWeeklyReviewRequest {
                    week: format_date(week.monday()),
                };
                let result = runtime.block_on(async {
                    let response = cycles
                        .get_weekly_review(request)
                        .await
                        .map_err(user_message)?
                        .into_inner();
                    // Listed after the roll-up, so the lineup holds every
                    // Tracker the roll-up names: none is ever deleted.
                    let lineup = list_trackers(&mut cycles).await?;
                    Ok::<_, String>((response, lineup))
                });
                Reply::WeeklyReview(
                    week,
                    result.and_then(|(response, lineup)| {
                        Ok((
                            parse_weekly_review(response.weekly_review)?,
                            Box::new(parse_rollup(week, response.rollup, lineup)?),
                        ))
                    }),
                )
            }
            Command::SaveWeeklyReview {
                review,
                expected_version,
            } => {
                let week = review.week();
                let request = pb::SaveWeeklyReviewRequest {
                    week: format_date(week.monday()),
                    done_steps: review
                        .done_steps()
                        .iter()
                        .map(|s| i32::from(review_step_to_proto(*s)))
                        .collect(),
                    notes: review.notes().to_owned(),
                    completed: review.completed(),
                    expected_version,
                };
                let result = runtime.block_on(cycles.save_weekly_review(request));
                Reply::WeeklyReviewSaved(
                    week,
                    match result {
                        Err(status) if status.code() == Code::Aborted => Err(SaveError::Stale),
                        Err(status) => Err(SaveError::Refused(user_message(status))),
                        Ok(response) => parse_weekly_review(response.into_inner().weekly_review)
                            .map_err(SaveError::Refused),
                    },
                )
            }
            Command::GetAnnualReview(year) => {
                let request = pb::GetAnnualReviewRequest { year: year.get() };
                let result = runtime.block_on(async {
                    let response = cycles
                        .get_annual_review(request)
                        .await
                        .map_err(user_message)?
                        .into_inner();
                    // Listed after the roll-up, as for the week.
                    let lineup = list_trackers(&mut cycles).await?;
                    Ok::<_, String>((response, lineup))
                });
                Reply::AnnualReview(
                    year,
                    result.and_then(|(response, lineup)| {
                        Ok((
                            parse_annual_review(response.annual_review)?,
                            Box::new(parse_year_rollup(response.rollup, lineup)?),
                        ))
                    }),
                )
            }
            Command::SaveAnnualReview {
                review,
                expected_version,
            } => {
                let year = review.year();
                let reflection = review.reflection();
                let request = pb::SaveAnnualReviewRequest {
                    year: year.get(),
                    highlights: reflection.highlights.as_str().to_owned(),
                    lessons: reflection.lessons.as_str().to_owned(),
                    next_focus: reflection.next_focus.as_str().to_owned(),
                    completed: review.completed(),
                    expected_version,
                };
                let result = runtime.block_on(cycles.save_annual_review(request));
                Reply::AnnualReviewSaved(
                    year,
                    match result {
                        Err(status) if status.code() == Code::Aborted => Err(SaveError::Stale),
                        Err(status) => Err(SaveError::Refused(user_message(status))),
                        Ok(response) => parse_annual_review(response.into_inner().annual_review)
                            .map_err(SaveError::Refused),
                    },
                )
            }
            Command::CurrentDuoCycle { today } => {
                let request = pb::CurrentDuoCycleRequest {
                    today: format_date(today),
                };
                let result = runtime.block_on(cycles.current_duo_cycle(request));
                Reply::CurrentDuoCycle(result.map_err(user_message).and_then(|response| {
                    let response = response.into_inner();
                    let Some(cycle) = response.duo_cycle else {
                        return Ok(None);
                    };
                    let week = u8::try_from(response.week)
                        .ok()
                        .filter(|w| (1..=8).contains(w))
                        .ok_or_else(|| unreadable_cycle(format!("week {}", response.week)))?;
                    Ok(Some((parse_duo_cycle(Some(cycle))?, week)))
                }))
            }
            Command::CreateDuoCycle(cycle) => {
                let request = pb::CreateDuoCycleRequest {
                    id: Uuid::from(cycle.id()).to_string(),
                    start: format_date(cycle.start().monday()),
                    priorities: cycle
                        .priorities()
                        .iter()
                        .map(duo_priority_to_proto)
                        .collect(),
                };
                let result = runtime.block_on(cycles.create_duo_cycle(request));
                Reply::DuoCycleCreated(match result {
                    // The one precondition of a create: the eight weeks
                    // are free.
                    Err(status) if status.code() == Code::FailedPrecondition => {
                        Err(OVERLAP.to_owned())
                    }
                    Err(status) => Err(user_message(status)),
                    Ok(response) => parse_duo_cycle(response.into_inner().duo_cycle),
                })
            }
            Command::SaveDuoCycle {
                cycle,
                today,
                expected_version,
            } => {
                let request = pb::SaveDuoCycleRequest {
                    start: None,
                    id: Uuid::from(cycle.id()).to_string(),
                    priorities: cycle
                        .priorities()
                        .iter()
                        .map(duo_priority_to_proto)
                        .collect(),
                    today: format_date(today),
                    expected_version,
                };
                let result = runtime.block_on(cycles.save_duo_cycle(request));
                Reply::DuoCycleSaved(match result {
                    Err(status) if status.code() == Code::Aborted => Err(SaveError::Stale),
                    Err(status) => Err(SaveError::Refused(user_message(status))),
                    Ok(response) => {
                        parse_duo_cycle(response.into_inner().duo_cycle).map_err(SaveError::Refused)
                    }
                })
            }
            Command::ListGoals => Reply::Goals(runtime.block_on(list_goals(&mut alignment))),
            Command::ListTrackers => Reply::Trackers(runtime.block_on(list_trackers(&mut cycles))),
            Command::DefineTracker { id, name, kind } => {
                let request = pb::DefineTrackerRequest {
                    id: Uuid::from(id).to_string(),
                    name: name.as_str().to_owned(),
                    kind: Some(tracker_kind_to_proto(&kind)),
                };
                let result = runtime.block_on(cycles.define_tracker(request));
                Reply::TrackerDefined(
                    id,
                    result.map_err(user_message).and_then(|response| {
                        parse_tracker(response.into_inner().tracker.unwrap_or_default())
                    }),
                )
            }
            Command::SaveTracker {
                tracker,
                expected_version,
            } => {
                let request = pb::SaveTrackerRequest {
                    id: Uuid::from(tracker.id()).to_string(),
                    name: tracker.name().as_str().to_owned(),
                    archived: tracker.archived(),
                    position: tracker.position().map_or(0, u32::from),
                    expected_version,
                };
                let result = runtime.block_on(cycles.save_tracker(request));
                Reply::TrackerSaved(
                    tracker.id(),
                    match result {
                        Err(status) if status.code() == Code::Aborted => Err(SaveError::Stale),
                        Err(status) => Err(SaveError::Refused(user_message(status))),
                        Ok(response) => {
                            parse_tracker(response.into_inner().tracker.unwrap_or_default())
                                .map_err(SaveError::Refused)
                        }
                    },
                )
            }
            Command::ListValues { on } => {
                let request = pb::ListValuesRequest {
                    from: format_date(on),
                    to: format_date(on),
                };
                let result = runtime.block_on(cycles.list_values(request));
                Reply::TrackedValues(
                    on,
                    result.map_err(user_message).and_then(|response| {
                        response
                            .into_inner()
                            .entries
                            .into_iter()
                            .map(parse_tracker_entry)
                            .collect()
                    }),
                )
            }
            Command::SetValue {
                tracker,
                on,
                value,
                today,
            } => {
                let tracker_id = Uuid::from(tracker).to_string();
                let result = match value {
                    Some(value) => {
                        let request = pb::RecordValueRequest {
                            tracker_id,
                            on: format_date(on),
                            value: Some(tracked_value_to_proto(value)),
                            today: format_date(today),
                        };
                        runtime
                            .block_on(cycles.record_value(request))
                            .map(|_| Some(value))
                    }
                    None => {
                        let request = pb::ClearValueRequest {
                            tracker_id,
                            on: format_date(on),
                        };
                        runtime.block_on(cycles.clear_value(request)).map(|_| None)
                    }
                };
                Reply::ValueSet(tracker, on, result.map_err(user_message))
            }
            Command::ListTopics => {
                let result = runtime.block_on(knowledge.list_topics(pb::ListTopicsRequest {}));
                Reply::Topics(result.map_err(user_message).and_then(|response| {
                    response
                        .into_inner()
                        .topics
                        .into_iter()
                        .map(parse_topic_summary)
                        .collect::<Result<_, _>>()
                        .map_err(|e| format!("The server sent a Topic the client cannot read: {e}"))
                }))
            }
            Command::CreateTopic(topic) => {
                let request = pb::CreateTopicRequest {
                    id: Uuid::from(topic.id()).to_string(),
                    title: topic.title().as_str().to_owned(),
                    description: topic.description().to_owned(),
                };
                let result = runtime.block_on(knowledge.create_topic(request));
                Reply::TopicCreated(
                    topic.id(),
                    match result {
                        // CreateTopic names the title when another Topic has it.
                        Err(status)
                            if status.code() == Code::AlreadyExists
                                && status.message().starts_with("title") =>
                        {
                            Err(DUPLICATE_TOPIC.to_owned())
                        }
                        Err(status) => Err(user_message(status)),
                        Ok(_) => Ok(()),
                    },
                )
            }
            Command::GetTopicPage { id, today } => {
                let request = pb::GetTopicPageRequest {
                    id: Uuid::from(id).to_string(),
                    today: format_date(today),
                };
                let result = runtime.block_on(knowledge.get_topic_page(request));
                Reply::TopicPage(
                    id,
                    result.map_err(user_message).and_then(|response| {
                        parse_topic_page(response.into_inner())
                            .map(Box::new)
                            .map_err(|e| {
                                format!("The server sent a Topic page the client cannot read: {e}")
                            })
                    }),
                )
            }
            Command::ListNeuroBits => {
                let request = pb::ListNeuroBitsRequest {
                    kind: None,
                    stage: None,
                };
                let result = runtime.block_on(knowledge.list_neuro_bits(request));
                Reply::NeuroBits(result.map_err(user_message).and_then(|response| {
                    response
                        .into_inner()
                        .neurobits
                        .into_iter()
                        .map(parse_neurobit)
                        .collect::<Result<_, _>>()
                }))
            }
            Command::CreateNeuroBit(bit) => {
                let request = pb::CreateNeuroBitRequest {
                    id: Uuid::from(bit.id()).to_string(),
                    title: bit.title().as_str().to_owned(),
                    kind: segment_to_proto(bit.kind().segment()).into(),
                    url: bit.url().map_or("", Url::as_str).to_owned(),
                    body: bit.body().to_owned(),
                    topic_ids: topic_ids(bit.topics()),
                    stage: None,
                    rating: None,
                };
                let result = runtime.block_on(knowledge.create_neuro_bit(request));
                Reply::NeuroBitCreated(bit.id(), result.map(drop).map_err(user_message))
            }
            Command::SaveNeuroBit {
                bit,
                expected_version,
            } => {
                let request = pb::SaveNeuroBitRequest {
                    id: Uuid::from(bit.id()).to_string(),
                    title: bit.title().as_str().to_owned(),
                    url: bit.url().map_or("", Url::as_str).to_owned(),
                    body: bit.body().to_owned(),
                    topic_ids: topic_ids(bit.topics()),
                    stage: bit.kind().stage().map(|s| stage_to_proto(s).into()),
                    rating: bit.kind().rating().map(|r| r.get().into()),
                    expected_version,
                };
                let result = runtime.block_on(knowledge.save_neuro_bit(request));
                Reply::NeuroBitSaved(
                    bit.id(),
                    match result {
                        Err(status) if status.code() == Code::Aborted => Err(SaveError::Stale),
                        Err(status) => Err(SaveError::Refused(user_message(status))),
                        Ok(response) => {
                            let bit = response.into_inner().neurobit;
                            bit.ok_or_else(|| unreadable_neurobit("no NeuroBit".to_owned()))
                                .and_then(parse_neurobit)
                                .map_err(SaveError::Refused)
                        }
                    },
                )
            }
            Command::ListPeople => {
                let result = runtime.block_on(knowledge.list_people(pb::ListPeopleRequest {}));
                Reply::People(result.map_err(user_message).and_then(|response| {
                    response
                        .into_inner()
                        .people
                        .into_iter()
                        .map(parse_person_summary)
                        .collect::<Result<_, _>>()
                        .map_err(unreadable_person)
                }))
            }
            Command::CreatePerson(person) => {
                let request = pb::CreatePersonRequest {
                    id: Uuid::from(person.id()).to_string(),
                    name: person.name().as_str().to_owned(),
                    note: person.note().to_owned(),
                    topic_ids: topic_ids(person.topics()),
                };
                let result = runtime.block_on(knowledge.create_person(request));
                Reply::PersonCreated(person.id(), result.map(drop).map_err(user_message))
            }
            Command::SavePerson {
                person,
                expected_version,
            } => {
                let request = pb::SavePersonRequest {
                    id: Uuid::from(person.id()).to_string(),
                    name: person.name().as_str().to_owned(),
                    note: person.note().to_owned(),
                    topic_ids: topic_ids(person.topics()),
                    expected_version,
                };
                let result = runtime.block_on(knowledge.save_person(request));
                Reply::PersonSaved(
                    person.id(),
                    match result {
                        Err(status) if status.code() == Code::Aborted => Err(SaveError::Stale),
                        Err(status) => Err(SaveError::Refused(user_message(status))),
                        Ok(response) => parse_person(response.into_inner().person)
                            .map_err(|e| SaveError::Refused(unreadable_person(e))),
                    },
                )
            }
            Command::GetPerson(id) => {
                let request = pb::GetPersonRequest {
                    id: Uuid::from(id).to_string(),
                };
                let result = runtime.block_on(knowledge.get_person(request));
                Reply::PersonPage(
                    id,
                    result.map_err(user_message).and_then(|response| {
                        parse_person_page(response.into_inner()).map_err(unreadable_person)
                    }),
                )
            }
            Command::AddInteraction(interaction) => {
                let request = pb::AddInteractionRequest {
                    id: Uuid::from(interaction.id()).to_string(),
                    person_id: Uuid::from(interaction.person()).to_string(),
                    on: format_date(interaction.on()),
                    note: interaction.note().to_owned(),
                    topic_ids: topic_ids(interaction.topics()),
                };
                let result = runtime.block_on(knowledge.add_interaction(request));
                Reply::InteractionSaved(
                    interaction.person(),
                    interaction.id(),
                    result.map(drop).map_err(user_message),
                )
            }
            Command::EditInteraction(interaction) => {
                let request = pb::EditInteractionRequest {
                    id: Uuid::from(interaction.id()).to_string(),
                    on: format_date(interaction.on()),
                    note: interaction.note().to_owned(),
                    topic_ids: topic_ids(interaction.topics()),
                };
                let result = runtime.block_on(knowledge.edit_interaction(request));
                Reply::InteractionSaved(
                    interaction.person(),
                    interaction.id(),
                    result.map(drop).map_err(user_message),
                )
            }
            Command::ListNotables => {
                let request = pb::ListNotablesRequest { year: None };
                let result = runtime.block_on(knowledge.list_notables(request));
                Reply::Notables(result.map_err(user_message).and_then(|response| {
                    response
                        .into_inner()
                        .notables
                        .into_iter()
                        .map(parse_notable)
                        .collect::<Result<_, _>>()
                        .map_err(|e| {
                            format!("The server sent a Notable the client cannot read: {e}")
                        })
                }))
            }
            Command::MarkNotable {
                id,
                item,
                today,
                note,
            } => {
                let request = pb::MarkNotableRequest {
                    id: Uuid::from(id).to_string(),
                    item: Some(notable_item_to_proto(item)),
                    today: format_date(today),
                    note: note.as_str().to_owned(),
                };
                let result = runtime.block_on(knowledge.mark_notable(request));
                Reply::NotableChanged(
                    item,
                    match result {
                        // Another client marked it first.
                        Err(status)
                            if status.code() == Code::AlreadyExists
                                && status.message().starts_with("item") =>
                        {
                            Err(ALREADY_NOTABLE.to_owned())
                        }
                        Err(status) => Err(user_message(status)),
                        Ok(_) => Ok(()),
                    },
                )
            }
            Command::EditNotable { id, item, note } => {
                let request = pb::EditNotableRequest {
                    id: Uuid::from(id).to_string(),
                    note: note.as_str().to_owned(),
                };
                let result = runtime.block_on(knowledge.edit_notable(request));
                Reply::NotableChanged(item, result.map(drop).map_err(user_message))
            }
            Command::UnmarkNotable { id, item } => {
                let request = pb::UnmarkNotableRequest {
                    id: Uuid::from(id).to_string(),
                };
                let result = runtime.block_on(knowledge.unmark_notable(request));
                Reply::NotableChanged(item, result.map(drop).map_err(user_message))
            }
        };
        if replies.send(reply).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

const OVERLAP: &str = "These eight weeks share days with another DuoCycle.";
const DUPLICATE_TOPIC: &str = "Already a Topic.";
const ALREADY_NOTABLE: &str = "Already Notable.";

/// The Goals of every aspiration, one dashboard at a time: the server has
/// no call that lists Goals alone.
async fn list_trackers(cycles: &mut CycleServiceClient<Channel>) -> Result<TrackerLineup, String> {
    let trackers = cycles
        .list_trackers(pb::ListTrackersRequest {})
        .await
        .map_err(user_message)?
        .into_inner()
        .trackers
        .into_iter()
        .map(parse_tracker)
        .collect::<Result<_, _>>()?;
    Ok(TrackerLineup::restore(trackers))
}

async fn list_goals(alignment: &mut AlignmentServiceClient<Channel>) -> Result<Vec<Goal>, String> {
    let unreadable = |e: String| format!("The server sent a Goal the client cannot read: {e}");
    let aspirations = alignment
        .list_aspirations(pb::ListAspirationsRequest {})
        .await
        .map_err(user_message)?
        .into_inner()
        .aspirations;
    let mut goals = Vec::new();
    for aspiration in aspirations {
        let request = pb::GetAspirationDashboardRequest {
            aspiration_id: aspiration.id,
        };
        let dashboard = alignment
            .get_aspiration_dashboard(request)
            .await
            .map_err(user_message)?
            .into_inner();
        for row in dashboard.goals {
            let goal = row
                .goal
                .ok_or_else(|| unreadable("a row has no Goal".to_owned()))?;
            goals.push(parse_goal(goal).map_err(unreadable)?);
        }
    }
    Ok(goals)
}

fn connect_lazy(server: ServerAddr) -> Channel {
    Endpoint::from_shared(format!("http://{server}"))
        .expect("a socket address forms a valid URI")
        .connect_timeout(CALL_TIMEOUT)
        .timeout(CALL_TIMEOUT)
        .connect_lazy()
}

/// The server's own words for a request it refused. Any other failure, such
/// as a refused connection or a timeout, reads as unreachable.
fn user_message(status: Status) -> String {
    match status.code() {
        Code::InvalidArgument | Code::AlreadyExists | Code::NotFound | Code::FailedPrecondition => {
            status.message().to_owned()
        }
        Code::Internal => "The server hit an error. Try again.".to_owned(),
        _ => "Could not reach the server. Try again.".to_owned(),
    }
}

fn create_request(action: &Action) -> pb::CreateActionRequest {
    pb::CreateActionRequest {
        id: Uuid::from(action.id()).to_string(),
        title: action.title().as_str().to_owned(),
        do_date: format_date(action.do_date()),
        priority: priority_to_proto(action.priority()).into(),
        // The form links only Projects. Routines add their own Actions.
        project_id: match action.link() {
            ActionLink::None | ActionLink::Routine(_) => None,
            ActionLink::Project(id) => Some(Uuid::from(id).to_string()),
        },
        neurobit_id: action.neurobit().map(|bit| Uuid::from(bit).to_string()),
        ..pb::CreateActionRequest::default()
    }
}

fn parse_focus_view(response: pb::ListFocusResponse) -> Result<(FocusView, LinkTitles), String> {
    let view = FocusView {
        open: response
            .open
            .into_iter()
            .map(parse_focus_row)
            .collect::<Result<_, _>>()?,
        // This client does not list them.
        waiting: Vec::new(),
        completed_today: response
            .completed_today
            .into_iter()
            .map(parse_action)
            .collect::<Result<_, _>>()?,
    };
    let projects = response.project_titles.iter().map(|(id, title)| {
        let id = ProjectId::from(parse_uuid(id)?);
        Ok((ActionLink::Project(id), parse_title(title)?))
    });
    let routines = response.routine_titles.iter().map(|(id, title)| {
        let id = RoutineId::from(parse_uuid(id)?);
        Ok((ActionLink::Routine(id), parse_title(title)?))
    });
    let titles = projects.chain(routines).collect::<Result<_, String>>()?;
    Ok((view, titles))
}

fn parse_focus_row(row: pb::FocusAction) -> Result<(Action, Timing), String> {
    let action = parse_action(row.action.ok_or("an open row has no Action")?)?;
    let timing = match pb::Timing::try_from(row.timing) {
        Ok(pb::Timing::Backlog) => Timing::Backlog,
        Ok(pb::Timing::Today) => Timing::Today,
        Ok(pb::Timing::Future) => Timing::Future,
        Ok(pb::Timing::Unspecified) | Err(_) => {
            return Err(format!("unknown timing {}", row.timing));
        }
    };
    Ok((action, timing))
}

fn parse_action(action: pb::Action) -> Result<Action, String> {
    let id = parse_uuid(&action.id)?;
    let title = parse_title(&action.title)?;
    let do_date = parse_date(&action.do_date)?;
    let priority = parse_priority(action.priority)?;
    let state = match (action.completed_on, action.dropped_on) {
        (Some(on), _) => ActionState::Done {
            completed_on: parse_date(&on)?,
        },
        (None, Some(on)) => ActionState::Dropped {
            dropped_on: parse_date(&on)?,
        },
        (None, None) => ActionState::Open,
    };
    let link = match (action.project_id, action.routine_id) {
        (Some(project), _) => ActionLink::Project(ProjectId::from(parse_uuid(&project)?)),
        (None, Some(routine)) => ActionLink::Routine(RoutineId::from(parse_uuid(&routine)?)),
        (None, None) => ActionLink::None,
    };
    let neurobit = action.neurobit_id.as_deref().map(parse_uuid).transpose()?;
    let neurobit = neurobit.map(NeuroBitId::from);
    Ok(Action::restore(
        ActionId::from(id),
        title,
        do_date,
        priority,
        state,
        link,
        neurobit,
        parse_topics(&action.topic_ids)?,
        action
            .time
            .as_deref()
            .map(TimeOfDay::parse)
            .transpose()
            .map_err(|e| e.to_string())?,
        action
            .passed_days
            .iter()
            .map(|day| parse_date(day))
            .collect::<Result<_, _>>()?,
        // This client shows none of them.
        ActionDetails::default(),
    ))
}

/// Takes the server's order and its `needs_active_goal` as they are: the
/// server built them with `AspirationDashboard::build`.
fn parse_dashboard(
    response: pb::GetAspirationDashboardResponse,
) -> Result<AspirationDashboard, String> {
    let aspiration = parse_aspiration(response.aspiration.ok_or("no aspiration")?)?;
    let goals = response
        .goals
        .into_iter()
        .map(|row| {
            let goal = parse_goal(row.goal.ok_or("a dashboard row has no Goal")?)?;
            let health = parse_health(row.project_health)?;
            let projects = row
                .projects
                .into_iter()
                .map(|project| {
                    let project = parse_project(project)?;
                    let health = health
                        .get(&project.id())
                        .copied()
                        .unwrap_or(ProjectHealth::NotActive);
                    Ok((project, health))
                })
                .collect::<Result<_, String>>()?;
            let routines = row
                .routines
                .into_iter()
                .map(parse_routine)
                .collect::<Result<_, String>>()?;
            Ok(GoalSection {
                goal,
                projects,
                routines,
            })
        })
        .collect::<Result<_, String>>()?;
    Ok(AspirationDashboard {
        aspiration,
        goals,
        needs_active_goal: response.needs_active_goal,
    })
}

/// Each Active Project's health by id. A Project with no entry is not Active.
fn parse_health(
    rows: Vec<pb::ProjectHealth>,
) -> Result<std::collections::HashMap<ProjectId, ProjectHealth>, String> {
    rows.into_iter()
        .map(|row| {
            let id = ProjectId::from(parse_uuid(&row.project_id)?);
            let health = match std::num::NonZeroU32::new(row.open_actions) {
                Some(n) => ProjectHealth::OpenActions(n),
                None => ProjectHealth::NoNextAction,
            };
            Ok((id, health))
        })
        .collect()
}

/// Takes the server's `needs_more_pillars` as it is: the server is the
/// authority on the hint.
fn parse_pillars(set: Option<pb::PillarsAndPurpose>) -> Result<StoredPillars, String> {
    let unreadable = |e: String| format!("The server sent Pillars the client cannot read: {e}");
    let set = set.ok_or_else(|| unreadable("no Pillars and Purpose".to_owned()))?;
    let pillars = set
        .pillars
        .iter()
        .map(|p| PillarText::parse(p).map_err(|e| unreadable(format!("{p:?}: {e}"))))
        .collect::<Result<_, _>>()?;
    let stored = PillarsAndPurpose::restore(&set.purpose, pillars, set.version)
        .map_err(|e| unreadable(e.to_string()))?;
    Ok(StoredPillars {
        set: stored,
        needs_more_pillars: set.needs_more_pillars,
    })
}

fn parse_daily_entry(entry: Option<pb::DailyEntry>) -> Result<DailyEntry, String> {
    let unreadable =
        |e: String| format!("The server sent a daily entry the client cannot read: {e}");
    let entry = entry.ok_or_else(|| unreadable("no daily entry".to_owned()))?;
    let date = parse_date(&entry.date).map_err(unreadable)?;
    let success = entry
        .success_ids
        .iter()
        .map(|id| parse_uuid(id).map(ActionId::from))
        .collect::<Result<_, _>>()
        .map_err(unreadable)?;
    DailyEntry::restore(date, success, &entry.reflection, entry.version)
        .map_err(|e| unreadable(e.to_string()))
}

fn parse_weekly_review(review: Option<pb::WeeklyReview>) -> Result<WeeklyReview, String> {
    let unreadable =
        |e: String| format!("The server sent a weekly review the client cannot read: {e}");
    let review = review.ok_or_else(|| unreadable("no weekly review".to_owned()))?;
    let week = parse_week(&review.week).map_err(unreadable)?;
    let done_steps = review
        .done_steps
        .iter()
        .map(|raw| parse_review_step(*raw))
        .collect::<Result<_, _>>()
        .map_err(unreadable)?;
    Ok(WeeklyReview::restore(
        week,
        done_steps,
        &review.notes,
        review.completed,
        review.version,
    ))
}

fn parse_rollup(
    week: WeekStart,
    rollup: Option<pb::WeekRollup>,
    lineup: TrackerLineup,
) -> Result<WeekRollupView, String> {
    let unreadable =
        |e: String| format!("The server sent a week roll-up the client cannot read: {e}");
    let rollup = rollup.ok_or_else(|| unreadable("no roll-up".to_owned()))?;
    let days: Vec<DayRollup> = rollup
        .days
        .into_iter()
        .map(parse_day_rollup)
        .collect::<Result<_, _>>()
        .map_err(unreadable)?;
    let days: [DayRollup; 7] = days
        .try_into()
        .map_err(|d: Vec<_>| unreadable(format!("{} days", d.len())))?;
    if days.iter().map(|d| d.date).ne(week.days()) {
        return Err(unreadable("days that are not the week's".to_owned()));
    }
    let duo_cycle = match rollup.duo_cycle_id {
        None => None,
        Some(id) => {
            let id = DuoCycleId::from(parse_uuid(&id).map_err(unreadable)?);
            let week = u8::try_from(rollup.duo_cycle_week)
                .map_err(|_| unreadable(format!("week {}", rollup.duo_cycle_week)))?;
            Some((id, week))
        }
    };
    let trackers = rollup
        .trackers
        .into_iter()
        .map(|summary| parse_tracker_summary(summary, &lineup))
        .collect::<Result<Vec<_>, _>>()
        .map_err(unreadable)?;
    let named = |id: TrackerId| trackers.iter().any(|s| s.tracker == id);
    if let Some(entry) = days
        .iter()
        .flat_map(|d| &d.values)
        .find(|e| !named(e.tracker()))
    {
        return Err(unreadable(format!(
            "a value of {}, which is not among the week's Trackers",
            Uuid::from(entry.tracker())
        )));
    }
    let aspirations_without_goal =
        parse_rollup_items(rollup.unserved_aspirations).map_err(unreadable)?;
    let stalled_projects =
        parse_rollup_items(rollup.projects_without_action).map_err(unreadable)?;
    Ok(WeekRollupView {
        rollup: WeekRollup {
            days,
            aspirations_without_goal,
            stalled_projects,
            duo_cycle,
            trackers,
        },
        lineup,
    })
}

fn parse_rollup_items<Id: From<Uuid>>(
    items: Vec<pb::RollupItem>,
) -> Result<Vec<(Id, Title)>, String> {
    items
        .into_iter()
        .map(|item| Ok((parse_uuid(&item.id)?.into(), parse_title(&item.title)?)))
        .collect()
}

/// A summary of a Tracker the lineup holds, with the tally its kind has.
fn parse_tracker_summary(
    summary: pb::TrackerSummary,
    lineup: &TrackerLineup,
) -> Result<TrackerSummary, String> {
    let id = TrackerId::from(parse_uuid(&summary.tracker_id)?);
    let tracker = lineup.get(id).ok_or_else(|| {
        format!(
            "a summary of {}, a Tracker it did not list",
            summary.tracker_id
        )
    })?;
    let tally = match (tracker.kind(), summary.yes_days) {
        (TrackerKind::YesNo, Some(yes)) => TrackerTally::YesDays(yes),
        (TrackerKind::YesNo, None) => return Err("a Yes/No summary with no yes days".to_owned()),
        (_, _) => TrackerTally::Average(parse_average(summary.average.as_deref())?),
    };
    Ok(TrackerSummary {
        tracker: id,
        days_recorded: summary.days_recorded,
        tally,
    })
}

fn parse_average(raw: Option<&str>) -> Result<Option<Decimal>, String> {
    raw.map(|raw| Decimal::parse(raw).map_err(|e| format!("the average {raw:?}: {e}")))
        .transpose()
}

fn parse_day_rollup(day: pb::DayRollup) -> Result<DayRollup, String> {
    let success = day
        .success
        .into_iter()
        .map(|star| {
            Ok(StarredAction {
                id: ActionId::from(parse_uuid(&star.id)?),
                title: parse_title(&star.title)?,
                done: star.done,
            })
        })
        .collect::<Result<_, String>>()?;
    Ok(DayRollup {
        date: parse_date(&day.date)?,
        completed: day.completed,
        success,
        reflection: day.reflection,
        values: day
            .values
            .into_iter()
            .map(parse_tracker_entry)
            .collect::<Result<_, _>>()?,
    })
}

fn parse_annual_review(review: Option<pb::AnnualReview>) -> Result<AnnualReview, String> {
    let unreadable =
        |e: String| format!("The server sent an annual review the client cannot read: {e}");
    let review = review.ok_or_else(|| unreadable("no annual review".to_owned()))?;
    let year = Year::new(review.year).map_err(|e| unreadable(e.to_string()))?;
    let text = |raw: &str| ReflectionText::parse(raw).map_err(|e| unreadable(e.to_string()));
    let reflection = AnnualReflection {
        highlights: text(&review.highlights)?,
        lessons: text(&review.lessons)?,
        next_focus: text(&review.next_focus)?,
    };
    Ok(AnnualReview::restore(
        year,
        reflection,
        review.completed,
        review.version,
    ))
}

fn parse_year_rollup(
    rollup: Option<pb::YearRollup>,
    lineup: TrackerLineup,
) -> Result<YearRollupView, String> {
    let unreadable =
        |e: String| format!("The server sent a year roll-up the client cannot read: {e}");
    let rollup = rollup.ok_or_else(|| unreadable("no roll-up".to_owned()))?;
    let goals_completed = rollup
        .goals_completed
        .iter()
        .map(|g| {
            Ok(CompletedGoal {
                title: parse_title(&g.title)?,
                target: parse_date(&g.target)?,
            })
        })
        .collect::<Result<_, String>>()
        .map_err(unreadable)?;
    let duo_cycles = rollup
        .duo_cycles
        .into_iter()
        .map(|c| {
            let achieved =
                u8::try_from(c.achieved).map_err(|_| unreadable_cycle(c.achieved.to_string()))?;
            Ok((parse_duo_cycle(c.duo_cycle)?, achieved))
        })
        .collect::<Result<_, String>>()?;
    let mut notables_by_kind = NotableKind::ALL.map(|kind| (kind, 0));
    for count in &rollup.notables_by_kind {
        let kind = parse_notable_kind(count.kind).map_err(unreadable)?;
        if let Some(slot) = notables_by_kind.iter_mut().find(|(k, _)| *k == kind) {
            slot.1 = count.count;
        }
    }
    let trackers = rollup
        .trackers
        .into_iter()
        .map(|t| {
            let summary = t.summary.ok_or("a Tracker's year with no summary")?;
            let summary = parse_tracker_summary(summary, &lineup)?;
            let months: Vec<Option<Decimal>> = t
                .months
                .iter()
                .map(|m| parse_average(m.average.as_deref()))
                .collect::<Result<_, _>>()?;
            let months = months
                .try_into()
                .map_err(|m: Vec<_>| format!("{} months", m.len()))?;
            Ok(TrackerYear { summary, months })
        })
        .collect::<Result<_, String>>()
        .map_err(unreadable)?;
    Ok(YearRollupView {
        actions_completed: rollup.actions_completed,
        goals_completed,
        duo_cycles,
        weekly_reviews_completed: rollup.weekly_reviews_completed,
        weeks: rollup.weeks,
        notables_by_kind,
        trackers,
        lineup,
    })
}

fn unreadable_cycle(e: String) -> String {
    format!("The server sent a DuoCycle the client cannot read: {e}")
}

fn parse_duo_cycle(cycle: Option<pb::DuoCycle>) -> Result<DuoCycle, String> {
    let cycle = cycle.ok_or_else(|| unreadable_cycle("no DuoCycle".to_owned()))?;
    let parse = || -> Result<DuoCycle, String> {
        let priorities = cycle
            .priorities
            .iter()
            .map(|p| {
                Ok(DuoPriority {
                    title: parse_title(&p.title)?,
                    goal: p
                        .goal_id
                        .as_deref()
                        .map(parse_uuid)
                        .transpose()?
                        .map(GoalId::from),
                    achieved: p.achieved,
                })
            })
            .collect::<Result<_, String>>()?;
        DuoCycle::restore(
            DuoCycleId::from(parse_uuid(&cycle.id)?),
            parse_week(&cycle.start)?,
            priorities,
            cycle.version,
        )
        .map_err(|e| e.to_string())
    };
    parse().map_err(unreadable_cycle)
}

fn parse_tracker(tracker: pb::Tracker) -> Result<Tracker, String> {
    use pb::tracker_kind::Kind;
    let parse = || -> Result<Tracker, String> {
        let kind = match tracker.kind.and_then(|k| k.kind).ok_or("no kind")? {
            Kind::Number(number) => TrackerKind::Number {
                unit: Unit::parse(&number.unit).map_err(|e| e.to_string())?,
                decimals: Decimals::new(number.decimals).map_err(|e| e.to_string())?,
            },
            Kind::Scale(_) => TrackerKind::Scale,
            Kind::YesNo(_) => TrackerKind::YesNo,
        };
        let position = if tracker.archived {
            None
        } else {
            let position = u8::try_from(tracker.position)
                .map_err(|_| format!("bad position {}", tracker.position))?;
            Some(position)
        };
        Ok(Tracker::restore(
            TrackerId::from(parse_uuid(&tracker.id)?),
            TrackerName::parse(&tracker.name).map_err(|e| e.to_string())?,
            kind,
            position,
            tracker.version,
        ))
    };
    parse().map_err(|e| format!("The server sent a Tracker the client cannot read: {e}"))
}

fn parse_tracker_entry(entry: pb::TrackerEntry) -> Result<TrackerEntry, String> {
    use pb::tracked_value::Value;
    let parse = || -> Result<TrackerEntry, String> {
        let value = match entry.value.and_then(|v| v.value).ok_or("no value")? {
            Value::Number(text) => {
                TrackedValue::Number(Decimal::parse(&text).map_err(|e| e.to_string())?)
            }
            Value::Scale(point) => {
                TrackedValue::Scale(ScaleValue::new(point).map_err(|e| e.to_string())?)
            }
            Value::YesNo(yes) => TrackedValue::YesNo(yes),
        };
        Ok(TrackerEntry::restore(
            TrackerId::from(parse_uuid(&entry.tracker_id)?),
            parse_date(&entry.on)?,
            value,
        ))
    };
    parse().map_err(|e| format!("The server sent a tracked value the client cannot read: {e}"))
}

fn tracker_kind_to_proto(kind: &TrackerKind) -> pb::TrackerKind {
    use pb::tracker_kind::Kind;
    let kind = match kind {
        TrackerKind::Number { unit, decimals } => Kind::Number(pb::NumberKind {
            unit: unit.as_str().to_owned(),
            decimals: decimals.get().into(),
        }),
        TrackerKind::Scale => Kind::Scale(pb::ScaleKind {}),
        TrackerKind::YesNo => Kind::YesNo(pb::YesNoKind {}),
    };
    pb::TrackerKind { kind: Some(kind) }
}

fn tracked_value_to_proto(value: TrackedValue) -> pb::TrackedValue {
    use pb::tracked_value::Value;
    let value = match value {
        TrackedValue::Number(number) => Value::Number(number.to_string()),
        TrackedValue::Scale(point) => Value::Scale(point.get().into()),
        TrackedValue::YesNo(yes) => Value::YesNo(yes),
    };
    pb::TrackedValue { value: Some(value) }
}

fn duo_priority_to_proto(priority: &DuoPriority) -> pb::DuoPriority {
    pb::DuoPriority {
        title: priority.title.as_str().to_owned(),
        goal_id: priority.goal.map(|g| Uuid::from(g).to_string()),
        achieved: priority.achieved,
    }
}

fn parse_week(raw: &str) -> Result<WeekStart, String> {
    WeekStart::parse(parse_date(raw)?).map_err(|e| format!("{raw}: {e}"))
}

fn parse_review_step(raw: i32) -> Result<ReviewStep, String> {
    Ok(match pb::ReviewStep::try_from(raw) {
        Ok(pb::ReviewStep::Pillars) => ReviewStep::Pillars,
        Ok(pb::ReviewStep::AspirationsWithoutGoal) => ReviewStep::AspirationsWithoutGoal,
        Ok(pb::ReviewStep::StalledProjects) => ReviewStep::StalledProjects,
        Ok(pb::ReviewStep::DuoCyclePriorities) => ReviewStep::DuoCyclePriorities,
        Ok(pb::ReviewStep::PlanNextWeek) => ReviewStep::PlanNextWeek,
        Ok(pb::ReviewStep::Unspecified) | Err(_) => return Err(format!("unknown step {raw}")),
    })
}

fn review_step_to_proto(step: ReviewStep) -> pb::ReviewStep {
    match step {
        ReviewStep::Pillars => pb::ReviewStep::Pillars,
        ReviewStep::AspirationsWithoutGoal => pb::ReviewStep::AspirationsWithoutGoal,
        ReviewStep::StalledProjects => pb::ReviewStep::StalledProjects,
        ReviewStep::DuoCyclePriorities => pb::ReviewStep::DuoCyclePriorities,
        ReviewStep::PlanNextWeek => pb::ReviewStep::PlanNextWeek,
    }
}

fn parse_aspiration(aspiration: pb::LifeAspiration) -> Result<LifeAspiration, String> {
    let activity = match pb::Activity::try_from(aspiration.activity) {
        Ok(pb::Activity::Active) => Activity::Active,
        Ok(pb::Activity::Inactive) => Activity::Inactive,
        Ok(pb::Activity::Unspecified) | Err(_) => {
            return Err(format!("unknown activity {}", aspiration.activity));
        }
    };
    Ok(LifeAspiration::restore(
        LifeAspirationId::from(parse_uuid(&aspiration.id)?),
        parse_title(&aspiration.title)?,
        &aspiration.why,
        activity,
    ))
}

fn parse_start(starts_on: Option<&str>) -> Result<Option<NaiveDate>, String> {
    starts_on.map(parse_date).transpose()
}

fn parse_goal(goal: pb::Goal) -> Result<Goal, String> {
    let status = match pb::GoalStatus::try_from(goal.status) {
        Ok(pb::GoalStatus::NotStarted) => GoalStatus::NotStarted,
        Ok(pb::GoalStatus::Active) => GoalStatus::Active,
        Ok(pb::GoalStatus::Completed) => GoalStatus::Completed,
        Ok(pb::GoalStatus::Dropped) => GoalStatus::Dropped,
        Ok(pb::GoalStatus::Unspecified) | Err(_) => {
            return Err(format!("unknown Goal status {}", goal.status));
        }
    };
    Ok(Goal::restore(
        GoalId::from(parse_uuid(&goal.id)?),
        LifeAspirationId::from(parse_uuid(&goal.aspiration_id)?),
        parse_title(&goal.title)?,
        parse_date(&goal.target)?,
        status,
        parse_topics(&goal.topic_ids)?,
        parse_date(&goal.created_on)?,
        goal.tracker_id
            .as_deref()
            .map(parse_uuid)
            .transpose()?
            .map(|tracker| GoalMeasure::restore(tracker.into(), None)),
        parse_start(goal.starts_on.as_deref())?,
    ))
}

fn parse_project(project: pb::Project) -> Result<Project, String> {
    let status = match pb::ProjectStatus::try_from(project.status) {
        Ok(pb::ProjectStatus::Planned) => ProjectStatus::Planned,
        Ok(pb::ProjectStatus::Active) => ProjectStatus::Active,
        Ok(pb::ProjectStatus::OnHold) => ProjectStatus::OnHold,
        Ok(pb::ProjectStatus::Completed) => ProjectStatus::Completed,
        Ok(pb::ProjectStatus::Dropped) => ProjectStatus::Dropped,
        Ok(pb::ProjectStatus::Unspecified) | Err(_) => {
            return Err(format!("unknown Project status {}", project.status));
        }
    };
    Ok(Project::restore(
        ProjectId::from(parse_uuid(&project.id)?),
        GoalId::from(parse_uuid(&project.goal_id)?),
        parse_title(&project.title)?,
        parse_date(&project.target)?,
        status,
    ))
}

fn parse_routine(routine: pb::Routine) -> Result<Routine, String> {
    let status = match pb::RoutineStatus::try_from(routine.status) {
        Ok(pb::RoutineStatus::Active) => RoutineStatus::Active,
        Ok(pb::RoutineStatus::Paused) => RoutineStatus::Paused,
        Ok(pb::RoutineStatus::Unspecified) | Err(_) => {
            return Err(format!("unknown Routine status {}", routine.status));
        }
    };
    Ok(Routine::restore(
        RoutineId::from(parse_uuid(&routine.id)?),
        GoalId::from(parse_uuid(&routine.goal_id)?),
        parse_title(&routine.title)?,
        status,
        RoutineDays::from_fields(routine.weekdays, routine.month_day).map_err(|e| e.to_string())?,
        parse_start(routine.starts_on.as_deref())?,
        parse_date(&routine.created_on)?,
        // The server plans. This client only shows.
        None,
    ))
}

fn project_status_to_proto(status: ProjectStatus) -> pb::ProjectStatus {
    match status {
        ProjectStatus::Planned => pb::ProjectStatus::Planned,
        ProjectStatus::Active => pb::ProjectStatus::Active,
        ProjectStatus::OnHold => pb::ProjectStatus::OnHold,
        ProjectStatus::Completed => pb::ProjectStatus::Completed,
        ProjectStatus::Dropped => pb::ProjectStatus::Dropped,
    }
}

fn routine_status_to_proto(status: RoutineStatus) -> pb::RoutineStatus {
    match status {
        RoutineStatus::Active => pb::RoutineStatus::Active,
        RoutineStatus::Paused => pb::RoutineStatus::Paused,
    }
}

fn goal_status_to_proto(status: GoalStatus) -> pb::GoalStatus {
    match status {
        GoalStatus::NotStarted => pb::GoalStatus::NotStarted,
        GoalStatus::Active => pb::GoalStatus::Active,
        GoalStatus::Completed => pb::GoalStatus::Completed,
        GoalStatus::Dropped => pb::GoalStatus::Dropped,
    }
}

fn parse_topic(topic: Option<pb::Topic>) -> Result<Topic, String> {
    let topic = topic.ok_or("no Topic")?;
    let title = TopicTitle::parse(&topic.title).map_err(|e| format!("bad title: {e}"))?;
    let id = TopicId::from(parse_uuid(&topic.id)?);
    Ok(Topic::new(id, title, &topic.description))
}

fn parse_topic_summary(summary: pb::TopicSummary) -> Result<(Topic, TopicLinkCounts), String> {
    let counts = TopicLinkCounts {
        goals: summary.goals,
        actions: summary.actions,
        neurobits: summary.neurobits,
        people: summary.people,
    };
    Ok((parse_topic(summary.topic)?, counts))
}

/// Takes the server's order as it is: the server built the page with
/// `TopicPage::build`.
fn parse_topic_page(response: pb::GetTopicPageResponse) -> Result<TopicPageView, String> {
    let actions = |rows: Vec<pb::Action>| {
        rows.into_iter()
            .map(parse_action)
            .collect::<Result<Vec<_>, _>>()
    };
    let page = TopicPage {
        topic: parse_topic(response.topic)?,
        goals: response
            .goals
            .into_iter()
            .map(parse_goal)
            .collect::<Result<_, _>>()?,
        open_actions: actions(response.open_actions)?,
        recent_done: actions(response.recent_done)?,
    };
    let neurobits = response
        .neurobits
        .into_iter()
        .map(parse_neurobit_summary)
        .collect::<Result<_, _>>()?;
    let people = response
        .people
        .into_iter()
        .map(parse_person_summary)
        .collect::<Result<_, _>>()?;
    Ok(TopicPageView {
        page,
        neurobits,
        people,
    })
}

fn unreadable_person(e: String) -> String {
    format!("The server sent a Person the client cannot read: {e}")
}

fn parse_person(person: Option<pb::Person>) -> Result<Person, String> {
    let person = person.ok_or("no Person")?;
    let name = PersonName::parse(&person.name).map_err(|e| format!("bad name: {e}"))?;
    Ok(Person::restore(
        PersonId::from(parse_uuid(&person.id)?),
        name,
        &person.note,
        parse_topics(&person.topic_ids)?,
        person.version,
    ))
}

fn parse_person_summary(summary: pb::PersonSummary) -> Result<(Person, Option<NaiveDate>), String> {
    let last = summary
        .last_interaction
        .as_deref()
        .map(parse_date)
        .transpose()?;
    Ok((parse_person(summary.person)?, last))
}

/// Takes the server's order as it is: newest first.
fn parse_person_page(response: pb::GetPersonResponse) -> Result<PersonPage, String> {
    let person = parse_person(response.person)?;
    let interactions = response
        .interactions
        .into_iter()
        .map(|i| {
            Ok(Interaction::new(
                InteractionId::from(parse_uuid(&i.id)?),
                PersonId::from(parse_uuid(&i.person_id)?),
                parse_date(&i.on)?,
                &i.note,
                parse_topics(&i.topic_ids)?,
            ))
        })
        .collect::<Result<_, String>>()?;
    Ok(PersonPage {
        person,
        interactions,
    })
}

fn unreadable_neurobit(e: String) -> String {
    format!("The server sent a NeuroBit the client cannot read: {e}")
}

fn parse_neurobit(bit: pb::NeuroBit) -> Result<NeuroBit, String> {
    let parse = || -> Result<NeuroBit, String> {
        Ok(NeuroBit::restore(
            NeuroBitId::from(parse_uuid(&bit.id)?),
            parse_title(&bit.title)?,
            parse_neurobit_kind(bit.kind, bit.stage, bit.rating)?,
            Url::parse(&bit.url).map_err(|e| format!("bad url: {e}"))?,
            &bit.body,
            parse_topics(&bit.topic_ids)?,
            bit.version,
        ))
    };
    parse().map_err(unreadable_neurobit)
}

fn parse_neurobit_summary(bit: pb::NeuroBitSummary) -> Result<NeuroBitSummary, String> {
    Ok(NeuroBitSummary {
        id: NeuroBitId::from(parse_uuid(&bit.id)?),
        title: parse_title(&bit.title)?,
        kind: parse_neurobit_kind(bit.kind, bit.stage, bit.rating)?,
        url: Url::parse(&bit.url).map_err(|e| format!("bad url: {e}"))?,
    })
}

/// Only Media has a stage, and only Completed Media a rating.
fn parse_neurobit_kind(
    kind: i32,
    stage: Option<i32>,
    rating: Option<u32>,
) -> Result<NeuroBitKind, String> {
    let rating = rating
        .map(|r| Rating::new(r).map_err(|e| e.to_string()))
        .transpose()?;
    let stage = stage.map(pb::MediaStage::try_from);
    Ok(match (pb::NeuroBitKind::try_from(kind), stage, rating) {
        (Ok(pb::NeuroBitKind::Media), Some(Ok(pb::MediaStage::Plan)), None) => {
            NeuroBitKind::Media(MediaState::Plan)
        }
        (Ok(pb::NeuroBitKind::Media), Some(Ok(pb::MediaStage::Viewing)), None) => {
            NeuroBitKind::Media(MediaState::Viewing)
        }
        (Ok(pb::NeuroBitKind::Media), Some(Ok(pb::MediaStage::Completed)), rating) => {
            NeuroBitKind::Media(MediaState::Completed { rating })
        }
        (Ok(pb::NeuroBitKind::Note), None, None) => NeuroBitKind::Note,
        (Ok(pb::NeuroBitKind::Document), None, None) => NeuroBitKind::Document,
        _ => {
            return Err(format!(
                "kind {kind} at stage {stage:?} with rating {rating:?}"
            ));
        }
    })
}

fn segment_to_proto(segment: NeuroBitSegment) -> pb::NeuroBitKind {
    match segment {
        NeuroBitSegment::Media => pb::NeuroBitKind::Media,
        NeuroBitSegment::Note => pb::NeuroBitKind::Note,
        NeuroBitSegment::Document => pb::NeuroBitKind::Document,
    }
}

fn stage_to_proto(stage: MediaStage) -> pb::MediaStage {
    match stage {
        MediaStage::Plan => pb::MediaStage::Plan,
        MediaStage::Viewing => pb::MediaStage::Viewing,
        MediaStage::Completed => pb::MediaStage::Completed,
    }
}

fn parse_notable(notable: pb::Notable) -> Result<NotableEntry, String> {
    let item = notable.item.ok_or("no item")?;
    let kind = parse_notable_kind(item.kind)?;
    let note = NotableNote::parse(&notable.note).map_err(|e| e.to_string())?;
    Ok(NotableEntry {
        notable: Notable::new(
            NotableId::from(parse_uuid(&notable.id)?),
            NotableItem::of(kind, parse_uuid(&item.id)?),
            parse_date(&notable.marked_on)?,
            note,
        ),
        title: notable.item_title,
    })
}

fn parse_notable_kind(raw: i32) -> Result<NotableKind, String> {
    Ok(match pb::NotableKind::try_from(raw) {
        Ok(pb::NotableKind::Action) => NotableKind::Action,
        Ok(pb::NotableKind::Goal) => NotableKind::Goal,
        Ok(pb::NotableKind::Project) => NotableKind::Project,
        Ok(pb::NotableKind::NeuroBit) => NotableKind::NeuroBit,
        Ok(pb::NotableKind::Person) => NotableKind::Person,
        Ok(pb::NotableKind::Unspecified) | Err(_) => return Err(format!("item kind {raw}")),
    })
}

fn notable_item_to_proto(item: NotableItem) -> pb::NotableItem {
    let kind = match item.kind() {
        NotableKind::Action => pb::NotableKind::Action,
        NotableKind::Goal => pb::NotableKind::Goal,
        NotableKind::Project => pb::NotableKind::Project,
        NotableKind::NeuroBit => pb::NotableKind::NeuroBit,
        NotableKind::Person => pb::NotableKind::Person,
    };
    pb::NotableItem {
        kind: kind.into(),
        id: item.id().to_string(),
    }
}

fn topic_ids(topics: &TopicSet) -> Vec<String> {
    topics.iter().map(|id| Uuid::from(id).to_string()).collect()
}

fn parse_uuid(raw: &str) -> Result<Uuid, String> {
    Uuid::parse_str(raw).map_err(|_| format!("bad id {raw:?}"))
}

fn parse_topics(raw: &[String]) -> Result<TopicSet, String> {
    let ids = raw
        .iter()
        .map(|id| parse_uuid(id).map(TopicId::from))
        .collect::<Result<Vec<_>, _>>()?;
    TopicSet::new(ids).map_err(|e| format!("bad Topics: {e}"))
}

fn parse_title(raw: &str) -> Result<Title, String> {
    Title::parse(raw).map_err(|e| format!("bad title: {e}"))
}

fn parse_date(raw: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| format!("bad date {raw:?}"))
}

fn format_date(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

fn parse_priority(raw: i32) -> Result<Priority, String> {
    Ok(match pb::Priority::try_from(raw) {
        Ok(pb::Priority::Urgent) => Priority::Urgent,
        Ok(pb::Priority::Scheduled) => Priority::Scheduled,
        Ok(pb::Priority::P1) => Priority::P1,
        Ok(pb::Priority::P2) => Priority::P2,
        Ok(pb::Priority::P3) => Priority::P3,
        Ok(pb::Priority::P4) => Priority::P4,
        Ok(pb::Priority::Quick) => Priority::Quick,
        Ok(pb::Priority::Reminder) => Priority::Reminder,
        Ok(pb::Priority::Unspecified) | Err(_) => return Err(format!("unknown priority {raw}")),
    })
}

fn priority_to_proto(priority: Priority) -> pb::Priority {
    match priority {
        Priority::Urgent => pb::Priority::Urgent,
        Priority::Scheduled => pb::Priority::Scheduled,
        Priority::P1 => pb::Priority::P1,
        Priority::P2 => pb::Priority::P2,
        Priority::P3 => pb::Priority::P3,
        Priority::P4 => pb::Priority::P4,
        Priority::Quick => pb::Priority::Quick,
        Priority::Reminder => pb::Priority::Reminder,
    }
}
