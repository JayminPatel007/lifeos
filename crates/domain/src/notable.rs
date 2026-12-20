use chrono::NaiveDate;
use uuid::Uuid;

use crate::{ActionId, GoalId, NeuroBitId, NotableId, PersonId, ProjectId, Year};

/// The kinds of item that can be Notable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NotableKind {
    Action,
    Goal,
    Project,
    NeuroBit,
    Person,
}

impl NotableKind {
    pub const ALL: [NotableKind; 5] = [
        NotableKind::Action,
        NotableKind::Goal,
        NotableKind::Project,
        NotableKind::NeuroBit,
        NotableKind::Person,
    ];
}

/// The one item a Notable marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotableItem {
    Action(ActionId),
    Goal(GoalId),
    Project(ProjectId),
    NeuroBit(NeuroBitId),
    Person(PersonId),
}

impl NotableItem {
    pub fn of(kind: NotableKind, id: Uuid) -> Self {
        match kind {
            NotableKind::Action => NotableItem::Action(id.into()),
            NotableKind::Goal => NotableItem::Goal(id.into()),
            NotableKind::Project => NotableItem::Project(id.into()),
            NotableKind::NeuroBit => NotableItem::NeuroBit(id.into()),
            NotableKind::Person => NotableItem::Person(id.into()),
        }
    }

    pub fn kind(self) -> NotableKind {
        match self {
            NotableItem::Action(_) => NotableKind::Action,
            NotableItem::Goal(_) => NotableKind::Goal,
            NotableItem::Project(_) => NotableKind::Project,
            NotableItem::NeuroBit(_) => NotableKind::NeuroBit,
            NotableItem::Person(_) => NotableKind::Person,
        }
    }

    pub fn id(self) -> Uuid {
        match self {
            NotableItem::Action(id) => id.into(),
            NotableItem::Goal(id) => id.into(),
            NotableItem::Project(id) => id.into(),
            NotableItem::NeuroBit(id) => id.into(),
            NotableItem::Person(id) => id.into(),
        }
    }
}

/// Why an item mattered: one line, trimmed, at most 200 characters, and
/// possibly empty.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct NotableNote(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotableNoteError {
    #[error("a note is one line")]
    MultiLine,
    #[error("a note is longer than {} characters", NotableNote::MAX_CHARS)]
    TooLong,
}

impl NotableNote {
    pub const MAX_CHARS: usize = 200;

    /// Trims surrounding whitespace, so a trailing newline is fine. A line
    /// break inside is refused rather than joined, so the note stays as
    /// written.
    pub fn parse(raw: &str) -> Result<Self, NotableNoteError> {
        let trimmed = raw.trim();
        if trimmed.contains(['\n', '\r']) {
            return Err(NotableNoteError::MultiLine);
        }
        if trimmed.chars().count() > Self::MAX_CHARS {
            return Err(NotableNoteError::TooLong);
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// An item marked Notable on a day. It belongs to that day's year's
/// Remembrance. An item has at most one Notable, which the store enforces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notable {
    id: NotableId,
    item: NotableItem,
    marked_on: NaiveDate,
    note: NotableNote,
}

impl Notable {
    pub fn new(id: NotableId, item: NotableItem, marked_on: NaiveDate, note: NotableNote) -> Self {
        Self {
            id,
            item,
            marked_on,
            note,
        }
    }

    pub fn id(&self) -> NotableId {
        self.id
    }

    pub fn item(&self) -> NotableItem {
        self.item
    }

    pub fn marked_on(&self) -> NaiveDate {
        self.marked_on
    }

    pub fn note(&self) -> &NotableNote {
        &self.note
    }

    /// The year of the day it was marked.
    pub fn year(&self) -> Year {
        Year::of(self.marked_on)
    }

    /// The item and the day never change. Marking again later means
    /// unmarking first.
    pub fn edit_note(&mut self, note: NotableNote) {
        self.note = note;
    }
}

/// A Notable and its item's title (a Person's name), as Remembrance lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotableEntry {
    pub notable: Notable,
    pub title: String,
}
