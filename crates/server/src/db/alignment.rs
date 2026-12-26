use chrono::NaiveDate;
use domain::{
    Activity, ChildInsert, Decimal, Goal, GoalId, GoalMeasure, GoalRepository, GoalStatus,
    LifeAspiration, LifeAspirationId, LifeAspirationRepository, OpenActionCounts, PillarText,
    PillarsAndPurpose, PillarsRepository, Project, ProjectId, ProjectRepository, ProjectStatus,
    Routine, RoutineDays, RoutineId, RoutineRepository, RoutineStatus, Title, TopicId, TopicsSave,
};
use sqlx::postgres::PgQueryResult;
use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

use crate::db::knowledge::{TopicLinks, replace_topics, topic_set};

/// The columns of a `GoalRow` for the Goal `g`.
macro_rules! goal_columns {
    () => {
        "g.id, g.aspiration_id, g.title, g.target, g.status, \
         ARRAY(SELECT l.topic_id FROM goal_topics l WHERE l.goal_id = g.id \
         ORDER BY l.topic_id), g.created_on, g.tracker_id, g.reach_hundredths, g.starts_on, \
         g.dropped_on"
    };
}

const GOAL_TOPICS: TopicLinks = TopicLinks {
    delete: "DELETE FROM goal_topics WHERE goal_id = $1",
    insert: "INSERT INTO goal_topics (goal_id, topic_id) \
             SELECT $1, t.id FROM topics t WHERE t.id = ANY($2) RETURNING topic_id",
};

pub struct PgAspirations {
    pool: PgPool,
}

pub struct PgGoals {
    pool: PgPool,
}

pub struct PgProjects {
    pool: PgPool,
}

pub struct PgPillars {
    pool: PgPool,
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error("stored {kind} {id} has a bad {field}: {reason}")]
    BadRow {
        kind: &'static str,
        id: Uuid,
        field: &'static str,
        reason: String,
    },
    #[error("the stored Pillars and Purpose are bad: {0}")]
    BadPillars(String),
}

type AspirationRow = (Uuid, String, String, String);
/// A Project's row: id, Goal id, title, target, status.
type ChildRow = (Uuid, Uuid, String, NaiveDate, String);
/// A Goal's row: id, aspiration id, title, target, status, topic ids, creation
/// day, Tracker id, the number to reach.
type GoalRow = (
    Uuid,
    Uuid,
    String,
    NaiveDate,
    String,
    Vec<Uuid>,
    NaiveDate,
    Option<Uuid>,
    Option<i64>,
    Option<NaiveDate>,
    Option<NaiveDate>,
);

impl PgAspirations {
    pub fn new(pool: PgPool) -> Self {
        PgAspirations { pool }
    }
}

impl PgGoals {
    pub fn new(pool: PgPool) -> Self {
        PgGoals { pool }
    }
}

impl PgProjects {
    pub fn new(pool: PgPool) -> Self {
        PgProjects { pool }
    }
}

impl PgPillars {
    pub fn new(pool: PgPool) -> Self {
        PgPillars { pool }
    }
}

impl LifeAspirationRepository for PgAspirations {
    type Error = DbError;

    async fn get(&self, id: LifeAspirationId) -> Result<Option<LifeAspiration>, DbError> {
        let row: Option<AspirationRow> =
            sqlx::query_as("SELECT id, title, why, activity FROM life_aspirations WHERE id = $1")
                .bind(Uuid::from(id))
                .fetch_optional(&self.pool)
                .await?;
        row.map(parse_aspiration).transpose()
    }

