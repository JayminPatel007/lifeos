//! What the commands answer. The JSON made from these types is a contract
//! with the programs that read it: adding a field is fine, and removing or
//! changing one raises `SCHEMA_VERSION`.

use std::collections::HashMap;

use chrono::NaiveDate;
use clap::ValueEnum;
use proto::lifeos::v1 as pb;
use serde::{Serialize, Serializer};

use crate::error::Error;
use crate::priority;
use crate::undo::Left;

const SCHEMA_VERSION: u32 = 1;

/// The release that `scripts/bundle.sh` built, or `dev` for any other build.
pub const VERSION: &str = match option_env!("LIFEOS_VERSION") {
    Some(version) => version,
    None => "dev",
};

/// What a command answers, for a program and for a person.
pub trait View: Serialize {
    fn text(&self) -> String;
}

/// A view in both of its forms.
pub struct Answer {
    pub json: String,
    pub text: String,
    /// What an undo can do about it.
    pub left: Left,
}

impl Answer {
    pub fn leaving(self, left: Left) -> Self {
        Answer { left, ..self }
    }
}

impl<V: View> From<V> for Answer {
    fn from(view: V) -> Self {
        #[derive(Serialize)]
        struct Document<'a, V> {
            schema_version: u32,
            #[serde(flatten)]
            view: &'a V,
        }
        Answer {
            json: serde_json::to_string(&Document {
                schema_version: SCHEMA_VERSION,
                view: &view,
            })
            .expect("a view has only string keys"),
            text: view.text(),
            left: Left::NoWay,
        }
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
    /// What waits for someone else, whatever its Do Date, the longest wait first.
    pub waiting: Vec<FocusItem>,
    pub completed_today: Vec<FocusItem>,
}

/// An Action on the day's list, with the titles of what it belongs to.
#[derive(Debug, Serialize)]
pub struct FocusItem {
    #[serde(flatten)]
    pub action: ActionView,
    /// Absent for one that waits or is done, which is in neither.
    pub timing: Option<Timing>,
    /// Whether it is a success Action of its Do Date, also when it is done.
    pub starred: bool,
    pub project: Option<Titled>,
    pub routine: Option<Titled>,
    pub neurobit_id: Option<String>,
    /// The title is the Person's name.
    pub person: Option<Titled>,
    pub topic_ids: Vec<String>,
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
    #[serde(skip)]
    pub names: LinkNames,
    pub action: ChangedAction,
}

/// What a changed Action links to, by name, for the ones that the change set.
#[derive(Debug, Default)]
pub struct LinkNames {
    pub project: Option<String>,
    pub neurobit: Option<String>,
    pub person: Option<String>,
}

/// The answer of a command that changes several Actions at once.
#[derive(Debug, Serialize)]
pub struct ChangedTogetherView {
    #[serde(skip)]
    pub change: Change,
    pub actions: Vec<ChangedAction>,
    /// Only for the Backlog.
    #[serde(flatten)]
    pub stayed: Option<Stayed>,
}

/// What was in the Backlog and could not move, because its Routine has an
/// Action on the day `on` already.
#[derive(Debug, Serialize)]
pub struct Stayed {
    #[serde(skip)]
    pub on: NaiveDate,
    #[serde(rename = "stayed")]
    pub actions: Vec<Titled>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Added,
    Completed,
    Reopened,
    Moved,
    Dropped,
    Renamed,
    Prioritized,
    Timed,
    Noted,
    Linked,
    NeuroBitSet,
    DeadlineSet,
    PersonSet,
    Waits,
    Resumed,
    TopicsSet,
    PutOnToday,
}

/// An Action as a change returns it, with ids and no titles.
#[derive(Debug, Serialize)]
pub struct ChangedAction {
    #[serde(flatten)]
    pub action: ActionView,
    pub project_id: Option<String>,
    pub routine_id: Option<String>,
    pub neurobit_id: Option<String>,
    pub person_id: Option<String>,
    pub topic_ids: Vec<String>,
    /// The Do Date it had before this move.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moved_from: Option<String>,
    /// The day of which it is no success Action any more, because this change
    /// took it off that day before the day had passed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub star_lost_on: Option<String>,
}

/// What every answer says about an Action.
#[derive(Debug, Serialize)]
pub struct ActionView {
    pub id: String,
    pub title: String,
    pub state: State,
    pub do_date: String,
    pub time: Option<String>,
    /// The last day on which doing it still counts.
    pub deadline: Option<String>,
    pub priority: &'static str,
    /// Over any number of lines, or `""`.
    pub note: String,
    /// The day an open Action began to wait for someone else.
    pub waiting_since: Option<String>,
    pub completed_on: Option<String>,
    pub dropped_on: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Open,
    Done,
    Dropped,
}

