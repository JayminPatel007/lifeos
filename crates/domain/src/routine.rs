use chrono::NaiveDate;

use crate::{
    Action, ActionId, ActionLink, Activity, Goal, GoalId, GoalStatus, Priority, RoutineDays,
    RoutineId, Title,
};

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
    days: RoutineDays,
    /// It brings nothing before this day.
    starts_on: Option<NaiveDate>,
    created_on: NaiveDate,
    /// The last day that is done with: it came, or it was passed over.
    planned_through: Option<NaiveDate>,
}

impl Routine {
    pub fn create(
        id: RoutineId,
        goal: GoalId,
        title: Title,
        days: RoutineDays,
        starts_on: Option<NaiveDate>,
        created_on: NaiveDate,
    ) -> Self {
        Self::restore(
            id,
            goal,
            title,
            RoutineStatus::Active,
            days,
            starts_on,
            created_on,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: RoutineId,
        goal: GoalId,
        title: Title,
        status: RoutineStatus,
        days: RoutineDays,
        starts_on: Option<NaiveDate>,
        created_on: NaiveDate,
        planned_through: Option<NaiveDate>,
    ) -> Self {
        Self {
            id,
            goal,
            title,
            status,
            days,
            starts_on,
            created_on,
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
    pub fn days(&self) -> RoutineDays {
        self.days
    }

    /// The first day it can come by itself. Its Goal may start later.
    pub fn starts_on(&self) -> Option<NaiveDate> {
        self.starts_on
    }

    pub fn created_on(&self) -> NaiveDate {
        self.created_on
    }

    pub fn planned_through(&self) -> Option<NaiveDate> {
        self.planned_through
    }

    /// True when `other` carries the id, Goal, title, days and start that created
    /// `self`, so a create of `other` is a retry of that create. The status
    /// is not compared: a retry after a pause still matches. Neither is the day,
    /// so a retry after midnight does too.
    pub fn matches_creation(&self, other: &Routine) -> bool {
        self.id == other.id
            && self.goal == other.goal
            && self.title == other.title
            && self.days == other.days
            && self.starts_on == other.starts_on
    }

    /// Changes what the coming Actions are called, the days they come on, and
    /// the first day they do. Actions that are already on a list stay as they are.
    pub fn edit(&mut self, title: Title, days: RoutineDays, starts_on: Option<NaiveDate>) {
        self.title = title;
        self.days = days;
        self.starts_on = starts_on;
    }

    /// The Action to put on the list of `today`, once per day: moving that
    /// Action to another day, or dropping it, does not bring it back. A day of
    /// the month that passed without a call is caught up with, on its own
    /// date. A day of the week is skipped, so missed ones never pile up.
    ///
    /// Call it for every Routine, also one that brings nothing because it is
    /// Paused, or because `goal` or its Life Aspiration is not Active. The days
    /// until then are passed over, and do not come once it is Active again.
    /// Neither do the days before the start of either, also when no call came
    /// between that day and `today`.
    pub fn plan(
        &mut self,
        id: ActionId,
        goal: &Goal,
        aspiration: Activity,
        today: NaiveDate,
    ) -> Option<Action> {
        if self.planned_through.is_some_and(|day| day >= today) {
            return None;
        }
        // Today stays open, for an edit or a start that makes it come today.
        let yesterday = today.pred_opt()?;
        let planned = self.planned_through.replace(yesterday).unwrap_or(yesterday);
        let start = self.starts_on.max(goal.starts_on());
        let is_running = goal.status() == GoalStatus::Active && aspiration == Activity::Active;
        if !is_running || start.is_some_and(|start| start > today) {
            return None;
        }
        let before_start = start.and_then(|start| start.pred_opt());
        let planned = before_start.map_or(planned, |day| day.max(planned));
        let day = self.days.due(planned, today)?;
        let action = self.action_for(id, day, Priority::P2).ok()?;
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
