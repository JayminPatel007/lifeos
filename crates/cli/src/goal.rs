use std::collections::HashMap;

use chrono::NaiveDate;
use clap::{Args, Subcommand, ValueEnum};
use domain::{Decimal, GoalId, LifeAspirationId, Title, TrackerId};
use proto::lifeos::v1 as pb;
use serde::Serialize;
use uuid::Uuid;

use crate::alignment;
use crate::args::{parse_id, word};
use crate::aspiration;
use crate::date::{Day, parse_coming_day};
use crate::dropped::DroppedView;
use crate::error::Error;
use crate::id::{self, IdArg};
use crate::project::ProjectView;
use crate::rollup::value_text;
use crate::routine::RoutineView;
use crate::server::Server;
use crate::text::OneLine;
use crate::topic_flags::{RequiredTopicFlags, TopicChange};
use crate::undo::Left;
use crate::view::{Answer, Titled, View, linked, titled};

pub const NAMES: (&str, &str) = ("Goal", "goal");

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum GoalCommand {
    /// List the Goals, by Life Aspiration and then by target
    List {
        /// Only those of this Life Aspiration
        #[arg(long, value_name = "ID")]
        aspiration: Option<IdArg<LifeAspirationId>>,
        /// Only those with this status
        #[arg(long)]
        status: Option<GoalStatus>,
    },
    /// Show a Goal with its Topics, Tracker, Projects, and Routines
    Show {
        /// An id from `lifeos goal list`
        id: IdArg<GoalId>,
    },
    /// Add a Goal. It is not started yet
    #[command(alias = "add")]
    Create(NewGoal),
    /// Change a Goal's title, target, start, or Life Aspiration
    Edit {
        /// The id of the Goal
        id: IdArg<GoalId>,
        #[command(flatten)]
        edit: GoalEdit,
    },
    /// Start, complete, drop, or reopen a Goal
    ///
    /// active starts a Goal, and reopens a completed or dropped one. A Goal
    /// cannot be deleted. Dropping one keeps it, and drops its Projects that are
    /// not completed and its open Actions too. active brings none of those back:
    /// use `lifeos project status` and `lifeos action reopen` for each.
    Status {
        /// The id of the Goal
        id: IdArg<GoalId>,
        /// The new status
        status: GoalStatus,
    },
    /// Name the Tracker that measures a Goal, or none
    ///
    /// Without --reach, a number to reach that it had is cleared.
    Tracker {
        /// The id of the Goal
        id: IdArg<GoalId>,
        /// The id of the Tracker
        #[arg(required_unless_present = "no_tracker", conflicts_with = "no_tracker")]
        tracker: Option<IdArg<TrackerId>>,
        /// Measure it with none
        #[arg(long)]
        no_tracker: bool,
        /// The number to reach, such as 20. Only for a Number Tracker, whose latest value counts toward it
        #[arg(long, value_name = "NUMBER", value_parser = Decimal::parse)]
        #[arg(allow_negative_numbers = true, conflicts_with = "no_tracker")]
        reach: Option<Decimal>,
    },
    /// Change the Topics that a Goal links to
    Topics {
        /// The id of the Goal
        id: IdArg<GoalId>,
        #[command(flatten)]
        topics: RequiredTopicFlags,
    },
}

#[derive(Debug, PartialEq, Eq, Args)]
pub struct NewGoal {
    /// Its title, in quotes, such as "Run a 10K"
    #[arg(value_parser = Title::parse)]
    title: Title,
    /// The Life Aspiration it serves, with an id from `lifeos aspiration list`
    #[arg(long, value_name = "ID")]
    aspiration: IdArg<LifeAspirationId>,
    /// The day to reach it by: today, tomorrow, monday, 'next monday', 'in 3 weeks', +2d, or YYYY-MM-DD
    #[arg(long, value_name = "DATE", value_parser = parse_coming_day)]
    target: Day,
    /// The day it becomes active by itself: today, tomorrow, monday, 'next monday', 'in 3 weeks', +2d, or YYYY-MM-DD
    #[arg(long, value_name = "DATE", value_parser = parse_coming_day)]
    starts: Option<Day>,
    /// A UUID for the new Goal. A repeat with the same id and fields adds nothing
    #[arg(long, value_name = "UUID", value_parser = parse_id::<GoalId>)]
    id: Option<GoalId>,
}

