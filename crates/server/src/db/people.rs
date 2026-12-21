use chrono::NaiveDate;
use domain::{
    Interaction, InteractionId, InteractionInsert, InteractionRepository, Person, PersonId,
    PersonInsert, PersonName, PersonRepository, PersonSave, TopicId,
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::db::knowledge::{TopicLinks, replace_topics, topic_set};

/// The columns of a `PersonRow` for the Person `p`, its Topic ids last.
macro_rules! person_columns {
    () => {
        "p.id, p.name, p.note, p.version, \
         ARRAY(SELECT l.topic_id FROM person_topics l WHERE l.person_id = p.id \
         ORDER BY l.topic_id)"
    };
}

/// `person_columns!` and then the date of the Person's newest interaction,
/// read from the top of `interactions_by_person`.
macro_rules! dated_person_columns {
    () => {
        concat!(
            person_columns!(),
            ", (SELECT max(i.on_date) FROM interactions i WHERE i.person_id = p.id)"
        )
    };
}

const PERSON_TOPICS: TopicLinks = TopicLinks {
    delete: "DELETE FROM person_topics WHERE person_id = $1",
    insert: "INSERT INTO person_topics (person_id, topic_id) \
             SELECT $1, t.id FROM topics t WHERE t.id = ANY($2) RETURNING topic_id",
};

pub struct PgPeople {
    pool: PgPool,
}

pub struct PgInteractions {
    pool: PgPool,
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error("stored Person {id} is bad: {reason}")]
    BadRow { id: Uuid, reason: String },
}

/// id, name, note, version, topic ids.
type PersonRow = (Uuid, String, String, i64, Vec<Uuid>);
/// A `PersonRow` and the date of the newest interaction.
type DatedPersonRow = (Uuid, String, String, i64, Vec<Uuid>, Option<NaiveDate>);
/// id, person_id, on_date, note.
type InteractionRow = (Uuid, Uuid, NaiveDate, String);

impl PgPeople {
    pub fn new(pool: PgPool) -> Self {
        PgPeople { pool }
    }
}

impl PgInteractions {
    pub fn new(pool: PgPool) -> Self {
        PgInteractions { pool }
    }
}

impl PersonRepository for PgPeople {
    type Error = DbError;

    async fn get(&self, id: PersonId) -> Result<Option<Person>, DbError> {
        let row: Option<PersonRow> = sqlx::query_as(concat!(
            "SELECT ",
            person_columns!(),
            " FROM people p WHERE p.id = $1"
        ))
        .bind(Uuid::from(id))
        .fetch_optional(&self.pool)
        .await?;
        row.map(parse_person).transpose()
    }

    /// `ON CONFLICT (id) DO NOTHING` skips the row before any Topic is
    /// linked, so a taken id wins over a missing Topic.
    async fn insert(&self, person: &Person) -> Result<PersonInsert, DbError> {
        let mut tx = self.pool.begin().await?;
        let inserted = sqlx::query(
            "INSERT INTO people (id, name, note, version) VALUES ($1, $2, $3, $4) \
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(Uuid::from(person.id()))
        .bind(person.name().as_str())
        .bind(person.note())
        .bind(person.version())
        .execute(&mut *tx)
        .await?;
        if inserted.rows_affected() == 0 {
            return Ok(PersonInsert::IdTaken);
        }
        if let Some(topic) =
            replace_topics(&mut tx, &PERSON_TOPICS, person.id().into(), person.topics()).await?
        {
            return Ok(PersonInsert::TopicMissing(topic));
        }
        tx.commit().await?;
        Ok(PersonInsert::Stored)
    }

    /// The version check takes the row's lock, so a second save at the same
    /// version waits for the first, then finds the version moved on.
    async fn save(&self, person: &Person, loaded: i64) -> Result<PersonSave, DbError> {
        let mut tx = self.pool.begin().await?;
        let updated = sqlx::query(
            "UPDATE people SET name = $2, note = $3, version = $4 \
             WHERE id = $1 AND version = $5",
        )
        .bind(Uuid::from(person.id()))
        .bind(person.name().as_str())
        .bind(person.note())
        .bind(person.version())
        .bind(loaded)
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() == 0 {
            return Ok(PersonSave::Stale);
        }
        if let Some(topic) =
            replace_topics(&mut tx, &PERSON_TOPICS, person.id().into(), person.topics()).await?
        {
            return Ok(PersonSave::TopicMissing(topic));
        }
        tx.commit().await?;
        Ok(PersonSave::Stored)
    }

    async fn list(&self) -> Result<Vec<(Person, Option<NaiveDate>)>, DbError> {
        let rows: Vec<DatedPersonRow> = sqlx::query_as(concat!(
            "SELECT ",
            dated_person_columns!(),
            " FROM people p ORDER BY lower(p.name), p.id"
        ))
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_dated).collect()
    }

