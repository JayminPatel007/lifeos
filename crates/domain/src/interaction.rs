use chrono::NaiveDate;

use crate::{InteractionId, PersonId};

/// One time you were in touch with a Person: a date and a short note. It
/// belongs to its Person by id. It can be edited and is never deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interaction {
    id: InteractionId,
    person: PersonId,
    on: NaiveDate,
    note: String,
}

impl Interaction {
    /// The note is free text. It is trimmed and may be empty.
    pub fn new(id: InteractionId, person: PersonId, on: NaiveDate, note: &str) -> Self {
        Self {
            id,
            person,
            on,
            note: note.trim().to_owned(),
        }
    }

    pub fn id(&self) -> InteractionId {
        self.id
    }

    pub fn person(&self) -> PersonId {
        self.person
    }

    pub fn on(&self) -> NaiveDate {
        self.on
    }

    pub fn note(&self) -> &str {
        &self.note
    }

    /// Replaces the date and note. The Person never changes.
    pub fn edit(&mut self, on: NaiveDate, note: &str) {
        self.on = on;
        self.note = note.trim().to_owned();
    }
}