    async fn insert(&self, aspiration: &LifeAspiration) -> Result<bool, DbError> {
        let result = sqlx::query(
            "INSERT INTO life_aspirations (id, title, why, activity) \
             VALUES ($1, $2, $3, $4) ON CONFLICT (id) DO NOTHING",
        )
        .bind(Uuid::from(aspiration.id()))
        .bind(aspiration.title().as_str())
        .bind(aspiration.why())
        .bind(activity_column(aspiration.activity()))
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    async fn save_activity(&self, aspiration: &LifeAspiration) -> Result<bool, DbError> {
        let result = sqlx::query(
            "UPDATE life_aspirations SET activity = $2 WHERE id = $1 AND activity <> $2",
        )
        .bind(Uuid::from(aspiration.id()))
        .bind(activity_column(aspiration.activity()))
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    async fn list(&self) -> Result<Vec<LifeAspiration>, DbError> {
        let rows: Vec<AspirationRow> = sqlx::query_as(
            "SELECT id, title, why, activity FROM life_aspirations ORDER BY created_at, id",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_aspiration).collect()
    }
}

/// Stores the status, the start, and the day of a drop over the one that is still `loaded`. `false` when it is not.
pub async fn store_goal_status(
    executor: impl PgExecutor<'_>,
    goal: &Goal,
    loaded: GoalStatus,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE goals SET status = $2, starts_on = $4, dropped_on = $5 \
         WHERE id = $1 AND status = $3",
    )
    .bind(Uuid::from(goal.id()))
    .bind(goal_status_column(goal.status()))
    .bind(goal_status_column(loaded))
    .bind(goal.starts_on())
    .bind(goal.dropped_on())
    .execute(executor)
    .await?;
    Ok(result.rows_affected() == 1)
}

impl GoalRepository for PgGoals {
    type Error = DbError;

    async fn get(&self, id: GoalId) -> Result<Option<Goal>, DbError> {
        let row: Option<GoalRow> = sqlx::query_as(concat!(
            "SELECT ",
            goal_columns!(),
            " FROM goals g WHERE g.id = $1"
        ))
        .bind(Uuid::from(id))
        .fetch_optional(&self.pool)
        .await?;
        row.map(parse_goal).transpose()
    }

    async fn insert(&self, goal: &Goal) -> Result<ChildInsert, DbError> {
        debug_assert!(goal.topics().is_empty(), "a new Goal has no Topics");
        debug_assert!(goal.measure().is_none(), "a new Goal has no Tracker");
        let result = sqlx::query(
            "INSERT INTO goals (id, aspiration_id, title, target, status, created_on, starts_on) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (id) DO NOTHING",
        )
        .bind(Uuid::from(goal.id()))
        .bind(Uuid::from(goal.aspiration()))
        .bind(goal.title().as_str())
        .bind(goal.target())
        .bind(goal_status_column(goal.status()))
        .bind(goal.created_on())
        .bind(goal.starts_on())
        .execute(&self.pool)
        .await;
        child_insert(result)
    }

    async fn save_status(&self, goal: &Goal, loaded: GoalStatus) -> Result<bool, DbError> {
        Ok(store_goal_status(&self.pool, goal, loaded).await?)
    }

    async fn save_details(&self, goal: &Goal) -> Result<bool, DbError> {
        let result = sqlx::query(
            "UPDATE goals SET aspiration_id = $2, title = $3, target = $4, starts_on = $5 WHERE id = $1",
        )
        .bind(Uuid::from(goal.id()))
        .bind(Uuid::from(goal.aspiration()))
        .bind(goal.title().as_str())
        .bind(goal.target())
        .bind(goal.starts_on())
        .execute(&self.pool)
        .await;
        parent_stored(result)
    }

    async fn save_measure(&self, goal: &Goal) -> Result<bool, DbError> {
        let measure = goal.measure();
        let result =
            sqlx::query("UPDATE goals SET tracker_id = $2, reach_hundredths = $3 WHERE id = $1")
                .bind(Uuid::from(goal.id()))
                .bind(measure.map(|measure| Uuid::from(measure.tracker())))
                .bind(measure.and_then(|measure| Some(measure.reach()?.hundredths())))
                .execute(&self.pool)
                .await;
        parent_stored(result)
    }