    /// Starts from the Topic's links, through their index on `topic_id`.
    async fn on_topic(&self, topic: TopicId) -> Result<Vec<(Person, Option<NaiveDate>)>, DbError> {
        let rows: Vec<DatedPersonRow> = sqlx::query_as(concat!(
            "SELECT ",
            dated_person_columns!(),
            " FROM person_topics t JOIN people p ON p.id = t.person_id \
             WHERE t.topic_id = $1 ORDER BY lower(p.name), p.id"
        ))
        .bind(Uuid::from(topic))
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_dated).collect()
    }
}

impl InteractionRepository for PgInteractions {
    type Error = DbError;

    async fn get(&self, id: InteractionId) -> Result<Option<Interaction>, DbError> {
        let row: Option<InteractionRow> =
            sqlx::query_as("SELECT id, person_id, on_date, note FROM interactions WHERE id = $1")
                .bind(Uuid::from(id))
                .fetch_optional(&self.pool)
                .await?;
        Ok(row.map(parse_interaction))
    }

    /// `ON CONFLICT (id) DO NOTHING` skips the row before its foreign key is
    /// checked, so a taken id wins over a missing Person.
    async fn insert(&self, interaction: &Interaction) -> Result<InteractionInsert, DbError> {
        let result = sqlx::query(
            "INSERT INTO interactions (id, person_id, on_date, note) VALUES ($1, $2, $3, $4) \
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(Uuid::from(interaction.id()))
        .bind(Uuid::from(interaction.person()))
        .bind(interaction.on())
        .bind(interaction.note())
        .execute(&self.pool)
        .await;
        match result {
            Ok(done) if done.rows_affected() == 0 => Ok(InteractionInsert::IdTaken),
            Ok(_) => Ok(InteractionInsert::Stored),
            Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => {
                Ok(InteractionInsert::PersonMissing)
            }
            Err(e) => Err(e.into()),
        }
    }

    async fn update(&self, interaction: &Interaction) -> Result<bool, DbError> {
        let updated = sqlx::query("UPDATE interactions SET on_date = $2, note = $3 WHERE id = $1")
            .bind(Uuid::from(interaction.id()))
            .bind(interaction.on())
            .bind(interaction.note())
            .execute(&self.pool)
            .await?;
        Ok(updated.rows_affected() == 1)
    }

    async fn of_person(&self, person: PersonId) -> Result<Vec<Interaction>, DbError> {
        let rows: Vec<InteractionRow> = sqlx::query_as(
            "SELECT id, person_id, on_date, note FROM interactions WHERE person_id = $1",
        )
        .bind(Uuid::from(person))
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(parse_interaction).collect())
    }

    async fn since(&self, from: NaiveDate) -> Result<Vec<Interaction>, DbError> {
        let rows: Vec<InteractionRow> = sqlx::query_as(
            "SELECT id, person_id, on_date, note FROM interactions WHERE on_date >= $1 \
             ORDER BY person_id, on_date DESC, created_at DESC, id",
        )
        .bind(from)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(parse_interaction).collect())
    }
}

fn parse_person((id, name, note, version, topics): PersonRow) -> Result<Person, DbError> {
    let bad = |reason: String| DbError::BadRow { id, reason };
    let name = PersonName::parse(&name).map_err(|e| bad(format!("name {name:?}: {e}")))?;
    let topics = topic_set(topics).map_err(bad)?;
    Ok(Person::restore(id.into(), name, &note, topics, version))
}

fn parse_dated(
    (id, name, note, version, topics, last): DatedPersonRow,
) -> Result<(Person, Option<NaiveDate>), DbError> {
    Ok((parse_person((id, name, note, version, topics))?, last))
}

fn parse_interaction((id, person, on, note): InteractionRow) -> Interaction {
    Interaction::new(id.into(), person.into(), on, &note)
}
