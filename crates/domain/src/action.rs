use chrono::NaiveDate;

use crate::{ActionId, Title};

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
    Done { completed_on: NaiveDate },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ActionError {
    #[error("a done Action cannot be rescheduled")]
    AlreadyDone,
}

#[derive(Debug, Clone)]
pub struct Action {
    id: ActionId,
    title: Title,
    do_date: NaiveDate,
    priority: Priority,
    state: ActionState,
}

impl Action {
    pub fn create(id: ActionId, title: Title, do_date: NaiveDate, priority: Priority) -> Self {
        Self::restore(id, title, do_date, priority, ActionState::Open)
    }

    /// Rebuilds a stored Action. Every combination of valid fields is a valid
    /// Action, including one completed before its Do Date.
    pub fn restore(
        id: ActionId,
        title: Title,
        do_date: NaiveDate,
        priority: Priority,
        state: ActionState,
    ) -> Self {
        Self {
            id,
            title,
            do_date,
            priority,
            state,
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

    pub fn reschedule(&mut self, to: NaiveDate) -> Result<(), ActionError> {
        match self.state {
            ActionState::Open => {
                self.do_date = to;
                Ok(())
            }
            ActionState::Done { .. } => Err(ActionError::AlreadyDone),
        }
    }

    pub fn complete(&mut self, on: NaiveDate) {
        if self.state == ActionState::Open {
            self.state = ActionState::Done { completed_on: on };
        }
    }

    pub fn reopen(&mut self) {
        self.state = ActionState::Open;
    }
}
