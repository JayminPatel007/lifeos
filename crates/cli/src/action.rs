use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use chrono::NaiveDate;
use clap::{Args, Subcommand};
use domain::{ActionId, NeuroBitId, PersonId, Priority, ProjectId, TimeOfDay, Title, TopicId};
use proto::lifeos::v1 as pb;
use proto::lifeos::v1::change_actions_request::{Change as SharedChange, Move};
use serde::Serialize;
use uuid::Uuid;

use crate::alignment;
use crate::args::parse_id;
use crate::date::{Day, parse_coming_day, parse_date, parse_day, parse_past_day};
use crate::error::Error;
use crate::id::{self, IdArg};
use crate::long_text::{LongText, TextOrFile, long_text_args};
use crate::person;
use crate::priority;
use crate::project;
use crate::server::Server;
use crate::text::{OneLine, Paragraphs};
use crate::time::parse_time;
use crate::topic_flags::{self, RequiredTopicFlags, TopicChange};
use crate::undo::Left;
use crate::view::{
    ActionView, Answer, Change, ChangedAction, ChangedTogetherView, ChangedView, LinkNames, State,
    Stayed, Titled, View, iso_date, linked, titled,
};

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum ActionCommand {
    /// List every open Action, and the others of some days
    ///
    /// Every open Action is listed, whatever its Do Date. Beside them come the
    /// Actions that were done, dropped, or due from --from to --to. With
    /// --days-only, an open Action is listed only if it is due on those days.
    List {
        /// The first day [default: today, or --to when that is earlier]
        #[arg(long, value_name = "DATE", value_parser = parse_day)]
        from: Option<Day>,
        /// The last day [default: today, or --from when that is later]
        #[arg(long, value_name = "DATE", value_parser = parse_day)]
        to: Option<Day>,
        /// Leave out the open Actions of other days
        #[arg(long)]
        days_only: bool,
        /// Only those of this Project, with an id from `lifeos project list`
        #[arg(long, value_name = "ID")]
        project: Option<IdArg<ProjectId>>,
    },
    /// Show one Action with all that it has, however long ago it was
    Show {
        /// The id of the Action
        id: IdArg<ActionId>,
    },
    /// Add an Action
    #[command(alias = "create")]
    Add(NewAction),
    /// Mark one Action or several done
    ///
    /// Of several, all of them change or none does.
    #[command(visible_alias = "done")]
    Complete {
        /// The ids, from `lifeos today`
        #[arg(value_name = "ID", required = true)]
        ids: Vec<IdArg<ActionId>>,
        /// The day it was done: today, yesterday, or an earlier YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_past_day)]
        on: Day,
    },
    /// Open a done or dropped Action again
    Reopen {
        /// The id of the Action
        id: IdArg<ActionId>,
    },
    /// Move one open Action or several to another day
    ///
    /// Of several, all of them change or none does.
    Move {
        /// The ids, from `lifeos today` or `lifeos action list`
        #[arg(value_name = "ID", required_unless_present = "backlog")]
        ids: Vec<IdArg<ActionId>>,
        /// Every Action in the Backlog, instead of ids
        ///
        /// One of a Routine stays when the Routine has an Action on that day
        /// already. The answer names it.
        #[arg(long, conflicts_with = "ids")]
        backlog: bool,
        /// The new Do Date: today, tomorrow, monday, 'next monday', 'in 3 weeks', +2d, or YYYY-MM-DD
        ///
        /// A weekday is the first one from today on, so on a Monday `monday` is
        /// today. `'next monday'` is the one in next week.
        #[arg(long, value_name = "DATE", value_parser = parse_coming_day)]
        to: Day,
    },
    /// Let one open Action or several go. Nothing is deleted, and reopen brings one back
    ///
    /// Of several, all of them change or none does.
    Drop {
        /// The ids, from `lifeos today` or `lifeos action list`
        #[arg(value_name = "ID", required = true)]
        ids: Vec<IdArg<ActionId>>,
    },
    /// Change an Action's title
    Rename {
        /// The id of the Action
        id: IdArg<ActionId>,
        /// The new title, in quotes
        #[arg(value_parser = Title::parse)]
        title: Title,
    },
    /// Change an Action's priority
    Priority {
        /// The id of the Action
        id: IdArg<ActionId>,
        /// urgent, scheduled, p1, p2, p3, p4, quick, or reminder
        #[arg(value_parser = priority::parse)]
        priority: Priority,
    },
    /// Set or clear the time of day an Action is for
    Time {
        /// The id of an open or done Action
        id: IdArg<ActionId>,
        /// Such as 15:30, 3pm, or '3:30 pm'
        #[arg(value_name = "TIME", value_parser = parse_time)]
        #[arg(required_unless_present = "no_time", conflicts_with = "no_time")]
        time: Option<TimeOfDay>,
        /// Clear the time
        #[arg(long)]
        no_time: bool,
    },
    /// Write or clear the note of an Action
    Note {
        /// The id of the Action
        id: IdArg<ActionId>,
        #[command(flatten)]
        note: TextOrFile,
        /// Add the text as a paragraph after what is there
        #[arg(long)]
        append: bool,
    },
    /// Link an Action to a Project, or to none
    ///
    /// Either replaces the link of an Action that belongs to a Routine.
    Link {
        /// The id of an open or done Action
        id: IdArg<ActionId>,
        /// An id from `lifeos projects`
        #[arg(long, value_name = "ID")]
        #[arg(required_unless_present = "no_project", conflicts_with = "no_project")]
        project: Option<IdArg<ProjectId>>,
        /// Unlink it
        #[arg(long)]
        no_project: bool,
    },
    /// Set or clear the NeuroBit that an Action puts to use
    Neurobit {
        /// The id of the Action
        id: IdArg<ActionId>,
        /// The id of the NeuroBit
        #[arg(
            required_unless_present = "no_neurobit",
            conflicts_with = "no_neurobit"
        )]
        neurobit: Option<IdArg<NeuroBitId>>,
        /// Clear it
        #[arg(long)]
        no_neurobit: bool,
    },
    /// Set or clear the last day on which doing an Action still counts
    ///
    /// The Do Date, which `move` changes, is the day you plan to do it.
    Deadline {
        /// The id of the Action
        id: IdArg<ActionId>,
        /// today, tomorrow, a weekday such as friday, 'in 3 weeks', +2d, or YYYY-MM-DD
        #[arg(value_parser = parse_coming_day)]
        #[arg(
            required_unless_present = "no_deadline",
            conflicts_with = "no_deadline"
        )]
        deadline: Option<Day>,
        /// Clear it
        #[arg(long)]
        no_deadline: bool,
    },
    /// Set or clear the Person that an Action is about
    Person {
        /// The id of the Action
        id: IdArg<ActionId>,
        /// An id from `lifeos person list`
        #[arg(required_unless_present = "no_person", conflicts_with = "no_person")]
        person: Option<IdArg<PersonId>>,
        /// Clear it
        #[arg(long)]
        no_person: bool,
    },
    /// Say that an open Action waits for someone else
    ///
    /// It leaves the Backlog and the day's list for the list of what waits.
    Wait {
        /// An id from `lifeos today`
        id: IdArg<ActionId>,
        /// The day it began to wait: today, yesterday, or an earlier YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_past_day)]
        since: Day,
    },
    /// Say that an Action waits for no one, so that it is yours to do again
    Resume {
        /// The id of the Action
        id: IdArg<ActionId>,
    },
    /// Change the Topics that an Action links to
    Topics {
        /// The id of the Action
        id: IdArg<ActionId>,
        #[command(flatten)]
        topics: RequiredTopicFlags,
    },
}

