use crate::{Goal, GoalStatus, LifeAspirationId, Title};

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

    /// True when `other` carries the id, title and why that created `self`,
    /// so a create of `other` is a retry of that create. The activity is not
    /// compared: a retry after deactivation still matches.
    pub fn matches_creation(&self, other: &LifeAspiration) -> bool {
        self.id == other.id && self.title == other.title && self.why == other.why
    }

    /// True when the aspiration is Active and none of its Goals among
    /// `goals` is Active. Goals of other aspirations are ignored.
    pub fn needs_active_goal<'a>(&self, goals: impl IntoIterator<Item = &'a Goal>) -> bool {
        self.activity == Activity::Active
            && !goals
                .into_iter()
                .any(|goal| goal.aspiration() == self.id && goal.status() == GoalStatus::Active)
    }

    pub fn activate(&mut self) {
        self.activity = Activity::Active;
    }

    /// Its Goals keep their status, and nothing under it asks for anything
    /// until it is Active again. What is on a day already stays there.
    pub fn deactivate(&mut self) {
        self.activity = Activity::Inactive;
    }
}
