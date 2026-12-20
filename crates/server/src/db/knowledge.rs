use domain::{TopicId, TopicSet};
use sqlx::PgConnection;
use uuid::Uuid;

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