#[derive(Debug, PartialEq, Eq, Args)]
pub struct NewAction {
    /// What to do, in quotes, such as "Buy milk"
    #[arg(value_parser = Title::parse)]
    title: Title,
    /// The Do Date: today, tomorrow, monday, 'next monday', 'in 3 weeks', +2d, or YYYY-MM-DD
    ///
    /// A weekday is the first one from today on, so on a Monday `monday` is
    /// today. `'next monday'` is the one in next week.
    #[arg(long = "do", value_name = "DATE", default_value = "today", value_parser = parse_coming_day)]
    do_date: Day,
    /// urgent, scheduled, p1, p2, p3, p4, quick, or reminder
    #[arg(long, default_value = "p2", value_parser = priority::parse)]
    priority: Priority,
    /// The time of day it is for, such as 15:30, 3pm, or '3:30 pm'
    #[arg(long, value_name = "TIME", value_parser = parse_time)]
    time: Option<TimeOfDay>,
    #[command(flatten)]
    note: NoteText,
    /// The Project it belongs to, with an id from `lifeos projects`
    #[arg(long, value_name = "ID")]
    project: Option<IdArg<ProjectId>>,
    /// The NeuroBit it puts to use
    #[arg(long, value_name = "ID")]
    neurobit: Option<IdArg<NeuroBitId>>,
    /// The last day on which doing it still counts, written as for `--do`
    #[arg(long, value_name = "DATE", value_parser = parse_coming_day)]
    deadline: Option<Day>,
    /// The Person it is about, with an id from `lifeos person list`
    #[arg(long, value_name = "ID")]
    person: Option<IdArg<PersonId>>,
    /// A Topic it links to. Repeat it for more, up to 5
    #[arg(long = "topic", value_name = "ID")]
    topics: Vec<IdArg<TopicId>>,
    /// A UUID for the new Action. A repeat with the same id and fields adds nothing
    #[arg(long, value_name = "UUID", value_parser = parse_id::<ActionId>)]
    id: Option<ActionId>,
}

