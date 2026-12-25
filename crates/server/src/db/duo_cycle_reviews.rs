use domain::{DuoCycleId, DuoCycleReview, DuoCycleReviewRepository, ReflectionText};
use sqlx::PgPool;
use uuid::Uuid;

pub struct PgDuoCycleReviews {
    pool: PgPool,
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error("the stored review of DuoCycle {cycle} is bad: {reason}")]
    BadRow { cycle: Uuid, reason: String },
}

type Row = (Uuid, String, bool, i64);

impl PgDuoCycleReviews {
    pub fn new(pool: PgPool) -> Self {
        PgDuoCycleReviews { pool }
    }
}

impl DuoCycleReviewRepository for PgDuoCycleReviews {
    type Error = DbError;

    async fn get(&self, cycle: DuoCycleId) -> Result<DuoCycleReview, DbError> {
        let row: Option<Row> = sqlx::query_as(
            "SELECT cycle_id, notes, completed, version FROM duo_cycle_reviews \
             WHERE cycle_id = $1",
        )
        .bind(Uuid::from(cycle))
        .fetch_optional(&self.pool)
        .await?;
        row.map_or_else(|| Ok(DuoCycleReview::empty(cycle)), parse_review)
    }

    /// Version 0 has no row, so its save is an INSERT that skips an existing
    /// row, and of two first saves exactly one lands. A later save is an
    /// UPDATE that matches only the version it read.
    async fn save(&self, review: &DuoCycleReview, loaded: i64) -> Result<bool, DbError> {
        let sql = if loaded == 0 {
            "INSERT INTO duo_cycle_reviews (cycle_id, notes, completed, version) \
             VALUES ($1, $2, $3, $4) ON CONFLICT (cycle_id) DO NOTHING"
        } else {
            "UPDATE duo_cycle_reviews SET notes = $2, completed = $3, version = $4 \
             WHERE cycle_id = $1 AND version = $5"
        };
        let mut query = sqlx::query(sql)
            .bind(Uuid::from(review.cycle()))
            .bind(review.notes().as_str())
            .bind(review.completed())
            .bind(review.version());
        if loaded != 0 {
            query = query.bind(loaded);
        }
        Ok(query.execute(&self.pool).await?.rows_affected() == 1)
    }

    async fn list(&self) -> Result<Vec<DuoCycleReview>, DbError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT r.cycle_id, r.notes, r.completed, r.version \
             FROM duo_cycle_reviews r JOIN duo_cycles c ON c.id = r.cycle_id \
             ORDER BY c.start_date",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_review).collect()
    }
}

fn parse_review((cycle, notes, completed, version): Row) -> Result<DuoCycleReview, DbError> {
    let notes = ReflectionText::parse(&notes).map_err(|e| DbError::BadRow {
        cycle,
        reason: e.to_string(),
    })?;
    Ok(DuoCycleReview::restore(
        cycle.into(),
        notes,
        completed,
        version,
    ))
}