#[derive(Debug, PartialEq, Eq, Args)]
#[group(required = true, multiple = true)]
pub struct GoalEdit {
    /// The new title, in quotes
    #[arg(long, value_parser = Title::parse)]
    title: Option<Title>,
    /// The new day to reach it by: today, tomorrow, monday, 'next monday', 'in 3 weeks', +2d, or YYYY-MM-DD
    #[arg(long, value_name = "DATE", value_parser = parse_coming_day)]
    target: Option<Day>,
    /// The new day a Goal that is not started becomes active by itself
    #[arg(long, value_name = "DATE", value_parser = parse_coming_day)]
    starts: Option<Day>,
    /// Wait for `lifeos goal status <id> active` instead
    #[arg(long, conflicts_with = "starts")]
    no_start: bool,
    /// The Life Aspiration it serves now
    #[arg(long, value_name = "ID")]
    aspiration: Option<IdArg<LifeAspirationId>>,
}

/// The words for a status, in arguments and in JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum GoalStatus {
    NotStarted,
    Active,
    Completed,
    Dropped,
}

impl GoalStatus {
    fn to_proto(self) -> pb::GoalStatus {
        match self {
            GoalStatus::NotStarted => pb::GoalStatus::NotStarted,
            GoalStatus::Active => pb::GoalStatus::Active,
            GoalStatus::Completed => pb::GoalStatus::Completed,
            GoalStatus::Dropped => pb::GoalStatus::Dropped,
        }
    }

    pub fn from_proto(status: pb::GoalStatus) -> Result<Self, Error> {
        Ok(match status {
            pb::GoalStatus::Unspecified => {
                return Err(Error::unreadable("a Goal with an unknown status"));
            }
            pb::GoalStatus::NotStarted => GoalStatus::NotStarted,
            pb::GoalStatus::Active => GoalStatus::Active,
            pb::GoalStatus::Completed => GoalStatus::Completed,
            pb::GoalStatus::Dropped => GoalStatus::Dropped,
        })
    }
}