    async fn list_for_aspiration(
        &self,
        aspiration: LifeAspirationId,
    ) -> Result<Vec<Goal>, DbError> {
        let rows: Vec<GoalRow> = sqlx::query_as(concat!(
            "SELECT ",
            goal_columns!(),
            " FROM goals g WHERE g.aspiration_id = $1"
        ))
        .bind(Uuid::from(aspiration))
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_goal).collect()
    }

    async fn list(&self) -> Result<Vec<Goal>, DbError> {
        let rows: Vec<GoalRow> = sqlx::query_as(concat!(
            "SELECT ",
            goal_columns!(),
            " FROM goals g ORDER BY g.target, g.created_at, g.id"
        ))
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_goal).collect()
    }

    /// Locks the Goal's row first, so two replaces of its Topics never interleave.
    async fn save_topics(&self, goal: &Goal) -> Result<TopicsSave, DbError> {
        let mut tx = self.pool.begin().await?;
        let id = Uuid::from(goal.id());
        let locked = sqlx::query("SELECT 1 FROM goals WHERE id = $1 FOR NO KEY UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
        if locked.is_none() {
            return Ok(TopicsSave::OwnerMissing);
        }
        if let Some(topic) = replace_topics(&mut tx, &GOAL_TOPICS, id, goal.topics()).await? {
            return Ok(TopicsSave::TopicMissing(topic));
        }
        tx.commit().await?;
        Ok(TopicsSave::Stored)
    }

    async fn on_topic(&self, topic: TopicId) -> Result<Vec<Goal>, DbError> {
        let rows: Vec<GoalRow> = sqlx::query_as(concat!(
            "SELECT ",
            goal_columns!(),
            " FROM goal_topics t JOIN goals g ON g.id = t.goal_id WHERE t.topic_id = $1"
        ))
        .bind(Uuid::from(topic))
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_goal).collect()
    }
}

/// Like `store_goal_status`.
pub async fn store_project_status(
    executor: impl PgExecutor<'_>,
    project: &Project,
    loaded: ProjectStatus,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("UPDATE projects SET status = $2 WHERE id = $1 AND status = $3")
        .bind(Uuid::from(project.id()))
        .bind(project_status_column(project.status()))
        .bind(project_status_column(loaded))
        .execute(executor)
        .await?;
    Ok(result.rows_affected() == 1)
}