long_text_args!(NoteText, note, note_file);

impl ActionCommand {
    pub async fn run(self, server: &Server, today: NaiveDate) -> Result<Answer, Error> {
        let mut focus = server.focus();
        match self {
            ActionCommand::List {
                from,
                to,
                days_only,
                project,
            } => {
                let project = id::whole(server, project).await?;
                let from = from.map(|day| day.date(today));
                let to = to.map(|day| day.date(today));
                let filter = Filter {
                    from: from.unwrap_or_else(|| to.map_or(today, |to| to.min(today))),
                    to: to.unwrap_or_else(|| from.map_or(today, |from| from.max(today))),
                    days_only,
                    project,
                };
                list(server, filter).await
            }
            ActionCommand::Show { id } => {
                let id = id.whole(server).await?;
                show(server, id).await
            }
            ActionCommand::Add(new) => new.add(server, today).await,
            ActionCommand::Complete { ids, on } => {
                let ids = id::all_whole(server, ids).await?;
                let change = SharedChange::CompleteOn(on.date(today).to_string());
                change_all(server, &ids, Change::Completed, change).await
            }
            ActionCommand::Reopen { id } => {
                let id = id.whole(server).await?;
                let reply = server.call(focus.reopen_action(pb::ReopenActionRequest {
                    id: Uuid::from(id).to_string(),
                }));
                changed(Change::Reopened, reply.await?.action)
            }
            ActionCommand::Move { ids, backlog, to } => {
                let to = to.date(today);
                let change = SharedChange::Move(Move {
                    to: to.to_string(),
                    today: today.to_string(),
                });
                if backlog {
                    return move_backlog(server, today, to, change).await;
                }
                let ids = id::all_whole(server, ids).await?;
                change_all(server, &ids, Change::Moved, change).await
            }
            ActionCommand::Drop { ids } => {
                let ids = id::all_whole(server, ids).await?;
                let change = SharedChange::DropOn(today.to_string());
                change_all(server, &ids, Change::Dropped, change).await
            }
            ActionCommand::Rename { id, title } => {
                let id = id.whole(server).await?;
                let reply = server.call(focus.rename_action(pb::RenameActionRequest {
                    id: Uuid::from(id).to_string(),
                    title: title.as_str().to_owned(),
                }));
                changed(Change::Renamed, reply.await?.action)
            }
            ActionCommand::Priority { id, priority } => {
                let id = id.whole(server).await?;
                let reply = server.call(focus.set_action_priority(pb::SetActionPriorityRequest {
                    id: Uuid::from(id).to_string(),
                    priority: priority::to_proto(priority).into(),
                }));
                changed(Change::Prioritized, reply.await?.action)
            }
            ActionCommand::Time { id, time, .. } => {
                let id = id.whole(server).await?;
                changed(Change::Timed, set_time(server, id, time).await?)
            }
            ActionCommand::Note { id, note, append } => {
                let id = id.whole(server).await?;
                let note = note.read()?;
                let stored = match append {
                    true => get(server, id).await?.0.note,
                    false => String::new(),
                };
                let note = LongText::over(note, &stored, append);
                changed(Change::Noted, set_note(server, id, note).await?)
            }
            ActionCommand::Link { id, project, .. } => {
                let id = id.whole(server).await?;
                let project = id::whole(server, project).await?;
                let names = link_names(server, project, None, None).await?;
                let reply = server.call(focus.link_action(pb::LinkActionRequest {
                    id: Uuid::from(id).to_string(),
                    project_id: project.map(|id| Uuid::from(id).to_string()),
                }));
                changed_link(Change::Linked, names, reply.await?.action)
            }
            ActionCommand::Neurobit { id, neurobit, .. } => {
                let id = id.whole(server).await?;
                let neurobit = id::whole(server, neurobit).await?;
                let names = link_names(server, None, neurobit, None).await?;
                let reply = server.call(focus.set_action_neuro_bit(pb::SetActionNeuroBitRequest {
                    id: Uuid::from(id).to_string(),
                    neurobit_id: neurobit.map(|id| Uuid::from(id).to_string()),
                }));
                changed_link(Change::NeuroBitSet, names, reply.await?.action)
            }
            ActionCommand::Deadline { id, deadline, .. } => {
                let id = id.whole(server).await?;
                let deadline = deadline.map(|day| day.date(today));
                changed(
                    Change::DeadlineSet,
                    set_deadline(server, id, deadline).await?,
                )
            }
            ActionCommand::Person { id, person, .. } => {
                let id = id.whole(server).await?;
                let person = id::whole(server, person).await?;
                let names = link_names(server, None, None, person).await?;
                let reply = server.call(focus.set_action_person(pb::SetActionPersonRequest {
                    id: Uuid::from(id).to_string(),
                    person_id: person.map(|id| Uuid::from(id).to_string()),
                }));
                changed_link(Change::PersonSet, names, reply.await?.action)
            }
            ActionCommand::Wait { id, since } => {
                let id = id.whole(server).await?;
                let since = Some(since.date(today));
                changed(Change::Waits, set_waiting(server, id, since).await?)
            }
            ActionCommand::Resume { id } => {
                let id = id.whole(server).await?;
                changed(Change::Resumed, set_waiting(server, id, None).await?)
            }
            ActionCommand::Topics { id, topics } => {
                let id = id.whole(server).await?;
                let topic_ids = match topics.flags.whole(server).await? {
                    TopicChange::Set(whole) => whole,
                    members => {
                        let mut stored = get(server, id).await?.0.topic_ids;
                        members.apply(&mut stored);
                        stored
                    }
                };
                changed(Change::TopicsSet, set_topics(server, id, topic_ids).await?)
            }
        }
    }
}

