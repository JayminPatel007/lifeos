//! `lifeos search`, for what you half remember. The server searches, so that
//! it finds what the search field of the app finds, in the same order.

use proto::lifeos::v1 as pb;
use proto::lifeos::v1::search_hit::Item;
use serde::Serialize;

use crate::error::Error;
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

pub async fn run(server: &Server, query: String) -> Result<Answer, Error> {
    let request = pb::SearchRequest {
        query: query.clone(),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Topic,
    Neurobit,
    Person,
    Action,
    Interaction,
}

#[derive(Debug, Serialize)]
struct Hit {
    kind: Kind,
    id: String,
    /// A Person's name, also for an interaction with them.
    title: String,
    /// One line of its text. Empty when it has none.
    excerpt: String,
    /// `None` for all but an interaction, as is `on`.
    person_id: Option<String>,
    on: Option<String>,
    /// `None` for all but an Action.
    action: Option<ActionPlace>,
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
        let found = |kind, id| Hit {
            kind,
            id,
            title: hit.title,
            excerpt: hit.excerpt,
            person_id: None,
            on: None,
            action: None,
        };
        Ok(match item {
            Item::TopicId(id) => found(Kind::Topic, id),
            Item::NeurobitId(id) => found(Kind::Neurobit, id),
            Item::PersonId(id) => found(Kind::Person, id),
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
        })
    }

    /// The kind, and what it is called.
    fn name(&self) -> String {
        let kind = match self.kind {
            Kind::Topic => "topic",
            Kind::Neurobit => "neurobit",
            Kind::Person => "person",
            Kind::Action => "action",
            Kind::Interaction => "interaction",
        };
        format!("{kind:<11}  {}", OneLine(&self.title))
    }

    /// Such as "done 2027-01-10".
    fn place(&self) -> Option<String> {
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
            let place = hit
                .place()
                .map(|place| format!("  [{place}]"))
                .unwrap_or_default();
            text += &format!("{}  {}{place}\n", hit.id, hit.name());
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
