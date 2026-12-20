use std::ops::RangeInclusive;

use chrono::NaiveDate;
use domain::{ReviewStep, WeekStart, WeeklyReview, WeeklyReviewRepository};
use sqlx::PgPool;

pub struct PgWeeklyReviews {
    pool: PgPool,
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error("the stored weekly review of {week} is bad: {reason}")]
    BadRow { week: NaiveDate, reason: String },
}

impl PgWeeklyReviews {
    pub fn new(pool: PgPool) -> Self {
        PgWeeklyReviews { pool }
    }
}

impl WeeklyReviewRepository for PgWeeklyReviews {
    type Error = DbError;

    async fn get(&self, week: WeekStart) -> Result<WeeklyReview, DbError> {
        let row: Option<(Vec<String>, String, bool, i64)> = sqlx::query_as(
            "SELECT done_steps, notes, completed, version FROM weekly_reviews WHERE week = $1",
        )
        .bind(week.monday())
        .fetch_optional(&self.pool)
        .await?;
        let Some((done_steps, notes, completed, version)) = row else {
            return Ok(WeeklyReview::empty(week));
        };
        parse_review(week.monday(), done_steps, &notes, completed, version)
    }

    /// Version 0 has no row, so its save is an INSERT that skips an existing
    /// row. Of two first saves, the second waits on the first's row and then
    /// skips it, so exactly one lands. A later save is an UPDATE that matches
    /// only the version it read.
    async fn save(&self, review: &WeeklyReview, loaded: i64) -> Result<bool, DbError> {
        let done_steps: Vec<&str> = review
            .done_steps()
            .iter()
            .map(|s| step_column(*s))
            .collect();
        let week = review.week().monday();
        let written = if loaded == 0 {
            sqlx::query(
                "INSERT INTO weekly_reviews (week, done_steps, notes, completed, version) \
                 VALUES ($1, $2, $3, $4, $5) ON CONFLICT (week) DO NOTHING",
            )
            .bind(week)
            .bind(&done_steps)
            .bind(review.notes())
            .bind(review.completed())
            .bind(review.version())
            .execute(&self.pool)
            .await?
        } else {
            sqlx::query(
                "UPDATE weekly_reviews SET done_steps = $2, notes = $3, completed = $4, \
                 version = $5 WHERE week = $1 AND version = $6",
            )
            .bind(week)
            .bind(&done_steps)
            .bind(review.notes())
            .bind(review.completed())
            .bind(review.version())
            .bind(loaded)
            .execute(&self.pool)
            .await?
        };
        Ok(written.rows_affected() == 1)
    }

    async fn of_weeks_in(
        &self,
        mondays: RangeInclusive<NaiveDate>,
    ) -> Result<Vec<WeeklyReview>, DbError> {
        let rows: Vec<(NaiveDate, Vec<String>, String, bool, i64)> = sqlx::query_as(
            "SELECT week, done_steps, notes, completed, version FROM weekly_reviews \
             WHERE week BETWEEN $1 AND $2",
        )
        .bind(mondays.start())
        .bind(mondays.end())
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|(week, done_steps, notes, completed, version)| {
                parse_review(week, done_steps, &notes, completed, version)
            })
            .collect()
    }
}

fn parse_review(
    monday: NaiveDate,
    done_steps: Vec<String>,
    notes: &str,
    completed: bool,
    version: i64,
) -> Result<WeeklyReview, DbError> {
    let bad = |reason: String| DbError::BadRow {
        week: monday,
        reason,
    };
    let week = WeekStart::parse(monday).map_err(|e| bad(e.to_string()))?;
    let done_steps = done_steps
        .iter()
        .map(|column| parse_step(column).ok_or_else(|| bad(format!("unknown step {column:?}"))))
        .collect::<Result<_, _>>()?;
    Ok(WeeklyReview::restore(
        week, done_steps, notes, completed, version,
    ))
}

fn step_column(step: ReviewStep) -> &'static str {
    match step {
        ReviewStep::Pillars => "pillars",
        ReviewStep::AspirationsWithoutGoal => "aspirations_without_goal",
        ReviewStep::StalledProjects => "stalled_projects",
        ReviewStep::DuoCyclePriorities => "duo_cycle_priorities",
        ReviewStep::PlanNextWeek => "plan_next_week",
    }
}

fn parse_step(column: &str) -> Option<ReviewStep> {
    ReviewStep::ALL
        .into_iter()
        .find(|step| step_column(*step) == column)
}
