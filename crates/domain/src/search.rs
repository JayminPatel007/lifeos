//! What you half remember: one rule for what matches, and one order.

use std::collections::HashMap;

use chrono::{Datelike, NaiveDate};
use unicode_normalization::char::{decompose_canonical, is_combining_mark};
use uuid::Uuid;

use crate::{
    ActionId, ActionState, Activity, DuoCycleId, GoalId, GoalStatus, InteractionId,
    LifeAspirationId, NeuroBitId, PersonId, ProjectId, ProjectStatus, RoutineId, TopicId,
    WeekStart, Year,
};

/// How much of a text an excerpt has before what was found, and in all.
const LEAD_CHARS: usize = 40;
const EXCERPT_CHARS: usize = 160;

/// The kinds of item that a search can be kept to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchKind {
    Topic,
    NeuroBit,
    Person,
    LifeAspiration,
    Goal,
    Project,
    Action,
    Interaction,
    Reflection,
    WeeklyReview,
    DuoCycleReview,
    AnnualReview,
}

/// Something that can be found, with what tells where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchItem {
    Topic(TopicId),
    NeuroBit(NeuroBitId),
    Person(PersonId),
    LifeAspiration {
        id: LifeAspirationId,
        activity: Activity,
    },
    Goal {
        id: GoalId,
        aspiration: LifeAspirationId,
        status: GoalStatus,
    },
    Project {
        id: ProjectId,
        goal: GoalId,
        /// The one that its Goal serves, whose page shows the Project.
        aspiration: LifeAspirationId,
        status: ProjectStatus,
    },
    Action {
        id: ActionId,
        routine: Option<RoutineId>,
        do_date: NaiveDate,
        state: ActionState,
        /// Only for an open one.
        waiting_since: Option<NaiveDate>,
    },
    Interaction {
        id: InteractionId,
        person: PersonId,
        on: NaiveDate,
    },
    Reflection(NaiveDate),
    WeeklyReview(WeekStart),
    DuoCycleReview {
        cycle: DuoCycleId,
        start: WeekStart,
    },
    AnnualReview(Year),
}

impl SearchItem {
    fn kind(&self) -> SearchKind {
        match self {
            Self::Topic(_) => SearchKind::Topic,
            Self::NeuroBit(_) => SearchKind::NeuroBit,
            Self::Person(_) => SearchKind::Person,
            Self::LifeAspiration { .. } => SearchKind::LifeAspiration,
            Self::Goal { .. } => SearchKind::Goal,
            Self::Project { .. } => SearchKind::Project,
            Self::Action { .. } => SearchKind::Action,
            Self::Interaction { .. } => SearchKind::Interaction,
            Self::Reflection(_) => SearchKind::Reflection,
            Self::WeeklyReview(_) => SearchKind::WeeklyReview,
            Self::DuoCycleReview { .. } => SearchKind::DuoCycleReview,
            Self::AnnualReview(_) => SearchKind::AnnualReview,
        }
    }

    /// The place of its kind among those found, and its own within the kind.
    /// What shares a place goes by title.
    fn place(&self) -> (u8, i32) {
        let latest_first = |day: &NaiveDate| -day.num_days_from_ce();
        match self {
            Self::Topic(_) => (0, 0),
            Self::NeuroBit(_) => (1, 0),
            Self::Person(_) => (2, 0),
            // What still asks for something is before what is over.
            Self::LifeAspiration { activity, .. } => (3, i32::from(*activity != Activity::Active)),
            Self::Goal { status, .. } => (4, i32::from(status.is_over())),
            Self::Project { status, .. } => (5, i32::from(status.is_over())),
            Self::Action { do_date, state, .. } => match state {
                ActionState::Open => (6, do_date.num_days_from_ce()),
                ActionState::Done { completed_on: day }
                | ActionState::Dropped { dropped_on: day } => (7, latest_first(day)),
            },
            Self::Interaction { on, .. } => (8, latest_first(on)),
            Self::Reflection(day) => (9, latest_first(day)),
            Self::WeeklyReview(week) => (10, latest_first(&week.monday())),
            Self::DuoCycleReview { start, .. } => (11, latest_first(&start.monday())),
            Self::AnnualReview(year) => (12, -year.get()),
        }
    }
}

/// Everything that a search can match of one item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchEntry {
    pub item: SearchItem,
    /// An interaction has the name of its Person. A reflection and a review
    /// have none, so that "review" does not find each of them.
    pub title: String,
    pub texts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub item: SearchItem,
    pub title: String,
    /// One line of its texts, or empty.
    pub excerpt: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The first of them, at most `Found::SHOWN`.
    pub hits: Vec<SearchHit>,
    /// How many there are in all.
    pub total: usize,
}