impl NewAction {
    /// The create takes no note and no Topics, so each needs a call after it.
    async fn add(self, server: &Server, today: NaiveDate) -> Result<Answer, Error> {
        let note = self.note.read()?.unwrap_or_default();
        let project = id::whole(server, self.project).await?;
        let neurobit = id::whole(server, self.neurobit).await?;
        let person = id::whole(server, self.person).await?;
        let topics = id::all_whole(server, self.topics).await?;
        let names = link_names(server, project, neurobit, person).await?;
        let id = self.id.unwrap_or_else(ActionId::new);
        let time = self.time.map(|time| time.to_string());
        let deadline = self.deadline.map(|day| day.date(today));
        let request = pb::CreateActionRequest {
            id: Uuid::from(id).to_string(),
            title: self.title.as_str().to_owned(),
            do_date: self.do_date.date(today).to_string(),
            priority: priority::to_proto(self.priority).into(),
            project_id: project.map(|id| Uuid::from(id).to_string()),
            neurobit_id: neurobit.map(|id| Uuid::from(id).to_string()),
            person_id: person.map(|id| Uuid::from(id).to_string()),
            time: time.clone(),
            deadline: deadline.map(|day| day.to_string()),
        };
        let mut action = server
            .call(server.focus().create_action(request))
            .await
            .map_err(|e| e.of_create("Action", id))?
            .action;
        // A run that finishes an earlier one can bring another time or deadline.
        if time.is_some() && action.as_ref().is_some_and(|stored| stored.time != time) {
            action = set_time(server, id, self.time)
                .await
                .map_err(|e| e.after_add(id))?;
        }
        let due = deadline.map(|day| day.to_string());
        if due.is_some() && action.as_ref().is_some_and(|stored| stored.deadline != due) {
            action = set_deadline(server, id, deadline)
                .await
                .map_err(|e| e.after_add(id))?;
        }
        if !note.trim().is_empty() {
            action = set_note(server, id, note)
                .await
                .map_err(|e| e.after_add(id))?;
        }
        if !topics.is_empty() {
            action = set_topics(server, id, topic_flags::ids(&topics))
                .await
                .map_err(|e| e.after_add(id))?;
        }
        changed_link(Change::Added, names, action)
    }
}

