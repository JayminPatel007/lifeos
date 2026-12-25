use std::iter::zip;

use chrono::NaiveDate;
use domain::{
    Action, ActionId, Branch, BranchRepository, DailyEntry, DailyEntrySave, Dropped, GoalId,
    GoalRepository, ProjectId, ProjectRepository, RoutineId, RoutineRepository,
};
use sqlx::PgPool;

use crate::db::alignment::{
    PgGoals, PgProjects, PgRoutines, store_goal_status, store_project_status, store_routine_status,
};
use crate::db::{actions, alignment, cycles};

pub struct PgBranches {
    pool: PgPool,
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error(transparent)]
    Alignment(#[from] alignment::DbError),
    #[error(transparent)]
    Action(#[from] actions::DbError),
    #[error(transparent)]
    Entry(#[from] cycles::DbError),
}

impl PgBranches {
    pub fn new(pool: PgPool) -> Self {
        PgBranches { pool }
    }

    async fn entries_of(&self, actions: &[Action]) -> Result<Vec<DailyEntry>, DbError> {
        let mut days: Vec<NaiveDate> = actions.iter().map(Action::do_date).collect();
        days.sort_unstable();
        days.dedup();
        Ok(cycles::entries_on(&self.pool, &days).await?)
    }
}

impl BranchRepository for PgBranches {
    type Error = DbError;

    async fn of_goal(&self, id: GoalId) -> Result<Option<Branch>, DbError> {
        let Some(goal) = PgGoals::new(self.pool.clone()).get(id).await? else {
            return Ok(None);
        };
        let actions = actions::open_of_goal(&self.pool, id).await?;
        Ok(Some(Branch {
            goal: Some(goal),
            projects: alignment::projects_of_goal(&self.pool, id).await?,
            routine: None,
            entries: self.entries_of(&actions).await?,
            actions,
        }))
    }

    async fn of_project(&self, id: ProjectId) -> Result<Option<Branch>, DbError> {
        let Some(project) = PgProjects::new(self.pool.clone()).get(id).await? else {
            return Ok(None);
        };
        let actions = actions::open_of_project(&self.pool, id).await?;
        Ok(Some(Branch {
            goal: None,
            projects: vec![project],
            routine: None,
            entries: self.entries_of(&actions).await?,
            actions,
        }))
    }

    async fn of_routine(&self, id: RoutineId) -> Result<Option<Branch>, DbError> {
        let Some(routine) = PgRoutines::new(self.pool.clone()).get(id).await? else {
            return Ok(None);
        };
        let actions = actions::open_of_routine(&self.pool, id).await?;
        Ok(Some(Branch {
            goal: None,
            projects: vec![],
            routine: Some(routine),
            entries: self.entries_of(&actions).await?,
            actions,
        }))
    }

    async fn of_drop(&self, dropped: &Dropped) -> Result<Branch, DbError> {
        let goal = match dropped.goal {
            Some((id, _)) => PgGoals::new(self.pool.clone()).get(id).await?,
            None => None,
        };
        let routine = match dropped.routine {
            Some((id, _)) => PgRoutines::new(self.pool.clone()).get(id).await?,
            None => None,
        };
        let projects: Vec<ProjectId> = dropped.projects.iter().map(|(id, _)| *id).collect();
        let ids: Vec<ActionId> = dropped.actions.iter().map(|action| action.id).collect();
        let actions = actions::reopenable(&self.pool, &ids).await?;
        Ok(Branch {
            goal,
            projects: alignment::projects_among(&self.pool, &projects).await?,
            routine,
            entries: self.entries_of(&actions).await?,
            actions,
        })
    }

    /// A star names an Action on its day. So an entry that loses stars is
    /// written before the Actions leave the day, and one that gets stars back
    /// is written after they are there again.
    async fn save(&self, branch: &Branch, loaded: &Branch) -> Result<bool, DbError> {
        let changed = zip(&branch.entries, &loaded.entries)
            .filter(|(entry, loaded)| entry.version() != loaded.version());
        let (gaining, losing): (Vec<_>, Vec<_>) =
            changed.partition(|(entry, loaded)| entry.success().len() > loaded.success().len());
        let days: Vec<NaiveDate> = (gaining.iter().chain(&losing))
            .map(|(entry, _)| entry.date())
            .collect();

        let mut tx = self.pool.begin().await?;
        // The same first lock as `store_entry`, so that a save of one of the
        // Actions and this one never wait for each other.
        sqlx::query("SELECT FROM daily_entries WHERE date = ANY($1) ORDER BY date FOR UPDATE")
            .bind(&days)
            .execute(&mut *tx)
            .await?;
        for (entry, loaded) in losing {
            let saved = cycles::store_entry(&mut tx, entry, loaded.version()).await?;
            if saved != DailyEntrySave::Stored {
                return Ok(false);
            }
        }
        if let (Some(goal), Some(loaded)) = (&branch.goal, &loaded.goal)
            && goal.status() != loaded.status()
            && !store_goal_status(&mut *tx, goal, loaded.status()).await?
        {
            return Ok(false);
        }
        for (project, loaded) in zip(&branch.projects, &loaded.projects) {
            if project.status() != loaded.status()
                && !store_project_status(&mut *tx, project, loaded.status()).await?
            {
                return Ok(false);
            }
        }
        if let (Some(routine), Some(loaded)) = (&branch.routine, &loaded.routine)
            && routine.status() != loaded.status()
            && !store_routine_status(&mut *tx, routine, loaded.status()).await?
        {
            return Ok(false);
        }
        if !actions::store_drops(&mut *tx, &branch.actions, &loaded.actions).await? {
            return Ok(false);
        }
        for (entry, loaded) in gaining {
            let saved = cycles::store_entry(&mut tx, entry, loaded.version()).await?;
            if saved != DailyEntrySave::Stored {
                return Ok(false);
            }
        }
        tx.commit().await?;
        Ok(true)
    }
}
