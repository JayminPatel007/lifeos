use chrono::NaiveDate;

use crate::{Action, ActionId, ActionLink, GoalId, Priority, RoutineId, Title};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoutineStatus {
    Active,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RoutineError {
    #[error("a Paused Routine makes no Actions")]
    Paused,
}

/// A behavior you repeat under a Goal. Each time you do it is an Action.
#[derive(Debug, Clone)]
pub struct Routine {
    id: RoutineId,
    goal: GoalId,
    title: Title,
    status: RoutineStatus,
}

impl Routine {
    pub fn create(id: RoutineId, goal: GoalId, title: Title) -> Self {
        Self::restore(id, goal, title, RoutineStatus::Active)
    }

    pub fn restore(id: RoutineId, goal: GoalId, title: Title, status: RoutineStatus) -> Self {
        Self {
            id,
            goal,
            title,
            status,
        }
    }

    pub fn id(&self) -> RoutineId {
        self.id
    }

    pub fn goal(&self) -> GoalId {
        self.goal
    }

    pub fn title(&self) -> &Title {
        &self.title
    }

    pub fn status(&self) -> RoutineStatus {
        self.status
    }

    /// True when `other` carries the id, Goal and title that created `self`,
    /// so a create of `other` is a retry of that create. The status is not
    /// compared: a retry after a pause still matches.
    pub fn matches_creation(&self, other: &Routine) -> bool {
        self.id == other.id && self.goal == other.goal && self.title == other.title
    }

    /// Pausing a Paused Routine changes nothing.
    pub fn pause(&mut self) {
        self.status = RoutineStatus::Paused;
    }

    /// Resuming an Active Routine changes nothing.
    pub fn resume(&mut self) {
        self.status = RoutineStatus::Active;
    }

    /// Today's Action for this Routine: its title, due `today`, and linked to it.
    pub fn action_for(
        &self,
        id: ActionId,
        today: NaiveDate,
        priority: Priority,
    ) -> Result<Action, RoutineError> {
        match self.status {
            RoutineStatus::Active => Ok(Action::create(
                id,
                self.title.clone(),
                today,
                priority,
                ActionLink::Routine(self.id),
            )),
            RoutineStatus::Paused => Err(RoutineError::Paused),
        }
    }
}