/// Read before a change, because one that landed must not end in a failure. A
/// name that is not there is for the server to refuse.
async fn link_names(
    server: &Server,
    project: Option<ProjectId>,
    neurobit: Option<NeuroBitId>,
    person: Option<PersonId>,
) -> Result<LinkNames, Error> {
    if (project, neurobit, person) == (None, None, None) {
        return Ok(LinkNames::default());
    }
    let titles = Titles::read(server).await?;
    let name = |id: Option<Uuid>, titles: &HashMap<String, String>| {
        id.and_then(|id| titles.get(&id.to_string())).cloned()
    };
    Ok(LinkNames {
        project: name(project.map(Uuid::from), &titles.projects),
        neurobit: name(neurobit.map(Uuid::from), &titles.neurobits),
        person: name(person.map(Uuid::from), &titles.people),
    })
}

async fn set_time(
    server: &Server,
    id: ActionId,
    time: Option<TimeOfDay>,
) -> Result<Option<pb::Action>, Error> {
    let request = pb::SetActionTimeRequest {
        id: Uuid::from(id).to_string(),
        time: time.map(|time| time.to_string()),
    };
    let reply = server.call(server.focus().set_action_time(request)).await?;
    Ok(reply.action)
}

async fn set_deadline(
    server: &Server,
    id: ActionId,
    deadline: Option<NaiveDate>,
) -> Result<Option<pb::Action>, Error> {
    let request = pb::SetActionDeadlineRequest {
        id: Uuid::from(id).to_string(),
        deadline: deadline.map(|day| day.to_string()),
    };
    let reply = server
        .call(server.focus().set_action_deadline(request))
        .await?;
    Ok(reply.action)
}

async fn set_waiting(
    server: &Server,
    id: ActionId,
    since: Option<NaiveDate>,
) -> Result<Option<pb::Action>, Error> {
    let request = pb::SetActionWaitingRequest {
        id: Uuid::from(id).to_string(),
        since: since.map(|day| day.to_string()),
    };
    let reply = server
        .call(server.focus().set_action_waiting(request))
        .await?;
    Ok(reply.action)
}

async fn set_note(
    server: &Server,
    id: ActionId,
    note: String,
) -> Result<Option<pb::Action>, Error> {
    let request = pb::SetActionNoteRequest {
        id: Uuid::from(id).to_string(),
        note,
    };
    let reply = server.call(server.focus().set_action_note(request)).await?;
    Ok(reply.action)
}

async fn set_topics(
    server: &Server,
    id: ActionId,
    topic_ids: Vec<String>,
) -> Result<Option<pb::Action>, Error> {
    let request = pb::SetActionTopicsRequest {
        action_id: Uuid::from(id).to_string(),
        topic_ids,
    };
    let reply = server
        .call(server.knowledge().set_action_topics(request))
        .await?;
    Ok(reply.action)
}

/// Changes the Actions in one call, so that a failure leaves none of them
/// behind. One of them alone answers as every other change does.
async fn change_all(
    server: &Server,
    ids: &[ActionId],
    what: Change,
    change: SharedChange,
) -> Result<Answer, Error> {
    let (mut actions, left) = change_together(server, ids, change).await?;
    let answer: Answer = if actions.len() == 1 {
        ChangedView::new(what, actions.remove(0)).into()
    } else {
        ChangedTogetherView {
            change: what,
            actions,
            stayed: None,
        }
        .into()
    };
    Ok(answer.leaving(left))
}

