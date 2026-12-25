use chrono::NaiveDate;

use crate::{
    Action, ActionId, ActionState, DailyEntry, Goal, GoalError, GoalId, GoalStatus, Project,
    ProjectError, ProjectId, ProjectStatus, Routine, RoutineError, RoutineId, RoutineStatus,
};

/// What one drop let go of, with the status that each had before, so that the
/// drop can be taken back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dropped {
    pub goal: Option<(GoalId, GoalStatus)>,
    pub projects: Vec<(ProjectId, ProjectStatus)>,
    /// Only when the Routine itself was dropped. One under a dropped Goal
    /// keeps its status.
    pub routine: Option<(RoutineId, RoutineStatus)>,
    /// Each was open.
    pub actions: Vec<DroppedAction>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DroppedAction {
    pub id: ActionId,
    /// The place of the star that the drop took from it, among the success
    /// Actions of its day. 0 is the first.
    pub star: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DropError {
    #[error(transparent)]
    Goal(#[from] GoalError),
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error(transparent)]
    Routine(#[from] RoutineError),
}

/// What one drop reaches, or what taking it back does. These are aggregates of
/// their own. They are loaded and saved together, so that no failure leaves
/// some of them dropped and others not.
#[derive(Debug, Clone, Default)]
pub struct Branch {
    pub goal: Option<Goal>,
    pub projects: Vec<Project>,
    /// The Routine to drop or bring back, and never one under `goal`.
    pub routine: Option<Routine>,
    pub actions: Vec<Action>,
    /// The entry of every day that one of `actions` is due on.
    pub entries: Vec<DailyEntry>,
}

impl Branch {
    /// Drops the Goal, and with it each of its Projects that can be dropped
    /// and each Action that is open. Without a Goal, drops the Project or the
    /// Routine, and its open Actions. One that is dropped already lets go of
    /// nothing.
    pub fn drop_on(&mut self, on: NaiveDate) -> Result<Dropped, DropError> {
        let mut dropped = Dropped::default();
        if let Some(goal) = &mut self.goal {
            let before = goal.status();
            goal.change_status(GoalStatus::Dropped)?;
            if before == GoalStatus::Dropped {
                return Ok(dropped);
            }
            dropped.goal = Some((goal.id(), before));
        }
        for project in &mut self.projects {
            let before = project.status();
            let can_go = before.allowed_next().any(|to| to == ProjectStatus::Dropped);
            if dropped.goal.is_some() && !can_go {
                continue;
            }
            project.change_status(ProjectStatus::Dropped)?;
            if before != ProjectStatus::Dropped {
                dropped.projects.push((project.id(), before));
            }
        }
        if let Some(routine) = &mut self.routine {
            let before = routine.status();
            routine.change_status(RoutineStatus::Dropped)?;
            if before != RoutineStatus::Dropped {
                dropped.routine = Some((routine.id(), before));
            }
        }
        if dropped != Dropped::default() {
            dropped.actions = self.drop_actions(on);
        }
        Ok(dropped)
    }

    fn drop_actions(&mut self, on: NaiveDate) -> Vec<DroppedAction> {
        // The places before the first star goes, because the others move up.
        let starred: Vec<_> = (self.entries.iter())
            .map(|entry| (entry.date(), entry.success().to_vec()))
            .collect();
        let mut dropped = Vec::new();
        for action in &mut self.actions {
            if action.state() != ActionState::Open || action.drop_on(on).is_err() {
                continue;
            }
            let day = action.do_date();
            let mut star = None;
            // A day that had passed keeps the Action, and its star.
            if !action.is_on(day) {
                star = (starred.iter().find(|(date, _)| *date == day))
                    .and_then(|(_, success)| success.iter().position(|id| *id == action.id()));
                for entry in self.entries.iter_mut().filter(|entry| entry.date() == day) {
                    entry.unstar_if_gone(action);
                }
            }
            let id = action.id();
            dropped.push(DroppedAction { id, star });
        }
        dropped
    }

    /// Undoes a drop: everything in `dropped` is again what it was before,
    /// except what is no longer dropped, which stays as it is.
    pub fn take_back(&mut self, dropped: &Dropped) -> Result<(), DropError> {
        if let (Some(goal), Some((_, before))) = (&mut self.goal, dropped.goal) {
            goal.take_back_drop(before)?;
        }
        for project in &mut self.projects {
            let id = project.id();
            if let Some((_, before)) = dropped.projects.iter().find(|(was, _)| *was == id) {
                project.take_back_drop(*before)?;
            }
        }
        if let (Some(routine), Some((_, before))) = (&mut self.routine, dropped.routine) {
            routine.take_back_drop(before)?;
        }
        // By place, so that each star finds the ones before it in theirs.
        let mut actions = dropped.actions.clone();
        actions.sort_by_key(|action| action.star);
        for DroppedAction { id, star } in actions {
            let Some(action) = self.actions.iter_mut().find(|action| {
                action.id() == id && matches!(action.state(), ActionState::Dropped { .. })
            }) else {
                continue;
            };
            action.reopen();
            let day = action.do_date();
            if let Some(place) = star
                && let Some(entry) = self.entries.iter_mut().find(|entry| entry.date() == day)
            {
                entry.restore_star(action, place);
            }
        }
        Ok(())
    }
}
