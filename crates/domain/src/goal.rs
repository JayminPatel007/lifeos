use chrono::NaiveDate;

use crate::{GoalId, LifeAspirationId, Title, TopicSet};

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

    /// The one table of status changes. Completed and Dropped Goals reopen
    /// as Active. Nothing returns to NotStarted.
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
}

impl Goal {
    /// A new Goal is NotStarted and has no Topics.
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
        )
    }

    pub fn restore(
        id: GoalId,
        aspiration: LifeAspirationId,
        title: Title,
        target: NaiveDate,
        status: GoalStatus,
        topics: TopicSet,
        created_on: NaiveDate,
    ) -> Self {
        Self {
            id,
            aspiration,
            title,
            target,
            status,
            topics,
            created_on,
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

    /// True when `other` carries the id, aspiration, title and target that
    /// created `self`, so a create of `other` is a retry of that create. The
    /// status and the Topics are not compared: a retry after either changed
    /// still matches. Neither is the day, so a retry after midnight does too.
    pub fn matches_creation(&self, other: &Goal) -> bool {
        self.id == other.id
            && self.aspiration == other.aspiration
            && self.title == other.title
            && self.target == other.target
    }

    /// Moving to the current status succeeds and changes nothing, so a retry lands once.
    pub fn change_status(&mut self, to: GoalStatus) -> Result<(), GoalError> {
        if self.status != to && !self.status.can_become(to) {
            return Err(GoalError::InvalidTransition {
                from: self.status,
                to,
            });
        }
        self.status = to;
        Ok(())
    }

    /// Corrects what the Goal says and which Life Aspiration it serves,
    /// whatever the status.
    pub fn edit(&mut self, aspiration: LifeAspirationId, title: Title, target: NaiveDate) {
        self.aspiration = aspiration;
        self.title = title;
        self.target = target;
    }

    /// Replaces the Topics, whatever the status.
    pub fn set_topics(&mut self, topics: TopicSet) {
        self.topics = topics;
    }
}
