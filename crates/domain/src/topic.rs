use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use chrono::{Days, NaiveDate};

use crate::{Action, ActionState, Goal, TopicId};

/// A Topic's title: trimmed, 1 to 60 characters.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TopicTitle(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TopicTitleError {
    #[error("a Topic title is required")]
    Empty,
    #[error("a Topic title is longer than {} characters", TopicTitle::MAX_CHARS)]
    TooLong,
}

impl TopicTitle {
    pub const MAX_CHARS: usize = 60;

    /// Trims surrounding whitespace, then checks the length in characters, not bytes.
    pub fn parse(raw: &str) -> Result<Self, TopicTitleError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(TopicTitleError::Empty);
        }
        if trimmed.chars().count() > Self::MAX_CHARS {
            return Err(TopicTitleError::TooLong);
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Two titles with the same key name the same Topic, so no two stored
    /// Topics share a key. Case is ignored.
    pub fn key(&self) -> String {
        self.0.to_lowercase()
    }
}

/// A subject that Goals and Actions link to, so that everything about it
/// gathers on its Topic page. Topics are flat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Topic {
    id: TopicId,
    title: TopicTitle,
    description: String,
}

impl Topic {
    /// The description is free text. It is trimmed and may be empty.
    pub fn new(id: TopicId, title: TopicTitle, description: &str) -> Self {
        Self {
            id,
            title,
            description: description.trim().to_owned(),
        }
    }

    pub fn id(&self) -> TopicId {
        self.id
    }

    pub fn title(&self) -> &TopicTitle {
        &self.title
    }

    pub fn description(&self) -> &str {
        &self.description
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TopicSetError {
    #[error("more than {} Topics", TopicSet::MAX)]
    TooMany,
}

/// The Topics an Action or a Goal links to: at most `MAX` distinct ids.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct TopicSet(BTreeSet<TopicId>);

impl TopicSet {
    pub const MAX: usize = 5;

    pub fn empty() -> Self {
        Self::default()
    }

    /// A repeated id counts once.
    pub fn new(ids: impl IntoIterator<Item = TopicId>) -> Result<Self, TopicSetError> {
        let ids: BTreeSet<TopicId> = ids.into_iter().collect();
        if ids.len() > Self::MAX {
            return Err(TopicSetError::TooMany);
        }
        Ok(Self(ids))
    }

    /// In id order, which is creation order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = TopicId> + '_ {
        self.0.iter().copied()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn contains(&self, id: TopicId) -> bool {
        self.0.contains(&id)
    }
}

/// A Topic with the Goals and Actions linked to it, computed on every read
/// and never stored. NeuroBits and People sit beside it on the page.
#[derive(Debug, Clone)]
pub struct TopicPage {
    pub topic: Topic,
    /// By target date, then creation order, as on the aspiration dashboard.
    pub goals: Vec<Goal>,
    /// Open Actions by Do Date, then priority, then creation order, so the
    /// next thing to do on the Topic comes first.
    pub open_actions: Vec<Action>,
    /// Actions completed in `recent_window(today)`, newest completion first,
    /// then creation order.
    pub recent_done: Vec<Action>,
}

impl TopicPage {
    /// How many days, `today` included, count as recently done.
    pub const RECENT_DAYS: u64 = 30;

    /// The days an Action's completion must fall in to be recently done:
    /// the `RECENT_DAYS` days that end on `today`.
    pub fn recent_window(today: NaiveDate) -> RangeInclusive<NaiveDate> {
        let first = today
            .checked_sub_days(Days::new(Self::RECENT_DAYS - 1))
            .unwrap_or(NaiveDate::MIN);
        first..=today
    }

    /// Goals and Actions not linked to the Topic, and Actions completed
    /// outside `recent_window(today)`, are left out, and so are dropped ones. `today` is the client's
    /// local date.
    pub fn build(
        topic: Topic,
        goals: impl IntoIterator<Item = Goal>,
        actions: impl IntoIterator<Item = Action>,
        today: NaiveDate,
    ) -> Self {
        let id = topic.id();
        let mut goals: Vec<Goal> = goals
            .into_iter()
            .filter(|goal| goal.topics().contains(id))
            .collect();
        goals.sort_by_key(|goal| (goal.target(), goal.id()));
        let window = Self::recent_window(today);
        let mut open_actions = Vec::new();
        let mut recent_done = Vec::new();
        for action in actions
            .into_iter()
            .filter(|action| action.topics().contains(id))
        {
            match action.state() {
                ActionState::Open => open_actions.push(action),
                ActionState::Done { completed_on } if window.contains(&completed_on) => {
                    recent_done.push(action)
                }
                ActionState::Done { .. } | ActionState::Dropped { .. } => {}
            }
        }
        open_actions.sort_by_key(|action| (action.do_date(), action.priority(), action.id()));
        recent_done.sort_by_key(|action| (Reverse(completed_on(action)), action.id()));
        Self {
            topic,
            goals,
            open_actions,
            recent_done,
        }
    }
}

fn completed_on(action: &Action) -> Option<NaiveDate> {
    match action.state() {
        ActionState::Open | ActionState::Dropped { .. } => None,
        ActionState::Done { completed_on } => Some(completed_on),
    }
}

/// How many of each kind link to one Topic, whatever their state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TopicLinkCounts {
    pub goals: u64,
    pub actions: u64,
    pub neurobits: u64,
    pub people: u64,
}
