use chrono::NaiveDate;
use domain::{ActionId, DailyEntry, DailyEntryRepository, DailyEntrySave, WeekStart};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

pub struct PgDailyEntries {
    pool: PgPool,
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error("the stored daily entry for {date} is bad: {reason}")]
    BadEntry { date: NaiveDate, reason: String },
}

impl PgDailyEntries {
    pub fn new(pool: PgPool) -> Self {
        PgDailyEntries { pool }
    }
}

impl DailyEntryRepository for PgDailyEntries {
    type Error = DbError;

    async fn get(&self, date: NaiveDate) -> Result<DailyEntry, DbError> {
        let row: Option<(String, i64, Vec<Uuid>)> = sqlx::query_as(
            "SELECT e.reflection, e.version, \
             ARRAY(SELECT s.action_id FROM daily_entry_stars s \
                   WHERE s.date = e.date ORDER BY s.position) \
             FROM daily_entries e WHERE e.date = $1",
        )
        .bind(date)
        .fetch_optional(&self.pool)
        .await?;
        let Some((reflection, version, success)) = row else {
            return Ok(DailyEntry::empty(date));
        };
        restore(date, success, &reflection, version)
    }

    async fn in_week(&self, week: WeekStart) -> Result<Vec<DailyEntry>, DbError> {
        let [monday, .., sunday] = week.days();
        let rows: Vec<(NaiveDate, String, i64, Vec<Uuid>)> = sqlx::query_as(
            "SELECT e.date, e.reflection, e.version, \
             ARRAY(SELECT s.action_id FROM daily_entry_stars s \
                   WHERE s.date = e.date ORDER BY s.position) \
             FROM daily_entries e WHERE e.date BETWEEN $1 AND $2",
        )
        .bind(monday)
        .bind(sunday)
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|(date, reflection, version, success)| {
                restore(date, success, &reflection, version)
            })
            .collect()
    }

    async fn starred(&self, actions: &[ActionId]) -> Result<Vec<ActionId>, DbError> {
        let ids: Vec<Uuid> = sqlx::query_scalar(
            "SELECT a.id FROM actions a \
             JOIN daily_entry_stars s ON s.action_id = a.id AND s.date = a.do_date \
             WHERE a.id = ANY($1)",
        )
        .bind(actions.iter().map(|id| Uuid::from(*id)).collect::<Vec<_>>())
        .fetch_all(&self.pool)
        .await?;
        Ok(ids.into_iter().map(ActionId::from).collect())
    }

    async fn save(&self, entry: &DailyEntry, loaded: i64) -> Result<DailyEntrySave, DbError> {
        let mut tx = self.pool.begin().await?;
        let saved = store_entry(&mut tx, entry, loaded).await?;
        if saved == DailyEntrySave::Stored {
            tx.commit().await?;
        }
        Ok(saved)
    }
}

/// The entry of each of `days`. A day that was never saved has an empty one.
pub async fn entries_on(pool: &PgPool, days: &[NaiveDate]) -> Result<Vec<DailyEntry>, DbError> {
    let rows: Vec<(NaiveDate, String, i64, Vec<Uuid>)> = sqlx::query_as(
        "SELECT d.date, COALESCE(e.reflection, ''), COALESCE(e.version, 0), \
         ARRAY(SELECT s.action_id FROM daily_entry_stars s \
               WHERE s.date = d.date ORDER BY s.position) \
         FROM unnest($1::date[]) AS d(date) LEFT JOIN daily_entries e ON e.date = d.date",
    )
    .bind(days)
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(|(date, reflection, version, success)| restore(date, success, &reflection, version))
        .collect()
}

fn restore(
    date: NaiveDate,
    success: Vec<Uuid>,
    reflection: &str,
    version: i64,
) -> Result<DailyEntry, DbError> {
    let success = success.into_iter().map(ActionId::from).collect();
    DailyEntry::restore(date, success, reflection, version).map_err(|e| DbError::BadEntry {
        date,
        reason: e.to_string(),
    })
}

/// Writes `entry` over the stored version `loaded` on `conn`, which must be
/// inside a transaction the caller commits only on `Stored`.
///
/// Version 0 has no row, so its save is an INSERT that skips an existing
/// row. Of two first saves, the second waits on the first's row and then
/// skips it, so exactly one lands. A later save is an UPDATE that matches
/// only the version it read. The star foreign keys refuse an Action that
/// is gone, or that was moved or dropped before that day had passed.
pub async fn store_entry(
    conn: &mut PgConnection,
    entry: &DailyEntry,
    loaded: i64,
) -> Result<DailyEntrySave, sqlx::Error> {
    let written = if loaded == 0 {
        sqlx::query(
            "INSERT INTO daily_entries (date, reflection, version) VALUES ($1, $2, $3) \
             ON CONFLICT (date) DO NOTHING",
        )
        .bind(entry.date())
        .bind(entry.reflection())
        .bind(entry.version())
        .execute(&mut *conn)
        .await?
    } else {
        sqlx::query(
            "UPDATE daily_entries SET reflection = $2, version = $3 \
             WHERE date = $1 AND version = $4",
        )
        .bind(entry.date())
        .bind(entry.reflection())
        .bind(entry.version())
        .bind(loaded)
        .execute(&mut *conn)
        .await?
    };
    if written.rows_affected() != 1 {
        return Ok(DailyEntrySave::Stale);
    }
    sqlx::query("DELETE FROM daily_entry_stars WHERE date = $1")
        .bind(entry.date())
        .execute(&mut *conn)
        .await?;
    let success: Vec<Uuid> = entry.success().iter().copied().map(Uuid::from).collect();
    let starred = sqlx::query(
        "INSERT INTO daily_entry_stars (date, action_id, position, has_passed) \
         SELECT $1, s.id, s.position::smallint, EXISTS ( \
             SELECT FROM action_passed_days p WHERE p.action_id = s.id AND p.day = $1) \
         FROM unnest($2::uuid[]) WITH ORDINALITY AS s(id, position)",
    )
    .bind(entry.date())
    .bind(&success)
    .execute(&mut *conn)
    .await;
    match starred {
        Ok(_) => Ok(DailyEntrySave::Stored),
        Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => {
            Ok(DailyEntrySave::ActionOffDay)
        }
        Err(e) => Err(e),
    }
}
