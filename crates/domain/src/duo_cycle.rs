use chrono::NaiveDate;

use crate::{DuoCycleId, GoalId, Title, WeekStart};

/// One thing that would make a DuoCycle a success, optionally toward a Goal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuoPriority {
    pub title: Title,
    pub goal: Option<GoalId>,
    pub achieved: bool,
}

impl DuoPriority {
    /// True when both commit to the same thing: the same title and Goal.
    /// Whether it is achieved is not part of the commitment.
    fn same_commitment(&self, other: &DuoPriority) -> bool {
        let DuoPriority {
            title,
            goal,
            achieved: _,
        } = self;
        *title == other.title && *goal == other.goal
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DuoCycleError {
    #[error("a DuoCycle needs at least one priority")]
    Empty,
    #[error("a DuoCycle has at most {} priorities", DuoCycle::MAX_PRIORITIES)]
    TooMany,
    #[error("the priorities are locked once the DuoCycle's second week begins")]
    Locked,
    /// It has weeks that happened, and a review can look back on them.
    #[error("the DuoCycle has begun, so it can no longer be moved or removed")]
    Begun,
    /// A review looks back on all of its weeks.
    #[error("the DuoCycle is not over, so there is nothing to review yet")]
    NotOver,
    #[error("the DuoCycle has no priority {}", .index + 1)]
    IndexOutOfRange { index: usize },
}

/// Eight weeks from a Monday that commit to one to three priorities. The
/// priorities can change until the second week begins. After that only
/// whether each is achieved can change. Until its first day it can also move
/// to another Monday or be removed. `version` counts the changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuoCycle {
    id: DuoCycleId,
    start: WeekStart,
    priorities: Vec<DuoPriority>,
    version: i64,
}

impl DuoCycle {
    pub const WEEKS: usize = 8;
    pub const MAX_PRIORITIES: usize = 3;

    /// A new DuoCycle is at version 1.
    pub fn create(
        id: DuoCycleId,
        start: WeekStart,
        priorities: Vec<DuoPriority>,
    ) -> Result<Self, DuoCycleError> {
        Self::restore(id, start, priorities, 1)
    }

    pub fn restore(
        id: DuoCycleId,
        start: WeekStart,
        priorities: Vec<DuoPriority>,
        version: i64,
    ) -> Result<Self, DuoCycleError> {
        check_count(&priorities)?;
        Ok(Self {
            id,
            start,
            priorities,
            version,
        })
    }

    pub fn id(&self) -> DuoCycleId {
        self.id
    }

    pub fn start(&self) -> WeekStart {
        self.start
    }

    pub fn priorities(&self) -> &[DuoPriority] {
        &self.priorities
    }

    pub fn version(&self) -> i64 {
        self.version
    }

    pub fn weeks(&self) -> [WeekStart; Self::WEEKS] {
        std::array::from_fn(|i| self.start.plus_weeks(i as u32))
    }

    /// 1 for the first week, 8 for the last, and `None` outside the cycle.
    pub fn week_of(&self, day: NaiveDate) -> Option<u8> {
        let offset = (day - self.start.monday()).num_days();
        (0..7 * Self::WEEKS as i64)
            .contains(&offset)
            .then(|| (offset / 7 + 1) as u8)
    }

    pub fn contains(&self, day: NaiveDate) -> bool {
        self.week_of(day).is_some()
    }

    /// From the first day of week 2 on.
    pub fn is_locked(&self, today: NaiveDate) -> bool {
        today >= self.start.plus_weeks(1).monday()
    }

    /// Whether it can still move or be removed: only while all of it is ahead.
    pub fn check_ahead(&self, today: NaiveDate) -> Result<(), DuoCycleError> {
        if today >= self.start.monday() {
            return Err(DuoCycleError::Begun);
        }
        Ok(())
    }

    /// Whether it can be reviewed: only once all of it is past.
    pub fn check_over(&self, today: NaiveDate) -> Result<(), DuoCycleError> {
        if today < self.start.plus_weeks(Self::WEEKS as u32).monday() {
            return Err(DuoCycleError::NotOver);
        }
        Ok(())
    }

    /// True when `other` carries the id and start that created `self`, so a
    /// create of `other` is a retry of that create. The priorities are not
    /// compared: a retry after a save still matches.
    pub fn matches_creation(&self, other: &DuoCycle) -> bool {
        self.id == other.id && self.start == other.start
    }

    /// Replaces the priorities. Once locked, a list with the same titles and
    /// Goals in the same order is still accepted, so achieved flags travel in
    /// the same save. The version goes up by one only when something changed.
    pub fn set_priorities(
        &mut self,
        priorities: Vec<DuoPriority>,
        today: NaiveDate,
    ) -> Result<(), DuoCycleError> {
        self.replan(self.start, priorities, today)
    }

    /// Moves it to `start` and replaces the priorities, as one change. A
    /// DuoCycle that has begun keeps its start.
    pub fn replan(
        &mut self,
        start: WeekStart,
        priorities: Vec<DuoPriority>,
        today: NaiveDate,
    ) -> Result<(), DuoCycleError> {
        check_count(&priorities)?;
        if (self.start, &self.priorities) == (start, &priorities) {
            return Ok(());
        }
        if self.start != start {
            self.check_ahead(today)?;
        }
        let same_commitments = self.priorities.len() == priorities.len()
            && self
                .priorities
                .iter()
                .zip(&priorities)
                .all(|(old, new)| old.same_commitment(new));
        if !same_commitments && self.is_locked(today) {
            return Err(DuoCycleError::Locked);
        }
        (self.start, self.priorities) = (start, priorities);
        self.version += 1;
        Ok(())
    }

    /// Works when locked. Marking a priority as it already is changes nothing.
    pub fn mark_achieved(&mut self, index: usize, achieved: bool) -> Result<(), DuoCycleError> {
        let priority = self
            .priorities
            .get_mut(index)
            .ok_or(DuoCycleError::IndexOutOfRange { index })?;
        if priority.achieved != achieved {
            priority.achieved = achieved;
            self.version += 1;
        }
        Ok(())
    }
}

fn check_count(priorities: &[DuoPriority]) -> Result<(), DuoCycleError> {
    match priorities.len() {
        0 => Err(DuoCycleError::Empty),
        n if n > DuoCycle::MAX_PRIORITIES => Err(DuoCycleError::TooMany),
        _ => Ok(()),
    }
}
