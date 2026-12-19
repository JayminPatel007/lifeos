use chrono::NaiveDate;
use domain::{Action, ActionId, ActionLink, ActionRepository, ActionState, Priority, Title};
use sqlx::PgPool;
use uuid::Uuid;

pub struct PgActions {
    pool: PgPool,
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error("stored Action {id} has a bad {field}: {reason}")]
    BadRow {
        id: Uuid,
        field: &'static str,
        reason: String,
    },
}

type ActionRow = (Uuid, String, NaiveDate, String, Option<NaiveDate>);

impl PgActions {
    pub fn new(pool: PgPool) -> Self {
        PgActions { pool }
    }
}

impl ActionRepository for PgActions {
    type Error = DbError;

    async fn get(&self, id: ActionId) -> Result<Option<Action>, DbError> {
        let row: Option<ActionRow> = sqlx::query_as(
            "SELECT id, title, do_date, priority, completed_on FROM actions WHERE id = $1",
        )
        .bind(Uuid::from(id))
        .fetch_optional(&self.pool)
        .await?;
        row.map(parse_row).transpose()
    }

    async fn insert(&self, action: &Action) -> Result<bool, DbError> {
        let result = sqlx::query(
            "INSERT INTO actions (id, title, do_date, priority, completed_on) \
             VALUES ($1, $2, $3, $4, $5) ON CONFLICT (id) DO NOTHING",
        )
        .bind(Uuid::from(action.id()))
        .bind(action.title().as_str())
        .bind(action.do_date())
        .bind(priority_column(action.priority()))
        .bind(completed_on(action.state()))
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    async fn update(&self, action: &Action, loaded: ActionState) -> Result<bool, DbError> {
        let result = sqlx::query(
            "UPDATE actions SET title = $2, do_date = $3, priority = $4, completed_on = $5 \
             WHERE id = $1 AND completed_on IS NOT DISTINCT FROM $6",
        )
        .bind(Uuid::from(action.id()))
        .bind(action.title().as_str())
        .bind(action.do_date())
        .bind(priority_column(action.priority()))
        .bind(completed_on(action.state()))
        .bind(completed_on(loaded))
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    async fn focus_candidates(&self, today: NaiveDate) -> Result<Vec<Action>, DbError> {
        let rows: Vec<ActionRow> = sqlx::query_as(
            "SELECT id, title, do_date, priority, completed_on FROM actions \
             WHERE (completed_on IS NULL AND do_date <= $1) OR completed_on = $1",
        )
        .bind(today)
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_row).collect()
    }
}

/// The one place a stored row becomes an `Action`. A row the domain rejects
/// is an error for the request, not a panic.
fn parse_row((id, title, do_date, priority, completed_on): ActionRow) -> Result<Action, DbError> {
    let bad = |field, reason: String| DbError::BadRow { id, field, reason };
    let title = Title::parse(&title).map_err(|e| bad("title", e.to_string()))?;
    let priority =
        parse_priority(&priority).ok_or_else(|| bad("priority", format!("{priority:?}")))?;
    let state = match completed_on {
        None => ActionState::Open,
        Some(completed_on) => ActionState::Done { completed_on },
    };
    Ok(Action::restore(
        id.into(),
        title,
        do_date,
        priority,
        state,
        ActionLink::None,
    ))
}

fn completed_on(state: ActionState) -> Option<NaiveDate> {
    match state {
        ActionState::Open => None,
        ActionState::Done { completed_on } => Some(completed_on),
    }
}

/// The words the migration's CHECK on `priority` allows.
fn priority_column(priority: Priority) -> &'static str {
    match priority {
        Priority::Urgent => "urgent",
        Priority::Scheduled => "scheduled",
        Priority::P1 => "p1",
        Priority::P2 => "p2",
        Priority::P3 => "p3",
        Priority::P4 => "p4",
        Priority::Quick => "quick",
        Priority::Reminder => "reminder",
    }
}

fn parse_priority(column: &str) -> Option<Priority> {
    Some(match column {
        "urgent" => Priority::Urgent,
        "scheduled" => Priority::Scheduled,
        "p1" => Priority::P1,
        "p2" => Priority::P2,
        "p3" => Priority::P3,
        "p4" => Priority::P4,
        "quick" => Priority::Quick,
        "reminder" => Priority::Reminder,
        _ => return None,
    })
}
