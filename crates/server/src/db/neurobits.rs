use domain::{
    MediaStage, MediaState, NeuroBit, NeuroBitId, NeuroBitInsert, NeuroBitKind, NeuroBitRepository,
    NeuroBitSave, NeuroBitSummary, Rating, Title, TopicId, Url,
};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::db::knowledge::{TopicLinks, replace_topics, topic_set};

/// The columns of a `Row` for the NeuroBit `n`, its Topic ids last.
macro_rules! neurobit_columns {
    () => {
        "n.id, n.title, n.kind, n.stage, n.rating, n.url, n.body, n.version, \
         ARRAY(SELECT l.topic_id FROM neurobit_topics l WHERE l.neurobit_id = n.id \
         ORDER BY l.topic_id)"
    };
}

const NEUROBIT_TOPICS: TopicLinks = TopicLinks {
    delete: "DELETE FROM neurobit_topics WHERE neurobit_id = $1",
    insert: "INSERT INTO neurobit_topics (neurobit_id, topic_id) \
             SELECT $1, t.id FROM topics t WHERE t.id = ANY($2) RETURNING topic_id",
};

pub struct PgNeuroBits {
    pool: PgPool,
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error("stored NeuroBit {id} has a bad {field}: {reason}")]
    BadRow {
        id: Uuid,
        field: &'static str,
        reason: String,
    },
}

/// id, title, kind, stage, rating, url, body, version, topic ids.
type Row = (
    Uuid,
    String,
    String,
    Option<String>,
    Option<i16>,
    String,
    String,
    i64,
    Vec<Uuid>,
);

/// id, title, kind, stage, rating, url.
type SummaryRow = (Uuid, String, String, Option<String>, Option<i16>, String);

impl PgNeuroBits {
    pub fn new(pool: PgPool) -> Self {
        PgNeuroBits { pool }
    }
}

impl NeuroBitRepository for PgNeuroBits {
    type Error = DbError;

    async fn get(&self, id: NeuroBitId) -> Result<Option<NeuroBit>, DbError> {
        let row: Option<Row> = sqlx::query_as(concat!(
            "SELECT ",
            neurobit_columns!(),
            " FROM neurobits n WHERE n.id = $1"
        ))
        .bind(Uuid::from(id))
        .fetch_optional(&self.pool)
        .await?;
        row.map(parse_neurobit).transpose()
    }

    /// The insert holds the new row's lock until the Topics are written.
    async fn insert(&self, bit: &NeuroBit) -> Result<NeuroBitInsert, DbError> {
        let mut tx = self.pool.begin().await?;
        let (kind, stage, rating) = kind_columns(bit.kind());
        let inserted = sqlx::query(
            "INSERT INTO neurobits (id, title, kind, stage, rating, url, body, version) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8) ON CONFLICT (id) DO NOTHING",
        )
        .bind(Uuid::from(bit.id()))
        .bind(bit.title().as_str())
        .bind(kind)
        .bind(stage)
        .bind(rating)
        .bind(url_column(bit))
        .bind(bit.body())
        .bind(bit.version())
        .execute(&mut *tx)
        .await?;
        if inserted.rows_affected() == 0 {
            return Ok(NeuroBitInsert::IdTaken);
        }
        if let Some(topic) = write_topics(&mut tx, bit).await? {
            return Ok(NeuroBitInsert::TopicMissing(topic));
        }
        tx.commit().await?;
        Ok(NeuroBitInsert::Stored)
    }

    /// The version check takes the row's lock, so a second save at the same
    /// version waits for the first, then finds the version moved on. The
    /// kind column is never written: a NeuroBit's segment is fixed.
    async fn save(&self, bit: &NeuroBit, loaded: i64) -> Result<NeuroBitSave, DbError> {
        let mut tx = self.pool.begin().await?;
        let (_, stage, rating) = kind_columns(bit.kind());
        let updated = sqlx::query(
            "UPDATE neurobits SET title = $2, stage = $3, rating = $4, url = $5, body = $6, \
             version = $7 WHERE id = $1 AND version = $8",
        )
        .bind(Uuid::from(bit.id()))
        .bind(bit.title().as_str())
        .bind(stage)
        .bind(rating)
        .bind(url_column(bit))
        .bind(bit.body())
        .bind(bit.version())
        .bind(loaded)
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() == 0 {
            return Ok(NeuroBitSave::Stale);
        }
        if let Some(topic) = write_topics(&mut tx, bit).await? {
            return Ok(NeuroBitSave::TopicMissing(topic));
        }
        tx.commit().await?;
        Ok(NeuroBitSave::Stored)
    }

