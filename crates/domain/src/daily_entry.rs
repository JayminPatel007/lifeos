use chrono::NaiveDate;

use crate::{Action, ActionId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DailyEntryError {
    #[error("more than {} success Actions for one day", DailyEntry::MAX_SUCCESS)]
    TooMany,
    #[error("Action {} is on {do_date}, not on the entry's day", uuid::Uuid::from(*.action))]
    WrongDay {
        action: ActionId,
        do_date: NaiveDate,
    },
    #[error("Action {} was dropped", uuid::Uuid::from(*.0))]
    Dropped(ActionId),
    /// Only a stored entry can repeat a star. `star` keeps one.
    #[error("Action {} is starred twice", uuid::Uuid::from(*.0))]
    Repeated(ActionId),
}

/// What would make one day a success, and how the day went. There is one
/// per date. `version` counts the saves that changed something, so a date
/// that was never saved is empty at version 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyEntry {
    date: NaiveDate,
    success: Vec<ActionId>,
    reflection: String,
    version: i64,
}

impl DailyEntry {
    /// "One or two things, maybe three."
    pub const MAX_SUCCESS: usize = 3;

    pub fn empty(date: NaiveDate) -> Self {
        Self {
            date,
            success: Vec::new(),
            reflection: String::new(),
            version: 0,
        }
    }

    /// Rebuilds a stored entry. It cannot check the Do Dates, because it
    /// has only the ids.
    pub fn restore(
        date: NaiveDate,
        success: Vec<ActionId>,
        reflection: &str,
        version: i64,
    ) -> Result<Self, DailyEntryError> {
        if success.len() > Self::MAX_SUCCESS {
            return Err(DailyEntryError::TooMany);
        }
        for (index, id) in success.iter().enumerate() {
            if success[..index].contains(id) {
                return Err(DailyEntryError::Repeated(*id));
            }
        }
        Ok(Self {
            date,
            success,
            reflection: reflection.trim().to_owned(),
            version,
        })
    }

    pub fn date(&self) -> NaiveDate {
        self.date
    }

    /// The success Actions, in the order they were starred.
    pub fn success(&self) -> &[ActionId] {
        &self.success
    }

    pub fn reflection(&self) -> &str {
        &self.reflection
    }

    pub fn version(&self) -> i64 {
        self.version
    }

    /// Adds `action` as a success Action. It must be on this day, open or
    /// done. Starring a starred Action changes nothing.
    pub fn star(&mut self, action: &Action) -> Result<(), DailyEntryError> {
        if self.add(action)? {
            self.version += 1;
        }
        Ok(())
    }

    /// Stars `action` again in the `place` it had, 0 for the first. It gets no
    /// star when the day has no room left, or when it is not on this day.
    pub fn restore_star(&mut self, action: &Action, place: usize) {
        if self.add(action) == Ok(true) {
            self.success.pop();
            let place = place.min(self.success.len());
            self.success.insert(place, action.id());
            self.version += 1;
        }
    }

    pub fn unstar(&mut self, id: ActionId) {
        let before = self.success.len();
        self.success.retain(|starred| *starred != id);
        if self.success.len() != before {
            self.version += 1;
        }
    }

    /// Removes the star of an Action that was moved or dropped before this
    /// day had passed. A star only ever names an Action on the entry's day.
    pub fn unstar_if_gone(&mut self, action: &Action) {
        if !action.is_on(self.date) {
            self.unstar(action.id());
        }
    }

    /// The reflection is free text. It is trimmed and may be empty.
    pub fn reflect(&mut self, text: &str) {
        let text = text.trim();
        if self.reflection != text {
            self.reflection = text.to_owned();
            self.version += 1;
        }
    }

    /// Replaces the success Actions and the reflection together, as one
    /// save. `success` is in star order, and a repeated Action keeps its
    /// first place. The version goes up by one only when something changed.
    pub fn replace(&mut self, success: &[Action], reflection: &str) -> Result<(), DailyEntryError> {
        let mut next = Self::empty(self.date);
        for action in success {
            next.add(action)?;
        }
        let reflection = reflection.trim();
        if self.success != next.success || self.reflection != reflection {
            self.success = next.success;
            self.reflection = reflection.to_owned();
            self.version += 1;
        }
        Ok(())
    }

    /// Stars `action` without counting a version. True when it was not starred.
    fn add(&mut self, action: &Action) -> Result<bool, DailyEntryError> {
        if !action.is_on(self.date) {
            return Err(if action.do_date() == self.date {
                DailyEntryError::Dropped(action.id())
            } else {
                DailyEntryError::WrongDay {
                    action: action.id(),
                    do_date: action.do_date(),
                }
            });
        }
        if self.success.contains(&action.id()) {
            return Ok(false);
        }
        if self.success.len() == Self::MAX_SUCCESS {
            return Err(DailyEntryError::TooMany);
        }
        self.success.push(action.id());
        Ok(true)
    }
}
