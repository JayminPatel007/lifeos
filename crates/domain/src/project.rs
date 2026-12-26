use std::num::NonZeroU32;

use chrono::NaiveDate;

use crate::{GoalId, ProjectId, Title};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProjectStatus {
    Planned,
    Active,
    OnHold,
    Completed,
    /// Let go. It is not completed and not to do.
    Dropped,
}

impl ProjectStatus {
    pub const ALL: [ProjectStatus; 5] = [
        ProjectStatus::Planned,
        ProjectStatus::Active,
        ProjectStatus::OnHold,
        ProjectStatus::Completed,
        ProjectStatus::Dropped,
    ];

    /// The statuses a Project in this status can change to, in `ALL` order.
    pub fn allowed_next(self) -> impl DoubleEndedIterator<Item = ProjectStatus> {
        Self::ALL.into_iter().filter(move |to| self.can_become(*to))
    }

    /// Completed or Dropped, so there is nothing left to do for it.
    pub fn is_over(self) -> bool {
        matches!(self, ProjectStatus::Completed | ProjectStatus::Dropped)
    }

    /// The one table of status changes. Only an Active Project completes, a
    /// Completed or Dropped one reopens as Active, and nothing returns to
    /// Planned, except by `Project::take_back_drop`.
    fn can_become(self, to: ProjectStatus) -> bool {
        use ProjectStatus::*;
        matches!(
            (self, to),
            (Planned, Active | OnHold | Dropped)
                | (Active, OnHold | Completed | Dropped)
                | (OnHold, Active | Dropped)
                | (Completed | Dropped, Active)
        )
    }
}

/// Whether an Active Project has a next Action. PPV Pro calls an Active
/// Project with no open Actions stalled. It is a hint and blocks nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProjectHealth {
    /// Planned, On hold, Completed or Dropped. Only an Active Project needs a next Action.
    NotActive,
    OpenActions(NonZeroU32),
    NoNextAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProjectError {
    #[error("a {from:?} Project cannot become {to:?}")]
    InvalidTransition {
        from: ProjectStatus,
        to: ProjectStatus,
    },
    #[error("a {0:?} Project cannot be dropped, so no drop of one can be taken back")]
    NeverDropped(ProjectStatus),
}

#[derive(Debug, Clone)]
pub struct Project {
    id: ProjectId,
    goal: GoalId,
    title: Title,
    target: NaiveDate,
    status: ProjectStatus,
}

impl Project {
    pub fn create(id: ProjectId, goal: GoalId, title: Title, target: NaiveDate) -> Self {
        Self::restore(id, goal, title, target, ProjectStatus::Planned)
    }

    pub fn restore(
        id: ProjectId,
        goal: GoalId,
        title: Title,
        target: NaiveDate,
        status: ProjectStatus,
    ) -> Self {
        Self {
            id,
            goal,
            title,
            target,
            status,
        }
    }

    pub fn id(&self) -> ProjectId {
        self.id
    }

    pub fn goal(&self) -> GoalId {
        self.goal
    }

    pub fn title(&self) -> &Title {
        &self.title
    }

    pub fn target(&self) -> NaiveDate {
        self.target
    }

    pub fn status(&self) -> ProjectStatus {
        self.status
    }

    /// True when `other` carries the id, Goal, title and target that
    /// created `self`, so a create of `other` is a retry of that create. The
    /// status is not compared: a retry after a status change still matches.
    pub fn matches_creation(&self, other: &Project) -> bool {
        self.id == other.id
            && self.goal == other.goal
            && self.title == other.title
            && self.target == other.target
    }

    /// `open_actions` counts the Actions linked to this Project that are not done.
    pub fn health(&self, open_actions: u32) -> ProjectHealth {
        match (self.status, NonZeroU32::new(open_actions)) {
            (ProjectStatus::Active, Some(n)) => ProjectHealth::OpenActions(n),
            (ProjectStatus::Active, None) => ProjectHealth::NoNextAction,
            _ => ProjectHealth::NotActive,
        }
    }

    /// Moving to the current status succeeds and changes nothing, so a retry lands once.
    pub fn change_status(&mut self, to: ProjectStatus) -> Result<(), ProjectError> {
        if self.status != to && !self.status.can_become(to) {
            return Err(ProjectError::InvalidTransition {
                from: self.status,
                to,
            });
        }
        self.status = to;
        Ok(())
    }

    /// Undoes a drop, so that the Project is again what it was `before`. That
    /// can be Planned. A Project that is no longer Dropped stays as it is.
    pub fn take_back_drop(&mut self, before: ProjectStatus) -> Result<(), ProjectError> {
        if !before.can_become(ProjectStatus::Dropped) {
            return Err(ProjectError::NeverDropped(before));
        }
        if self.status == ProjectStatus::Dropped {
            self.status = before;
        }
        Ok(())
    }

    /// Corrects what the Project says, whatever the status. It stays under
    /// its Goal.
    pub fn edit(&mut self, title: Title, target: NaiveDate) {
        self.title = title;
        self.target = target;
    }
}