    async fn list(&self) -> Result<Vec<NeuroBit>, DbError> {
        let rows: Vec<Row> = sqlx::query_as(concat!(
            "SELECT ",
            neurobit_columns!(),
            " FROM neurobits n ORDER BY lower(n.title), n.id"
        ))
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_neurobit).collect()
    }

    async fn summaries(&self) -> Result<Vec<NeuroBitSummary>, DbError> {
        let rows: Vec<SummaryRow> = sqlx::query_as(
            "SELECT n.id, n.title, n.kind, n.stage, n.rating, n.url \
             FROM neurobits n ORDER BY lower(n.title), n.id",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_summary).collect()
    }

    /// Reads no body and no Topic ids, which the page does not show.
    async fn on_topic(&self, topic: TopicId) -> Result<Vec<NeuroBitSummary>, DbError> {
        let rows: Vec<SummaryRow> = sqlx::query_as(
            "SELECT n.id, n.title, n.kind, n.stage, n.rating, n.url \
             FROM neurobit_topics t JOIN neurobits n ON n.id = t.neurobit_id \
             WHERE t.topic_id = $1 ORDER BY lower(n.title), n.id",
        )
        .bind(Uuid::from(topic))
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_summary).collect()
    }
}

async fn write_topics(
    conn: &mut PgConnection,
    bit: &NeuroBit,
) -> Result<Option<TopicId>, sqlx::Error> {
    replace_topics(conn, &NEUROBIT_TOPICS, bit.id().into(), bit.topics()).await
}

/// The words and number the migration's CHECKs allow: kind, stage, rating.
fn kind_columns(kind: NeuroBitKind) -> (&'static str, Option<&'static str>, Option<i16>) {
    let word = match kind {
        NeuroBitKind::Media(_) => "media",
        NeuroBitKind::Note => "note",
        NeuroBitKind::Document => "document",
    };
    let stage = kind.stage().map(|stage| match stage {
        MediaStage::Plan => "plan",
        MediaStage::Viewing => "viewing",
        MediaStage::Completed => "completed",
    });
    (word, stage, kind.rating().map(|r| i16::from(r.get())))
}

fn url_column(bit: &NeuroBit) -> &str {
    bit.url().map_or("", Url::as_str)
}

fn parse_neurobit(
    (id, title, kind, stage, rating, url, body, version, topics): Row,
) -> Result<NeuroBit, DbError> {
    let summary = parse_summary((id, title, kind, stage, rating, url))?;
    let topics = topic_set(topics).map_err(|reason| DbError::BadRow {
        id,
        field: "topics",
        reason,
    })?;
    Ok(NeuroBit::restore(
        summary.id,
        summary.title,
        summary.kind,
        summary.url,
        &body,
        topics,
        version,
    ))
}

fn parse_summary(
    (id, title, kind, stage, rating, url): SummaryRow,
) -> Result<NeuroBitSummary, DbError> {
    let bad = |field: &'static str, reason: String| DbError::BadRow { id, field, reason };
    let title = Title::parse(&title).map_err(|e| bad("title", e.to_string()))?;
    let rating = rating
        .map(|r| Rating::new(u32::try_from(r).unwrap_or(0)))
        .transpose()
        .map_err(|e| bad("rating", e.to_string()))?;
    let kind = match (kind.as_str(), stage.as_deref(), rating) {
        ("media", Some("plan"), None) => NeuroBitKind::Media(MediaState::Plan),
        ("media", Some("viewing"), None) => NeuroBitKind::Media(MediaState::Viewing),
        ("media", Some("completed"), rating) => {
            NeuroBitKind::Media(MediaState::Completed { rating })
        }
        ("note", None, None) => NeuroBitKind::Note,
        ("document", None, None) => NeuroBitKind::Document,
        _ => {
            return Err(bad(
                "kind",
                format!("{kind:?} at stage {stage:?} with rating {rating:?}"),
            ));
        }
    };
    let url = Url::parse(&url).map_err(|e| bad("url", e.to_string()))?;
    Ok(NeuroBitSummary {
        id: id.into(),
        title,
        kind,
        url,
    })
}