impl GoalCommand {
    pub async fn run(self, server: &Server, today: NaiveDate) -> Result<Answer, Error> {
        let mut alignment = server.alignment();
        match self {
            GoalCommand::List { aspiration, status } => {
                let aspiration = id::whole(server, aspiration).await?;
                list(server, aspiration, status).await
            }
            GoalCommand::Show { id } => {
                let id = id.whole(server).await?;
                show(server, id, today).await
            }
            GoalCommand::Create(new) => {
                let aspiration = new.aspiration.whole(server).await?;
                let id = new.id.unwrap_or_else(GoalId::new);
                let request = pb::CreateGoalRequest {
                    id: Uuid::from(id).to_string(),
                    aspiration_id: Uuid::from(aspiration).to_string(),
                    title: new.title.as_str().to_owned(),
                    target: new.target.date(today).to_string(),
                    created_on: today.to_string(),
                    starts_on: new.starts.map(|start| start.date(today).to_string()),
                };
                let reply = server.call(alignment.create_goal(request)).await;
                let goal = reply.map_err(|e| e.of_create("Goal", id))?.goal;
                changed(goal, None, |goal, title| {
                    let starts = goal.starts();
                    format!(
                        "Added the Goal \"{title}\", to reach by {}{starts}.",
                        goal.target
                    )
                })
            }
            GoalCommand::Edit { id, edit } => {
                let id = id.whole(server).await?;
                let aspiration = id::whole(server, edit.aspiration).await?;
                let stored = alignment::read(server).await?.goals;
                let stored = alignment::find(NAMES, id, stored, |goal| &goal.id)?;
                let request = pb::EditGoalRequest {
                    goal_id: stored.id,
                    aspiration_id: aspiration
                        .map_or(stored.aspiration_id, |id| Uuid::from(id).to_string()),
                    title: (edit.title).map_or(stored.title, |title| title.as_str().to_owned()),
                    target: (edit.target)
                        .map_or(stored.target, |target| target.date(today).to_string()),
                    starts_on: (edit.starts.map(|start| start.date(today).to_string()))
                        .or(stored.starts_on)
                        .filter(|_| !edit.no_start),
                };
                let reply = server.call(alignment.edit_goal(request)).await?;
                changed(reply.goal, None, |goal, title| {
                    let starts = goal.starts();
                    format!(
                        "Saved the Goal \"{title}\", to reach by {}{starts}.",
                        goal.target
                    )
                })
            }
            GoalCommand::Status { id, status } => {
                let id = id.whole(server).await?;
                let goal_id = Uuid::from(id).to_string();
                let (goal, dropped, left) = if status == GoalStatus::Dropped {
                    let request = pb::DropGoalRequest {
                        goal_id,
                        today: today.to_string(),
                    };
                    let reply = server.call(alignment.drop_goal(request)).await?;
                    let left = Left::by_drop(reply.dropped.as_ref());
                    let dropped = reply.dropped.map(DroppedView::of_goal).transpose()?;
                    (reply.goal, dropped, left)
                } else {
                    let request = pb::SetGoalStatusRequest {
                        goal_id,
                        status: status.to_proto().into(),
                    };
                    let reply = server.call(alignment.set_goal_status(request)).await?;
                    (reply.goal, None, Left::NoWay)
                };
                let with = dropped.as_ref().map(DroppedView::with).unwrap_or_default();
                let answer = changed(goal, dropped, |goal, title| {
                    format!("The Goal \"{title}\" is {} now{with}.", word(goal.status))
                })?;
                Ok(answer.leaving(left))
            }
            GoalCommand::Tracker {
                id, tracker, reach, ..
            } => {
                let id = id.whole(server).await?;
                let tracker = id::whole(server, tracker).await?;
                let request = pb::SetGoalTrackerRequest {
                    goal_id: Uuid::from(id).to_string(),
                    tracker_id: tracker.map(|id| Uuid::from(id).to_string()),
                    number_to_reach: reach.map(|reach| reach.to_string()),
                };
                let reply = server.call(alignment.set_goal_tracker(request)).await?;
                let to = reach.map_or(String::new(), |reach| format!(", up to {reach}"));
                changed(reply.goal, None, |_, title| match tracker {
                    Some(id) => format!(
                        "The Tracker {} measures the Goal \"{title}\" now{to}.",
                        Uuid::from(id)
                    ),
                    None => format!("No Tracker measures the Goal \"{title}\" now."),
                })
            }
            GoalCommand::Topics { id, topics } => {
                let id = id.whole(server).await?;
                let topic_ids = match topics.flags.whole(server).await? {
                    TopicChange::Set(whole) => whole,
                    members => {
                        let stored = alignment::read(server).await?.goals;
                        let mut stored =
                            alignment::find(NAMES, id, stored, |goal| &goal.id)?.topic_ids;
                        members.apply(&mut stored);
                        stored
                    }
                };
                let request = pb::SetGoalTopicsRequest {
                    goal_id: Uuid::from(id).to_string(),
                    topic_ids,
                };
                let reply = server
                    .call(server.knowledge().set_goal_topics(request))
                    .await?;
                changed(reply.goal, None, |_, title| {
                    format!("Set the Topics of the Goal \"{title}\".")
                })
            }
        }
    }
}

async fn list(
    server: &Server,
    aspiration: Option<LifeAspirationId>,
    status: Option<GoalStatus>,
) -> Result<Answer, Error> {
    let all = alignment::read(server).await?;
    // Every screen lists Goals in this order too.
    let mut goals = Vec::new();
    for one in &all.aspirations {
        for goal in all.goals.iter().filter(|goal| goal.aspiration_id == one.id) {
            goals.push(ListedGoal {
                goal: GoalView::new(goal)?,
                aspiration: Titled {
                    id: one.id.clone(),
                    title: one.title.clone(),
                },
                topic_ids: goal.topic_ids.clone(),
                tracker_id: goal.tracker_id.clone(),
                number_to_reach: goal.number_to_reach.clone(),
            });
        }
    }
    if let Some(id) = aspiration {
        let only = alignment::find(aspiration::NAMES, id, all.aspirations, |one| &one.id)?;
        goals.retain(|goal| goal.aspiration.id == only.id);
    }
    if let Some(status) = status {
        goals.retain(|goal| goal.goal.status == status);
    }
    Ok(GoalsView { goals }.into())
}

