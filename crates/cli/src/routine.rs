use chrono::NaiveDate;
use clap::{Args, Subcommand, ValueEnum};
use domain::{ActionId, GoalId, MonthDay, Priority, RoutineDays, RoutineId, Title, Weekdays};
use proto::lifeos::v1 as pb;
use serde::Serialize;
use uuid::Uuid;

use crate::action;
use crate::alignment;
use crate::args::{parse_id, word};
use crate::date::{Day, parse_coming_day};
use crate::dropped::DroppedView;
use crate::error::Error;
use crate::goal;
use crate::id::IdArg;
use crate::priority;
use crate::server::Server;
use crate::text::OneLine;
use crate::undo::Left;
use crate::view::{Answer, Change, Titled, View, linked};

const NAMES: (&str, &str) = ("Routine", "routine");

/// Monday first, as the numbers from 1 to 7 that the server takes.
const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum RoutineCommand {
    /// List every Routine, oldest first
    List,
    /// Show a Routine and the Goal it serves, if any
    Show {
        /// An id from `lifeos routine list`
        id: IdArg<RoutineId>,
    },
    /// Add an active Routine, for a Goal or as upkeep
    #[command(alias = "add")]
    Create(NewRoutine),
    /// Change a Routine's title, days, or start
    Edit {
        /// The id of the Routine
        id: IdArg<RoutineId>,
        #[command(flatten)]
        edit: RoutineEdit,
    },
    /// Stop a Routine for now, so that it brings no Actions
    Pause {
        /// The id of the Routine
        id: IdArg<RoutineId>,
    },
    /// Make a paused or dropped Routine active again
    Resume {
        /// The id of the Routine
        id: IdArg<RoutineId>,
    },
    /// Drop a Routine you let go of, with its open Actions
    ///
    /// What was done stays done, and nothing is deleted. `lifeos undo` brings all
    /// of it back while the drop is the last change. `lifeos routine resume`
    /// brings back the Routine alone.
    Drop {
        /// The id of the Routine
        id: IdArg<RoutineId>,
    },
    /// Put a Routine on today's list. A repeat adds nothing
    AddToday {
        /// The id of an Active Routine
        id: IdArg<RoutineId>,
        /// urgent, scheduled, p1, p2, p3, p4, quick, or reminder
        #[arg(long, default_value = "p2", value_parser = priority::parse)]
        priority: Priority,
    },
}

#[derive(Debug, PartialEq, Eq, Args)]
pub struct NewRoutine {
    /// Its title, in quotes, such as "Morning run"
    #[arg(value_parser = Title::parse)]
    title: Title,
    /// The Goal it serves, with an id from `lifeos goal list`. Without one, it is
    /// upkeep, such as a chore. This cannot change later
    #[arg(long, value_name = "ID")]
    goal: Option<IdArg<GoalId>>,
    /// The days it comes by itself, such as mon,wed,fri
    #[arg(long, value_name = "DAYS", value_parser = parse_days)]
    days: Option<Weekdays>,
    /// The day of every month it comes instead, 1 to 31. 31 is always the last day
    #[arg(long, value_name = "DAY", value_parser = parse_month_day, conflicts_with = "days")]
    month_day: Option<MonthDay>,
    /// Bring no Action by itself, as without --days and --month-day
    #[arg(long, conflicts_with_all = ["days", "month_day"])]
    no_days: bool,
    /// The first day it can come by itself: today, tomorrow, monday, 'next monday', 'in 3 weeks', +2d, or YYYY-MM-DD
    #[arg(long, value_name = "DATE", value_parser = parse_coming_day)]
    starts: Option<Day>,
    /// A UUID for the new Routine. A repeat with the same id and fields adds nothing
    #[arg(long, value_name = "UUID", value_parser = parse_id::<RoutineId>)]
    id: Option<RoutineId>,
}

