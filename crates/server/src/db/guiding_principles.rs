use domain::{GuidingPrinciples, GuidingPrinciplesError, GuidingPrinciplesRepository};
use sqlx::PgPool;

pub struct PgGuidingPrinciples {
    pool: PgPool,
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error("the stored Guiding Principles are bad: {0}")]
    Bad(#[from] GuidingPrinciplesError),
}

impl PgGuidingPrinciples {
    pub fn new(pool: PgPool) -> Self {
        PgGuidingPrinciples { pool }
    }
}

impl GuidingPrinciplesRepository for PgGuidingPrinciples {
    type Error = DbError;

    /// The migration seeds the one row, so it is always there.
    async fn get(&self) -> Result<GuidingPrinciples, DbError> {
        let (text, version): (String, i64) =
            sqlx::query_as("SELECT text, version FROM guiding_principles")
                .fetch_one(&self.pool)
                .await?;
        Ok(GuidingPrinciples::restore(&text, version)?)
    }

    async fn save(&self, page: &GuidingPrinciples, loaded: i64) -> Result<bool, DbError> {
        let result =
            sqlx::query("UPDATE guiding_principles SET text = $1, version = $2 WHERE version = $3")
                .bind(page.text())
                .bind(page.version())
                .bind(loaded)
                .execute(&self.pool)
                .await?;
        Ok(result.rows_affected() == 1)
    }
}