/// The Topics and the Trackers are read last. None is ever deleted, so they
/// have each one that the Goal names.
async fn show(server: &Server, id: GoalId, today: NaiveDate) -> Result<Answer, Error> {
    let all = alignment::read(server).await?;
    let goal = alignment::find(NAMES, id, all.goals, |goal| &goal.id)?;
    let (mut knowledge, mut cycles, mut values) =
        (server.knowledge(), server.cycles(), server.cycles());
    let summarize = pb::SummarizeTrackersRequest {
        from: today.to_string(),
        to: today.to_string(),
    };
    let (topics, trackers, values) = tokio::try_join!(
        server.call(knowledge.list_topics(pb::ListTopicsRequest {})),
        server.call(cycles.list_trackers(pb::ListTrackersRequest {})),
        server.call(values.summarize_trackers(summarize)),
    )?;
    let latest_value = (values.latest.into_iter())
        .find(|entry| goal.tracker_id.as_ref() == Some(&entry.tracker_id))
        .map(|entry| {
            Ok::<_, Error>(LatestValue {
                date: entry.on,
                value: value_text(entry.value)?,
            })
        })
        .transpose()?;
    let aspirations: HashMap<_, _> = (all.aspirations.into_iter())
        .map(|aspiration| (aspiration.id, aspiration.title))
        .collect();
    let topics: HashMap<_, _> = (topics.topics.into_iter())
        .filter_map(|summary| summary.topic)
        .map(|topic| (topic.id, topic.title))
        .collect();
    let trackers: HashMap<_, _> = (trackers.trackers.into_iter())
        .map(|tracker| (tracker.id, tracker.name))
        .collect();
    Ok(ShownView {
        goal: ShownGoal {
            goal: GoalView::new(&goal)?,
            aspiration: titled(&goal.aspiration_id, &aspirations)?,
            topics: (goal.topic_ids.iter())
                .map(|id| titled(id, &topics))
                .collect::<Result<_, _>>()?,
            tracker: linked(goal.tracker_id.as_ref(), &trackers)?,
            number_to_reach: goal.number_to_reach.clone(),
            latest_value,
            projects: (all.projects.iter())
                .filter(|project| project.goal_id == goal.id)
                .map(ProjectView::new)
                .collect::<Result<_, _>>()?,
            routines: (all.routines.iter())
                .filter(|routine| routine.goal_id.as_ref() == Some(&goal.id))
                .map(RoutineView::new)
                .collect::<Result<_, _>>()?,
        },
    }
    .into())
}

pub fn titles(goals: &[pb::Goal]) -> HashMap<String, String> {
    (goals.iter())
        .map(|goal| (goal.id.clone(), goal.title.clone()))
        .collect()
}

fn changed(
    goal: Option<pb::Goal>,
    dropped: Option<DroppedView>,
    says: impl Fn(&GoalView, OneLine) -> String,
) -> Result<Answer, Error> {
    let goal = goal.ok_or_else(|| Error::unreadable("an answer without its Goal"))?;
    let view = GoalView::new(&goal)?;
    Ok(ChangedView {
        says: says(&view, OneLine(&goal.title)),
        goal: ChangedGoal {
            goal: view,
            aspiration_id: goal.aspiration_id,
            topic_ids: goal.topic_ids,
            tracker_id: goal.tracker_id,
            number_to_reach: goal.number_to_reach,
        },
        dropped,
    }
    .into())
}

/// What every answer says about a Goal.
#[derive(Debug, Serialize)]
pub struct GoalView {
    id: String,
    title: String,
    status: GoalStatus,
    target: String,
    /// The day it becomes active by itself, or did.
    starts_on: Option<String>,
    created_on: String,
}

#[derive(Debug, Serialize)]
struct GoalsView {
    /// By Life Aspiration, oldest first, and then by target.
    goals: Vec<ListedGoal>,
}

#[derive(Debug, Serialize)]
struct ListedGoal {
    #[serde(flatten)]
    goal: GoalView,
    aspiration: Titled,
    topic_ids: Vec<String>,
    tracker_id: Option<String>,
    number_to_reach: Option<String>,
}