/// Like `store_goal_status`.
pub async fn store_routine_status(
    executor: impl PgExecutor<'_>,
    routine: &Routine,
    loaded: RoutineStatus,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("UPDATE routines SET status = $2 WHERE id = $1 AND status = $3")
        .bind(Uuid::from(routine.id()))
        .bind(routine_status_column(routine.status()))
        .bind(routine_status_column(loaded))
        .execute(executor)
        .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn projects_of_goal(pool: &PgPool, goal: GoalId) -> Result<Vec<Project>, DbError> {
    let rows: Vec<ChildRow> = sqlx::query_as(
        "SELECT id, goal_id, title, target, status FROM projects WHERE goal_id = $1 ORDER BY id",
    )
    .bind(Uuid::from(goal))
    .fetch_all(pool)
    .await?;
    rows.into_iter().map(parse_project).collect()
}

/// The stored ones among `ids`.
pub async fn projects_among(pool: &PgPool, ids: &[ProjectId]) -> Result<Vec<Project>, DbError> {
    let ids: Vec<Uuid> = ids.iter().copied().map(Uuid::from).collect();
    let rows: Vec<ChildRow> = sqlx::query_as(
        "SELECT id, goal_id, title, target, status FROM projects WHERE id = ANY($1) ORDER BY id",
    )
    .bind(&ids)
    .fetch_all(pool)
    .await?;
    rows.into_iter().map(parse_project).collect()
}

impl ProjectRepository for PgProjects {
    type Error = DbError;

    async fn get(&self, id: ProjectId) -> Result<Option<Project>, DbError> {
        let row: Option<ChildRow> =
            sqlx::query_as("SELECT id, goal_id, title, target, status FROM projects WHERE id = $1")
                .bind(Uuid::from(id))
                .fetch_optional(&self.pool)
                .await?;
        row.map(parse_project).transpose()
    }

    async fn insert(&self, project: &Project) -> Result<ChildInsert, DbError> {
        let result = sqlx::query(
            "INSERT INTO projects (id, goal_id, title, target, status) \
             VALUES ($1, $2, $3, $4, $5) ON CONFLICT (id) DO NOTHING",
        )
        .bind(Uuid::from(project.id()))
        .bind(Uuid::from(project.goal()))
        .bind(project.title().as_str())
        .bind(project.target())
        .bind(project_status_column(project.status()))
        .execute(&self.pool)
        .await;
        child_insert(result)
    }

    async fn save_status(&self, project: &Project, loaded: ProjectStatus) -> Result<bool, DbError> {
        Ok(store_project_status(&self.pool, project, loaded).await?)
    }

    async fn list_for_aspiration(
        &self,
        aspiration: LifeAspirationId,
    ) -> Result<Vec<Project>, DbError> {
        let rows: Vec<ChildRow> = sqlx::query_as(
            "SELECT p.id, p.goal_id, p.title, p.target, p.status \
             FROM projects p JOIN goals g ON g.id = p.goal_id WHERE g.aspiration_id = $1",
        )
        .bind(Uuid::from(aspiration))
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_project).collect()
    }

    /// One grouped query for the whole aspiration.
    async fn open_action_counts(
        &self,
        aspiration: LifeAspirationId,
    ) -> Result<OpenActionCounts, DbError> {
        let rows: Vec<(Uuid, i64)> = sqlx::query_as(
            "SELECT a.project_id, count(*) FROM actions a \
             JOIN projects p ON p.id = a.project_id JOIN goals g ON g.id = p.goal_id \
             WHERE g.aspiration_id = $1 AND a.completed_on IS NULL AND a.dropped_on IS NULL \
             GROUP BY a.project_id",
        )
        .bind(Uuid::from(aspiration))
        .fetch_all(&self.pool)
        .await?;
        Ok(counts(rows))
    }

    async fn list_active(&self) -> Result<Vec<Project>, DbError> {
        let rows: Vec<ChildRow> = sqlx::query_as(
            "SELECT id, goal_id, title, target, status FROM projects \
             WHERE status = $1 ORDER BY lower(title), id",
        )
        .bind(project_status_column(ProjectStatus::Active))
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_project).collect()
    }

    async fn open_action_counts_of_active(&self) -> Result<OpenActionCounts, DbError> {
        let rows: Vec<(Uuid, i64)> = sqlx::query_as(
            "SELECT a.project_id, count(*) FROM actions a \
             JOIN projects p ON p.id = a.project_id \
             WHERE p.status = $1 AND a.completed_on IS NULL AND a.dropped_on IS NULL \
             GROUP BY a.project_id",
        )
        .bind(project_status_column(ProjectStatus::Active))
        .fetch_all(&self.pool)
        .await?;
        Ok(counts(rows))
    }

    async fn save_details(&self, project: &Project) -> Result<(), DbError> {
        sqlx::query("UPDATE projects SET title = $2, target = $3 WHERE id = $1")
            .bind(Uuid::from(project.id()))
            .bind(project.title().as_str())
            .bind(project.target())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn list(&self) -> Result<Vec<Project>, DbError> {
        let rows: Vec<ChildRow> =
            sqlx::query_as("SELECT id, goal_id, title, target, status FROM projects ORDER BY target, created_at, id")
                .fetch_all(&self.pool)
                .await?;
        rows.into_iter().map(parse_project).collect()
    }
}

impl PillarsRepository for PgPillars {
    type Error = DbError;

