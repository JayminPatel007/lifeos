use crate::{LifeAspirationId, Title};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Activity {
    Active,
    Inactive,
}

#[derive(Debug, Clone)]
pub struct LifeAspiration {
    id: LifeAspirationId,
    title: Title,
    why: String,
    activity: Activity,
}

impl LifeAspiration {
    /// A new aspiration starts Active, so it asks for an active Goal at once.
    pub fn create(id: LifeAspirationId, title: Title, why: &str) -> Self {
        Self::restore(id, title, why, Activity::Active)
    }

    /// The "why" is free text. It is trimmed and may be empty.
    pub fn restore(id: LifeAspirationId, title: Title, why: &str, activity: Activity) -> Self {
        Self {
            id,
            title,
            why: why.trim().to_owned(),
            activity,
        }
    }

    pub fn id(&self) -> LifeAspirationId {
        self.id
    }

    pub fn title(&self) -> &Title {
        &self.title
    }

    pub fn why(&self) -> &str {
        &self.why
    }

    pub fn activity(&self) -> Activity {
        self.activity
    }

    pub fn activate(&mut self) {
        self.activity = Activity::Active;
    }

    pub fn deactivate(&mut self) {
        self.activity = Activity::Inactive;
    }
}