/// The Actions as they are now, with what the change took from each, in the
/// order of `ids`.
async fn change_together(
    server: &Server,
    ids: &[ActionId],
    change: SharedChange,
) -> Result<(Vec<ChangedAction>, Left), Error> {
    let ids: Vec<_> = (ids.iter()).map(|id| Uuid::from(*id).to_string()).collect();
    let request = pb::ChangeActionsRequest {
        ids: ids.clone(),
        change: Some(change),
    };
    let mut focus = server.focus();
    let reply = server.call(focus.change_actions(request.clone())).await?;
    let mut actions = reply.actions;
    actions.sort_by_key(|action| ids.iter().position(|id| *id == action.id));
    let actions = (actions.into_iter())
        .map(|action| {
            let before = reply.before.iter().find(|before| before.id == action.id);
            ChangedAction::after(action, before)
        })
        .collect::<Result<_, _>>()?;
    Ok((actions, Left::by_change(request, reply.before)))
}

/// Moves what `lifeos today` has in the Backlog. A Routine has one Action on
/// a day, so a second one stays where it is, as with **Move all** in the app.
async fn move_backlog(
    server: &Server,
    today: NaiveDate,
    to: NaiveDate,
    change: SharedChange,
) -> Result<Answer, Error> {
    server.plan_routines(today).await?;
    let (focus, there) = tokio::try_join!(server.list_focus(today), server.list_actions(to, to))?;
    let day = to.to_string();
    let mut taken: HashSet<String> = (there.actions.into_iter())
        .filter(|action| action.do_date == day && action.dropped_on.is_none())
        .filter_map(|action| action.routine_id)
        .collect();
    let (mut ids, mut stayed) = (Vec::new(), Vec::new());
    for item in focus.open {
        if item.timing() != pb::Timing::Backlog {
            continue;
        }
        let action = item.action.ok_or_else(no_action)?;
        match action.routine_id {
            Some(routine) if !taken.insert(routine.clone()) => stayed.push(Titled {
                id: action.id,
                title: action.title,
            }),
            _ => ids.push(action_id(&action.id)?),
        }
    }
    let (moved, left) = match ids.is_empty() {
        true => (Vec::new(), Left::NoChange),
        false => change_together(server, &ids, change).await?,
    };
    let stayed = Stayed {
        on: to,
        actions: stayed,
    };
    let answer: Answer = ChangedTogetherView {
        change: Change::Moved,
        actions: moved,
        stayed: Some(stayed),
    }
    .into();
    Ok(answer.leaving(left))
}

pub fn action_id(raw: &str) -> Result<ActionId, Error> {
    let id = Uuid::parse_str(raw).map_err(|_| Error::unreadable("an id it cannot have"))?;
    Ok(id.into())
}

pub async fn get(server: &Server, id: ActionId) -> Result<(pb::Action, bool), Error> {
    let request = pb::GetActionRequest {
        id: Uuid::from(id).to_string(),
    };
    let reply = server.call(server.focus().get_action(request)).await?;
    let action = reply.action.ok_or_else(no_action)?;
    Ok((action, reply.is_success))
}

fn no_action() -> Error {
    Error::unreadable("an answer without its Action")
}

pub fn changed(change: Change, action: Option<pb::Action>) -> Result<Answer, Error> {
    let action = action.ok_or_else(no_action)?;
    Ok(ChangedView::new(change, ChangedAction::new(action)?).into())
}

/// As `changed`, for a change that says what it linked to.
fn changed_link(
    change: Change,
    names: LinkNames,
    action: Option<pb::Action>,
) -> Result<Answer, Error> {
    let action = action.ok_or_else(no_action)?;
    Ok(ChangedView {
        names,
        ..ChangedView::new(change, ChangedAction::new(action)?)
    }
    .into())
}

/// What `lifeos action list` asks for.
#[derive(Debug, Clone, Copy)]
struct Filter {
    from: NaiveDate,
    to: NaiveDate,
    days_only: bool,
    project: Option<ProjectId>,
}

