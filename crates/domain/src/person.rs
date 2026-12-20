use std::cmp::Reverse;

use crate::{Interaction, PersonId, TopicSet};

/// A Person's name: trimmed, 1 to 80 characters. Two people may share one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PersonName(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PersonNameError {
    #[error("a name is required")]
    Empty,
    #[error("a name is longer than {} characters", PersonName::MAX_CHARS)]
    TooLong,
}

impl PersonName {
    pub const MAX_CHARS: usize = 80;

    /// Trims surrounding whitespace, then checks the length in characters, not bytes.
    pub fn parse(raw: &str) -> Result<Self, PersonNameError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(PersonNameError::Empty);
        }
        if trimmed.chars().count() > Self::MAX_CHARS {
            return Err(PersonNameError::TooLong);
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Someone you keep in touch with. Their interactions are aggregates of
/// their own, so a Person stays small however long the history grows.
/// `version` counts the changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    id: PersonId,
    name: PersonName,
    note: String,
    topics: TopicSet,
    version: i64,
}

impl Person {
    /// A new Person is at version 1. The note is free text. It is trimmed
    /// and may be empty.
    pub fn create(id: PersonId, name: PersonName, note: &str, topics: TopicSet) -> Self {
        Self::restore(id, name, note, topics, 1)
    }

    pub fn restore(
        id: PersonId,
        name: PersonName,
        note: &str,
        topics: TopicSet,
        version: i64,
    ) -> Self {
        Self {
            id,
            name,
            note: note.trim().to_owned(),
            topics,
            version,
        }
    }

    pub fn id(&self) -> PersonId {
        self.id
    }

    pub fn name(&self) -> &PersonName {
        &self.name
    }

    pub fn note(&self) -> &str {
        &self.note
    }

    pub fn topics(&self) -> &TopicSet {
        &self.topics
    }

    pub fn version(&self) -> i64 {
        self.version
    }

    /// True when `other` has the id and fields of `self`, so a create of
    /// `other` is a retry of the create that stored `self`. The version is
    /// not compared.
    pub fn matches_creation(&self, other: &Person) -> bool {
        self.id == other.id
            && self.name == other.name
            && self.note == other.note
            && self.topics == other.topics
    }

    /// Replaces the name, note, and Topics together. The version goes up by
    /// one only when something changed, so saving the same fields is a no-op.
    pub fn edit(&mut self, name: PersonName, note: &str, topics: TopicSet) {
        let note = note.trim();
        if self.name != name || self.note != note || self.topics != topics {
            self.name = name;
            self.note = note.to_owned();
            self.topics = topics;
            self.version += 1;
        }
    }
}

/// A Person with their interactions, newest first, computed on every read.
#[derive(Debug, Clone)]
pub struct PersonPage {
    pub person: Person,
    /// By date, newest first, then the one added later first.
    pub interactions: Vec<Interaction>,
}

impl PersonPage {
    pub fn build(person: Person, interactions: impl IntoIterator<Item = Interaction>) -> Self {
        let mut interactions: Vec<Interaction> = interactions.into_iter().collect();
        interactions.sort_by_key(|i| (Reverse(i.on()), Reverse(i.id())));
        Self {
            person,
            interactions,
        }
    }
}