#[derive(Debug, Serialize)]
struct ShownView {
    goal: ShownGoal,
}

#[derive(Debug, Serialize)]
struct ShownGoal {
    #[serde(flatten)]
    goal: GoalView,
    aspiration: Titled,
    topics: Vec<Titled>,
    tracker: Option<Titled>,
    number_to_reach: Option<String>,
    /// What the Tracker said last, however long ago.
    latest_value: Option<LatestValue>,
    projects: Vec<ProjectView>,
    routines: Vec<RoutineView>,
}

#[derive(Debug, Serialize)]
struct LatestValue {
    date: String,
    value: String,
}

#[derive(Debug, Serialize)]
struct ChangedView {
    #[serde(skip)]
    says: String,
    goal: ChangedGoal,
    /// Only after a drop.
    #[serde(skip_serializing_if = "Option::is_none")]
    dropped: Option<DroppedView>,
}

/// A Goal as a change returns it, with ids and no titles.
#[derive(Debug, Serialize)]
struct ChangedGoal {
    #[serde(flatten)]
    goal: GoalView,
    aspiration_id: String,
    topic_ids: Vec<String>,
    tracker_id: Option<String>,
    number_to_reach: Option<String>,
}

impl GoalView {
    pub fn new(goal: &pb::Goal) -> Result<Self, Error> {
        Ok(GoalView {
            status: GoalStatus::from_proto(goal.status())?,
            id: goal.id.clone(),
            title: goal.title.clone(),
            target: goal.target.clone(),
            starts_on: goal.starts_on.clone(),
            created_on: goal.created_on.clone(),
        })
    }

    /// Empty unless it is to start by itself.
    fn starts(&self) -> String {
        (self.starts_on.as_ref())
            .filter(|_| self.status == GoalStatus::NotStarted)
            .map_or_else(String::new, |start| format!(", starting on {start}"))
    }

    pub fn line(&self) -> String {
        format!(
            "{}  {}  {:<11}  {}{}",
            self.id,
            self.target,
            word(self.status),
            OneLine(&self.title),
            self.starts()
        )
    }
}

impl View for GoalsView {
    fn text(&self) -> String {
        if self.goals.is_empty() {
            return "No Goals found.".to_owned();
        }
        (self.goals.iter())
            .map(|goal| {
                let aspiration = OneLine(&goal.aspiration.title);
                format!("{}  [Life Aspiration: {aspiration}]\n", goal.goal.line())
            })
            .collect()
    }
}

impl View for ShownView {
    fn text(&self) -> String {
        let ShownGoal {
            goal,
            aspiration,
            topics,
            tracker,
            number_to_reach,
            latest_value,
            projects,
            routines,
        } = &self.goal;
        let mut text = format!(
            "{}\nId: {}\nStatus: {}\nTarget: {}\nCreated: {}\n",
            OneLine(&goal.title),
            goal.id,
            word(goal.status),
            goal.target,
            goal.created_on
        );
        if let Some(start) = &goal.starts_on {
            text += &format!("Starts: {start}\n");
        }
        let links = [("Life Aspiration", aspiration)]
            .into_iter()
            .chain(tracker.iter().map(|tracker| ("Tracker", tracker)))
            .chain(topics.iter().map(|topic| ("Topic", topic)));
        for (kind, link) in links {
            text += &format!("{kind}: {}  {}\n", link.id, OneLine(&link.title));
        }
        if let Some(number) = number_to_reach {
            text += &format!("Number to reach: {number}\n");
        }
        if let Some(LatestValue { date, value }) = latest_value {
            text += &format!("Latest value: {value}, on {date}\n");
        }
        text += &format!("\nProjects ({})\n", projects.len());
        for project in projects {
            text += &format!("  {}\n", project.line());
        }
        text += &format!("\nRoutines ({})\n", routines.len());
        for routine in routines {
            text += &format!("  {}\n", routine.line());
        }
        text
    }
}

impl View for ChangedView {
    fn text(&self) -> String {
        format!("{}\nId: {}", self.says, self.goal.goal.id)
    }
}