    /// The migration seeds the one row, so it is always there.
    async fn get(&self) -> Result<PillarsAndPurpose, DbError> {
        let (purpose, pillars, version): (String, Vec<String>, i64) =
            sqlx::query_as("SELECT purpose, pillars, version FROM pillars_and_purpose")
                .fetch_one(&self.pool)
                .await?;
        let bad = |e: &dyn std::fmt::Display| DbError::BadPillars(e.to_string());
        let pillars = pillars
            .iter()
            .map(|p| PillarText::parse(p))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| bad(&e))?;
        PillarsAndPurpose::restore(&purpose, pillars, version).map_err(|e| bad(&e))
    }

    async fn save(&self, set: &PillarsAndPurpose, loaded: i64) -> Result<bool, DbError> {
        let pillars: Vec<&str> = set.pillars().iter().map(PillarText::as_str).collect();
        let result = sqlx::query(
            "UPDATE pillars_and_purpose SET purpose = $1, pillars = $2, version = $3 \
             WHERE version = $4",
        )
        .bind(set.purpose())
        .bind(&pillars)
        .bind(set.version())
        .bind(loaded)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }
}

pub struct PgRoutines {
    pool: PgPool,
}

impl PgRoutines {
    pub fn new(pool: PgPool) -> Self {
        PgRoutines { pool }
    }
}

/// The columns of a `RoutineRow` for the Routine `r`.
macro_rules! routine_columns {
    () => {
        "r.id, r.goal_id, r.title, r.status, r.weekdays, r.month_day, r.starts_on, \
         r.created_on, r.planned_through"
    };
}

/// A Routine's row: id, goal id if any, title, status, days of the week, day of the
/// month, start, day of creation, last planned day.
type RoutineRow = (
    Uuid,
    Option<Uuid>,
    String,
    String,
    Vec<i16>,
    Option<i16>,
    Option<NaiveDate>,
    NaiveDate,
    Option<NaiveDate>,
);

impl RoutineRepository for PgRoutines {
    type Error = DbError;

    async fn get(&self, id: RoutineId) -> Result<Option<Routine>, DbError> {
        let row: Option<RoutineRow> = sqlx::query_as(concat!(
            "SELECT ",
            routine_columns!(),
            " FROM routines r WHERE r.id = $1"
        ))
        .bind(Uuid::from(id))
        .fetch_optional(&self.pool)
        .await?;
        row.map(parse_routine).transpose()
    }

    async fn insert(&self, routine: &Routine) -> Result<ChildInsert, DbError> {
        let result = sqlx::query(
            "INSERT INTO routines (id, goal_id, title, status, weekdays, month_day, starts_on, created_on, planned_through) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) ON CONFLICT (id) DO NOTHING",
        )
        .bind(Uuid::from(routine.id()))
        .bind(routine.goal().map(Uuid::from))
        .bind(routine.title().as_str())
        .bind(routine_status_column(routine.status()))
        .bind(weekdays_column(routine.days()))
        .bind(month_day_column(routine.days()))
        .bind(routine.starts_on())
        .bind(routine.created_on())
        .bind(routine.planned_through())
        .execute(&self.pool)
        .await;
        child_insert(result)
    }

    async fn save_status(&self, routine: &Routine, loaded: RoutineStatus) -> Result<bool, DbError> {
        Ok(store_routine_status(&self.pool, routine, loaded).await?)
    }

