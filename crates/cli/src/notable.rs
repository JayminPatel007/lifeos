use chrono::NaiveDate;
use clap::Subcommand;
use domain::{ActionId, GoalId, NeuroBitId, NotableId, NotableNote, PersonId, ProjectId};
use proto::lifeos::v1 as pb;
use serde::Serialize;
use uuid::Uuid;

use crate::args::parse_id;
use crate::error::Error;
use crate::id::{self, IdArg, IdOf};
use crate::server::Server;
use crate::text::OneLine;
use crate::view::{Answer, View};
use crate::words::Words;

const KINDS: Words<pb::NotableKind> = Words(&[
    ("action", pb::NotableKind::Action),
    ("goal", pb::NotableKind::Goal),
    ("project", pb::NotableKind::Project),
    ("neurobit", pb::NotableKind::NeuroBit),
    ("person", pb::NotableKind::Person),
]);

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum NotableCommand {
    /// List the Notables, newest first, with their one-line notes
    List {
        /// Only those marked in this year, such as 2027
        #[arg(long)]
        year: Option<i32>,
    },
    /// Mark something Notable today, because it mattered
    Mark {
        /// action, goal, project, neurobit, or person
        #[arg(value_parser = |raw: &str| KINDS.parse(raw))]
        kind: pb::NotableKind,
        /// The id of that Action, Goal, Project, NeuroBit, or Person
        #[arg(value_name = "ID")]
        item: IdArg<Uuid>,
        /// Why it mattered, in one line of up to 200 characters
        #[arg(long, value_name = "TEXT", value_parser = NotableNote::parse)]
        note: Option<NotableNote>,
        /// A UUID for the mark itself. A repeat with the same id and item adds nothing
        #[arg(long, value_name = "UUID", value_parser = parse_id::<NotableId>)]
        id: Option<NotableId>,
    },
    /// Change the note of a Notable
    Edit {
        /// The id of the mark, from `lifeos notable list`
        id: IdArg<NotableId>,
        /// Why it mattered, in one line of up to 200 characters. '' clears it
        #[arg(long, value_name = "TEXT", value_parser = NotableNote::parse)]
        note: NotableNote,
    },
    /// Remove a mark and its note. The item itself stays
    Unmark {
        /// The id of the mark, from `lifeos notable list`
        id: IdArg<NotableId>,
    },
}

fn id_kind(kind: pb::NotableKind) -> Result<id::Kind, Error> {
    Ok(match kind {
        pb::NotableKind::Action => ActionId::KIND,
        pb::NotableKind::Goal => GoalId::KIND,
        pb::NotableKind::Project => ProjectId::KIND,
        pb::NotableKind::NeuroBit => NeuroBitId::KIND,
        pb::NotableKind::Person => PersonId::KIND,
        pb::NotableKind::Unspecified => return Err(Error::usage("say what kind of thing it is")),
    })
}

impl NotableCommand {
    pub async fn run(self, server: &Server, today: NaiveDate) -> Result<Answer, Error> {
        match self {
            NotableCommand::List { year } => Ok(NotablesView {
                year,
                notables: (list(server, year).await?.into_iter())
                    .map(NotableEntry::new)
                    .collect::<Result<_, _>>()?,
            }
            .into()),
            NotableCommand::Mark {
                kind,
                item,
                note,
                id,
            } => {
                let item = item.whole_of(server, id_kind(kind)?).await?;
                let id = id.unwrap_or_else(NotableId::new);
                let request = pb::MarkNotableRequest {
                    id: Uuid::from(id).to_string(),
                    item: Some(pb::NotableItem {
                        kind: kind.into(),
                        id: item.to_string(),
                    }),
                    today: today.to_string(),
                    note: note.unwrap_or_default().as_str().to_owned(),
                };
                let reply = server
                    .call(server.knowledge().mark_notable(request))
                    .await
                    .map_err(|e| e.of_create("Notable", id))?;
                changed("Marked as Notable", reply.notable)
            }
            NotableCommand::Edit { id, note } => {
                let id = id.whole(server).await?;
                let request = pb::EditNotableRequest {
                    id: Uuid::from(id).to_string(),
                    note: note.as_str().to_owned(),
                };
                let reply = server
                    .call(server.knowledge().edit_notable(request))
                    .await?;
                changed("Saved the Notable", reply.notable)
            }
            NotableCommand::Unmark { id } => {
                let id = id.whole(server).await?;
                let id = Uuid::from(id).to_string();
                let unmarked = (list(server, None).await?.into_iter())
                    .find(|notable| notable.id == id)
                    .map(NotableEntry::new)
                    .transpose()?;
                let request = pb::UnmarkNotableRequest { id };
                server
                    .call(server.knowledge().unmark_notable(request))
                    .await?;
                Ok(UnmarkedView { unmarked }.into())
            }
        }
    }
}