#[derive(Debug, PartialEq, Eq, Args)]
#[group(required = true, multiple = true)]
pub struct RoutineEdit {
    /// The new title, in quotes
    #[arg(long, value_parser = Title::parse)]
    title: Option<Title>,
    /// All the days it comes by itself, such as mon,wed,fri
    #[arg(long, value_name = "DAYS", value_parser = parse_days)]
    days: Option<Weekdays>,
    /// The day of every month it comes instead, 1 to 31. 31 is always the last day
    #[arg(long, value_name = "DAY", value_parser = parse_month_day, conflicts_with = "days")]
    month_day: Option<MonthDay>,
    /// Bring no Action by itself. `lifeos routine add-today` still can
    #[arg(long, conflicts_with_all = ["days", "month_day"])]
    no_days: bool,
    /// The first day it can come by itself
    #[arg(long, value_name = "DATE", value_parser = parse_coming_day)]
    starts: Option<Day>,
    /// Come from now on
    #[arg(long, conflicts_with = "starts")]
    no_start: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RoutineStatus {
    Active,
    Paused,
    Dropped,
}

impl RoutineStatus {
    pub fn from_proto(status: pb::RoutineStatus) -> Result<Self, Error> {
        Ok(match status {
            pb::RoutineStatus::Unspecified => {
                return Err(Error::unreadable("a Routine with an unknown status"));
            }
            pb::RoutineStatus::Active => RoutineStatus::Active,
            pb::RoutineStatus::Paused => RoutineStatus::Paused,
            pb::RoutineStatus::Dropped => RoutineStatus::Dropped,
        })
    }
}

fn parse_days(raw: &str) -> Result<Weekdays, String> {
    raw.split(',')
        .map(|day| {
            let day = day.trim();
            (1..)
                .zip(DAYS)
                .find(|(_, name)| name.eq_ignore_ascii_case(day))
                .map(|(number, _)| number)
        })
        .collect::<Option<Vec<u32>>>()
        .and_then(|numbers| Weekdays::from_iso(numbers).ok())
        .ok_or_else(|| {
            format!(
                "use one or more of {}, with commas and no spaces between them, as in mon,wed,fri",
                DAYS.join(", ")
            )
        })
}

fn parse_month_day(raw: &str) -> Result<MonthDay, String> {
    (raw.parse().ok())
        .and_then(|number| MonthDay::new(number).ok())
        .ok_or_else(|| "use a day of the month from 1 to 31".to_owned())
}

/// `None` when neither flag was given.
fn chosen(days: Option<Weekdays>, month_day: Option<MonthDay>) -> Option<RoutineDays> {
    (days.map(RoutineDays::Weekly)).or(month_day.map(RoutineDays::Monthly))
}

impl RoutineCommand {
    pub async fn run(self, server: &Server, today: NaiveDate) -> Result<Answer, Error> {
        let mut alignment = server.alignment();
        match self {
            RoutineCommand::List => Ok(RoutinesView {
                routines: listed(&alignment::read(server).await?)?,
            }
            .into()),
            RoutineCommand::Show { id } => {
                let id = id.whole(server).await?;
                let all = listed(&alignment::read(server).await?)?;
                let routine = alignment::find(NAMES, id, all, |routine| &routine.routine.id)?;
                Ok(ShownView { routine }.into())
            }
            RoutineCommand::Create(new) => {
                let goal = match new.goal {
                    Some(goal) => Some(goal.whole(server).await?),
                    None => None,
                };
                let id = new.id.unwrap_or_else(RoutineId::new);
                let days = chosen(new.days, new.month_day).unwrap_or(RoutineDays::NONE);
                let request = pb::CreateRoutineRequest {
                    id: Uuid::from(id).to_string(),
                    goal_id: goal.map(|goal| Uuid::from(goal).to_string()),
                    title: new.title.as_str().to_owned(),
                    weekdays: days.weekdays().iso_numbers().collect(),
                    month_day: days.month_day().map(MonthDay::number),
                    created_on: today.to_string(),
                    starts_on: new.starts.map(|start| start.date(today).to_string()),
                };
                let reply = server.call(alignment.create_routine(request)).await;
                let routine = reply.map_err(|e| e.of_create("Routine", id))?.routine;
                changed(routine, None, |routine, title| {
                    let upkeep = if goal.is_none() {
                        " It serves no Goal, so its Actions are upkeep."
                    } else {
                        ""
                    };
                    format!("Added the Routine \"{title}\", {}.{upkeep}", routine.when())
                })
            }
            RoutineCommand::Edit { id, edit } => {
                let id = id.whole(server).await?;
                let stored = alignment::read(server).await?.routines;
                let stored = alignment::find(NAMES, id, stored, |routine| &routine.id)?;
                let (days, month_day) = (edit.no_days.then_some(RoutineDays::NONE))
                    .or(chosen(edit.days, edit.month_day))
                    .map_or((stored.weekdays, stored.month_day), |days| {
                        (
                            days.weekdays().iso_numbers().collect(),
                            days.month_day().map(MonthDay::number),
                        )
                    });
                let request = pb::EditRoutineRequest {
                    routine_id: stored.id,
                    title: (edit.title).map_or(stored.title, |title| title.as_str().to_owned()),
                    weekdays: days,
                    month_day,
                    starts_on: (edit.starts.map(|start| start.date(today).to_string()))
                        .or(stored.starts_on)
                        .filter(|_| !edit.no_start),
                };
                let reply = server.call(alignment.edit_routine(request)).await?;
                changed(reply.routine, None, |routine, title| {
                    format!("Saved the Routine \"{title}\", {}.", routine.when())
                })
            }
            RoutineCommand::Pause { id } => {
                let id = id.whole(server).await?;
                set_status(server, id, pb::RoutineStatus::Paused, "Paused").await
            }
            RoutineCommand::Resume { id } => {
                let id = id.whole(server).await?;
                set_status(server, id, pb::RoutineStatus::Active, "Resumed").await
            }
            RoutineCommand::Drop { id } => {
                let request = pb::DropRoutineRequest {
                    routine_id: Uuid::from(id.whole(server).await?).to_string(),
                    today: today.to_string(),
                };
                let reply = server.call(alignment.drop_routine(request)).await?;
                let left = Left::by_drop(reply.dropped.as_ref());
                let dropped = reply.dropped.map(DroppedView::of_actions);
                let with = dropped.as_ref().map(DroppedView::with).unwrap_or_default();
                let answer = changed(reply.routine, dropped, |_, title| {
                    format!("The Routine \"{title}\" is dropped now{with}.")
                })?;
                Ok(answer.leaving(left))
            }
            RoutineCommand::AddToday { id, priority } => {
                let id = id.whole(server).await?;
                let request = pb::AddRoutineTodayRequest {
                    routine_id: Uuid::from(id).to_string(),
                    action_id: Uuid::from(ActionId::new()).to_string(),
                    today: today.to_string(),
                    priority: priority::to_proto(priority).into(),
                };
                let reply = server
                    .call(server.focus().add_routine_today(request))
                    .await?;
                action::changed(Change::PutOnToday, reply.action)
            }
        }
    }
}

async fn set_status(
    server: &Server,
    id: RoutineId,
    status: pb::RoutineStatus,
    did: &str,
) -> Result<Answer, Error> {
    let request = pb::SetRoutineStatusRequest {
        routine_id: Uuid::from(id).to_string(),
        status: status.into(),
    };
    let reply = server
        .call(server.alignment().set_routine_status(request))
        .await?;
    changed(reply.routine, None, |_, title| {
        format!("{did} the Routine \"{title}\".")
    })
}

fn listed(all: &pb::ListAlignmentResponse) -> Result<Vec<ListedRoutine>, Error> {
    let goals = goal::titles(&all.goals);
    (all.routines.iter())
        .map(|routine| {
            Ok(ListedRoutine {
                routine: RoutineView::new(routine)?,
                goal: linked(routine.goal_id.as_ref(), &goals)?,
            })
        })
        .collect()
}

fn changed(
    routine: Option<pb::Routine>,
    dropped: Option<DroppedView>,
    says: impl Fn(&RoutineView, OneLine) -> String,
) -> Result<Answer, Error> {
    let routine = routine.ok_or_else(|| Error::unreadable("an answer without its Routine"))?;
    let view = RoutineView::new(&routine)?;
    Ok(ChangedView {
        says: says(&view, OneLine(&routine.title)),
        routine: ChangedRoutine {
            routine: view,
            goal_id: routine.goal_id,
        },
        dropped,
    }
    .into())
}

/// What every answer says about a Routine.
#[derive(Debug, Serialize)]
pub struct RoutineView {
    id: String,
    title: String,
    status: RoutineStatus,
    /// Monday first. With none, and no `month_day`, each Action is added by hand.
    days: Vec<&'static str>,
    /// The day of every month it comes instead, or the last one of a shorter month.
    month_day: Option<u32>,
    /// The first day it can come by itself.
    starts_on: Option<String>,
    created_on: String,
}

#[derive(Debug, Serialize)]
struct RoutinesView {
    /// Oldest first.
    routines: Vec<ListedRoutine>,
}

#[derive(Debug, Serialize)]
struct ShownView {
    routine: ListedRoutine,
}

#[derive(Debug, Serialize)]
struct ListedRoutine {
    #[serde(flatten)]
    routine: RoutineView,
    /// `None` for upkeep.
    goal: Option<Titled>,
}

#[derive(Debug, Serialize)]
struct ChangedView {
    #[serde(skip)]
    says: String,
    routine: ChangedRoutine,
    /// Only after a drop.
    #[serde(skip_serializing_if = "Option::is_none")]
    dropped: Option<DroppedView>,
}

/// A Routine as a change returns it, with the id of the Goal it has and no title.
#[derive(Debug, Serialize)]
struct ChangedRoutine {
    #[serde(flatten)]
    routine: RoutineView,
    goal_id: Option<String>,
}

impl RoutineView {
    pub fn new(routine: &pb::Routine) -> Result<Self, Error> {
        let days = RoutineDays::from_fields(routine.weekdays.iter().copied(), routine.month_day)
            .map_err(|_| Error::unreadable("a Routine with an unknown day"))?;
        Ok(RoutineView {
            status: RoutineStatus::from_proto(routine.status())?,
            days: (1..)
                .zip(DAYS)
                .filter(|(number, _)| days.weekdays().iso_numbers().any(|day| day == *number))
                .map(|(_, name)| name)
                .collect(),
            month_day: days.month_day().map(MonthDay::number),
            starts_on: routine.starts_on.clone(),
            created_on: routine.created_on.clone(),
            id: routine.id.clone(),
            title: routine.title.clone(),
        })
    }

