use chrono::NaiveDate;
use domain::{Interaction, InteractionId, Person, PersonId, PersonName, TopicId};
use proto::lifeos::v1 as pb;
use tonic::Status;
use uuid::Uuid;

use super::knowledge::parse_topic_set;
use super::{format_date, invalid, parse_date, parse_uuid, topic_ids};
use crate::app::people::{People, PeopleError};
use crate::db::people::{PgInteractions, PgPeople};

type Zone = People<PgPeople, PgInteractions>;

/// The People RPCs of `KnowledgeService`. Each takes the request message and
/// returns the response message, and `Knowledge` hands these RPCs to it.
pub struct PeopleRpcs {
    zone: Zone,
}

impl PeopleRpcs {
    pub fn new(zone: Zone) -> Self {
        PeopleRpcs { zone }
    }

    pub async fn create(
        &self,
        req: pb::CreatePersonRequest,
    ) -> Result<pb::CreatePersonResponse, Status> {
        let id = parse_person_id("id", &req.id)?;
        let name = parse_name(&req.name)?;
        let topics = parse_topic_set(&req.topic_ids)?;
        let person = self
            .zone
            .create_person(id, name, &req.note, topics)
            .await
            .map_err(status)?;
        Ok(pb::CreatePersonResponse {
            person: Some(person_to_proto(&person)),
        })
    }

    pub async fn save(&self, req: pb::SavePersonRequest) -> Result<pb::SavePersonResponse, Status> {
        let id = parse_person_id("id", &req.id)?;
        let name = parse_name(&req.name)?;
        let topics = parse_topic_set(&req.topic_ids)?;
        let person = self
            .zone
            .save_person(id, name, &req.note, topics, req.expected_version)
            .await
            .map_err(status)?;
        Ok(pb::SavePersonResponse {
            person: Some(person_to_proto(&person)),
        })
    }

    pub async fn list(&self) -> Result<pb::ListPeopleResponse, Status> {
        let people = self.zone.list_people().await.map_err(status)?;
        Ok(pb::ListPeopleResponse {
            people: summaries(&people),
        })
    }

    pub async fn get(&self, req: pb::GetPersonRequest) -> Result<pb::GetPersonResponse, Status> {
        let id = parse_person_id("id", &req.id)?;
        let page = self.zone.person_page(id).await.map_err(status)?;
        Ok(pb::GetPersonResponse {
            person: Some(person_to_proto(&page.person)),
            interactions: page.interactions.iter().map(interaction_to_proto).collect(),
        })
    }

    pub async fn list_interactions(
        &self,
        req: pb::ListInteractionsRequest,
    ) -> Result<pb::ListInteractionsResponse, Status> {
        let from = parse_date("from", &req.from)?;
        let interactions = self.zone.interactions_since(from).await.map_err(status)?;
        Ok(pb::ListInteractionsResponse {
            interactions: interactions.iter().map(interaction_to_proto).collect(),
        })
    }

    pub async fn add_interaction(
        &self,
        req: pb::AddInteractionRequest,
    ) -> Result<pb::AddInteractionResponse, Status> {
        let id = parse_interaction_id(&req.id)?;
        let person = parse_person_id("person_id", &req.person_id)?;
        let on = parse_date("on", &req.on)?;
        let topics = parse_topic_set(&req.topic_ids)?;
        let interaction = self
            .zone
            .add_interaction(id, person, on, &req.note, topics)
            .await
            .map_err(status)?;
        Ok(pb::AddInteractionResponse {
            interaction: Some(interaction_to_proto(&interaction)),
        })
    }

    pub async fn edit_interaction(
        &self,
        req: pb::EditInteractionRequest,
    ) -> Result<pb::EditInteractionResponse, Status> {
        let id = parse_interaction_id(&req.id)?;
        let on = parse_date("on", &req.on)?;
        let topics = parse_topic_set(&req.topic_ids)?;
        let interaction = self
            .zone
            .edit_interaction(id, on, &req.note, topics)
            .await
            .map_err(status)?;
        Ok(pb::EditInteractionResponse {
            interaction: Some(interaction_to_proto(&interaction)),
        })
    }

    /// The People on a Topic's page, for `GetTopicPageResponse.people`.
    pub async fn on_topic(&self, topic: TopicId) -> Result<Vec<pb::PersonSummary>, Status> {
        let people = self.zone.on_topic(topic).await.map_err(status)?;
        Ok(summaries(&people))
    }
}

fn status(e: PeopleError) -> Status {
    match e {
        PeopleError::AlreadyExists(_) | PeopleError::InteractionAlreadyExists(_) => {
            Status::already_exists(format!("id: {e}"))
        }
        PeopleError::NotFound(_) | PeopleError::InteractionNotFound(_) => {
            Status::not_found(format!("id: {e}"))
        }
        PeopleError::OwnerNotFound(_) => Status::not_found(format!("person_id: {e}")),
        PeopleError::TopicNotFound(_) => Status::not_found(format!("topic_ids: {e}")),
        PeopleError::Stale(_) => Status::aborted(format!("expected_version: {e}")),
        PeopleError::Storage(_) => {
            eprintln!("error: {e}");
            Status::internal("internal error")
        }
    }
}

fn parse_person_id(field: &str, raw: &str) -> Result<PersonId, Status> {
    parse_uuid(field, raw).map(PersonId::from)
}

fn parse_interaction_id(raw: &str) -> Result<InteractionId, Status> {
    parse_uuid("id", raw).map(InteractionId::from)
}

fn parse_name(raw: &str) -> Result<PersonName, Status> {
    PersonName::parse(raw).map_err(|e| invalid("name", e))
}

fn person_to_proto(person: &Person) -> pb::Person {
    pb::Person {
        id: Uuid::from(person.id()).to_string(),
        name: person.name().as_str().to_owned(),
        note: person.note().to_owned(),
        topic_ids: topic_ids(person.topics()),
        version: person.version(),
    }
}

fn summaries(people: &[(Person, Option<NaiveDate>)]) -> Vec<pb::PersonSummary> {
    people
        .iter()
        .map(|(person, last)| pb::PersonSummary {
            person: Some(person_to_proto(person)),
            last_interaction: last.map(format_date),
        })
        .collect()
}

fn interaction_to_proto(interaction: &Interaction) -> pb::Interaction {
    pb::Interaction {
        id: Uuid::from(interaction.id()).to_string(),
        person_id: Uuid::from(interaction.person()).to_string(),
        on: format_date(interaction.on()),
        note: interaction.note().to_owned(),
        topic_ids: topic_ids(interaction.topics()),
    }
}
