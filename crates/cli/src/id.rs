//! What an argument names a thing by: its id, or the start of one, as in git.

use std::str::FromStr;

use domain::{
    ActionId, GoalId, IdStart, InteractionId, LifeAspirationId, NeuroBitId, NotableId, PersonId,
    ProjectId, RoutineId, TopicId, TrackerId,
};
use proto::lifeos::v1 as pb;
use uuid::Uuid;

use crate::date::parse_coming_day;
use crate::error::Error;
use crate::server::Server;
use crate::view::Titled;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdArg<T> {
    Whole(T),
    Start(IdStart),
}

/// The kind of thing that an id is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind {
    wire: pb::IdKind,
    /// The word for it in an answer.
    thing: &'static str,
    /// The word for it in a command.
    command: &'static str,
}

/// An id that says what it is of.
pub trait IdOf: From<Uuid> {
    const KIND: Kind;
}

macro_rules! id_of {
    ($id:ident, $wire:ident, $thing:literal, $command:literal) => {
        impl IdOf for $id {
            const KIND: Kind = Kind {
                wire: pb::IdKind::$wire,
                thing: $thing,
                command: $command,
            };
        }
    };
}

id_of!(ActionId, Action, "Action", "action");
id_of!(
    LifeAspirationId,
    LifeAspiration,
    "Life Aspiration",
    "aspiration"
);
id_of!(GoalId, Goal, "Goal", "goal");
id_of!(ProjectId, Project, "Project", "project");
id_of!(RoutineId, Routine, "Routine", "routine");
id_of!(TopicId, Topic, "Topic", "topic");
id_of!(NeuroBitId, NeuroBit, "NeuroBit", "neurobit");
id_of!(PersonId, Person, "Person", "person");
id_of!(InteractionId, Interaction, "interaction", "interaction");
id_of!(NotableId, Notable, "Notable", "notable");
id_of!(TrackerId, Tracker, "Tracker", "tracker");

impl<T: From<Uuid>> FromStr for IdArg<T> {
    type Err = String;

    fn from_str(raw: &str) -> Result<Self, String> {
        if let Ok(id) = Uuid::parse_str(raw) {
            return Ok(IdArg::Whole(id.into()));
        }
        IdStart::parse(raw).map(IdArg::Start).map_err(|_| {
            if parse_coming_day(raw).is_ok() {
                return "this is a day, and not an id. A day needs its flag, such as --to or --on"
                    .to_owned();
            }
            format!(
                "use an id, or at least its first {} characters, such as 0198b1c2. The list \
                 commands print them, and `lifeos search` finds one by a word",
                IdStart::MIN_DIGITS
            )
        })
    }
}

impl<T: IdOf> IdArg<T> {
    /// The one id that it names. A start needs a call to the server.
    pub async fn whole(self, server: &Server) -> Result<T, Error> {
        match self {
            IdArg::Whole(id) => Ok(id),
            IdArg::Start(start) => find(server, T::KIND, start).await.map(T::from),
        }
    }
}

impl IdArg<Uuid> {
    /// `whole` for an argument whose kind is another argument.
    pub async fn whole_of(self, server: &Server, kind: Kind) -> Result<Uuid, Error> {
        match self {
            IdArg::Whole(id) => Ok(id),
            IdArg::Start(start) => find(server, kind, start).await,
        }
    }
}

/// `IdArg::whole` for an argument that can be left out.
pub async fn whole<T: IdOf>(server: &Server, arg: Option<IdArg<T>>) -> Result<Option<T>, Error> {
    match arg {
        Some(arg) => arg.whole(server).await.map(Some),
        None => Ok(None),
    }
}

/// `IdArg::whole` for an argument that can be repeated.
pub async fn all_whole<T: IdOf>(server: &Server, args: Vec<IdArg<T>>) -> Result<Vec<T>, Error> {
    let mut ids = Vec::with_capacity(args.len());
    for arg in args {
        ids.push(arg.whole(server).await?);
    }
    Ok(ids)
}

async fn find(server: &Server, kind: Kind, start: IdStart) -> Result<Uuid, Error> {
    let request = pb::FindByIdStartRequest {
        start: start.to_string(),
        kind: kind.wire.into(),
    };
    let found = server
        .call(server.search().find_by_id_start(request))
        .await?;
    match found.matches.as_slice() {
        [] => Err(Error::no_id_starts_with(
            kind.thing,
            &start.to_string(),
            kind.command,
        )),
        [one] => Uuid::parse_str(&one.id).map_err(|_| Error::unreadable("an id it cannot have")),
        _ => Err(Error::Ambiguous {
            thing: kind.thing,
            start: start.to_string(),
            matches: (found.matches.into_iter())
                .map(|found| Titled {
                    id: found.id,
                    title: found.title,
                })
                .collect(),
            more: found.more,
        }),
    }
}