    async fn save_details(&self, routine: &Routine) -> Result<(), DbError> {
        sqlx::query("UPDATE routines SET title = $2, weekdays = $3, month_day = $4, starts_on = $5 WHERE id = $1")
            .bind(Uuid::from(routine.id()))
            .bind(routine.title().as_str())
            .bind(weekdays_column(routine.days()))
            .bind(month_day_column(routine.days()))
            .bind(routine.starts_on())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn save_planned_through(&self, routine: &Routine) -> Result<(), DbError> {
        sqlx::query(
            "UPDATE routines SET planned_through = GREATEST(planned_through, $2) WHERE id = $1",
        )
        .bind(Uuid::from(routine.id()))
        .bind(routine.planned_through())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn list_for_aspiration(
        &self,
        aspiration: LifeAspirationId,
    ) -> Result<Vec<Routine>, DbError> {
        let rows: Vec<RoutineRow> = sqlx::query_as(concat!(
            "SELECT ",
            routine_columns!(),
            " FROM routines r JOIN goals g ON g.id = r.goal_id WHERE g.aspiration_id = $1"
        ))
        .bind(Uuid::from(aspiration))
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_routine).collect()
    }

    async fn list(&self) -> Result<Vec<Routine>, DbError> {
        let rows: Vec<RoutineRow> = sqlx::query_as(concat!(
            "SELECT ",
            routine_columns!(),
            " FROM routines r ORDER BY r.created_at, r.id"
        ))
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_routine).collect()
    }
}

/// `ON CONFLICT (id) DO NOTHING` skips the row before its foreign key is
/// checked, so a taken id wins over a missing parent.
fn child_insert(result: Result<PgQueryResult, sqlx::Error>) -> Result<ChildInsert, DbError> {
    match result {
        Ok(done) if done.rows_affected() == 1 => Ok(ChildInsert::Stored),
        Ok(_) => Ok(ChildInsert::IdTaken),
        Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => {
            Ok(ChildInsert::ParentMissing)
        }
        Err(e) => Err(e.into()),
    }
}

/// `false` when what the updated row names, such as a Goal's aspiration, is not stored.
fn parent_stored(result: Result<PgQueryResult, sqlx::Error>) -> Result<bool, DbError> {
    match result {
        Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => Ok(false),
        result => Ok(result.map(|_| true)?),
    }
}

fn parse_title(kind: &'static str, id: Uuid, title: &str) -> Result<Title, DbError> {
    Title::parse(title).map_err(|e| DbError::BadRow {
        kind,
        id,
        field: "title",
        reason: e.to_string(),
    })
}

pub fn bad_word(kind: &'static str, id: Uuid, field: &'static str, word: &str) -> DbError {
    DbError::BadRow {
        kind,
        id,
        field,
        reason: format!("{word:?}"),
    }
}

fn parse_aspiration((id, title, why, activity): AspirationRow) -> Result<LifeAspiration, DbError> {
    const KIND: &str = "Life Aspiration";
    let title = parse_title(KIND, id, &title)?;
    let activity =
        parse_activity(&activity).ok_or_else(|| bad_word(KIND, id, "activity", &activity))?;
    Ok(LifeAspiration::restore(id.into(), title, &why, activity))
}

fn counts(rows: Vec<(Uuid, i64)>) -> OpenActionCounts {
    rows.into_iter()
        .map(|(id, count)| (id.into(), u32::try_from(count).unwrap_or(u32::MAX)))
        .collect()
}

fn parse_goal(
    (
        id,
        aspiration,
        title,
        target,
        status,
        topics,
        created_on,
        tracker,
        reach,
        starts_on,
        dropped_on,
    ): GoalRow,
) -> Result<Goal, DbError> {
    const KIND: &str = "Goal";
    let title = parse_title(KIND, id, &title)?;
    let status = parse_goal_status(&status).ok_or_else(|| bad_word(KIND, id, "status", &status))?;
    let topics = topic_set(topics).map_err(|reason| DbError::BadRow {
        kind: KIND,
        id,
        field: "topics",
        reason,
    })?;
    let reach = reach
        .map(Decimal::from_hundredths)
        .transpose()
        .map_err(|e| DbError::BadRow {
            kind: KIND,
            id,
            field: "reach_hundredths",
            reason: e.to_string(),
        })?;
    Ok(Goal::restore(
        id.into(),
        aspiration.into(),
        title,
        target,
        status,
        topics,
        created_on,
        tracker.map(|tracker| GoalMeasure::restore(tracker.into(), reach)),
        starts_on,
        dropped_on,
    ))
}

