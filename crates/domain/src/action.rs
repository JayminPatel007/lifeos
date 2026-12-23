use chrono::NaiveDate;

use crate::{ActionId, ProjectId, RoutineId, TimeOfDay, Title, TopicSet};

/// Declared in Focus Zone sort order, so the derived `Ord` is that order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Priority {
    Urgent,
    Scheduled,
    P1,
    P2,
    P3,
    P4,
    Quick,
    Reminder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionState {
    Open,
    Done {
        completed_on: NaiveDate,
    },
    /// Let go. It is not done and not to do.
    Dropped {
        dropped_on: NaiveDate,
    },
}

/// What an Action belongs to. It belongs to at most one thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionLink {
    None,
    Project(ProjectId),
    Routine(RoutineId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ActionError {
    #[error("a done Action cannot be moved or dropped")]
    AlreadyDone,
    #[error("a dropped Action cannot be moved")]
    Dropped,
}

#[derive(Debug, Clone)]
pub struct Action {
    id: ActionId,
    title: Title,
    do_date: NaiveDate,
    priority: Priority,
    state: ActionState,
    link: ActionLink,
    topics: TopicSet,
    time: Option<TimeOfDay>,
}

impl Action {
    /// A new Action is open and has no Topics and no time.
    pub fn create(
        id: ActionId,
        title: Title,
        do_date: NaiveDate,
        priority: Priority,
        link: ActionLink,
    ) -> Self {
        Self::restore(
            id,
            title,
            do_date,
            priority,
            ActionState::Open,
            link,
            TopicSet::empty(),
            None,
        )
    }

    /// Rebuilds a stored Action. Every combination of valid fields is a valid
    /// Action, including one completed before its Do Date.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: ActionId,
        title: Title,
        do_date: NaiveDate,
        priority: Priority,
        state: ActionState,
        link: ActionLink,
        topics: TopicSet,
        time: Option<TimeOfDay>,
    ) -> Self {
        Self {
            id,
            title,
            do_date,
            priority,
            state,
            link,
            topics,
            time,
        }
    }

    pub fn id(&self) -> ActionId {
        self.id
    }

    pub fn title(&self) -> &Title {
        &self.title
    }

    pub fn do_date(&self) -> NaiveDate {
        self.do_date
    }

    pub fn priority(&self) -> Priority {
        self.priority
    }

    pub fn state(&self) -> ActionState {
        self.state
    }

    pub fn link(&self) -> ActionLink {
        self.link
    }

    pub fn topics(&self) -> &TopicSet {
        &self.topics
    }

    pub fn time(&self) -> Option<TimeOfDay> {
        self.time
    }

    /// True when the Action belongs to `day`: its Do Date is `day`, and it was
    /// not dropped before `day` had passed. A day that has passed keeps the
    /// Actions it had, so dropping one later changes nothing there.
    pub fn is_on(&self, day: NaiveDate) -> bool {
        let is_gone =
            matches!(self.state, ActionState::Dropped { dropped_on } if dropped_on <= day);
        self.do_date == day && !is_gone
    }

    /// True when `other` carries the id, title, Do Date, priority and link
    /// that created `self`, so a create of `other` is a retry of that create.
    /// The state, the Topics and the time are not compared: a retry after
    /// one of them changed still matches.
    pub fn matches_creation(&self, other: &Action) -> bool {
        self.id == other.id
            && self.title == other.title
            && self.do_date == other.do_date
            && self.priority == other.priority
            && self.link == other.link
    }

    pub fn reschedule(&mut self, to: NaiveDate) -> Result<(), ActionError> {
        match self.state {
            ActionState::Open => {
                self.do_date = to;
                Ok(())
            }
            ActionState::Done { .. } => Err(ActionError::AlreadyDone),
            ActionState::Dropped { .. } => Err(ActionError::Dropped),
        }
    }

    /// A done Action keeps its first completion date. A dropped one that was
    /// done after all becomes done.
    pub fn complete(&mut self, on: NaiveDate) {
        if !matches!(self.state, ActionState::Done { .. }) {
            self.state = ActionState::Done { completed_on: on };
        }
    }

    /// Lets the Action go. A dropped one keeps the day it was first dropped.
    pub fn drop_on(&mut self, on: NaiveDate) -> Result<(), ActionError> {
        match self.state {
            ActionState::Open => {
                self.state = ActionState::Dropped { dropped_on: on };
                Ok(())
            }
            ActionState::Dropped { .. } => Ok(()),
            ActionState::Done { .. } => Err(ActionError::AlreadyDone),
        }
    }

    /// Makes a done or dropped Action open again with the Do Date it had.
    pub fn reopen(&mut self) {
        self.state = ActionState::Open;
    }

    /// Corrects the title, whatever the state.
    pub fn rename(&mut self, title: Title) {
        self.title = title;
    }

    /// Changes the priority, whatever the state.
    pub fn prioritize(&mut self, priority: Priority) {
        self.priority = priority;
    }

    /// Sets or clears the time of day, open or done. A move to another day
    /// keeps it.
    pub fn set_time(&mut self, time: Option<TimeOfDay>) {
        self.time = time;
    }

    /// Sets or clears what the Action belongs to, open or done.
    pub fn link_to(&mut self, link: ActionLink) {
        self.link = link;
    }

    /// Replaces the Topics, open or done. The Topics sit beside the link:
    /// an Action can have a Project and Topics.
    pub fn set_topics(&mut self, topics: TopicSet) {
        self.topics = topics;
    }
}
