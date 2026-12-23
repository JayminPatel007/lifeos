//! What the commands answer. The JSON made from these types is a contract
//! with the programs that read it: adding a field is fine, and removing or
//! changing one raises `SCHEMA_VERSION`.

use std::collections::HashMap;

use chrono::NaiveDate;
use proto::lifeos::v1 as pb;
use serde::{Serialize, Serializer};

use crate::error::Error;
use crate::priority;

const SCHEMA_VERSION: u32 = 1;

/// The release that `scripts/bundle.sh` built, or `dev` for any other build.
pub const VERSION: &str = match option_env!("LIFEOS_VERSION") {
    Some(version) => version,
    None => "dev",
};

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum View {
    Status(StatusView),
    Today(TodayView),
    Projects(ProjectsView),
    Changed(ChangedView),
}

impl View {
    pub fn to_json(&self) -> String {
        #[derive(Serialize)]
        struct Document<'a> {
            schema_version: u32,
            #[serde(flatten)]
            view: &'a View,
        }
        serde_json::to_string(&Document {
            schema_version: SCHEMA_VERSION,
            view: self,
        })
        .expect("a view has only string keys")
    }
}

#[derive(Debug, Serialize)]
pub struct StatusView {
    pub server_version: String,
    pub cli_version: &'static str,
    pub db_ok: bool,
}

impl StatusView {
    pub fn new(ping: pb::PingResponse) -> Self {
        StatusView {
            server_version: ping.server_version,
            cli_version: VERSION,
            db_ok: ping.db_ok,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct TodayView {
    #[serde(serialize_with = "iso_date")]
    pub date: NaiveDate,
    /// In Focus Zone order.
    pub open: Vec<FocusItem>,
    pub completed_today: Vec<FocusItem>,
}

/// An Action on the day's list, with the titles of what it belongs to.
#[derive(Debug, Serialize)]
pub struct FocusItem {
    #[serde(flatten)]
    pub action: ActionView,
    /// Absent for a done Action, which is in neither.
    pub timing: Option<Timing>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starred: Option<bool>,
    pub project: Option<Titled>,
    pub routine: Option<Titled>,
}

#[derive(Debug, Serialize)]
pub struct ProjectsView {
    pub projects: Vec<Titled>,
}

/// The answer of a command that changes an Action.
#[derive(Debug, Serialize)]
pub struct ChangedView {
    #[serde(skip)]
    pub change: Change,
    pub action: ChangedAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Added,
    Completed,
    Reopened,
    Moved,
    Dropped,
}

/// An Action as a change returns it, with ids and no titles.
#[derive(Debug, Serialize)]
pub struct ChangedAction {
    #[serde(flatten)]
    pub action: ActionView,
    pub project_id: Option<String>,
    pub routine_id: Option<String>,
}

/// What every answer says about an Action.
#[derive(Debug, Serialize)]
pub struct ActionView {
    pub id: String,
    pub title: String,
    pub state: State,
    pub do_date: String,
    pub time: Option<String>,
    pub priority: &'static str,
    pub completed_on: Option<String>,
    pub dropped_on: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Open,
    Done,
    Dropped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Timing {
    Backlog,
    Today,
}

/// A Project or a Routine.
#[derive(Debug, Serialize)]
pub struct Titled {
    pub id: String,
    pub title: String,
}

impl TodayView {
    /// `starred` holds the ids of the open success Actions.
    pub fn new(
        date: NaiveDate,
        focus: pb::ListFocusResponse,
        starred: &[String],
    ) -> Result<Self, Error> {
        let titles = LinkTitles {
            projects: focus.project_titles,
            routines: focus.routine_titles,
        };
        Ok(TodayView {
            date,
            open: focus
                .open
                .into_iter()
                .map(|item| {
                    let timing = match item.timing() {
                        pb::Timing::Backlog => Timing::Backlog,
                        pb::Timing::Today => Timing::Today,
                        pb::Timing::Future | pb::Timing::Unspecified => {
                            return Err(Error::unreadable(
                                "an open Action with no timing for today",
                            ));
                        }
                    };
                    let action = item
                        .action
                        .ok_or_else(|| Error::unreadable("an item without its Action"))?;
                    let starred = starred.contains(&action.id);
                    FocusItem::new(action, Some(timing), Some(starred), &titles)
                })
                .collect::<Result<_, _>>()?,
            completed_today: focus
                .completed_today
                .into_iter()
                .map(|action| FocusItem::new(action, None, None, &titles))
                .collect::<Result<_, _>>()?,
        })
    }
}

impl ProjectsView {
    pub fn new(projects: Vec<pb::Project>) -> Self {
        ProjectsView {
            projects: projects
                .into_iter()
                .map(|project| Titled {
                    id: project.id,
                    title: project.title,
                })
                .collect(),
        }
    }
}

impl ChangedView {
    pub fn new(change: Change, action: pb::Action) -> Result<Self, Error> {
        Ok(ChangedView {
            change,
            action: ChangedAction {
                project_id: action.project_id.clone(),
                routine_id: action.routine_id.clone(),
                action: ActionView::new(action)?,
            },
        })
    }
}

struct LinkTitles {
    projects: HashMap<String, String>,
    routines: HashMap<String, String>,
}

impl FocusItem {
    fn new(
        action: pb::Action,
        timing: Option<Timing>,
        starred: Option<bool>,
        titles: &LinkTitles,
    ) -> Result<Self, Error> {
        Ok(FocusItem {
            project: linked(action.project_id.as_ref(), &titles.projects)?,
            routine: linked(action.routine_id.as_ref(), &titles.routines)?,
            action: ActionView::new(action)?,
            timing,
            starred,
        })
    }
}

impl ActionView {
    fn new(action: pb::Action) -> Result<Self, Error> {
        Ok(ActionView {
            state: match (&action.completed_on, &action.dropped_on) {
                (None, None) => State::Open,
                (Some(_), _) => State::Done,
                (None, Some(_)) => State::Dropped,
            },
            priority: priority::from_proto(action.priority)
                .map(priority::name)
                .ok_or_else(|| Error::unreadable("an Action with an unknown priority"))?,
            id: action.id,
            title: action.title,
            do_date: action.do_date,
            time: action.time,
            completed_on: action.completed_on,
            dropped_on: action.dropped_on,
        })
    }
}

fn linked(id: Option<&String>, titles: &HashMap<String, String>) -> Result<Option<Titled>, Error> {
    id.map(|id| {
        let title = titles
            .get(id)
            .ok_or_else(|| Error::unreadable("an Action whose Project or Routine has no title"))?;
        Ok(Titled {
            id: id.clone(),
            title: title.clone(),
        })
    })
    .transpose()
}

fn iso_date<S: Serializer>(date: &NaiveDate, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(date)
}