async fn list(server: &Server, year: Option<i32>) -> Result<Vec<pb::Notable>, Error> {
    let request = pb::ListNotablesRequest { year };
    let reply = server
        .call(server.knowledge().list_notables(request))
        .await?;
    Ok(reply.notables)
}

fn changed(did: &'static str, notable: Option<pb::Notable>) -> Result<Answer, Error> {
    let notable = notable.ok_or_else(|| Error::unreadable("an answer without its Notable"))?;
    let notable = NotableEntry::new(notable)?;
    Ok(ChangedNotable { did, notable }.into())
}

#[derive(Debug, Serialize)]
struct NotablesView {
    /// `None` for every year.
    year: Option<i32>,
    notables: Vec<NotableEntry>,
}

#[derive(Debug, Serialize)]
struct NotableEntry {
    /// The id of the mark, and not of the item.
    id: String,
    item: NotableItem,
    marked_on: String,
    note: String,
}

#[derive(Debug, Serialize)]
struct NotableItem {
    kind: &'static str,
    id: String,
    title: String,
}

impl NotableEntry {
    fn new(notable: pb::Notable) -> Result<Self, Error> {
        let item = notable
            .item
            .ok_or_else(|| Error::unreadable("a Notable without its item"))?;
        Ok(NotableEntry {
            item: NotableItem {
                kind: KINDS.of(item.kind)?,
                id: item.id,
                title: notable.item_title,
            },
            id: notable.id,
            marked_on: notable.marked_on,
            note: notable.note,
        })
    }

    fn line(&self) -> String {
        let note = match self.note.as_str() {
            "" => String::new(),
            note => format!("  [{}]", OneLine(note)),
        };
        format!(
            "{}  {}  {:<8}  {}{note}\n",
            self.id,
            self.marked_on,
            self.item.kind,
            OneLine(&self.item.title)
        )
    }
}

impl View for NotablesView {
    fn text(&self) -> String {
        match (self.notables.is_empty(), self.year) {
            (true, Some(year)) => format!("No Notables in {year}."),
            (true, None) => "No Notables.".to_owned(),
            _ => self.notables.iter().map(NotableEntry::line).collect(),
        }
    }
}

#[derive(Debug, Serialize)]
struct ChangedNotable {
    #[serde(skip)]
    did: &'static str,
    notable: NotableEntry,
}

impl View for ChangedNotable {
    fn text(&self) -> String {
        format!("{}\n{}", self.did, self.notable.line())
    }
}

#[derive(Debug, Serialize)]
struct UnmarkedView {
    /// What the mark was, or `None` when no mark had the id.
    unmarked: Option<NotableEntry>,
}

impl View for UnmarkedView {
    fn text(&self) -> String {
        match &self.unmarked {
            Some(notable) => format!("Removed the mark\n{}", notable.line()),
            None => "No Notable has this id, so nothing changed. \
                     `lifeos notable list` has the ids of the marks."
                .to_owned(),
        }
    }
}