fn parse_project((id, goal, title, target, status): ChildRow) -> Result<Project, DbError> {
    const KIND: &str = "Project";
    let title = parse_title(KIND, id, &title)?;
    let status =
        parse_project_status(&status).ok_or_else(|| bad_word(KIND, id, "status", &status))?;
    Ok(Project::restore(
        id.into(),
        goal.into(),
        title,
        target,
        status,
    ))
}

fn parse_routine(
    (id, goal, title, status, weekdays, month_day, starts_on, created_on, planned_through): RoutineRow,
) -> Result<Routine, DbError> {
    const KIND: &str = "Routine";
    let title = parse_title(KIND, id, &title)?;
    let status =
        parse_routine_status(&status).ok_or_else(|| bad_word(KIND, id, "status", &status))?;
    let number = |day: i16| u32::try_from(day).unwrap_or(0);
    let days = RoutineDays::from_fields(weekdays.into_iter().map(number), month_day.map(number))
        .map_err(|e| bad_word(KIND, id, "days", &e.to_string()))?;
    Ok(Routine::restore(
        id.into(),
        goal.map(Into::into),
        title,
        status,
        days,
        starts_on,
        created_on,
        planned_through,
    ))
}

fn weekdays_column(days: RoutineDays) -> Vec<i16> {
    (days.weekdays().iso_numbers())
        .map(|day| day as i16)
        .collect()
}

fn month_day_column(days: RoutineDays) -> Option<i16> {
    days.month_day().map(|day| day.number() as i16)
}

/// The words the migration's CHECK on `activity` allows.
fn activity_column(activity: Activity) -> &'static str {
    match activity {
        Activity::Active => "active",
        Activity::Inactive => "inactive",
    }
}

pub fn parse_activity(column: &str) -> Option<Activity> {
    Some(match column {
        "active" => Activity::Active,
        "inactive" => Activity::Inactive,
        _ => return None,
    })
}

/// The words the migration's CHECK on `goals.status` allows.
fn goal_status_column(status: GoalStatus) -> &'static str {
    match status {
        GoalStatus::NotStarted => "not_started",
        GoalStatus::Active => "active",
        GoalStatus::Completed => "completed",
        GoalStatus::Dropped => "dropped",
    }
}

pub fn parse_goal_status(column: &str) -> Option<GoalStatus> {
    Some(match column {
        "not_started" => GoalStatus::NotStarted,
        "active" => GoalStatus::Active,
        "completed" => GoalStatus::Completed,
        "dropped" => GoalStatus::Dropped,
        _ => return None,
    })
}

/// The words the migration's CHECK on `projects.status` allows.
fn project_status_column(status: ProjectStatus) -> &'static str {
    match status {
        ProjectStatus::Planned => "planned",
        ProjectStatus::Active => "active",
        ProjectStatus::OnHold => "on_hold",
        ProjectStatus::Completed => "completed",
        ProjectStatus::Dropped => "dropped",
    }
}

pub fn parse_project_status(column: &str) -> Option<ProjectStatus> {
    Some(match column {
        "planned" => ProjectStatus::Planned,
        "active" => ProjectStatus::Active,
        "on_hold" => ProjectStatus::OnHold,
        "completed" => ProjectStatus::Completed,
        "dropped" => ProjectStatus::Dropped,
        _ => return None,
    })
}

/// The words the migration's CHECK on `routines.status` allows.
fn routine_status_column(status: RoutineStatus) -> &'static str {
    match status {
        RoutineStatus::Active => "active",
        RoutineStatus::Paused => "paused",
        RoutineStatus::Dropped => "dropped",
    }
}

fn parse_routine_status(column: &str) -> Option<RoutineStatus> {
    Some(match column {
        "active" => RoutineStatus::Active,
        "paused" => RoutineStatus::Paused,
        "dropped" => RoutineStatus::Dropped,
        _ => return None,
    })
}
