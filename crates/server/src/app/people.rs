use chrono::NaiveDate;
use domain::{
    Interaction, InteractionId, InteractionInsert, InteractionRepository, InteractionUpdate,
    Person, PersonId, PersonInsert, PersonName, PersonPage, PersonRepository, PersonSave, TopicId,
    TopicSet,
};
use uuid::Uuid;

/// The People use cases of the Knowledge Zone. Callers pass already-parsed
/// domain values.
pub struct People<P, I> {
    people: P,
    interactions: I,
}

#[derive(Debug, thiserror::Error)]
pub enum PeopleError {
    #[error("a Person with id {} already exists with different fields", Uuid::from(*.0))]
    AlreadyExists(PersonId),
    #[error("no Person with id {}", Uuid::from(*.0))]
    NotFound(PersonId),
    #[error("the Person changed since version {0}")]
    Stale(i64),
    /// A Topic that the Person or the interaction names is not stored.
    #[error("no Topic with id {}", Uuid::from(*.0))]
    TopicNotFound(TopicId),
    #[error("an interaction with id {} already exists with different fields", Uuid::from(*.0))]
    InteractionAlreadyExists(InteractionId),
    #[error("no interaction with id {}", Uuid::from(*.0))]
    InteractionNotFound(InteractionId),
    /// The Person an added interaction names is not stored.
    #[error("no Person with id {}", Uuid::from(*.0))]
    OwnerNotFound(PersonId),
    #[error("storage failed: {0}")]
    Storage(Box<dyn std::error::Error + Send + Sync>),
}

impl<P: PersonRepository, I: InteractionRepository> People<P, I> {
    pub fn new(people: P, interactions: I) -> Self {
        People {
            people,
            interactions,
        }
    }

    /// Idempotent on `id`. A retry with the same fields returns the stored
    /// Person at the version it has now.
    pub async fn create_person(
        &self,
        id: PersonId,
        name: PersonName,
        note: &str,
        topics: TopicSet,
    ) -> Result<Person, PeopleError> {
        let person = Person::create(id, name, note, topics);
        match self.people.insert(&person).await.map_err(storage)? {
            PersonInsert::Stored => Ok(person),
            PersonInsert::TopicMissing(topic) => Err(PeopleError::TopicNotFound(topic)),
            PersonInsert::IdTaken => match self.people.get(id).await.map_err(storage)? {
                Some(stored) if stored.matches_creation(&person) => Ok(stored),
                Some(_) => Err(PeopleError::AlreadyExists(id)),
                None => Err(storage("the Person that blocked the insert is gone")),
            },
        }
    }

    /// Replaces the name, note, and Topics of the Person read at `expected`.
    /// A save equal to the stored Person returns it without a write.
    pub async fn save_person(
        &self,
        id: PersonId,
        name: PersonName,
        note: &str,
        topics: TopicSet,
        expected: i64,
    ) -> Result<Person, PeopleError> {
        let mut person = self
            .people
            .get(id)
            .await
            .map_err(storage)?
            .ok_or(PeopleError::NotFound(id))?;
        let loaded = person.version();
        if loaded != expected {
            return Err(PeopleError::Stale(expected));
        }
        person.edit(name, note, topics);
        if person.version() == loaded {
            return Ok(person);
        }
        match self.people.save(&person, loaded).await.map_err(storage)? {
            PersonSave::Stored => Ok(person),
            PersonSave::Stale => Err(PeopleError::Stale(expected)),
            PersonSave::TopicMissing(topic) => Err(PeopleError::TopicNotFound(topic)),
        }
    }

    pub async fn list_people(&self) -> Result<Vec<(Person, Option<NaiveDate>)>, PeopleError> {
        self.people.list().await.map_err(storage)
    }

    /// The People on a Topic's page, each with the date of their newest
    /// interaction.
    pub async fn on_topic(
        &self,
        topic: TopicId,
    ) -> Result<Vec<(Person, Option<NaiveDate>)>, PeopleError> {
        self.people.on_topic(topic).await.map_err(storage)
    }

    /// The two reads run at the same time, so they are not one snapshot. An
    /// interaction added between them may or may not show.
    pub async fn person_page(&self, id: PersonId) -> Result<PersonPage, PeopleError> {
        let (person, interactions) = tokio::try_join!(
            async { self.people.get(id).await.map_err(storage) },
            async { self.interactions.of_person(id).await.map_err(storage) },
        )?;
        let person = person.ok_or(PeopleError::NotFound(id))?;
        Ok(PersonPage::build(person, interactions))
    }

    /// Idempotent on `id`. A retry with the same fields returns the stored
    /// interaction.
    pub async fn interactions_since(
        &self,
        from: NaiveDate,
    ) -> Result<Vec<Interaction>, PeopleError> {
        self.interactions.since(from).await.map_err(storage)
    }

    pub async fn add_interaction(
        &self,
        id: InteractionId,
        person: PersonId,
        on: NaiveDate,
        note: &str,
        topics: TopicSet,
    ) -> Result<Interaction, PeopleError> {
        let interaction = Interaction::new(id, person, on, note, topics);
        match self
            .interactions
            .insert(&interaction)
            .await
            .map_err(storage)?
        {
            InteractionInsert::Stored => Ok(interaction),
            InteractionInsert::PersonMissing => Err(PeopleError::OwnerNotFound(person)),
            InteractionInsert::TopicMissing(topic) => Err(PeopleError::TopicNotFound(topic)),
            InteractionInsert::IdTaken => match self.interactions.get(id).await.map_err(storage)? {
                Some(stored) if stored == interaction => Ok(stored),
                Some(_) => Err(PeopleError::InteractionAlreadyExists(id)),
                None => Err(storage("the interaction that blocked the insert is gone")),
            },
        }
    }

    /// Replaces the date, note, and Topics. The last edit wins.
    pub async fn edit_interaction(
        &self,
        id: InteractionId,
        on: NaiveDate,
        note: &str,
        topics: TopicSet,
    ) -> Result<Interaction, PeopleError> {
        let mut interaction = self
            .interactions
            .get(id)
            .await
            .map_err(storage)?
            .ok_or(PeopleError::InteractionNotFound(id))?;
        interaction.edit(on, note, topics);
        match self
            .interactions
            .update(&interaction)
            .await
            .map_err(storage)?
        {
            InteractionUpdate::Stored => Ok(interaction),
            InteractionUpdate::Missing => Err(PeopleError::InteractionNotFound(id)),
            InteractionUpdate::TopicMissing(topic) => Err(PeopleError::TopicNotFound(topic)),
        }
    }
}

fn storage(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> PeopleError {
    PeopleError::Storage(e.into())
}
