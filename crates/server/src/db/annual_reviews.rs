use chrono::NaiveDate;
use domain::{AnnualReflection, AnnualReview, AnnualReviewRepository, ReflectionText, Year};
use sqlx::PgPool;

pub struct PgAnnualReviews {
    pool: PgPool,
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error("the stored annual review of {year} is bad: {reason}")]
    BadRow { year: i32, reason: String },
}

impl PgAnnualReviews {
    pub fn new(pool: PgPool) -> Self {
        PgAnnualReviews { pool }
    }
}

impl AnnualReviewRepository for PgAnnualReviews {
    type Error = DbError;

    async fn get(&self, year: Year) -> Result<Option<AnnualReview>, DbError> {
        let row: Option<(String, String, String, bool, i64)> = sqlx::query_as(
            "SELECT highlights, lessons, next_focus, completed, version \
             FROM annual_reviews WHERE year = $1",
        )
        .bind(year.get())
        .fetch_optional(&self.pool)
        .await?;
        let Some((highlights, lessons, next_focus, completed, version)) = row else {
            return Ok(None);
        };
        let text = |field: &str, raw: &str| {
            ReflectionText::parse(raw).map_err(|e| DbError::BadRow {
                year: year.get(),
                reason: format!("{field}: {e}"),
            })
        };
        let reflection = AnnualReflection {
            highlights: text("highlights", &highlights)?,
            lessons: text("lessons", &lessons)?,
            next_focus: text("next_focus", &next_focus)?,
        };
        Ok(Some(AnnualReview::restore(
            year, reflection, completed, version,
        )))
    }

    /// Version 0 has no row, so its save is an INSERT that skips an existing
    /// row. Of two first saves, the second waits on the first's row and then
    /// skips it, so exactly one lands. A later save is an UPDATE that matches
    /// only the version it read.
    async fn save(&self, review: &AnnualReview, loaded: i64) -> Result<bool, DbError> {
        let reflection = review.reflection();
        let sql = if loaded == 0 {
            "INSERT INTO annual_reviews \
             (year, highlights, lessons, next_focus, completed, version) \
             VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (year) DO NOTHING"
        } else {
            "UPDATE annual_reviews SET highlights = $2, lessons = $3, next_focus = $4, \
             completed = $5, version = $6 WHERE year = $1 AND version = $7"
        };
        let mut query = sqlx::query(sql)
            .bind(review.year().get())
            .bind(reflection.highlights.as_str())
            .bind(reflection.lessons.as_str())
            .bind(reflection.next_focus.as_str())
            .bind(review.completed())
            .bind(review.version());
        if loaded != 0 {
            query = query.bind(loaded);
        }
        let written = query.execute(&self.pool).await?;
        Ok(written.rows_affected() == 1)
    }

    /// Each part reads one end of an index. `least` leaves out what is NULL.
    async fn first_day(&self) -> Result<Option<NaiveDate>, DbError> {
        let day = sqlx::query_scalar(
            "SELECT least( \
                 (SELECT min(do_date) FROM actions WHERE dropped_on IS NULL), \
                 (SELECT min(completed_on) FROM actions), \
                 (SELECT min(day) FROM action_passed_days), \
                 (SELECT min(date) FROM daily_entries), \
                 (SELECT min(on_date) FROM tracker_entries), \
                 (SELECT min(week) FROM weekly_reviews))",
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(day)
    }
}
