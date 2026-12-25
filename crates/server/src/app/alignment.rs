use chrono::NaiveDate;
use domain::{
    Activity, AspirationDashboard, BranchRepository, ChildInsert, Decimal, DropError, Dropped,
    Goal, GoalError, GoalId, GoalMeasure, GoalMeasureError, GoalRepository, GoalStatus,
    LifeAspiration, LifeAspirationId, LifeAspirationRepository, PillarText, PillarsAndPurpose,
    PillarsError, PillarsRepository, Project, ProjectError, ProjectId, ProjectRepository,
    ProjectStatus, Routine, RoutineDays, RoutineError, RoutineId, RoutineRepository, RoutineStatus,
    Title, TrackerId, TrackerRepository,
};
use uuid::Uuid;

use crate::app::focus::SAVE_ATTEMPTS;

const KEPT_CHANGING: &str = "something kept changing while the drop was saved";

/// The Alignment Zone use cases. Callers pass already-parsed domain values.
pub struct AlignmentZone<A, G, P, L, R, B, T> {
    aspirations: A,
    goals: G,
    projects: P,
    pillars: L,
    routines: R,
    branches: B,
    trackers: T,
}

#[derive(Debug, thiserror::Error)]
pub enum AlignmentError {
    #[error("a {kind} with id {id} already exists with different fields")]
    AlreadyExists { kind: &'static str, id: Uuid },
    #[error("no Life Aspiration has id {}", Uuid::from(*.0))]
    AspirationNotFound(LifeAspirationId),
    #[error("no Goal has id {}", Uuid::from(*.0))]
    GoalNotFound(GoalId),
    #[error("no Project has id {}", Uuid::from(*.0))]
    ProjectNotFound(ProjectId),
    #[error("no Routine has id {}", Uuid::from(*.0))]
    RoutineNotFound(RoutineId),
    #[error("no Tracker has id {}", Uuid::from(*.0))]
    TrackerNotFound(TrackerId),
    #[error(transparent)]
    Goal(#[from] GoalError),
    #[error(transparent)]
    Measure(#[from] GoalMeasureError),
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error(transparent)]
    Routine(#[from] RoutineError),
    #[error(transparent)]
    Drop(#[from] DropError),
    #[error(transparent)]
    Pillars(#[from] PillarsError),
    #[error("the Pillars changed since version {0}")]
    StalePillars(i64),
    #[error("storage failed: {0}")]
    Storage(Box<dyn std::error::Error + Send + Sync>),
}

impl<A, G, P, L, R, B, T> AlignmentZone<A, G, P, L, R, B, T>
where
    A: LifeAspirationRepository,
    G: GoalRepository,
    P: ProjectRepository,
    L: PillarsRepository,
    R: RoutineRepository,
    B: BranchRepository,
    T: TrackerRepository,
{
    pub fn new(
        aspirations: A,
        goals: G,
        projects: P,
        pillars: L,
        routines: R,
        branches: B,
        trackers: T,
    ) -> Self {
        AlignmentZone {
            aspirations,
            goals,
            projects,
            pillars,
            routines,
            branches,
            trackers,
        }
    }

    /// Idempotent on `id`. A retry with the same fields returns the stored
    /// aspiration, whatever its activity is now.
    pub async fn create_aspiration(
        &self,
        id: LifeAspirationId,
        title: Title,
        why: &str,
    ) -> Result<LifeAspiration, AlignmentError> {
        let aspiration = LifeAspiration::create(id, title, why);
        let inserted = self
            .aspirations
            .insert(&aspiration)
            .await
            .map_err(storage)?;
        if inserted {
            return Ok(aspiration);
        }
        let stored = self.aspirations.get(id).await.map_err(storage)?;
        retried("Life Aspiration", id.into(), stored, |s| {
            s.matches_creation(&aspiration)
        })
    }

    /// Makes the aspiration Active or Inactive, and says whether it was not
    /// already. The last write wins.
    pub async fn set_aspiration_activity(
        &self,
        id: LifeAspirationId,
        to: Activity,
    ) -> Result<(LifeAspiration, bool), AlignmentError> {
        let mut aspiration = self
            .aspirations
            .get(id)
            .await
            .map_err(storage)?
            .ok_or(AlignmentError::AspirationNotFound(id))?;
        match to {
            Activity::Active => aspiration.activate(),
            Activity::Inactive => aspiration.deactivate(),
        }
        let changed = self
            .aspirations
            .save_activity(&aspiration)
            .await
            .map_err(storage)?;
        Ok((aspiration, changed))
    }

    /// Idempotent on `id`, like `create_aspiration`. The aspiration must be stored.
    pub async fn create_goal(
        &self,
        id: GoalId,
        aspiration: LifeAspirationId,
        title: Title,
        target: NaiveDate,
        starts_on: Option<NaiveDate>,
        created_on: NaiveDate,
    ) -> Result<Goal, AlignmentError> {
        let mut goal = Goal::create(id, aspiration, title, target, created_on);
        goal.start_on(starts_on)?;
        match self.goals.insert(&goal).await.map_err(storage)? {
            ChildInsert::Stored => Ok(goal),
            ChildInsert::ParentMissing => Err(AlignmentError::AspirationNotFound(aspiration)),
            ChildInsert::IdTaken => {
                let stored = self.goals.get(id).await.map_err(storage)?;
                retried("Goal", id.into(), stored, |s| s.matches_creation(&goal))
            }
        }
    }

    /// Idempotent on `id`, like `create_aspiration`. The Goal must be stored.
    pub async fn create_project(
        &self,
        id: ProjectId,
        goal: GoalId,
        title: Title,
        target: NaiveDate,
    ) -> Result<Project, AlignmentError> {
        let project = Project::create(id, goal, title, target);
        match self.projects.insert(&project).await.map_err(storage)? {
            ChildInsert::Stored => Ok(project),
            ChildInsert::ParentMissing => Err(AlignmentError::GoalNotFound(goal)),
            ChildInsert::IdTaken => {
                let stored = self.projects.get(id).await.map_err(storage)?;
                retried("Project", id.into(), stored, |s| {
                    s.matches_creation(&project)
                })
            }
        }
    }

    /// Every aspiration, Goal, Project, and Routine.
    pub async fn everything(
        &self,
    ) -> Result<(Vec<LifeAspiration>, Vec<Goal>, Vec<Project>, Vec<Routine>), AlignmentError> {
        Ok((
            self.aspirations.list().await.map_err(storage)?,
            self.goals.list().await.map_err(storage)?,
            self.projects.list().await.map_err(storage)?,
            self.routines.list().await.map_err(storage)?,
        ))
    }

    /// Changes the title, the target, the start, and the Life Aspiration it
    /// serves. The last write wins.
    pub async fn edit_goal(
        &self,
        id: GoalId,
        aspiration: LifeAspirationId,
        title: Title,
        target: NaiveDate,
        starts_on: Option<NaiveDate>,
    ) -> Result<Goal, AlignmentError> {
        let mut goal = self
            .goals
            .get(id)
            .await
            .map_err(storage)?
            .ok_or(AlignmentError::GoalNotFound(id))?;
        goal.edit(aspiration, title, target, starts_on)?;
        if self.goals.save_details(&goal).await.map_err(storage)? {
            Ok(goal)
        } else {
            Err(AlignmentError::AspirationNotFound(aspiration))
        }
    }

    /// Names the Tracker that measures the Goal with the number to reach, if
    /// any, or none. The last write wins.
    pub async fn set_goal_measure(
        &self,
        id: GoalId,
        measure: Option<(TrackerId, Option<Decimal>)>,
    ) -> Result<Goal, AlignmentError> {
        let mut goal = self
            .goals
            .get(id)
            .await
            .map_err(storage)?
            .ok_or(AlignmentError::GoalNotFound(id))?;
        let measure = match measure {
            Some((tracker, reach)) => {
                let lineup = self.trackers.lineup().await.map_err(storage)?;
                let tracker = lineup
                    .get(tracker)
                    .ok_or(AlignmentError::TrackerNotFound(tracker))?;
                Some(GoalMeasure::new(tracker, reach)?)
            }
            None => None,
        };
        goal.measure_by(measure);
        let is_stored = self.goals.save_measure(&goal).await.map_err(storage)?;
        match measure {
            Some(measure) if !is_stored => Err(AlignmentError::TrackerNotFound(measure.tracker())),
            _ => Ok(goal),
        }
    }

    /// Checks the change against the stored status at save time. If another
    /// write lands between the load and the save, it loads and checks again.
    pub async fn set_goal_status(
        &self,
        id: GoalId,
        to: GoalStatus,
    ) -> Result<Goal, AlignmentError> {
        loop {
            let mut goal = self
                .goals
                .get(id)
                .await
                .map_err(storage)?
                .ok_or(AlignmentError::GoalNotFound(id))?;
            let loaded = goal.status();
            goal.change_status(to)?;
            if loaded == to {
                return Ok(goal);
            }
            if self
                .goals
                .save_status(&goal, loaded)
                .await
                .map_err(storage)?
            {
                return Ok(goal);
            }
        }
    }

    /// Drops the Goal with its Projects that are not over and every open Action
    /// that serves it. Dropping a Dropped one lets go of nothing.
    pub async fn drop_goal(
        &self,
        id: GoalId,
        today: NaiveDate,
    ) -> Result<(Goal, Dropped), AlignmentError> {
        for _ in 0..SAVE_ATTEMPTS {
            let loaded = self.branches.of_goal(id).await.map_err(storage)?;
            let loaded = loaded.ok_or(AlignmentError::GoalNotFound(id))?;
            let mut branch = loaded.clone();
            let dropped = branch.drop_on(today)?;
            if self
                .branches
                .save(&branch, &loaded)
                .await
                .map_err(storage)?
            {
                let goal = branch.goal.ok_or(AlignmentError::GoalNotFound(id))?;
                return Ok((goal, dropped));
            }
        }
        Err(storage(KEPT_CHANGING))
    }

    pub async fn take_back_drop(&self, dropped: &Dropped) -> Result<(), AlignmentError> {
        for _ in 0..SAVE_ATTEMPTS {
            let loaded = self.branches.of_drop(dropped).await.map_err(storage)?;
            if let (Some((id, _)), None) = (dropped.goal, &loaded.goal) {
                return Err(AlignmentError::GoalNotFound(id));
            }
            for (id, _) in &dropped.projects {
                if !loaded.projects.iter().any(|project| project.id() == *id) {
                    return Err(AlignmentError::ProjectNotFound(*id));
                }
            }
            if let (Some((id, _)), None) = (dropped.routine, &loaded.routine) {
                return Err(AlignmentError::RoutineNotFound(id));
            }
            let mut branch = loaded.clone();
            branch.take_back(dropped)?;
            if self
                .branches
                .save(&branch, &loaded)
                .await
                .map_err(storage)?
            {
                return Ok(());
            }
        }
        Err(storage(KEPT_CHANGING))
    }

    /// Drops the Project with its open Actions. Dropping a Dropped one lets go
    /// of nothing.
    pub async fn drop_project(
        &self,
        id: ProjectId,
        today: NaiveDate,
    ) -> Result<(Project, Dropped), AlignmentError> {
        for _ in 0..SAVE_ATTEMPTS {
            let loaded = self.branches.of_project(id).await.map_err(storage)?;
            let loaded = loaded.ok_or(AlignmentError::ProjectNotFound(id))?;
            let mut branch = loaded.clone();
            let dropped = branch.drop_on(today)?;
            if self
                .branches
                .save(&branch, &loaded)
                .await
                .map_err(storage)?
            {
                let project = branch.projects.pop();
                let project = project.ok_or(AlignmentError::ProjectNotFound(id))?;
                return Ok((project, dropped));
            }
        }
        Err(storage(KEPT_CHANGING))
    }

    /// Changes the title and the target. The last write wins.
    pub async fn edit_project(
        &self,
        id: ProjectId,
        title: Title,
        target: NaiveDate,
    ) -> Result<Project, AlignmentError> {
        let mut project = self
            .projects
            .get(id)
            .await
            .map_err(storage)?
            .ok_or(AlignmentError::ProjectNotFound(id))?;
        project.edit(title, target);
        self.projects
            .save_details(&project)
            .await
            .map_err(storage)?;
        Ok(project)
    }

    /// Checks the change like `set_goal_status`, against the stored status
    /// at save time.
    pub async fn set_project_status(
        &self,
        id: ProjectId,
        to: ProjectStatus,
    ) -> Result<Project, AlignmentError> {
        loop {
            let mut project = self
                .projects
                .get(id)
                .await
                .map_err(storage)?
                .ok_or(AlignmentError::ProjectNotFound(id))?;
            let loaded = project.status();
            project.change_status(to)?;
            if loaded == to {
                return Ok(project);
            }
            if self
                .projects
                .save_status(&project, loaded)
                .await
                .map_err(storage)?
            {
                return Ok(project);
            }
        }
    }

    pub async fn active_projects(&self) -> Result<Vec<Project>, AlignmentError> {
        self.projects.list_active().await.map_err(storage)
    }

    pub async fn list_aspirations(&self) -> Result<Vec<LifeAspiration>, AlignmentError> {
        self.aspirations.list().await.map_err(storage)
    }

    /// Reads the aspiration, its Goals, Projects and Routines, and the
    /// open-Action counts at the same time, so the reads cost one database
    /// round trip, not five.
    pub async fn dashboard(
        &self,
        id: LifeAspirationId,
    ) -> Result<AspirationDashboard, AlignmentError> {
        let (aspiration, goals, projects, routines, open_actions) = tokio::try_join!(
            async { self.aspirations.get(id).await.map_err(storage) },
            async { self.goals.list_for_aspiration(id).await.map_err(storage) },
            async { self.projects.list_for_aspiration(id).await.map_err(storage) },
            async { self.routines.list_for_aspiration(id).await.map_err(storage) },
            async { self.projects.open_action_counts(id).await.map_err(storage) },
        )?;
        let aspiration = aspiration.ok_or(AlignmentError::AspirationNotFound(id))?;
        Ok(AspirationDashboard::build(
            aspiration,
            goals,
            projects,
            routines,
            &open_actions,
        ))
    }

    /// Idempotent on `id`, like `create_aspiration`. A Goal must be stored.
    pub async fn create_routine(
        &self,
        id: RoutineId,
        goal: Option<GoalId>,
        title: Title,
        days: RoutineDays,
        starts_on: Option<NaiveDate>,
        created_on: NaiveDate,
    ) -> Result<Routine, AlignmentError> {
        let routine = Routine::create(id, goal, title, days, starts_on, created_on);
        match self.routines.insert(&routine).await.map_err(storage)? {
            ChildInsert::Stored => Ok(routine),
            ChildInsert::ParentMissing => Err(goal.map_or_else(
                || storage("a Routine without a Goal misses one"),
                AlignmentError::GoalNotFound,
            )),
            ChildInsert::IdTaken => {
                let stored = self.routines.get(id).await.map_err(storage)?;
                retried("Routine", id.into(), stored, |s| {
                    s.matches_creation(&routine)
                })
            }
        }
    }

    /// Changes the title, the days, and the start. The last write wins.
    pub async fn edit_routine(
        &self,
        id: RoutineId,
        title: Title,
        days: RoutineDays,
        starts_on: Option<NaiveDate>,
    ) -> Result<Routine, AlignmentError> {
        let mut routine = self
            .routines
            .get(id)
            .await
            .map_err(storage)?
            .ok_or(AlignmentError::RoutineNotFound(id))?;
        routine.edit(title, days, starts_on);
        self.routines
            .save_details(&routine)
            .await
            .map_err(storage)?;
        Ok(routine)
    }

    /// Drops the Routine with its open Actions. Dropping a Dropped one lets go
    /// of nothing.
    pub async fn drop_routine(
        &self,
        id: RoutineId,
        today: NaiveDate,
    ) -> Result<(Routine, Dropped), AlignmentError> {
        for _ in 0..SAVE_ATTEMPTS {
            let loaded = self.branches.of_routine(id).await.map_err(storage)?;
            let loaded = loaded.ok_or(AlignmentError::RoutineNotFound(id))?;
            let mut branch = loaded.clone();
            let dropped = branch.drop_on(today)?;
            if self
                .branches
                .save(&branch, &loaded)
                .await
                .map_err(storage)?
            {
                let routine = branch.routine.ok_or(AlignmentError::RoutineNotFound(id))?;
                return Ok((routine, dropped));
            }
        }
        Err(storage(KEPT_CHANGING))
    }

    /// Pauses or resumes. Checks the change like `set_goal_status`, against the
    /// stored status at save time.
    pub async fn set_routine_status(
        &self,
        id: RoutineId,
        to: RoutineStatus,
    ) -> Result<Routine, AlignmentError> {
        loop {
            let mut routine = self
                .routines
                .get(id)
                .await
                .map_err(storage)?
                .ok_or(AlignmentError::RoutineNotFound(id))?;
            let loaded = routine.status();
            routine.change_status(to)?;
            if loaded == to {
                return Ok(routine);
            }
            if self
                .routines
                .save_status(&routine, loaded)
                .await
                .map_err(storage)?
            {
                return Ok(routine);
            }
        }
    }

    pub async fn pillars(&self) -> Result<PillarsAndPurpose, AlignmentError> {
        self.pillars.get().await.map_err(storage)
    }

    /// Replaces the set read at `expected`. Input is checked before the
    /// version, so a bad set is refused even when it is also stale. A save
    /// equal to the stored set returns it without a write.
    pub async fn set_pillars(
        &self,
        purpose: &str,
        pillars: Vec<PillarText>,
        expected: i64,
    ) -> Result<PillarsAndPurpose, AlignmentError> {
        let mut set = self.pillars.get().await.map_err(storage)?;
        let loaded = set.version();
        set.replace(purpose, pillars)?;
        if loaded != expected {
            return Err(AlignmentError::StalePillars(expected));
        }
        if set.version() == loaded {
            return Ok(set);
        }
        if self.pillars.save(&set, loaded).await.map_err(storage)? {
            Ok(set)
        } else {
            Err(AlignmentError::StalePillars(expected))
        }
    }
}

/// Settles a create whose id was taken: the stored record if the create is
/// a retry of the one that stored it, otherwise `AlreadyExists`.
fn retried<T>(
    kind: &'static str,
    id: Uuid,
    stored: Option<T>,
    is_retry: impl FnOnce(&T) -> bool,
) -> Result<T, AlignmentError> {
    match stored {
        Some(stored) if is_retry(&stored) => Ok(stored),
        Some(_) => Err(AlignmentError::AlreadyExists { kind, id }),
        None => Err(storage(format!(
            "the {kind} that blocked the insert is gone"
        ))),
    }
}

fn storage(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> AlignmentError {
    AlignmentError::Storage(e.into())
}
