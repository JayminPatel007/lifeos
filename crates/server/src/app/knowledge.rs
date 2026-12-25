use chrono::NaiveDate;
use domain::{
    Action, ActionId, ActionRepository, ActionUpdate, Goal, GoalId, GoalRepository, Topic, TopicId,
    TopicInsert, TopicLinkCounts, TopicPage, TopicRepository, TopicSet, TopicTitle, TopicUpdate,
    TopicsSave,
};
use uuid::Uuid;

use crate::app::focus::SAVE_ATTEMPTS;

/// The Topic use cases of the Knowledge Zone. Callers pass already-parsed
/// domain values.
pub struct Topics<T, A, G> {
    topics: T,
    actions: A,
    goals: G,
}

#[derive(Debug, thiserror::Error)]
pub enum KnowledgeError {
    #[error("a Topic with id {} already exists with different fields", Uuid::from(*.0))]
    AlreadyExists(TopicId),
    #[error("another Topic is titled {:?} when case is ignored", .0.as_str())]
    TitleTaken(TopicTitle),
    #[error("no Topic with id {}", Uuid::from(*.0))]
    NotFound(TopicId),
    /// A Topic that a set of Topics names is not stored.
    #[error("no Topic with id {}", Uuid::from(*.0))]
    LinkedTopicNotFound(TopicId),
    #[error("no Action with id {}", Uuid::from(*.0))]
    ActionNotFound(ActionId),
    #[error("no Goal with id {}", Uuid::from(*.0))]
    GoalNotFound(GoalId),
    #[error("storage failed: {0}")]
    Storage(Box<dyn std::error::Error + Send + Sync>),
}

impl<T: TopicRepository, A: ActionRepository, G: GoalRepository> Topics<T, A, G> {
    pub fn new(topics: T, actions: A, goals: G) -> Self {
        Topics {
            topics,
            actions,
            goals,
        }
    }

    /// Idempotent on `id`. A retry with the same fields returns the stored Topic.
    pub async fn create_topic(
        &self,
        id: TopicId,
        title: TopicTitle,
        description: &str,
    ) -> Result<Topic, KnowledgeError> {
        let topic = Topic::new(id, title, description);
        match self.topics.insert(&topic).await.map_err(storage)? {
            TopicInsert::Stored => return Ok(topic),
            TopicInsert::TitleTaken => {
                return Err(KnowledgeError::TitleTaken(topic.title().clone()));
            }
            TopicInsert::IdTaken => {}
        }
        let stored = self
            .topics
            .get(id)
            .await
            .map_err(storage)?
            .ok_or_else(|| storage("the Topic that blocked the insert is gone"))?;
        if stored == topic {
            Ok(stored)
        } else {
            Err(KnowledgeError::AlreadyExists(id))
        }
    }

    pub async fn update_topic(
        &self,
        id: TopicId,
        title: TopicTitle,
        description: &str,
    ) -> Result<Topic, KnowledgeError> {
        let topic = Topic::new(id, title, description);
        match self.topics.update(&topic).await.map_err(storage)? {
            TopicUpdate::Stored => Ok(topic),
            TopicUpdate::Missing => Err(KnowledgeError::NotFound(id)),
            TopicUpdate::TitleTaken => Err(KnowledgeError::TitleTaken(topic.title().clone())),
        }
    }

    pub async fn list_topics(&self) -> Result<Vec<(Topic, TopicLinkCounts)>, KnowledgeError> {
        self.topics.list().await.map_err(storage)
    }

    /// Stores the Action with its other fields as they are now: when a
    /// reschedule or completion lands after the load, the update is stale
    /// and starts over from the new Action, so neither undoes the other.
    pub async fn set_action_topics(
        &self,
        id: ActionId,
        topics: TopicSet,
    ) -> Result<Action, KnowledgeError> {
        for _ in 0..SAVE_ATTEMPTS {
            let mut action = self
                .actions
                .get(id)
                .await
                .map_err(storage)?
                .ok_or(KnowledgeError::ActionNotFound(id))?;
            if action.topics() == &topics {
                return Ok(action);
            }
            let loaded = action.clone();
            action.set_topics(topics.clone());
            match self
                .actions
                .update(&action, &loaded)
                .await
                .map_err(storage)?
            {
                ActionUpdate::Stored => return Ok(action),
                ActionUpdate::Stale => {}
                ActionUpdate::TopicMissing(topic) => {
                    return Err(KnowledgeError::LinkedTopicNotFound(topic));
                }
                ActionUpdate::LinkMissing
                | ActionUpdate::NeuroBitMissing(_)
                | ActionUpdate::PersonMissing(_)
                | ActionUpdate::RoutineDayTaken => {
                    return Err(storage("a Topic change kept the link and Do Date"));
                }
            }
        }
        Err(storage("the Action kept changing while it was saved"))
    }

    pub async fn set_goal_topics(
        &self,
        id: GoalId,
        topics: TopicSet,
    ) -> Result<Goal, KnowledgeError> {
        let mut goal = self
            .goals
            .get(id)
            .await
            .map_err(storage)?
            .ok_or(KnowledgeError::GoalNotFound(id))?;
        if goal.topics() == &topics {
            return Ok(goal);
        }
        goal.set_topics(topics);
        match self.goals.save_topics(&goal).await.map_err(storage)? {
            TopicsSave::Stored => Ok(goal),
            TopicsSave::OwnerMissing => Err(KnowledgeError::GoalNotFound(id)),
            TopicsSave::TopicMissing(topic) => Err(KnowledgeError::LinkedTopicNotFound(topic)),
        }
    }

    /// The reads run at the same time, each on its own connection, so they
    /// are not one snapshot. `TopicPage::build` leaves out what no longer
    /// links to the Topic.
    pub async fn topic_page(
        &self,
        id: TopicId,
        today: NaiveDate,
    ) -> Result<TopicPage, KnowledgeError> {
        let (topic, goals, actions) = tokio::try_join!(
            async { self.topics.get(id).await.map_err(storage) },
            async { self.goals.on_topic(id).await.map_err(storage) },
            async {
                self.actions
                    .on_topic(id, TopicPage::recent_window(today))
                    .await
                    .map_err(storage)
            },
        )?;
        let topic = topic.ok_or(KnowledgeError::NotFound(id))?;
        Ok(TopicPage::build(topic, goals, actions, today))
    }
}

fn storage(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> KnowledgeError {
    KnowledgeError::Storage(e.into())
}