    pub fn line(&self) -> String {
        format!(
            "{}  {:<7}  {:<27}  {}{}",
            self.id,
            word(self.status),
            match self.month_day {
                Some(day) => format!("every month on day {day}"),
                None => self.days.join(","),
            },
            OneLine(&self.title),
            self.from()
        )
    }

    /// Empty without a start.
    fn from(&self) -> String {
        (self.starts_on.as_ref()).map_or_else(String::new, |start| format!(", from {start}"))
    }

    fn when(&self) -> String {
        let from = self.from();
        if let Some(day) = self.month_day.and_then(|day| MonthDay::new(day).ok()) {
            let number = day.number();
            let or_last = if day.can_be_missing() {
                ", or its last day"
            } else {
                ""
            };
            format!("every month on day {number}{or_last}{from}")
        } else if self.days.is_empty() {
            format!("on no days by itself{from}")
        } else {
            format!("on {}{from}", self.days.join(","))
        }
    }
}

impl View for RoutinesView {
    fn text(&self) -> String {
        if self.routines.is_empty() {
            return "No Routines.".to_owned();
        }
        (self.routines.iter())
            .map(|routine| {
                let line = routine.routine.line();
                match &routine.goal {
                    Some(goal) => format!("{line}  [Goal: {}]\n", OneLine(&goal.title)),
                    None => format!("{line}  [Upkeep]\n"),
                }
            })
            .collect()
    }
}

impl View for ShownView {
    fn text(&self) -> String {
        let ListedRoutine { routine, goal } = &self.routine;
        let goal = goal
            .as_ref()
            .map_or("none, it is upkeep".to_owned(), |goal| {
                format!("{}  {}", goal.id, OneLine(&goal.title))
            });
        format!(
            "{}\nId: {}\nStatus: {}\nComes {}\nCreated: {}\nGoal: {goal}",
            OneLine(&routine.title),
            routine.id,
            word(routine.status),
            routine.when(),
            routine.created_on
        )
    }
}

impl View for ChangedView {
    fn text(&self) -> String {
        format!("{}\nId: {}", self.says, self.routine.routine.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_read_in_any_order() {
        let days = |raw| parse_days(raw).map(|days| days.iso_numbers().collect::<Vec<_>>());

        assert_eq!(days("sun,mon"), Ok(vec![1, 7]));
        assert_eq!(days("Fri, wed,fri"), Ok(vec![3, 5]));
        for raw in ["0", "32", "-1", "first", ""] {
            assert!(parse_month_day(raw).is_err(), "{raw:?}");
        }
        for raw in ["", "monday", "mon,", "1", "mon wed"] {
            assert!(days(raw).is_err(), "{raw:?}");
        }
    }
}