impl Filter {
    /// Whether to keep an Action that `ListActions` answers for the days. An
    /// Action that is not open is there because of one of them.
    fn keeps(&self, action: &pb::Action) -> Result<bool, Error> {
        let of_project = self.project.is_none_or(|id| {
            action.project_id.as_deref() == Some(Uuid::from(id).to_string().as_str())
        });
        if !of_project || !self.days_only || !is_open(action) {
            return Ok(of_project);
        }
        let due = parse_date(&action.do_date)
            .map_err(|_| Error::unreadable("an Action with a date it cannot have"))?;
        Ok((self.from..=self.to).contains(&due))
    }
}

fn is_open(action: &pb::Action) -> bool {
    action.completed_on.is_none() && action.dropped_on.is_none()
}

async fn show(server: &Server, id: ActionId) -> Result<Answer, Error> {
    let (action, is_success) = get(server, id).await?;
    // After the Action, so that whatever it links to is there.
    let titles = Titles::read(server).await?;
    let passed_days = action.passed_days.clone();
    Ok(ShownView {
        action: ShownAction {
            action: ListedAction::new(action, is_success, &titles)?,
            passed_days,
        },
    }
    .into())
}

async fn list(server: &Server, filter: Filter) -> Result<Answer, Error> {
    let (actions, titles) = tokio::try_join!(
        server.list_actions(filter.from, filter.to),
        Titles::read(server),
    )?;
    if let Some(id) = filter.project.map(|id| Uuid::from(id).to_string())
        && !titles.projects.contains_key(&id)
    {
        let (thing, command) = project::NAMES;
        return Err(Error::not_found(thing, &id, command));
    }
    let mut listed = Vec::new();
    for action in actions.actions {
        if filter.keeps(&action)? {
            let is_success = actions.success_ids.contains(&action.id);
            listed.push(ListedAction::new(action, is_success, &titles)?);
        }
    }
    Ok(ActionsView {
        from: filter.from,
        to: filter.to,
        actions: listed,
        filter,
    }
    .into())
}

/// Of all that an Action can link to.
struct Titles {
    projects: HashMap<String, String>,
    routines: HashMap<String, String>,
    neurobits: HashMap<String, String>,
    topics: HashMap<String, String>,
    people: HashMap<String, String>,
}

impl Titles {
    async fn read(server: &Server) -> Result<Self, Error> {
        let (mut neurobits, mut topics) = (server.knowledge(), server.knowledge());
        let (alignment, neurobits, topics, people) = tokio::try_join!(
            alignment::read(server),
            server.call(neurobits.list_neuro_bit_summaries(pb::ListNeuroBitSummariesRequest {})),
            server.call(topics.list_topics(pb::ListTopicsRequest {})),
            person::names(server),
        )?;
        Ok(Titles {
            projects: (alignment.projects.into_iter())
                .map(|project| (project.id, project.title))
                .collect(),
            routines: (alignment.routines.into_iter())
                .map(|routine| (routine.id, routine.title))
                .collect(),
            neurobits: (neurobits.neurobits.into_iter())
                .map(|neurobit| (neurobit.id, neurobit.title))
                .collect(),
            topics: (topics.topics.into_iter())
                .filter_map(|summary| summary.topic)
                .map(|topic| (topic.id, topic.title))
                .collect(),
            people,
        })
    }
}

#[derive(Debug, Serialize)]
struct ActionsView {
    #[serde(serialize_with = "iso_date")]
    from: NaiveDate,
    #[serde(serialize_with = "iso_date")]
    to: NaiveDate,
    /// By Do Date.
    actions: Vec<ListedAction>,
    #[serde(skip)]
    filter: Filter,
}

#[derive(Debug, Serialize)]
struct ListedAction {
    #[serde(flatten)]
    action: ActionView,
    /// Whether it is a success Action of its Do Date, also when it is done.
    starred: bool,
    project: Option<Titled>,
    routine: Option<Titled>,
    neurobit: Option<Titled>,
    /// The title is the Person's name.
    person: Option<Titled>,
    topics: Vec<Titled>,
}