impl Found {
    /// One letter finds nearly everything, and nobody reads that far.
    pub const SHOWN: usize = 200;
}

/// Something whose id has the start that was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdMatch {
    pub id: Uuid,
    /// An interaction has the name of its Person and its day, and a Notable
    /// the title of what is marked.
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("give a word to look for")]
pub struct NoWords;

/// Words that all have to be there, in any order, whatever their case and accents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchQuery {
    /// Folded, and at least one.
    words: Vec<String>,
    /// Every kind, when there is none.
    kinds: Vec<SearchKind>,
}

impl SearchQuery {
    pub fn parse(raw: &str) -> Result<Self, NoWords> {
        // A word of accents alone folds to nothing, which is everywhere.
        let words: Vec<_> = (raw.split_whitespace().map(fold))
            .filter(|word| !word.is_empty())
            .collect();
        if words.is_empty() {
            return Err(NoWords);
        }
        Ok(Self {
            words,
            kinds: Vec::new(),
        })
    }

    /// Finds only items of `kinds`, or of every kind when there is none.
    pub fn only(self, kinds: Vec<SearchKind>) -> Self {
        Self { kinds, ..self }
    }

    /// Those with every word in the title first, and then by kind.
    pub fn find(&self, entries: Vec<SearchEntry>) -> Found {
        let mut latest: HashMap<RoutineId, NaiveDate> = HashMap::new();
        for entry in &entries {
            if let SearchItem::Action {
                routine: Some(routine),
                do_date,
                ..
            } = entry.item
            {
                let day = latest.entry(routine).or_insert(do_date);
                *day = do_date.max(*day);
            }
        }
        // The title that many share finds one of them.
        let stands_for_its_title = |item: &SearchItem| match item {
            SearchItem::Interaction { .. } => false,
            SearchItem::Action {
                routine: Some(routine),
                do_date,
                ..
            } => latest[routine] == *do_date,
            _ => true,
        };
        let mut matching: Vec<_> = entries
            .into_iter()
            .filter(|entry| self.kinds.is_empty() || self.kinds.contains(&entry.item.kind()))
            .filter_map(|entry| {
                let title = fold(&entry.title);
                // No word has a line break in it, so none is found across two texts.
                let texts = fold(&entry.texts.join("\n"));
                let matches = (self.words.iter())
                    .all(|word| title.contains(word) || texts.contains(word))
                    && (stands_for_its_title(&entry.item)
                        || self.words.iter().any(|word| texts.contains(word)));
                let is_named = self.words.iter().all(|word| title.contains(word));
                matches.then(|| ((!is_named, entry.item.place(), title), entry))
            })
            .collect();
        matching.sort_by(|(a, _), (b, _)| a.cmp(b));
        let total = matching.len();
        let hits = (matching.into_iter().take(Found::SHOWN))
            .map(|(_, SearchEntry { item, title, texts })| SearchHit {
                item,
                title,
                excerpt: self.excerpt(&texts),
            })
            .collect();
        Found { hits, total }
    }

    /// One line of the first text with one of the words, from just before it.
    /// Without one, the first text from its start.
    fn excerpt(&self, texts: &[String]) -> String {
        let has_one = |word: &&str| {
            let word = fold(word);
            self.words.iter().any(|wanted| word.contains(wanted))
        };
        let found = texts.iter().find_map(|text| {
            let words: Vec<_> = text.split_whitespace().collect();
            let place = words.iter().position(has_one)?;
            let mut start = place;
            let mut lead = 0;
            while start > 0 {
                lead += words[start - 1].chars().count() + 1;
                if lead > LEAD_CHARS {
                    break;
                }
                start -= 1;
            }
            let cut = if start > 0 { "…" } else { "" };
            Some(format!("{cut}{}", words[start..].join(" ")))
        });
        let line = found.unwrap_or_else(|| {
            (texts.iter())
                .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "))
                .find(|line| !line.is_empty())
                .unwrap_or_default()
        });
        match line.char_indices().nth(EXCERPT_CHARS) {
            Some((end, _)) => format!("{}…", &line[..end]),
            None => line,
        }
    }
}

/// `text` without its case and accents. Each character on its own, because
/// most are ASCII, and normalizing the whole text takes ten times as long.
fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() {
            folded.push(c.to_ascii_lowercase());
        } else {
            decompose_canonical(c, |part| {
                if !is_combining_mark(part) {
                    folded.extend(part.to_lowercase());
                }
            });
        }
    }
    folded
}
