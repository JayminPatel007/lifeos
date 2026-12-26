use chrono::NaiveDate;

use crate::{Decimal, GoalId, LifeAspirationId, Title, TopicSet, Tracker, TrackerId, TrackerKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GoalStatus {
    NotStarted,
    Active,
    Completed,
    Dropped,
}

impl GoalStatus {
    pub const ALL: [GoalStatus; 4] = [
        GoalStatus::NotStarted,
        GoalStatus::Active,
        GoalStatus::Completed,
        GoalStatus::Dropped,
    ];

    /// The statuses a Goal in this status can change to, in `ALL` order.
    pub fn allowed_next(self) -> impl DoubleEndedIterator<Item = GoalStatus> {
        Self::ALL.into_iter().filter(move |to| self.can_become(*to))
    }

    /// Completed or Dropped, so there is nothing left to do for it.
    pub fn is_over(self) -> bool {
        matches!(self, GoalStatus::Completed | GoalStatus::Dropped)
    }

    /// The one table of status changes. Completed and Dropped Goals reopen
    /// as Active. Nothing returns to NotStarted, except by `Goal::take_back_drop`.
    fn can_become(self, to: GoalStatus) -> bool {
        use GoalStatus::*;
        matches!(
            (self, to),
            (NotStarted, Active | Dropped)
                | (Active, Completed | Dropped)
                | (Completed | Dropped, Active)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum GoalError {
    #[error("a {from:?} Goal cannot become {to:?}")]
    InvalidTransition { from: GoalStatus, to: GoalStatus },
    #[error("a {0:?} Goal cannot be dropped, so no drop of one can be taken back")]
    NeverDropped(GoalStatus),
    #[error("a Goal cannot start after its target")]
    StartsAfterTarget,
    #[error("a {0:?} Goal has started, so its start cannot change")]
    AlreadyStarted(GoalStatus),
}

/// What measures a Goal: a Tracker, and perhaps the number it has to reach,
/// such as 20 of the Tracker "Beta users". Its latest value counts toward it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GoalMeasure {
    tracker: TrackerId,
    reach: Option<Decimal>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum GoalMeasureError {
    #[error("only a Number Tracker can have a number to reach")]
    NotANumber,
    #[error("this Tracker allows {allowed} decimal places")]
    TooManyDecimals { allowed: u8 },
}

impl GoalMeasure {
    /// A Tracker never changes its kind, so this holds for good.
    pub fn new(tracker: &Tracker, reach: Option<Decimal>) -> Result<Self, GoalMeasureError> {
        match (tracker.kind(), reach) {
            (TrackerKind::Number { decimals, .. }, Some(reach))
                if reach.places() > decimals.get() =>
            {
                Err(GoalMeasureError::TooManyDecimals {
                    allowed: decimals.get(),
                })
            }
            (TrackerKind::Scale | TrackerKind::YesNo, Some(_)) => Err(GoalMeasureError::NotANumber),
            _ => Ok(Self::restore(tracker.id(), reach)),
        }
    }

    /// For storage, which holds only what `new` made.
    pub fn restore(tracker: TrackerId, reach: Option<Decimal>) -> Self {
        Self { tracker, reach }
    }

    pub fn tracker(&self) -> TrackerId {
        self.tracker
    }

    pub fn reach(&self) -> Option<Decimal> {
        self.reach
    }
}

#[derive(Debug, Clone)]
pub struct Goal {
    id: GoalId,
    aspiration: LifeAspirationId,
    title: Title,
    target: NaiveDate,
    status: GoalStatus,
    topics: TopicSet,
    created_on: NaiveDate,
    measure: Option<GoalMeasure>,
    /// The day it becomes Active by itself. It stays after that day, for what
    /// a Routine still has to catch up with.
    starts_on: Option<NaiveDate>,
    /// Only a Dropped Goal has one, and not one that was dropped before
    /// LifeOS kept the day.
    dropped_on: Option<NaiveDate>,
}

impl Goal {
    /// A new Goal is NotStarted and has no start, no Topics, and no Tracker.
    pub fn create(
        id: GoalId,
        aspiration: LifeAspirationId,
        title: Title,
        target: NaiveDate,
        created_on: NaiveDate,
    ) -> Self {
        Self::restore(
            id,
            aspiration,
            title,
            target,
            GoalStatus::NotStarted,
            TopicSet::empty(),
            created_on,
            None,
            None,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: GoalId,
        aspiration: LifeAspirationId,
        title: Title,
        target: NaiveDate,
        status: GoalStatus,
        topics: TopicSet,
        created_on: NaiveDate,
        measure: Option<GoalMeasure>,
        starts_on: Option<NaiveDate>,
        dropped_on: Option<NaiveDate>,
    ) -> Self {
        Self {
            id,
            aspiration,
            title,
            target,
            status,
            topics,
            created_on,
            measure,
            starts_on,
            dropped_on,
        }
    }

    pub fn id(&self) -> GoalId {
        self.id
    }

    pub fn aspiration(&self) -> LifeAspirationId {
        self.aspiration
    }

    pub fn title(&self) -> &Title {
        &self.title
    }

    pub fn target(&self) -> NaiveDate {
        self.target
    }

    pub fn status(&self) -> GoalStatus {
        self.status
    }

    pub fn topics(&self) -> &TopicSet {
        &self.topics
    }

    pub fn created_on(&self) -> NaiveDate {
        self.created_on
    }

    /// What measures the Goal, if it names a Tracker.
    pub fn measure(&self) -> Option<GoalMeasure> {
        self.measure
    }

    pub fn starts_on(&self) -> Option<NaiveDate> {
        self.starts_on
    }

    pub fn dropped_on(&self) -> Option<NaiveDate> {
        self.dropped_on
    }

    /// The day that places a Goal that is over in a year: the day it was
    /// dropped, or its target when that is all there is to go by.
    pub fn ended_on(&self) -> NaiveDate {
        self.dropped_on.unwrap_or(self.target)
    }

    /// True when `other` carries the id, aspiration, title and target that
    /// created `self`, so a create of `other` is a retry of that create. The
    /// status, the start, the Topics, and the Tracker are not compared: a retry
    /// after one of them changed still matches. Neither is the day, so a retry after midnight does too.
    pub fn matches_creation(&self, other: &Goal) -> bool {
        self.id == other.id
            && self.aspiration == other.aspiration
            && self.title == other.title
            && self.target == other.target
    }

    /// Moving to the current status succeeds and changes nothing, so a retry lands once.
    /// A Goal that you activate begins now, whatever start it had.
    pub fn change_status(&mut self, to: GoalStatus) -> Result<(), GoalError> {
        if self.status != to && !self.status.can_become(to) {
            return Err(GoalError::InvalidTransition {
                from: self.status,
                to,
            });
        }
        if self.status != to && to == GoalStatus::Active {
            self.starts_on = None;
        }
        if to != GoalStatus::Dropped {
            self.dropped_on = None;
        }
        self.status = to;
        Ok(())
    }

    /// Lets the Goal go on the day `on`. A Dropped one keeps the day it has.
    pub fn drop_on(&mut self, on: NaiveDate) -> Result<(), GoalError> {
        let before = self.status;
        self.change_status(GoalStatus::Dropped)?;
        if before != GoalStatus::Dropped {
            self.dropped_on = Some(on);
        }
        Ok(())
    }

    /// Becomes Active when it is NotStarted and its start has come by `today`.
    /// Returns whether it did.
    pub fn begin(&mut self, today: NaiveDate) -> bool {
        let is_due = self.status == GoalStatus::NotStarted
            && self.starts_on.is_some_and(|start| start <= today);
        if is_due {
            self.status = GoalStatus::Active;
        }
        is_due
    }

    /// Sets the day it becomes Active by itself, or none. That day may have
    /// come already. Only a NotStarted Goal can get another one.
    pub fn start_on(&mut self, start: Option<NaiveDate>) -> Result<(), GoalError> {
        if start == self.starts_on {
            return Ok(());
        }
        if self.status != GoalStatus::NotStarted {
            return Err(GoalError::AlreadyStarted(self.status));
        }
        if start.is_some_and(|start| start > self.target) {
            return Err(GoalError::StartsAfterTarget);
        }
        self.starts_on = start;
        Ok(())
    }

    /// Undoes a drop, so that the Goal is again what it was `before`. That can
    /// be NotStarted. A Goal that is no longer Dropped stays as it is.
    pub fn take_back_drop(&mut self, before: GoalStatus) -> Result<(), GoalError> {
        if !before.can_become(GoalStatus::Dropped) {
            return Err(GoalError::NeverDropped(before));
        }
        if self.status == GoalStatus::Dropped {
            self.status = before;
            self.dropped_on = None;
        }
        Ok(())
    }

    /// Corrects what the Goal says, which Life Aspiration it serves, and when
    /// it starts, as `start_on` does. An edit that is refused changes nothing.
    pub fn edit(
        &mut self,
        aspiration: LifeAspirationId,
        title: Title,
        target: NaiveDate,
        starts_on: Option<NaiveDate>,
    ) -> Result<(), GoalError> {
        let mut edited = self.clone();
        (edited.aspiration, edited.title, edited.target) = (aspiration, title, target);
        edited.start_on(starts_on)?;
        if edited.starts_on.is_some_and(|start| start > target) {
            return Err(GoalError::StartsAfterTarget);
        }
        *self = edited;
        Ok(())
    }

    /// Replaces the Topics, whatever the status.
    pub fn set_topics(&mut self, topics: TopicSet) {
        self.topics = topics;
    }

    /// Names what measures the Goal, or nothing, whatever the status.
    pub fn measure_by(&mut self, measure: Option<GoalMeasure>) {
        self.measure = measure;
    }
}
