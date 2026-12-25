use crate::{DuoCycleId, ReflectionText};

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DuoCycleReviewError {
    #[error("the DuoCycle review is complete; reopen it to change it")]
    Completed,
}

/// The review of one DuoCycle that is over: its notes and whether it is
/// complete. See `DuoCycle::check_over` for when it can be written. Apart from
/// the DuoCycle, because its priorities can still turn out achieved while
/// someone writes. A complete review refuses changes until it is reopened.
/// `version` counts the saves that changed something, so a DuoCycle that was
/// never reviewed has an empty one at version 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuoCycleReview {
    cycle: DuoCycleId,
    notes: ReflectionText,
    completed: bool,
    version: i64,
}

impl DuoCycleReview {
    pub fn empty(cycle: DuoCycleId) -> Self {
        Self::restore(cycle, ReflectionText::default(), false, 0)
    }

    pub fn restore(
        cycle: DuoCycleId,
        notes: ReflectionText,
        completed: bool,
        version: i64,
    ) -> Self {
        Self {
            cycle,
            notes,
            completed,
            version,
        }
    }

    pub fn cycle(&self) -> DuoCycleId {
        self.cycle
    }

    pub fn notes(&self) -> &ReflectionText {
        &self.notes
    }

    pub fn completed(&self) -> bool {
        self.completed
    }

    pub fn version(&self) -> i64 {
        self.version
    }

    /// Makes the review match one save, like `WeeklyReview::replace`: a save
    /// that changes the notes of a complete review without reopening it fails
    /// and changes nothing. The version goes up by one only when something
    /// changed.
    pub fn replace(
        &mut self,
        notes: ReflectionText,
        completed: bool,
    ) -> Result<(), DuoCycleReviewError> {
        if self.notes == notes && self.completed == completed {
            return Ok(());
        }
        if self.notes != notes && self.completed && completed {
            return Err(DuoCycleReviewError::Completed);
        }
        (self.notes, self.completed) = (notes, completed);
        self.version += 1;
        Ok(())
    }
}
