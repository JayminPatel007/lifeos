use std::ops::RangeInclusive;

use chrono::NaiveDate;
use domain::{
    DuoCycle, DuoCycleId, DuoCycleInsert, DuoCycleRepository, DuoCycleSave, DuoPriority, GoalId,
    Title, WeekStart,
};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

pub struct PgDuoCycles {
    pool: PgPool,
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error("stored DuoCycle {id} is bad: {reason}")]
    BadRow { id: Uuid, reason: String },
}

/// One priority of a cycle with the cycle's columns beside it: id,
/// start_date, version, title, goal_id, achieved.
type Row = (Uuid, NaiveDate, i64, String, Option<Uuid>, bool);

impl PgDuoCycles {
    pub fn new(pool: PgPool) -> Self {
        PgDuoCycles { pool }
    }
}

/// Each read is one statement that joins a cycle to its priorities, so
/// both come from the same snapshot. Every stored cycle has a priority.
impl DuoCycleRepository for PgDuoCycles {
    type Error = DbError;

    async fn get(&self, id: DuoCycleId) -> Result<Option<DuoCycle>, DbError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT c.id, c.start_date, c.version, p.title, p.goal_id, p.achieved \
             FROM duo_cycles c JOIN duo_priorities p ON p.cycle_id = c.id \
             WHERE c.id = $1 ORDER BY p.position",
        )
        .bind(Uuid::from(id))
        .fetch_all(&self.pool)
        .await?;
        parse_cycle(rows)
    }

    /// Creates take turns. Two inserts whose days overlap can each wait on
    /// the other's exclusion check, and Postgres then aborts one with a
    /// deadlock. In turn, each insert sees every earlier create committed.
    async fn insert(&self, cycle: &DuoCycle) -> Result<DuoCycleInsert, DbError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("LOCK TABLE duo_cycles IN SHARE ROW EXCLUSIVE MODE")
            .execute(&mut *tx)
            .await?;
        let result = sqlx::query(
            "INSERT INTO duo_cycles (id, start_date, version) VALUES ($1, $2, $3) \
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(Uuid::from(cycle.id()))
        .bind(cycle.start().monday())
        .bind(cycle.version())
        .execute(&mut *tx)
        .await;
        match result {
            Ok(done) if done.rows_affected() == 0 => return Ok(DuoCycleInsert::IdTaken),
            Ok(_) => {}
            Err(sqlx::Error::Database(e)) if e.constraint() == Some("duo_cycles_no_overlap") => {
                return Ok(DuoCycleInsert::Overlaps);
            }
            Err(e) => return Err(e.into()),
        }
        if !insert_priorities(&mut tx, cycle).await? {
            return Ok(DuoCycleInsert::GoalMissing);
        }
        tx.commit().await?;
        Ok(DuoCycleInsert::Stored)
    }

    /// The version check takes the row's lock, so a second save at the same
    /// version waits for the first, then finds the version moved on.
    async fn save(&self, cycle: &DuoCycle, loaded: i64) -> Result<DuoCycleSave, DbError> {
        let mut tx = self.pool.begin().await?;
        let updated =
            sqlx::query("UPDATE duo_cycles SET version = $2 WHERE id = $1 AND version = $3")
                .bind(Uuid::from(cycle.id()))
                .bind(cycle.version())
                .bind(loaded)
                .execute(&mut *tx)
                .await?;
        if updated.rows_affected() == 0 {
            return Ok(DuoCycleSave::Stale);
        }
        sqlx::query("DELETE FROM duo_priorities WHERE cycle_id = $1")
            .bind(Uuid::from(cycle.id()))
            .execute(&mut *tx)
            .await?;
        if !insert_priorities(&mut tx, cycle).await? {
            return Ok(DuoCycleSave::GoalMissing);
        }
        tx.commit().await?;
        Ok(DuoCycleSave::Stored)
    }

    async fn list(&self) -> Result<Vec<DuoCycle>, DbError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT c.id, c.start_date, c.version, p.title, p.goal_id, p.achieved \
             FROM duo_cycles c JOIN duo_priorities p ON p.cycle_id = c.id \
             ORDER BY c.start_date, p.position",
        )
        .fetch_all(&self.pool)
        .await?;
        parse_cycles(&rows)
    }

    async fn containing(&self, day: NaiveDate) -> Result<Option<DuoCycle>, DbError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT c.id, c.start_date, c.version, p.title, p.goal_id, p.achieved \
             FROM duo_cycles c JOIN duo_priorities p ON p.cycle_id = c.id \
             WHERE daterange(c.start_date, c.start_date + 56) @> $1::date \
             ORDER BY p.position",
        )
        .bind(day)
        .fetch_all(&self.pool)
        .await?;
        parse_cycle(rows)
    }

    async fn starting_in(&self, days: RangeInclusive<NaiveDate>) -> Result<Vec<DuoCycle>, DbError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT c.id, c.start_date, c.version, p.title, p.goal_id, p.achieved \
             FROM duo_cycles c JOIN duo_priorities p ON p.cycle_id = c.id \
             WHERE c.start_date BETWEEN $1 AND $2 \
             ORDER BY c.start_date, p.position",
        )
        .bind(days.start())
        .bind(days.end())
        .fetch_all(&self.pool)
        .await?;
        parse_cycles(&rows)
    }
}

/// Returns `false` when a priority names a Goal that is not stored. The
/// failed statement aborts `tx`, so the caller drops it and nothing lands.
async fn insert_priorities(
    tx: &mut Transaction<'_, Postgres>,
    cycle: &DuoCycle,
) -> Result<bool, DbError> {
    for (position, priority) in cycle.priorities().iter().enumerate() {
        let result = sqlx::query(
            "INSERT INTO duo_priorities (cycle_id, position, title, goal_id, achieved) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(Uuid::from(cycle.id()))
        .bind(position as i16)
        .bind(priority.title.as_str())
        .bind(priority.goal.map(Uuid::from))
        .bind(priority.achieved)
        .execute(&mut **tx)
        .await;
        match result {
            Ok(_) => {}
            Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => return Ok(false),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(true)
}

/// The rows of each cycle follow one another.
fn parse_cycles(rows: &[Row]) -> Result<Vec<DuoCycle>, DbError> {
    rows.chunk_by(|a, b| a.0 == b.0)
        .map(|cycle| parse_cycle(cycle.to_vec()).map(|c| c.expect("a chunk has a row")))
        .collect()
}

/// The rows of one cycle, in position order, or none.
fn parse_cycle(rows: Vec<Row>) -> Result<Option<DuoCycle>, DbError> {
    let Some(&(id, start, version, ..)) = rows.first() else {
        return Ok(None);
    };
    let bad = |reason: String| DbError::BadRow { id, reason };
    let start = WeekStart::parse(start).map_err(|e| bad(format!("start {start}: {e}")))?;
    let priorities = rows
        .into_iter()
        .map(|(_, _, _, title, goal, achieved)| {
            Ok(DuoPriority {
                title: Title::parse(&title).map_err(|e| bad(format!("title {title:?}: {e}")))?,
                goal: goal.map(GoalId::from),
                achieved,
            })
        })
        .collect::<Result<Vec<_>, DbError>>()?;
    DuoCycle::restore(id.into(), start, priorities, version)
        .map(Some)
        .map_err(|e| bad(e.to_string()))
}
