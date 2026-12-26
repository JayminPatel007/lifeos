//! `lifeos search`, for what you half remember. The server searches, so that
//! it finds what the search field of the app finds, in the same order.

use clap::ValueEnum;
use proto::lifeos::v1 as pb;
use proto::lifeos::v1::search_hit::Item;
use serde::Serialize;

use crate::args::word;
use crate::aspiration::Activity;
use crate::error::Error;
use crate::goal::GoalStatus;
use crate::project::ProjectStatus;
use crate::server::Server;
use crate::text::OneLine;
use crate::view::{Answer, State, View};

/// Text with at least one word in it.
pub fn parse_query(raw: &str) -> Result<String, String> {
    let query = raw.trim();
    if query.is_empty() {
        return Err("give a word to look for".to_owned());
    }
    Ok(query.to_owned())
}

pub async fn run(server: &Server, query: String, kinds: Vec<Kind>) -> Result<Answer, Error> {
    let request = pb::SearchRequest {
        query: query.clone(),
        kinds: kinds.into_iter().map(|kind| kind.wire().into()).collect(),
    };
    let found = server.call(server.search().search(request)).await?;
    Ok(HitsView {
        query,
        total: found.total,
        hits: (found.hits.into_iter())
            .map(Hit::new)
            .collect::<Result<_, _>>()?,
    }
    .into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Topic,
    Neurobit,
    Person,
    Aspiration,
    Goal,
    Project,
    Action,
    Interaction,
    Reflection,
    WeeklyReview,
    DuoCycleReview,
    AnnualReview,
}

impl Kind {
    fn wire(self) -> pb::SearchKind {
        match self {
            Kind::Topic => pb::SearchKind::Topic,
            Kind::Neurobit => pb::SearchKind::Neurobit,
            Kind::Person => pb::SearchKind::Person,
            Kind::Aspiration => pb::SearchKind::LifeAspiration,
            Kind::Goal => pb::SearchKind::Goal,
            Kind::Project => pb::SearchKind::Project,
            Kind::Action => pb::SearchKind::Action,
            Kind::Interaction => pb::SearchKind::Interaction,
            Kind::Reflection => pb::SearchKind::Reflection,
            Kind::WeeklyReview => pb::SearchKind::WeeklyReview,
            Kind::DuoCycleReview => pb::SearchKind::DuoCycleReview,
            Kind::AnnualReview => pb::SearchKind::AnnualReview,
        }
    }

    /// What stands for the title of something that has none.
    fn title(self) -> Option<&'static str> {
        match self {
            Kind::Reflection => Some("Reflection"),
            Kind::WeeklyReview => Some("Weekly review"),
            Kind::DuoCycleReview => Some("DuoCycle review"),
            Kind::AnnualReview => Some("Annual review"),
            _ => None,
        }
    }
}

#[derive(Debug, Serialize)]
struct Hit {
    kind: Kind,
    /// The day of a reflection, the Monday of a weekly review, the first Monday
    /// of a DuoCycle, or the year of an annual review, as their own commands
    /// take it.
    id: String,
    /// A Person's name, also for an interaction with them.
    title: String,
    /// One line of its text. Empty when it has none.
    excerpt: String,
    /// `None` for all but an interaction.
    person_id: Option<String>,
    /// The day of an interaction or a reflection, or the Monday of a weekly
    /// review or of a DuoCycle.
    on: Option<String>,
    /// `None` for all but an Action.
    action: Option<ActionPlace>,
    /// That of a Life Aspiration, a Goal, or a Project, in the words of its own
    /// commands. `None` for all others.
    status: Option<String>,
    /// `None` for all but a Project.
    goal_id: Option<String>,
}

/// Where an Action is, with the names that `ActionView` has for it.
#[derive(Debug, Serialize)]
struct ActionPlace {
    state: State,
    do_date: String,
    waiting_since: Option<String>,
    completed_on: Option<String>,
    dropped_on: Option<String>,
}

#[derive(Debug, Serialize)]
struct HitsView {
    query: String,
    /// How many there are, of which `hits` has the first.
    total: u32,
    hits: Vec<Hit>,
}

