use chrono::NaiveDate;

use crate::{Action, ActionId, ActionLink, GoalId, Priority, RoutineId, Title, Weekdays};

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
    weekdays: Weekdays,
    /// The last day the Routine put itself on the list.
    planned_through: Option<NaiveDate>,
}

impl Routine {
    pub fn create(id: RoutineId, goal: GoalId, title: Title, weekdays: Weekdays) -> Self {
        Self::restore(id, goal, title, RoutineStatus::Active, weekdays, None)
    }

    pub fn restore(
        id: RoutineId,
        goal: GoalId,
        title: Title,
        status: RoutineStatus,
        weekdays: Weekdays,
        planned_through: Option<NaiveDate>,
    ) -> Self {
        Self {
            id,
            goal,
            title,
            status,
            weekdays,
            planned_through,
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

    /// The days it puts itself on the day's list. With none, each Action is
    /// added by hand.
    pub fn weekdays(&self) -> Weekdays {
        self.weekdays
    }

    pub fn planned_through(&self) -> Option<NaiveDate> {
        self.planned_through
    }

    /// True when `other` carries the id, Goal, title and days that created
    /// `self`, so a create of `other` is a retry of that create. The status
    /// is not compared: a retry after a pause still matches.
    pub fn matches_creation(&self, other: &Routine) -> bool {
        self.id == other.id
            && self.goal == other.goal
            && self.title == other.title
            && self.weekdays == other.weekdays
    }

    /// Changes what the coming Actions are called and the days they come on.
    /// Actions that are already on a list stay as they are.
    pub fn edit(&mut self, title: Title, weekdays: Weekdays) {
        self.title = title;
        self.weekdays = weekdays;
    }

    /// The Action to put on the list of `today`, once per day: moving that
    /// Action to another day, or dropping it, does not bring it back. A day that passed
    /// without a call is skipped, so missed days never pile up.
    pub fn plan(&mut self, id: ActionId, today: NaiveDate) -> Option<Action> {
        let is_planned = self.planned_through.is_some_and(|day| day >= today);
        if is_planned || !self.weekdays.include(today) {
            return None;
        }
        let action = self.action_for(id, today, Priority::P2).ok()?;
        self.planned_through = Some(today);
        Some(action)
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
