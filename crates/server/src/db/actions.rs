use chrono::NaiveDate;
use domain::{
    Action, ActionId, ActionInsert, ActionLink, ActionRepository, ActionState, ActionUpdate,
    LinkTitles, Priority, ProjectId, Title,
};
use sqlx::PgPool;
use sqlx::postgres::PgQueryResult;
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

type ActionRow = (
    Uuid,
    String,
    NaiveDate,
    String,
    Option<NaiveDate>,
    Option<Uuid>,
);
/// An `ActionRow` and the title of the Project it links to.
type FocusRow = (
    Uuid,
    String,
    NaiveDate,
    String,
    Option<NaiveDate>,
    Option<Uuid>,
    Option<String>,
);

impl PgActions {
    pub fn new(pool: PgPool) -> Self {
        PgActions { pool }
    }
}

impl ActionRepository for PgActions {
    type Error = DbError;

    async fn get(&self, id: ActionId) -> Result<Option<Action>, DbError> {
        let row: Option<ActionRow> = sqlx::query_as(
            "SELECT id, title, do_date, priority, completed_on, project_id \
             FROM actions WHERE id = $1",
        )
        .bind(Uuid::from(id))
        .fetch_optional(&self.pool)
        .await?;
        row.map(parse_row).transpose()
    }

    /// `ON CONFLICT (id) DO NOTHING` skips the row before its foreign key is
    /// checked, so a taken id wins over a missing Project.
    async fn insert(&self, action: &Action) -> Result<ActionInsert, DbError> {
        let result = sqlx::query(
            "INSERT INTO actions (id, title, do_date, priority, completed_on, project_id) \
             VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (id) DO NOTHING",
        )
        .bind(Uuid::from(action.id()))
        .bind(action.title().as_str())
        .bind(action.do_date())
        .bind(priority_column(action.priority()))
        .bind(completed_on(action.state()))
        .bind(project_id(action.link()))
        .execute(&self.pool)
        .await;
        Ok(match rows_or_link_missing(result)? {
            None => ActionInsert::LinkMissing,
            Some(1) => ActionInsert::Stored,
            Some(_) => ActionInsert::IdTaken,
        })
    }

    async fn update(&self, action: &Action, loaded: &Action) -> Result<ActionUpdate, DbError> {
        let result = sqlx::query(
            "UPDATE actions \
             SET title = $2, do_date = $3, priority = $4, completed_on = $5, project_id = $6 \
             WHERE id = $1 AND (title, do_date, priority, completed_on, project_id) \
             IS NOT DISTINCT FROM ($7, $8, $9, $10, $11)",
        )
        .bind(Uuid::from(action.id()))
        .bind(action.title().as_str())
        .bind(action.do_date())
        .bind(priority_column(action.priority()))
        .bind(completed_on(action.state()))
        .bind(project_id(action.link()))
        .bind(loaded.title().as_str())
        .bind(loaded.do_date())
        .bind(priority_column(loaded.priority()))
        .bind(completed_on(loaded.state()))
        .bind(project_id(loaded.link()))
        .execute(&self.pool)
        .await;
        Ok(match rows_or_link_missing(result)? {
            None => ActionUpdate::LinkMissing,
            Some(1) => ActionUpdate::Stored,
            Some(_) => ActionUpdate::Stale,
        })
    }

    async fn focus_candidates(
        &self,
        today: NaiveDate,
    ) -> Result<(Vec<Action>, LinkTitles), DbError> {
        let rows: Vec<FocusRow> = sqlx::query_as(
            "SELECT a.id, a.title, a.do_date, a.priority, a.completed_on, a.project_id, p.title \
             FROM actions a LEFT JOIN projects p ON p.id = a.project_id \
             WHERE (a.completed_on IS NULL AND a.do_date <= $1) OR a.completed_on = $1",
        )
        .bind(today)
        .fetch_all(&self.pool)
        .await?;
        let mut actions = Vec::with_capacity(rows.len());
        let mut link_titles = LinkTitles::new();
        for (id, title, do_date, priority, completed_on, project, project_title) in rows {
            let action = parse_row((id, title, do_date, priority, completed_on, project))?;
            if let Some(project_title) = project_title {
                let project_title = Title::parse(&project_title).map_err(|e| DbError::BadRow {
                    id,
                    field: "project title",
                    reason: e.to_string(),
                })?;
                link_titles.insert(action.link(), project_title);
            }
            actions.push(action);
        }
        Ok((actions, link_titles))
    }
}

/// The rows the statement changed, or `None` when the Project the Action
/// links to is not stored.
fn rows_or_link_missing(
    result: Result<PgQueryResult, sqlx::Error>,
) -> Result<Option<u64>, DbError> {
    match result {
        Ok(done) => Ok(Some(done.rows_affected())),
        Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// The one place a stored row becomes an `Action`. A row the domain rejects
/// is an error for the request, not a panic.
fn parse_row(
    (id, title, do_date, priority, completed_on, project): ActionRow,
) -> Result<Action, DbError> {
    let bad = |field, reason: String| DbError::BadRow { id, field, reason };
    let title = Title::parse(&title).map_err(|e| bad("title", e.to_string()))?;
    let priority =
        parse_priority(&priority).ok_or_else(|| bad("priority", format!("{priority:?}")))?;
    let state = match completed_on {
        None => ActionState::Open,
        Some(completed_on) => ActionState::Done { completed_on },
    };
    let link = match project {
        None => ActionLink::None,
        Some(project) => ActionLink::Project(ProjectId::from(project)),
    };
    Ok(Action::restore(
        id.into(),
        title,
        do_date,
        priority,
        state,
        link,
    ))
}

fn project_id(link: ActionLink) -> Option<Uuid> {
    match link {
        ActionLink::None => None,
        ActionLink::Project(project) => Some(project.into()),
    }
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
