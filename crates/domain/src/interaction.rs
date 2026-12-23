use chrono::NaiveDate;

use crate::{InteractionId, PersonId, TopicSet};

/// One time you were in touch with a Person: a date, a short note, and the
/// Topics you talked about. It belongs to its Person by id. It can be edited
/// and is never deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interaction {
    id: InteractionId,
    person: PersonId,
    on: NaiveDate,
    note: String,
    topics: TopicSet,
}

impl Interaction {
    /// The note is free text. It is trimmed and may be empty.
    pub fn new(
        id: InteractionId,
        person: PersonId,
        on: NaiveDate,
        note: &str,
        topics: TopicSet,
    ) -> Self {
        Self {
            id,
            person,
            on,
            note: note.trim().to_owned(),
            topics,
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

    pub fn topics(&self) -> &TopicSet {
        &self.topics
    }

    /// Replaces the date, note, and Topics. The Person never changes.
    pub fn edit(&mut self, on: NaiveDate, note: &str, topics: TopicSet) {
        self.on = on;
        self.note = note.trim().to_owned();
        self.topics = topics;
    }
}
