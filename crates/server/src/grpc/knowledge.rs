use domain::{ActionId, GoalId, Topic, TopicId, TopicLinkCounts, TopicPage, TopicSet, TopicTitle};
use proto::lifeos::v1 as pb;
use proto::lifeos::v1::knowledge_service_server::KnowledgeService;
use tonic::{Request, Response, Status};
use uuid::Uuid;

use super::alignment::goal_to_proto;
use super::focus::to_proto as action_to_proto;
use super::neurobits::NeuroBitRpcs;
use super::notables::NotableRpcs;
use super::people::PeopleRpcs;
use super::{invalid, parse_date, parse_uuid};
use crate::app::knowledge::{KnowledgeError, Topics};
use crate::db::actions::PgActions;
use crate::db::alignment::PgGoals;
use crate::db::knowledge::PgTopics;

type Zone = Topics<PgTopics, PgActions, PgGoals>;

pub struct Knowledge {
    topics: Zone,
    neurobits: NeuroBitRpcs,
    people: PeopleRpcs,
    notables: NotableRpcs,
}

impl Knowledge {
    pub fn new(
        topics: Zone,
        neurobits: NeuroBitRpcs,
        people: PeopleRpcs,
        notables: NotableRpcs,
    ) -> Self {
        Knowledge {
            topics,
            neurobits,
            people,
            notables,
        }
    }
}

