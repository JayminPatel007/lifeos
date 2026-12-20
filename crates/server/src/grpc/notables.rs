use domain::{NotableEntry, NotableId, NotableItem, NotableKind, NotableNote, Year};
use proto::lifeos::v1 as pb;
use tonic::Status;
use uuid::Uuid;

use super::{format_date, invalid, parse_date, parse_uuid};
use crate::app::notables::{Notables, NotablesError};
use crate::db::notables::PgNotables;

type Zone = Notables<PgNotables>;

/// The Notable RPCs of `KnowledgeService`. Each takes the request message
/// and returns the response message, and `Knowledge` hands these RPCs to it.
pub struct NotableRpcs {
    zone: Zone,
}

impl NotableRpcs {
    pub fn new(zone: Zone) -> Self {
        NotableRpcs { zone }
    }

    pub async fn mark(
        &self,
        req: pb::MarkNotableRequest,
    ) -> Result<pb::MarkNotableResponse, Status> {
        let id = parse_notable_id(&req.id)?;
        let item = parse_item(req.item)?;
        let today = parse_date("today", &req.today)?;
        let note = parse_note(&req.note)?;
        let entry = self
            .zone
            .mark(id, item, today, note)
            .await
            .map_err(status)?;
        Ok(pb::MarkNotableResponse {
            notable: Some(to_proto(&entry)),
        })
    }

    pub async fn edit(
        &self,
        req: pb::EditNotableRequest,
    ) -> Result<pb::EditNotableResponse, Status> {
        let id = parse_notable_id(&req.id)?;
        let note = parse_note(&req.note)?;
        let entry = self.zone.edit(id, note).await.map_err(status)?;
        Ok(pb::EditNotableResponse {
            notable: Some(to_proto(&entry)),
        })
    }

    pub async fn unmark(
        &self,
        req: pb::UnmarkNotableRequest,
    ) -> Result<pb::UnmarkNotableResponse, Status> {
        let id = parse_notable_id(&req.id)?;
        self.zone.unmark(id).await.map_err(status)?;
        Ok(pb::UnmarkNotableResponse {})
    }

    pub async fn list(
        &self,
        req: pb::ListNotablesRequest,
    ) -> Result<pb::ListNotablesResponse, Status> {
        let year = req
            .year
            .map(Year::new)
            .transpose()
            .map_err(|e| invalid("year", e))?;
        let entries = self.zone.list(year).await.map_err(status)?;
        Ok(pb::ListNotablesResponse {
            notables: entries.iter().map(to_proto).collect(),
        })
    }
}

fn status(e: NotablesError) -> Status {
    match e {
        NotablesError::AlreadyExists(_) => Status::already_exists(format!("id: {e}")),
        NotablesError::NotFound(_) => Status::not_found(format!("id: {e}")),
        NotablesError::ItemTaken(_) => Status::already_exists(format!("item: {e}")),
        NotablesError::ItemNotFound(_) => Status::not_found(format!("item: {e}")),
        NotablesError::Storage(_) => {
            eprintln!("error: {e}");
            Status::internal("internal error")
        }
    }
}

fn parse_notable_id(raw: &str) -> Result<NotableId, Status> {
    parse_uuid("id", raw).map(NotableId::from)
}

fn parse_item(raw: Option<pb::NotableItem>) -> Result<NotableItem, Status> {
    let raw = raw.ok_or_else(|| invalid("item", "an item is required"))?;
    let kind = match pb::NotableKind::try_from(raw.kind) {
        Ok(pb::NotableKind::Action) => NotableKind::Action,
        Ok(pb::NotableKind::Goal) => NotableKind::Goal,
        Ok(pb::NotableKind::Project) => NotableKind::Project,
        Ok(pb::NotableKind::NeuroBit) => NotableKind::NeuroBit,
        Ok(pb::NotableKind::Person) => NotableKind::Person,
        Ok(pb::NotableKind::Unspecified) | Err(_) => {
            return Err(invalid(
                "item",
                format!("{} is not a NotableKind", raw.kind),
            ));
        }
    };
    Ok(NotableItem::of(kind, parse_uuid("item", &raw.id)?))
}

fn parse_note(raw: &str) -> Result<NotableNote, Status> {
    NotableNote::parse(raw).map_err(|e| invalid("note", e))
}

pub(super) fn kind_to_proto(kind: NotableKind) -> pb::NotableKind {
    match kind {
        NotableKind::Action => pb::NotableKind::Action,
        NotableKind::Goal => pb::NotableKind::Goal,
        NotableKind::Project => pb::NotableKind::Project,
        NotableKind::NeuroBit => pb::NotableKind::NeuroBit,
        NotableKind::Person => pb::NotableKind::Person,
    }
}

fn to_proto(entry: &NotableEntry) -> pb::Notable {
    let notable = &entry.notable;
    pb::Notable {
        id: Uuid::from(notable.id()).to_string(),
        item: Some(pb::NotableItem {
            kind: kind_to_proto(notable.item().kind()).into(),
            id: notable.item().id().to_string(),
        }),
        item_title: entry.title.clone(),
        marked_on: format_date(notable.marked_on()),
        note: notable.note().as_str().to_owned(),
    }
}