impl ListedAction {
    fn new(action: pb::Action, starred: bool, titles: &Titles) -> Result<Self, Error> {
        Ok(ListedAction {
            project: linked(action.project_id.as_ref(), &titles.projects)?,
            routine: linked(action.routine_id.as_ref(), &titles.routines)?,
            neurobit: linked(action.neurobit_id.as_ref(), &titles.neurobits)?,
            person: linked(action.person_id.as_ref(), &titles.people)?,
            topics: (action.topic_ids.iter())
                .map(|id| titled(id, &titles.topics))
                .collect::<Result<_, _>>()?,
            starred,
            action: ActionView::new(action)?,
        })
    }

    /// Each with the word for what it is.
    fn links(&self) -> impl Iterator<Item = (&'static str, &Titled)> {
        [
            ("Project", &self.project),
            ("Routine", &self.routine),
            ("NeuroBit", &self.neurobit),
            ("Person", &self.person),
        ]
        .into_iter()
        .filter_map(|(kind, link)| link.as_ref().map(|link| (kind, link)))
        .chain(self.topics.iter().map(|topic| ("Topic", topic)))
    }
}

#[derive(Debug, Serialize)]
struct ShownView {
    action: ShownAction,
}

#[derive(Debug, Serialize)]
struct ShownAction {
    #[serde(flatten)]
    action: ListedAction,
    /// The days that passed with it open on them, before it moved on.
    passed_days: Vec<String>,
}

impl View for ShownView {
    fn text(&self) -> String {
        let ShownAction {
            action: listed,
            passed_days,
        } = &self.action;
        let action = &listed.action;
        let state = match (&action.completed_on, &action.dropped_on) {
            (Some(day), _) => format!("done on {day}"),
            (_, Some(day)) => format!("dropped on {day}"),
            (None, None) => "open".to_owned(),
        };
        let star = if listed.starred {
            ", ★ success Action"
        } else {
            ""
        };
        let mut text = format!(
            "{}\nId: {}\nState: {state}\nDo Date: {}{star}\n",
            OneLine(&action.title),
            action.id,
            action.do_date,
        );
        for (name, value) in [
            ("Time", &action.time),
            ("Deadline", &action.deadline),
            ("Waiting since", &action.waiting_since),
        ] {
            if let Some(value) = value {
                text += &format!("{name}: {value}\n");
            }
        }
        text += &format!("Priority: {}\n", action.priority);
        for (kind, link) in listed.links() {
            text += &format!("{kind}: {}  {}\n", link.id, OneLine(&link.title));
        }
        if !passed_days.is_empty() {
            text += &format!("Was planned for: {}\n", passed_days.join(", "));
        }
        if !action.note.is_empty() {
            text += &format!("\nNote\n{}\n", Paragraphs(&action.note));
        }
        text
    }
}

impl View for ActionsView {
    fn text(&self) -> String {
        if self.actions.is_empty() {
            let of = match self.filter.project {
                Some(_) => " of this Project",
                None => "",
            };
            let (from, to) = (self.from, self.to);
            return if self.filter.days_only {
                format!("No Actions{of} from {from} to {to}.")
            } else {
                format!("No open Actions{of}, and no others from {from} to {to}.")
            };
        }
        let mut text = String::new();
        for listed in &self.actions {
            let ListedAction {
                action, starred, ..
            } = listed;
            let star = if *starred { "★" } else { " " };
            let time = action.time.as_deref().unwrap_or("");
            write!(
                text,
                "{}  {}  {star} {:<9} {time:<5}  {}",
                action.id,
                action.do_date,
                action.priority,
                OneLine(&action.title)
            )
            .expect("a String takes every write");
            match action.state {
                State::Open => {}
                State::Done => text += "  [done]",
                State::Dropped => text += "  [dropped]",
            }
            if let Some(deadline) = &action.deadline {
                text += &format!("  [due {deadline}]");
            }
            if let Some(since) = &action.waiting_since {
                text += &format!("  [waiting since {since}]");
            }
            for (kind, link) in listed.links() {
                text += &format!("  [{kind}: {}]", OneLine(&link.title));
            }
            if !action.note.is_empty() {
                text += "  [note]";
            }
            text.push('\n');
        }
        text
    }
}