#[tonic::async_trait]
impl KnowledgeService for Knowledge {
    async fn create_topic(
        &self,
        request: Request<pb::CreateTopicRequest>,
    ) -> Result<Response<pb::CreateTopicResponse>, Status> {
        let req = request.into_inner();
        let id = parse_topic_id("id", &req.id)?;
        let title = parse_title(&req.title)?;
        let topic = self
            .topics
            .create_topic(id, title, &req.description)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::CreateTopicResponse {
            topic: Some(topic_to_proto(&topic)),
        }))
    }

    async fn update_topic(
        &self,
        request: Request<pb::UpdateTopicRequest>,
    ) -> Result<Response<pb::UpdateTopicResponse>, Status> {
        let req = request.into_inner();
        let id = parse_topic_id("id", &req.id)?;
        let title = parse_title(&req.title)?;
        let topic = self
            .topics
            .update_topic(id, title, &req.description)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::UpdateTopicResponse {
            topic: Some(topic_to_proto(&topic)),
        }))
    }

    async fn list_topics(
        &self,
        _: Request<pb::ListTopicsRequest>,
    ) -> Result<Response<pb::ListTopicsResponse>, Status> {
        let topics = self.topics.list_topics().await.map_err(status)?;
        Ok(Response::new(pb::ListTopicsResponse {
            topics: topics
                .iter()
                .map(|(topic, counts)| summary_to_proto(topic, counts))
                .collect(),
        }))
    }

    async fn set_action_topics(
        &self,
        request: Request<pb::SetActionTopicsRequest>,
    ) -> Result<Response<pb::SetActionTopicsResponse>, Status> {
        let req = request.into_inner();
        let id = ActionId::from(parse_uuid("action_id", &req.action_id)?);
        let topics = parse_topic_set(&req.topic_ids)?;
        let action = self
            .topics
            .set_action_topics(id, topics)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::SetActionTopicsResponse {
            action: Some(action_to_proto(&action)),
        }))
    }

    async fn set_goal_topics(
        &self,
        request: Request<pb::SetGoalTopicsRequest>,
    ) -> Result<Response<pb::SetGoalTopicsResponse>, Status> {
        let req = request.into_inner();
        let id = GoalId::from(parse_uuid("goal_id", &req.goal_id)?);
        let topics = parse_topic_set(&req.topic_ids)?;
        let goal = self
            .topics
            .set_goal_topics(id, topics)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::SetGoalTopicsResponse {
            goal: Some(goal_to_proto(&goal)),
        }))
    }

    async fn get_topic_page(
        &self,
        request: Request<pb::GetTopicPageRequest>,
    ) -> Result<Response<pb::GetTopicPageResponse>, Status> {
        let req = request.into_inner();
        let id = parse_topic_id("id", &req.id)?;
        let today = parse_date("today", &req.today)?;
        let (page, neurobits, people) = tokio::try_join!(
            async { self.topics.topic_page(id, today).await.map_err(status) },
            self.neurobits.on_topic(id),
            self.people.on_topic(id),
        )?;
        Ok(Response::new(page_to_proto(&page, neurobits, people)))
    }

    async fn create_neuro_bit(
        &self,
        request: Request<pb::CreateNeuroBitRequest>,
    ) -> Result<Response<pb::CreateNeuroBitResponse>, Status> {
        self.neurobits
            .create(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn save_neuro_bit(
        &self,
        request: Request<pb::SaveNeuroBitRequest>,
    ) -> Result<Response<pb::SaveNeuroBitResponse>, Status> {
        self.neurobits
            .save(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn list_neuro_bits(
        &self,
        request: Request<pb::ListNeuroBitsRequest>,
    ) -> Result<Response<pb::ListNeuroBitsResponse>, Status> {
        self.neurobits
            .list(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn list_neuro_bit_summaries(
        &self,
        _: Request<pb::ListNeuroBitSummariesRequest>,
    ) -> Result<Response<pb::ListNeuroBitSummariesResponse>, Status> {
        self.neurobits.summaries().await.map(Response::new)
    }

    async fn create_person(
        &self,
        request: Request<pb::CreatePersonRequest>,
    ) -> Result<Response<pb::CreatePersonResponse>, Status> {
        self.people
            .create(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn save_person(
        &self,
        request: Request<pb::SavePersonRequest>,
    ) -> Result<Response<pb::SavePersonResponse>, Status> {
        self.people
            .save(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn list_people(
        &self,
        _: Request<pb::ListPeopleRequest>,
    ) -> Result<Response<pb::ListPeopleResponse>, Status> {
        self.people.list().await.map(Response::new)
    }

    async fn list_interactions(
        &self,
        request: Request<pb::ListInteractionsRequest>,
    ) -> Result<Response<pb::ListInteractionsResponse>, Status> {
        self.people
            .list_interactions(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn get_person(
        &self,
        request: Request<pb::GetPersonRequest>,
    ) -> Result<Response<pb::GetPersonResponse>, Status> {
        self.people
            .get(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn add_interaction(
        &self,
        request: Request<pb::AddInteractionRequest>,
    ) -> Result<Response<pb::AddInteractionResponse>, Status> {
        self.people
            .add_interaction(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn edit_interaction(
        &self,
        request: Request<pb::EditInteractionRequest>,
    ) -> Result<Response<pb::EditInteractionResponse>, Status> {
        self.people
            .edit_interaction(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn mark_notable(
        &self,
        request: Request<pb::MarkNotableRequest>,
    ) -> Result<Response<pb::MarkNotableResponse>, Status> {
        self.notables
            .mark(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn edit_notable(
        &self,
        request: Request<pb::EditNotableRequest>,
    ) -> Result<Response<pb::EditNotableResponse>, Status> {
        self.notables
            .edit(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn unmark_notable(
        &self,
        request: Request<pb::UnmarkNotableRequest>,
    ) -> Result<Response<pb::UnmarkNotableResponse>, Status> {
        self.notables
            .unmark(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn list_notables(
        &self,
        request: Request<pb::ListNotablesRequest>,
    ) -> Result<Response<pb::ListNotablesResponse>, Status> {
        self.notables
            .list(request.into_inner())
            .await
            .map(Response::new)
    }
}

fn status(e: KnowledgeError) -> Status {
    match e {
        KnowledgeError::AlreadyExists(_) => Status::already_exists(format!("id: {e}")),
        KnowledgeError::TitleTaken(_) => Status::already_exists(format!("title: {e}")),
        KnowledgeError::NotFound(_) => Status::not_found(format!("id: {e}")),
        KnowledgeError::LinkedTopicNotFound(_) => Status::not_found(format!("topic_ids: {e}")),
        KnowledgeError::ActionNotFound(_) => Status::not_found(format!("action_id: {e}")),
        KnowledgeError::GoalNotFound(_) => Status::not_found(format!("goal_id: {e}")),
        KnowledgeError::Storage(_) => {
            eprintln!("error: {e}");
            Status::internal("internal error")
        }
    }
}

fn parse_topic_id(field: &str, raw: &str) -> Result<TopicId, Status> {
    parse_uuid(field, raw).map(TopicId::from)
}

fn parse_title(raw: &str) -> Result<TopicTitle, Status> {
    TopicTitle::parse(raw).map_err(|e| invalid("title", e))
}

pub(super) fn parse_topic_set(raw: &[String]) -> Result<TopicSet, Status> {
    let ids = raw
        .iter()
        .map(|id| parse_topic_id("topic_ids", id))
        .collect::<Result<Vec<_>, _>>()?;
    TopicSet::new(ids).map_err(|e| invalid("topic_ids", e))
}

fn topic_to_proto(topic: &Topic) -> pb::Topic {
    pb::Topic {
        id: Uuid::from(topic.id()).to_string(),
        title: topic.title().as_str().to_owned(),
        description: topic.description().to_owned(),
    }
}

fn summary_to_proto(topic: &Topic, counts: &TopicLinkCounts) -> pb::TopicSummary {
    pb::TopicSummary {
        topic: Some(topic_to_proto(topic)),
        goals: counts.goals,
        actions: counts.actions,
        neurobits: counts.neurobits,
        people: counts.people,
    }
}

fn page_to_proto(
    page: &TopicPage,
    neurobits: Vec<pb::NeuroBitSummary>,
    people: Vec<pb::PersonSummary>,
) -> pb::GetTopicPageResponse {
    pb::GetTopicPageResponse {
        topic: Some(topic_to_proto(&page.topic)),
        goals: page.goals.iter().map(goal_to_proto).collect(),
        open_actions: page.open_actions.iter().map(action_to_proto).collect(),
        recent_done: page.recent_done.iter().map(action_to_proto).collect(),
        neurobits,
        people,
    }
}
