use std::collections::HashMap;
use std::fmt;

use chrono::{Days, NaiveDate};
use clap::{Args, Subcommand, value_parser};
use domain::{DuoCycle, DuoCycleId, GoalId, Title};
use proto::lifeos::v1 as pb;
use serde::Serialize;
use uuid::Uuid;

use crate::alignment;
use crate::args::parse_id;
use crate::date::{Day, parse_coming_day, parse_date, parse_day};
use crate::duo_cycle_review::DuoCycleReviewCommand;
use crate::error::{Error, Refusal};
use crate::goal;
use crate::id::{self, IdArg};
use crate::server::Server;
use crate::text::OneLine;
use crate::undo::{Left, Step};
use crate::version;
use crate::view::{Answer, Titled, View, iso_date, linked};

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum DuoCycleCommand {
    /// List every DuoCycle: the past ones, this one, and what is planned
    List,
    /// Show the DuoCycle that holds a day, with its priorities
    Show {
        /// The day: today, yesterday, tomorrow, +2d, or YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_day)]
        on: Day,
    },
    /// Start a DuoCycle of eight weeks, with 1 to 3 priorities
    #[command(alias = "add")]
    Create {
        /// The Monday it starts on, such as 'next monday' or 2027-01-11
        #[arg(long, value_name = "DATE", value_parser = parse_coming_day)]
        start: Day,
        /// What would make it a success. Repeat it for more, up to 3
        #[arg(long = "priority", value_name = "TITLE", required = true, value_parser = Title::parse)]
        priorities: Vec<Title>,
        /// A UUID for the new DuoCycle. A repeat with the same id and start adds nothing
        #[arg(long, value_name = "UUID", value_parser = parse_id::<DuoCycleId>)]
        id: Option<DuoCycleId>,
    },
    /// Move a DuoCycle that has not begun to another Monday
    Move {
        /// A day of the DuoCycle, such as +60d or 2027-03-15
        #[arg(long, value_name = "DATE", value_parser = parse_day)]
        on: Day,
        /// The Monday it starts on instead, such as 2027-03-08
        #[arg(long, value_name = "DATE", value_parser = parse_coming_day)]
        to: Day,
        /// Save only if the DuoCycle still has this version, from `lifeos duo-cycle list --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
    /// Remove a DuoCycle that has not begun, with its priorities
    Remove {
        /// A day of the DuoCycle, such as +60d or 2027-03-15
        #[arg(long, value_name = "DATE", value_parser = parse_day)]
        on: Day,
        /// Remove it only if it still has this version, from `lifeos duo-cycle list --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
    /// Change one priority. After the first week, only achieve and unachieve work
    #[command(subcommand)]
    Priority(PriorityCommand),
    /// Look back on a DuoCycle that is over
    #[command(subcommand)]
    Review(DuoCycleReviewCommand),
}

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum PriorityCommand {
    /// Add a priority after the others
    Add {
        /// The title, in quotes
        #[arg(value_parser = Title::parse)]
        title: Title,
        /// The Goal it moves forward
        #[arg(long, value_name = "ID")]
        goal: Option<IdArg<GoalId>>,
        /// A day of the DuoCycle: today, yesterday, tomorrow, +2d, or YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_day)]
        on: Day,
    },
    /// Change a priority's title or its Goal
    Edit {
        /// Its number, from 1, as `lifeos duo-cycle show` lists it
        #[arg(value_name = "N", value_parser = value_parser!(u8).range(1..))]
        number: u8,
        #[command(flatten)]
        change: PriorityChange,
        /// A day of the DuoCycle: today, yesterday, tomorrow, +2d, or YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_day)]
        on: Day,
        /// Save only if the DuoCycle still has this version, from `lifeos duo-cycle show --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
    /// Remove a priority. The ones after it move up by one
    Remove {
        /// Its number, from 1, as `lifeos duo-cycle show` lists it
        #[arg(value_name = "N", value_parser = value_parser!(u8).range(1..))]
        number: u8,
        /// A day of the DuoCycle: today, yesterday, tomorrow, +2d, or YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_day)]
        on: Day,
        /// Save only if the DuoCycle still has this version, from `lifeos duo-cycle show --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
    /// Mark a priority achieved
    Achieve {
        /// Its number, from 1, as `lifeos duo-cycle show` lists it
        #[arg(value_name = "N", value_parser = value_parser!(u8).range(1..))]
        number: u8,
        /// A day of the DuoCycle: today, yesterday, tomorrow, +2d, or YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_day)]
        on: Day,
    },
    /// Mark a priority not achieved
    Unachieve {
        /// Its number, from 1, as `lifeos duo-cycle show` lists it
        #[arg(value_name = "N", value_parser = value_parser!(u8).range(1..))]
        number: u8,
        /// A day of the DuoCycle: today, yesterday, tomorrow, +2d, or YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_day)]
        on: Day,
    },
}

#[derive(Debug, PartialEq, Eq, Args)]
#[group(required = true, multiple = true)]
pub struct PriorityChange {
    /// The new title, in quotes
    #[arg(long, value_parser = Title::parse)]
    title: Option<Title>,
    /// The Goal it moves forward
    #[arg(long, value_name = "ID")]
    goal: Option<IdArg<GoalId>>,
    /// Take away its Goal
    #[arg(long, conflicts_with = "goal")]
    no_goal: bool,
}

impl PriorityChange {
    async fn apply(self, server: &Server, priority: &mut pb::DuoPriority) -> Result<(), Error> {
        if let Some(title) = self.title {
            priority.title = title.as_str().to_owned();
        }
        if self.no_goal {
            priority.goal_id = None;
        }
        if let Some(goal) = self.goal {
            let goal = goal.whole(server).await?;
            priority.goal_id = Some(Uuid::from(goal).to_string());
        }
        Ok(())
    }
}

impl DuoCycleCommand {
    pub async fn run(self, server: &Server, today: NaiveDate) -> Result<Answer, Error> {
        match self {
            DuoCycleCommand::List => {
                let request = pb::ListDuoCyclesRequest {};
                let listed = server
                    .call(server.cycles().list_duo_cycles(request))
                    .await?;
                // After the DuoCycles, so that each of their Goals is there.
                let goals = goal_titles(server).await?;
                let duo_cycles = (listed.duo_cycles.into_iter())
                    .map(|cycle| CycleView::new(cycle, None, &goals))
                    .collect::<Result<_, _>>()?;
                Ok(ListView { duo_cycles }.into())
            }
            DuoCycleCommand::Show { on } => Ok(Found::read(server, on.date(today))
                .await?
                .view(false)?
                .into()),
            DuoCycleCommand::Create {
                start,
                priorities,
                id,
            } => {
                let id = id.unwrap_or_else(DuoCycleId::new);
                let request = pb::CreateDuoCycleRequest {
                    id: Uuid::from(id).to_string(),
                    start: start.date(today).to_string(),
                    priorities: (priorities.iter())
                        .map(|title| pb::DuoPriority {
                            title: title.as_str().to_owned(),
                            goal_id: None,
                            achieved: false,
                        })
                        .collect(),
                };
                // A repeat answers with the priorities as they are now, which
                // may have Goals.
                let goals = goal_titles(server).await?;
                let created = server
                    .call(server.cycles().create_duo_cycle(request))
                    .await
                    .map_err(|e| e.of_create("DuoCycle", id))?;
                let found = Found {
                    cycle: created.duo_cycle.ok_or_else(no_cycle)?,
                    week: None,
                    goals,
                };
                Ok(found.view(true)?.into())
            }
            DuoCycleCommand::Move { on, to, if_version } => {
                let found = Found::read(server, on.date(today)).await?;
                version::check(found.cycle.version, if_version)?;
                let moved = Found {
                    // The day it was found by may not be in it any more.
                    week: None,
                    ..found.save_from(server, today, Some(to.date(today))).await?
                };
                Ok(moved.view(true)?.into())
            }
            DuoCycleCommand::Remove { on, if_version } => {
                let found = Found::read(server, on.date(today)).await?;
                version::check(found.cycle.version, if_version)?;
                let put_back = pb::CreateDuoCycleRequest {
                    id: found.cycle.id.clone(),
                    start: found.cycle.start.clone(),
                    priorities: found.cycle.priorities.clone(),
                };
                let request = pb::RemoveDuoCycleRequest {
                    id: found.cycle.id.clone(),
                    today: today.to_string(),
                    expected_version: found.cycle.version,
                };
                server
                    .call(server.cycles().remove_duo_cycle(request))
                    .await?;
                let removed = CycleView::new(found.cycle, None, &found.goals)?;
                let answer = Answer::from(RemovedView { removed });
                Ok(answer.leaving(Left::Step(Step::DuoCycle(put_back))))
            }
            DuoCycleCommand::Priority(command) => {
                Ok(command.run(server, today).await?.view(true)?.into())
            }
            DuoCycleCommand::Review(command) => command.run(server, today).await,
        }
    }
}

impl PriorityCommand {
    async fn run(self, server: &Server, today: NaiveDate) -> Result<Found, Error> {
        match self {
            PriorityCommand::Add { title, goal, on } => {
                let goal = id::whole(server, goal).await?;
                let priority = pb::DuoPriority {
                    title: title.as_str().to_owned(),
                    goal_id: goal.map(|id| Uuid::from(id).to_string()),
                    achieved: false,
                };
                version::retry_when_stale(async || {
                    let mut found = Found::read(server, on.date(today)).await?;
                    found.cycle.priorities.push(priority.clone());
                    found.save(server, today).await
                })
                .await
            }
            PriorityCommand::Edit {
                number,
                change,
                on,
                if_version,
            } => {
                let mut found = Found::read(server, on.date(today)).await?;
                version::check(found.cycle.version, if_version)?;
                let index = found.index_of(number)?;
                (change.apply(server, &mut found.cycle.priorities[index])).await?;
                found.save(server, today).await
            }
            PriorityCommand::Remove {
                number,
                on,
                if_version,
            } => {
                let mut found = Found::read(server, on.date(today)).await?;
                version::check(found.cycle.version, if_version)?;
                let index = found.index_of(number)?;
                found.cycle.priorities.remove(index);
                found.save(server, today).await
            }
            PriorityCommand::Achieve { number, on } => {
                mark(server, today, on.date(today), number, true).await
            }
            PriorityCommand::Unachieve { number, on } => {
                mark(server, today, on.date(today), number, false).await
            }
        }
    }
}

/// Sets one achieved flag. Another writer may move the priorities between two
/// tries, so a later try must find the title of the first at that number.
async fn mark(
    server: &Server,
    today: NaiveDate,
    on: NaiveDate,
    number: u8,
    achieved: bool,
) -> Result<Found, Error> {
    let mut first_title = None;
    version::retry_when_stale(async || {
        let mut found = Found::read(server, on).await?;
        let index = match &first_title {
            None => found.index_of(number)?,
            Some(title) => (found.index_of(number).ok())
                .filter(|index| found.cycle.priorities[*index].title == *title)
                .ok_or_else(Error::stale)?,
        };
        let priority = &mut found.cycle.priorities[index];
        priority.achieved = achieved;
        first_title.get_or_insert_with(|| priority.title.clone());
        found.save(server, today).await
    })
    .await
}

/// A DuoCycle, and what its answer needs besides.
struct Found {
    cycle: pb::DuoCycle,
    /// The week of the day it was found by.
    week: Option<u32>,
    goals: HashMap<String, String>,
}

impl Found {
    async fn read(server: &Server, on: NaiveDate) -> Result<Self, Error> {
        // The call finds the DuoCycle by a day that it names `today`.
        let request = pb::CurrentDuoCycleRequest {
            today: on.to_string(),
        };
        let reply = server
            .call(server.cycles().current_duo_cycle(request))
            .await?;
        let cycle = reply.duo_cycle.ok_or_else(|| Error::Refused {
            refusal: Refusal::NotFound,
            message: format!(
                "no DuoCycle holds {on}. Name a day of another one with --on, or start one with \
                 `lifeos duo-cycle create`"
            ),
        })?;
        Ok(Found {
            cycle,
            week: Some(reply.week),
            // After the DuoCycle, so that each of its Goals is there.
            goals: goal_titles(server).await?,
        })
    }

    fn index_of(&self, number: u8) -> Result<usize, Error> {
        let index = usize::from(number) - 1;
        let count = self.cycle.priorities.len();
        if index < count {
            return Ok(index);
        }
        Err(Error::Refused {
            refusal: Refusal::Invalid,
            message: format!(
                "there is no priority {number}. The DuoCycle has {count}, and they count from 1"
            ),
        })
    }

    /// Saves over the version it was read at. The server locks the titles and
    /// Goals by the real `today`, not by the day the DuoCycle was found by.
    async fn save(self, server: &Server, today: NaiveDate) -> Result<Self, Error> {
        self.save_from(server, today, None).await
    }

    /// `start` is the Monday to move it to, if any.
    async fn save_from(
        self,
        server: &Server,
        today: NaiveDate,
        start: Option<NaiveDate>,
    ) -> Result<Self, Error> {
        let request = pb::SaveDuoCycleRequest {
            start: start.map(|start| start.to_string()),
            id: self.cycle.id,
            priorities: self.cycle.priorities,
            today: today.to_string(),
            expected_version: self.cycle.version,
        };
        let reply = server.call(server.cycles().save_duo_cycle(request)).await?;
        Ok(Found {
            cycle: reply.duo_cycle.ok_or_else(no_cycle)?,
            ..self
        })
    }

    fn view(self, saved: bool) -> Result<DuoCycleView, Error> {
        Ok(DuoCycleView {
            saved,
            duo_cycle: CycleView::new(self.cycle, self.week, &self.goals)?,
        })
    }
}

/// Creates a DuoCycle again that was removed, with its id and its Goals. Fails
/// when another one has a day of it now.
pub async fn put_back(
    server: &Server,
    request: pb::CreateDuoCycleRequest,
) -> Result<CycleView, Error> {
    let created = (server.call(server.cycles().create_duo_cycle(request))).await?;
    let cycle = created.duo_cycle.ok_or_else(no_cycle)?;
    CycleView::new(cycle, None, &goal_titles(server).await?)
}

fn no_cycle() -> Error {
    Error::unreadable("an answer without its DuoCycle")
}

/// The title of each Goal, by its id.
pub async fn goal_titles(server: &Server) -> Result<HashMap<String, String>, Error> {
    Ok(goal::titles(&alignment::read(server).await?.goals))
}

/// By start.
#[derive(Debug, Serialize)]
struct ListView {
    duo_cycles: Vec<CycleView>,
}

#[derive(Debug, Serialize)]
struct RemovedView {
    /// All that it was, so that `create` can bring it back.
    removed: CycleView,
}

#[derive(Debug, Serialize)]
struct DuoCycleView {
    #[serde(skip)]
    saved: bool,
    duo_cycle: CycleView,
}

#[derive(Debug, Serialize)]
pub struct CycleView {
    id: String,
    #[serde(serialize_with = "iso_date")]
    start: NaiveDate,
    /// Its last day, a Sunday.
    #[serde(serialize_with = "iso_date")]
    end: NaiveDate,
    /// 1 to 8, for the day that was asked about. Absent for a new one, and in a list.
    week: Option<u32>,
    priorities: Vec<PriorityView>,
    version: i64,
}

impl CycleView {
    fn new(
        cycle: pb::DuoCycle,
        week: Option<u32>,
        goals: &HashMap<String, String>,
    ) -> Result<Self, Error> {
        let start = parse_date(&cycle.start)
            .map_err(|_| Error::unreadable("a DuoCycle with no start date"))?;
        Ok(CycleView {
            id: cycle.id,
            start,
            end: start + Days::new(7 * DuoCycle::WEEKS as u64 - 1),
            week,
            priorities: priorities(cycle.priorities, goals)?,
            version: cycle.version,
        })
    }

    /// Its days, then its priorities.
    pub fn lines(&self) -> String {
        let CycleView {
            start,
            end,
            priorities,
            ..
        } = self;
        let mut text = format!("{start} to {end}\n");
        for priority in priorities {
            text += &format!("  {priority}\n");
        }
        text
    }
}

#[derive(Debug, Serialize)]
pub struct PriorityView {
    /// From 1, as the commands take it.
    number: usize,
    title: String,
    goal: Option<Titled>,
    achieved: bool,
}

pub fn priorities(
    priorities: Vec<pb::DuoPriority>,
    goals: &HashMap<String, String>,
) -> Result<Vec<PriorityView>, Error> {
    (priorities.into_iter().zip(1..))
        .map(|(priority, number)| {
            Ok(PriorityView {
                number,
                goal: linked(priority.goal_id.as_ref(), goals)?,
                title: priority.title,
                achieved: priority.achieved,
            })
        })
        .collect()
}

impl View for ListView {
    fn text(&self) -> String {
        if self.duo_cycles.is_empty() {
            return "No DuoCycles.".to_owned();
        }
        (self.duo_cycles.iter()).map(CycleView::lines).collect()
    }
}

impl View for RemovedView {
    fn text(&self) -> String {
        format!("Removed the DuoCycle\n{}", self.removed.lines())
    }
}

impl View for DuoCycleView {
    fn text(&self) -> String {
        let CycleView {
            id,
            start,
            end,
            week,
            priorities,
            ..
        } = &self.duo_cycle;
        let saved = if self.saved { "Saved " } else { "" };
        let mut text = format!("{saved}DuoCycle from {start} to {end}");
        if let Some(week) = week {
            text += &format!(", week {week} of {}", DuoCycle::WEEKS);
        }
        text += &format!("\nId: {id}\n\nPriorities ({})\n", priorities.len());
        for priority in priorities {
            text += &format!("  {priority}\n");
        }
        text
    }
}

impl fmt::Display for PriorityView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}  {}", self.number, OneLine(&self.title))?;
        if self.achieved {
            write!(f, "  [achieved]")?;
        }
        if let Some(goal) = &self.goal {
            write!(f, "  [Goal: {}]", OneLine(&goal.title))?;
        }
        Ok(())
    }
}
