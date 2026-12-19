use std::time::Duration;

use sqlx::migrate::{Migrate, MigrateError, Migrator};
use sqlx::postgres::{PgConnectOptions, PgConnection};
use sqlx::{ConnectOptions, Connection};

static MIGRATOR: Migrator = sqlx::migrate!();
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

pub struct Outcome {
    pub applied_now: Vec<i64>,
    pub version: Option<i64>,
}

pub async fn run(database: &PgConnectOptions) -> Result<Outcome, Box<dyn std::error::Error>> {
    let mut conn = tokio::time::timeout(CONNECT_TIMEOUT, database.connect())
        .await
        .map_err(|_| {
            format!("cannot connect to the database: no answer within {CONNECT_TIMEOUT:?}")
        })?
        .map_err(|e| format!("cannot connect to the database: {e}"))?;
    let before = applied_versions(&mut conn).await?;
    MIGRATOR.run(&mut conn).await?;
    let after = applied_versions(&mut conn).await?;
    conn.close().await?;
    Ok(Outcome {
        version: after.last().copied(),
        applied_now: after.into_iter().filter(|v| !before.contains(v)).collect(),
    })
}

async fn applied_versions(conn: &mut PgConnection) -> Result<Vec<i64>, MigrateError> {
    conn.ensure_migrations_table(&MIGRATOR.table_name).await?;
    let applied = conn.list_applied_migrations(&MIGRATOR.table_name).await?;
    Ok(applied.into_iter().map(|m| m.version).collect())
}