impl State {
    pub fn of(completed_on: &Option<String>, dropped_on: &Option<String>) -> Self {
        match (completed_on, dropped_on) {
            (None, None) => State::Open,
            (Some(_), _) => State::Done,
            (None, Some(_)) => State::Dropped,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Timing {
    Backlog,
    Today,
}

/// Something that another thing links to, by its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Titled {
    pub id: String,
    pub title: String,
}

impl TodayView {
    /// `starred` holds the ids of the success Actions, and `people` every
    /// Person's name.
    pub fn new(
        date: NaiveDate,
        focus: pb::ListFocusResponse,
        starred: &[String],
        people: HashMap<String, String>,
    ) -> Result<Self, Error> {
        let titles = LinkTitles {
            projects: focus.project_titles,
            routines: focus.routine_titles,
            people,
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
                    FocusItem::new(action, Some(timing), starred, &titles)
                })
                .collect::<Result<_, _>>()?,
            waiting: focus
                .waiting
                .into_iter()
                .map(|action| FocusItem::new(action, None, starred, &titles))
                .collect::<Result<_, _>>()?,
            completed_today: focus
                .completed_today
                .into_iter()
                .map(|action| FocusItem::new(action, None, starred, &titles))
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
    pub fn new(change: Change, action: ChangedAction) -> Self {
        ChangedView {
            change,
            names: LinkNames::default(),
            action,
        }
    }
}

impl ChangedAction {
    /// `before` is what the server says that a change took from it.
    pub fn after(action: pb::Action, before: Option<&pb::ActionBefore>) -> Result<Self, Error> {
        let left = before.filter(|before| before.star.is_some());
        let star_lost_on = left.map(|before| before.moved_from.as_ref().unwrap_or(&action.do_date));
        Ok(ChangedAction {
            moved_from: before.and_then(|before| before.moved_from.clone()),
            star_lost_on: star_lost_on.cloned(),
            ..Self::new(action)?
        })
    }

    pub fn new(action: pb::Action) -> Result<Self, Error> {
        Ok(ChangedAction {
            moved_from: None,
            star_lost_on: None,
            project_id: action.project_id.clone(),
            routine_id: action.routine_id.clone(),
            neurobit_id: action.neurobit_id.clone(),
            person_id: action.person_id.clone(),
            topic_ids: action.topic_ids.clone(),
            action: ActionView::new(action)?,
        })
    }
}

struct LinkTitles {
    projects: HashMap<String, String>,
    routines: HashMap<String, String>,
    people: HashMap<String, String>,
}

impl FocusItem {
    fn new(
        action: pb::Action,
        timing: Option<Timing>,
        starred: &[String],
        titles: &LinkTitles,
    ) -> Result<Self, Error> {
        Ok(FocusItem {
            project: linked(action.project_id.as_ref(), &titles.projects)?,
            routine: linked(action.routine_id.as_ref(), &titles.routines)?,
            neurobit_id: action.neurobit_id.clone(),
            person: linked(action.person_id.as_ref(), &titles.people)?,
            topic_ids: action.topic_ids.clone(),
            starred: starred.contains(&action.id),
            action: ActionView::new(action)?,
            timing,
        })
    }
}

impl ActionView {
    pub fn new(action: pb::Action) -> Result<Self, Error> {
        Ok(ActionView {
            state: State::of(&action.completed_on, &action.dropped_on),
            priority: priority::from_proto(action.priority)
                .map(priority::name)
                .ok_or_else(|| Error::unreadable("an Action with an unknown priority"))?,
            id: action.id,
            title: action.title,
            do_date: action.do_date,
            time: action.time,
            deadline: action.deadline,
            note: action.note,
            waiting_since: action.waiting_since,
            completed_on: action.completed_on,
            dropped_on: action.dropped_on,
        })
    }
}

pub fn linked(
    id: Option<&String>,
    titles: &HashMap<String, String>,
) -> Result<Option<Titled>, Error> {
    id.map(|id| titled(id, titles)).transpose()
}

pub fn titled(id: &str, titles: &HashMap<String, String>) -> Result<Titled, Error> {
    let title = titles
        .get(id)
        .ok_or_else(|| Error::unreadable("a link to something that has no title"))?;
    Ok(Titled {
        id: id.to_owned(),
        title: title.clone(),
    })
}

pub fn iso_date<S: Serializer>(date: &NaiveDate, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(date)
}
