use domain::{
    Topic, TopicId, TopicInsert, TopicLinkCounts, TopicRepository, TopicSet, TopicTitle,
    TopicUpdate,
};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

/// The unique constraint on `topics.title_key`.
const TITLE_TAKEN: &str = "topics_title_taken";

pub struct PgTopics {
    pool: PgPool,
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error("stored Topic {id} has a bad title: {reason}")]
    BadTitle { id: Uuid, reason: String },
}

type TopicRow = (Uuid, String, String);
/// A `TopicRow` and how many Goals, Actions, NeuroBits, and People link to
/// it.
type CountedTopicRow = (Uuid, String, String, i64, i64, i64, i64);

impl PgTopics {
    pub fn new(pool: PgPool) -> Self {
        PgTopics { pool }
    }
}

impl TopicRepository for PgTopics {
    type Error = DbError;

    async fn get(&self, id: TopicId) -> Result<Option<Topic>, DbError> {
        let row: Option<TopicRow> =
            sqlx::query_as("SELECT id, title, description FROM topics WHERE id = $1")
                .bind(Uuid::from(id))
                .fetch_optional(&self.pool)
                .await?;
        row.map(parse_topic).transpose()
    }

    /// `ON CONFLICT (id) DO NOTHING` skips the row before the title's
    /// constraint is checked, so a taken id wins over a taken title.
    async fn insert(&self, topic: &Topic) -> Result<TopicInsert, DbError> {
        let result = sqlx::query(
            "INSERT INTO topics (id, title, title_key, description) \
             VALUES ($1, $2, $3, $4) ON CONFLICT (id) DO NOTHING",
        )
        .bind(Uuid::from(topic.id()))
        .bind(topic.title().as_str())
        .bind(topic.title().key())
        .bind(topic.description())
        .execute(&self.pool)
        .await;
        Ok(match title_taken(result)? {
            None => TopicInsert::TitleTaken,
            Some(1) => TopicInsert::Stored,
            Some(_) => TopicInsert::IdTaken,
        })
    }

    async fn update(&self, topic: &Topic) -> Result<TopicUpdate, DbError> {
        let result = sqlx::query(
            "UPDATE topics SET title = $2, title_key = $3, description = $4 WHERE id = $1",
        )
        .bind(Uuid::from(topic.id()))
        .bind(topic.title().as_str())
        .bind(topic.title().key())
        .bind(topic.description())
        .execute(&self.pool)
        .await;
        Ok(match title_taken(result)? {
            None => TopicUpdate::TitleTaken,
            Some(1) => TopicUpdate::Stored,
            Some(_) => TopicUpdate::Missing,
        })
    }

    /// Each count reads one Topic's links through their index on `topic_id`.
    async fn list(&self) -> Result<Vec<(Topic, TopicLinkCounts)>, DbError> {
        let rows: Vec<CountedTopicRow> = sqlx::query_as(
            "SELECT t.id, t.title, t.description, \
             (SELECT count(*) FROM goal_topics l WHERE l.topic_id = t.id), \
             (SELECT count(*) FROM action_topics l WHERE l.topic_id = t.id), \
             (SELECT count(*) FROM neurobit_topics l WHERE l.topic_id = t.id), \
             (SELECT count(*) FROM person_topics l WHERE l.topic_id = t.id) \
             FROM topics t ORDER BY t.title_key, t.id",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(
                |(id, title, description, goals, actions, neurobits, people)| {
                    let counts = TopicLinkCounts {
                        goals: goals.unsigned_abs(),
                        actions: actions.unsigned_abs(),
                        neurobits: neurobits.unsigned_abs(),
                        people: people.unsigned_abs(),
                    };
                    Ok((parse_topic((id, title, description))?, counts))
                },
            )
            .collect()
    }
}

/// The rows written, or `None` when another Topic has the title's key.
fn title_taken(
    result: Result<sqlx::postgres::PgQueryResult, sqlx::Error>,
) -> Result<Option<u64>, DbError> {
    match result {
        Ok(done) => Ok(Some(done.rows_affected())),
        Err(sqlx::Error::Database(e)) if e.constraint() == Some(TITLE_TAKEN) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn parse_topic((id, title, description): TopicRow) -> Result<Topic, DbError> {
    let title = TopicTitle::parse(&title).map_err(|e| DbError::BadTitle {
        id,
        reason: e.to_string(),
    })?;
    Ok(Topic::new(id.into(), title, &description))
}

/// One kind's join table of Topic links, such as `action_topics`. Each kind
/// that holds Topics names its table in a `const` beside its other queries.
pub struct TopicLinks {
    /// Deletes every link of the owner `$1`.
    pub delete: &'static str,
    /// Links the owner `$1` to each stored Topic among the ids `$2`, and
    /// returns the Topic ids it linked.
    pub insert: &'static str,
}

/// Replaces every Topic link of `owner` with `topics`. The caller holds the
/// owner's row lock, so two replaces of one owner never interleave. Returns
/// a Topic that is not stored, if any, and then the caller must roll back.
pub async fn replace_topics(
    conn: &mut PgConnection,
    links: &TopicLinks,
    owner: Uuid,
    topics: &TopicSet,
) -> Result<Option<TopicId>, sqlx::Error> {
    sqlx::query(links.delete)
        .bind(owner)
        .execute(&mut *conn)
        .await?;
    if topics.is_empty() {
        return Ok(None);
    }
    let ids: Vec<Uuid> = topics.iter().map(Uuid::from).collect();
    let linked: Vec<Uuid> = sqlx::query_scalar(links.insert)
        .bind(owner)
        .bind(&ids)
        .fetch_all(&mut *conn)
        .await?;
    Ok(topics.iter().find(|id| !linked.contains(&Uuid::from(*id))))
}

/// The stored Topic ids of one owner as a `TopicSet`, or why they are not one.
pub fn topic_set(ids: Vec<Uuid>) -> Result<TopicSet, String> {
    TopicSet::new(ids.into_iter().map(TopicId::from)).map_err(|e| e.to_string())
}