impl Hit {
    fn new(hit: pb::SearchHit) -> Result<Self, Error> {
        let item =
            (hit.item).ok_or_else(|| Error::unreadable("a search hit of an unknown kind"))?;
        let found = |kind: Kind, id| Hit {
            kind,
            id,
            title: kind.title().map_or(hit.title, str::to_owned),
            excerpt: hit.excerpt,
            person_id: None,
            on: None,
            action: None,
            status: None,
            goal_id: None,
        };
        Ok(match item {
            Item::TopicId(id) => found(Kind::Topic, id),
            Item::NeurobitId(id) => found(Kind::Neurobit, id),
            Item::PersonId(id) => found(Kind::Person, id),
            Item::LifeAspiration(aspiration) => Hit {
                status: Some(word(Activity::from_proto(aspiration.activity())?)),
                ..found(Kind::Aspiration, aspiration.id)
            },
            Item::Goal(goal) => Hit {
                status: Some(word(GoalStatus::from_proto(goal.status())?)),
                ..found(Kind::Goal, goal.id)
            },
            Item::Project(project) => Hit {
                status: Some(word(ProjectStatus::from_proto(project.status())?)),
                goal_id: Some(project.goal_id),
                ..found(Kind::Project, project.id)
            },
            Item::Action(action) => Hit {
                action: Some(ActionPlace {
                    state: State::of(&action.completed_on, &action.dropped_on),
                    do_date: action.do_date,
                    waiting_since: action.waiting_since,
                    completed_on: action.completed_on,
                    dropped_on: action.dropped_on,
                }),
                ..found(Kind::Action, action.id)
            },
            Item::Interaction(talk) => Hit {
                person_id: Some(talk.person_id),
                on: Some(talk.on),
                ..found(Kind::Interaction, talk.id)
            },
            Item::ReflectionDay(day) => Hit {
                on: Some(day.clone()),
                ..found(Kind::Reflection, day)
            },
            Item::ReviewWeek(monday) => Hit {
                on: Some(monday.clone()),
                ..found(Kind::WeeklyReview, monday)
            },
            Item::DuoCycleReview(review) => Hit {
                on: Some(review.start.clone()),
                ..found(Kind::DuoCycleReview, review.start)
            },
            Item::ReviewYear(year) => found(Kind::AnnualReview, year.to_string()),
        })
    }

    /// The kind, what it is called, and where it is. A reflection or a review
    /// has all of that in its kind and its id.
    fn line(&self) -> String {
        let kind = word(self.kind);
        if self.kind.title().is_some() {
            return format!("{}  {kind}", self.id);
        }
        let place = self.place().map(|place| format!("  [{place}]"));
        let title = OneLine(&self.title);
        format!(
            "{}  {kind:<11}  {title}{}",
            self.id,
            place.unwrap_or_default()
        )
    }

    /// Such as "done 2027-01-10", or "active" for a Goal.
    fn place(&self) -> Option<String> {
        if self.status.is_some() {
            return self.status.clone();
        }
        let Some(action) = &self.action else {
            return self.on.as_ref().map(|on| format!("on {on}"));
        };
        Some(
            match (
                &action.completed_on,
                &action.dropped_on,
                &action.waiting_since,
            ) {
                (Some(day), _, _) => format!("done {day}"),
                (_, Some(day), _) => format!("dropped {day}"),
                (_, _, Some(day)) => format!("for {}, waiting since {day}", action.do_date),
                _ => format!("for {}", action.do_date),
            },
        )
    }
}

impl View for HitsView {
    fn text(&self) -> String {
        if self.hits.is_empty() {
            return format!("Nothing has \"{}\".", OneLine(&self.query));
        }
        let mut text = String::new();
        for hit in &self.hits {
            text += &format!("{}\n", hit.line());
            if !hit.excerpt.is_empty() {
                text += &format!("    {}\n", OneLine(&hit.excerpt));
            }
        }
        if self.hits.len() < self.total as usize {
            text += &format!(
                "These are the first {} of {}. Another word finds fewer.\n",
                self.hits.len(),
                self.total
            );
        }
        text
    }
}
