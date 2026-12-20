use chrono::NaiveDate;
use domain::{
    Notable, NotableEntry, NotableId, NotableInsert, NotableItem, NotableKind, NotableNote,
    NotableRepository, Year,
};
use sqlx::PgPool;
use uuid::Uuid;

/// A `NotableRow` for each Notable `n`, with its item's title from
/// whichever join matched.
macro_rules! select_entries {
    () => {
        "SELECT n.id, n.action_id, n.goal_id, n.project_id, n.neurobit_id, n.person_id, \
         n.marked_on, n.note, COALESCE(a.title, g.title, p.title, b.title, pe.name) \
         FROM notables n \
         LEFT JOIN actions a ON a.id = n.action_id \
         LEFT JOIN goals g ON g.id = n.goal_id \
         LEFT JOIN projects p ON p.id = n.project_id \
         LEFT JOIN neurobits b ON b.id = n.neurobit_id \
         LEFT JOIN people pe ON pe.id = n.person_id"
    };
}

macro_rules! newest_first {
    () => {
        " ORDER BY n.marked_on DESC, n.id DESC"
    };
}

pub struct PgNotables {
    pool: PgPool,
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error("stored Notable {id} is bad: {reason}")]
    BadRow { id: Uuid, reason: String },
}

/// id, the five item columns in `NotableKind::ALL` order, marked_on, note,
/// item title.
type NotableRow = (
    Uuid,
    Option<Uuid>,
    Option<Uuid>,
    Option<Uuid>,
    Option<Uuid>,
    Option<Uuid>,
    NaiveDate,
    String,
    Option<String>,
);

impl PgNotables {
    pub fn new(pool: PgPool) -> Self {
        PgNotables { pool }
    }
}

impl NotableRepository for PgNotables {
    type Error = DbError;

    async fn get(&self, id: NotableId) -> Result<Option<NotableEntry>, DbError> {
        let row: Option<NotableRow> =
            sqlx::query_as(concat!(select_entries!(), " WHERE n.id = $1"))
                .bind(Uuid::from(id))
                .fetch_optional(&self.pool)
                .await?;
        row.map(parse_entry).transpose()
    }

    /// `ON CONFLICT (id) DO NOTHING` skips the row before the item's unique
    /// key and foreign key are checked, so a taken id wins over both.
    async fn insert(&self, notable: &Notable) -> Result<NotableInsert, DbError> {
        let [action, goal, project, neurobit, person] = item_columns(notable.item());
        let result = sqlx::query(
            "INSERT INTO notables \
             (id, action_id, goal_id, project_id, neurobit_id, person_id, marked_on, note) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8) ON CONFLICT (id) DO NOTHING",
        )
        .bind(Uuid::from(notable.id()))
        .bind(action)
        .bind(goal)
        .bind(project)
        .bind(neurobit)
        .bind(person)
        .bind(notable.marked_on())
        .bind(notable.note().as_str())
        .execute(&self.pool)
        .await;
        match result {
            Ok(done) if done.rows_affected() == 0 => Ok(NotableInsert::IdTaken),
            Ok(_) => Ok(NotableInsert::Stored),
            Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
                Ok(NotableInsert::ItemTaken)
            }
            Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => {
                Ok(NotableInsert::ItemMissing)
            }
            Err(e) => Err(e.into()),
        }
    }

    async fn save_note(&self, notable: &Notable) -> Result<bool, DbError> {
        let updated = sqlx::query("UPDATE notables SET note = $2 WHERE id = $1")
            .bind(Uuid::from(notable.id()))
            .bind(notable.note().as_str())
            .execute(&self.pool)
            .await?;
        Ok(updated.rows_affected() == 1)
    }

    async fn delete(&self, id: NotableId) -> Result<(), DbError> {
        sqlx::query("DELETE FROM notables WHERE id = $1")
            .bind(Uuid::from(id))
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// A year reads its days from `notables_by_day`, already in order.
    async fn list(&self, year: Option<Year>) -> Result<Vec<NotableEntry>, DbError> {
        let rows: Vec<NotableRow> = match year {
            Some(year) => {
                let days = year.days();
                sqlx::query_as(concat!(
                    select_entries!(),
                    " WHERE n.marked_on BETWEEN $1 AND $2",
                    newest_first!()
                ))
                .bind(days.start())
                .bind(days.end())
                .fetch_all(&self.pool)
                .await?
            }
            None => {
                sqlx::query_as(concat!(select_entries!(), newest_first!()))
                    .fetch_all(&self.pool)
                    .await?
            }
        };
        rows.into_iter().map(parse_entry).collect()
    }

    /// `count(column)` counts the rows where that kind's column is set.
    async fn count_by_kind(&self, year: Year) -> Result<[(NotableKind, u32); 5], DbError> {
        let days = year.days();
        let counts: (i64, i64, i64, i64, i64) = sqlx::query_as(
            "SELECT count(action_id), count(goal_id), count(project_id), count(neurobit_id), \
             count(person_id) FROM notables WHERE marked_on BETWEEN $1 AND $2",
        )
        .bind(days.start())
        .bind(days.end())
        .fetch_one(&self.pool)
        .await?;
        let (action, goal, project, neurobit, person) = counts;
        let counts = [action, goal, project, neurobit, person].map(|n| n as u32);
        Ok(std::array::from_fn(|i| (NotableKind::ALL[i], counts[i])))
    }
}

/// The item's id in its kind's column, in `NotableKind::ALL` order.
fn item_columns(item: NotableItem) -> [Option<Uuid>; 5] {
    NotableKind::ALL.map(|kind| (kind == item.kind()).then(|| item.id()))
}

fn parse_entry(
    (id, action, goal, project, neurobit, person, marked_on, note, title): NotableRow,
) -> Result<NotableEntry, DbError> {
    let bad = |reason: String| DbError::BadRow { id, reason };
    let mut set = NotableKind::ALL
        .into_iter()
        .zip([action, goal, project, neurobit, person])
        .filter_map(|(kind, column)| column.map(|item| NotableItem::of(kind, item)));
    let item = match (set.next(), set.next()) {
        (Some(item), None) => item,
        _ => return Err(bad("it does not mark exactly one item".into())),
    };
    let note = NotableNote::parse(&note).map_err(|e| bad(format!("note {note:?}: {e}")))?;
    let title = title.ok_or_else(|| bad("its item has no title".into()))?;
    Ok(NotableEntry {
        notable: Notable::new(id.into(), item, marked_on, note),
        title,
    })
}
