use std::collections::HashMap;

use chrono::NaiveDate;
use clap::{Args, Subcommand};
use domain::{TopicId, TopicTitle};
use proto::lifeos::v1 as pb;
use serde::Serialize;
use uuid::Uuid;

use crate::args::parse_id;
use crate::error::Error;
use crate::goal::GoalView;
use crate::id::IdArg;
use crate::interaction;
use crate::long_text::{LongText, long_text_args};
use crate::neurobit::NeuroBitSummary;
use crate::person::{self, PersonSummary};
use crate::server::Server;
use crate::text::{OneLine, Paragraphs};
use crate::view::{ActionView, Answer, Titled, View, titled};

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum TopicCommand {
    /// List every Topic, and how much links to it
    ///
    /// It leaves out the descriptions. `lifeos topic show` has them.
    List,
    /// Show a Topic and everything that links to it
    ///
    /// Its Goals, open Actions, Actions done in the last 30 days, NeuroBits,
    /// People, and interactions. It leaves out the notes of the interactions,
    /// which `lifeos interaction list` has.
    Show {
        /// An id from `lifeos topic list`
        id: IdArg<TopicId>,
    },
    /// Create a Topic
    #[command(alias = "add")]
    Create {
        /// The title, in quotes, such as "Running". No other Topic can have it
        #[arg(value_parser = TopicTitle::parse)]
        title: TopicTitle,
        #[command(flatten)]
        description: DescriptionText,
        /// A UUID for the new Topic. A repeat with the same id and fields adds nothing
        #[arg(long, value_name = "UUID", value_parser = parse_id::<TopicId>)]
        id: Option<TopicId>,
    },
    /// Change a Topic's title or description
    Edit {
        /// An id from `lifeos topic list`
        id: IdArg<TopicId>,
        #[command(flatten)]
        edit: TopicEdit,
    },
}

#[derive(Debug, PartialEq, Eq, Args)]
#[group(required = true, multiple = true, args = ["title", "description", "description_file"])]
pub struct TopicEdit {
    /// The new title, in quotes
    #[arg(long, value_parser = TopicTitle::parse)]
    title: Option<TopicTitle>,
    #[command(flatten)]
    description: DescriptionText,
    /// Add the text as a paragraph after what is there
    #[arg(long, requires = "DescriptionText")]
    append: bool,
}

long_text_args!(DescriptionText, description, description_file);

impl TopicCommand {
    pub async fn run(self, server: &Server, today: NaiveDate) -> Result<Answer, Error> {
        match self {
            TopicCommand::List => {
                let request = pb::ListTopicsRequest {};
                let reply = server.call(server.knowledge().list_topics(request)).await?;
                Ok(TopicsView::new(reply)?.into())
            }
            TopicCommand::Show { id } => {
                let id = id.whole(server).await?;
                show(server, id, today).await
            }
            TopicCommand::Create {
                title,
                description,
                id,
            } => {
                let id = id.unwrap_or_else(TopicId::new);
                let request = pb::CreateTopicRequest {
                    id: Uuid::from(id).to_string(),
                    title: title.as_str().to_owned(),
                    description: description.read()?.unwrap_or_default(),
                };
                let reply = server
                    .call(server.knowledge().create_topic(request))
                    .await
                    .map_err(|e| e.of_create("Topic", id))?;
                changed("Added", reply.topic)
            }
            TopicCommand::Edit { id, edit } => {
                let id = id.whole(server).await?;
                let description = edit.description.read()?;
                let mut topic = page(server, id, today).await?.topic.ok_or_else(no_topic)?;
                if let Some(title) = edit.title {
                    topic.title = title.as_str().to_owned();
                }
                if let Some(new) = description {
                    topic.description = LongText::over(new, &topic.description, edit.append);
                }
                let request = pb::UpdateTopicRequest {
                    id: topic.id,
                    title: topic.title,
                    description: topic.description,
                };
                let reply = server
                    .call(server.knowledge().update_topic(request))
                    .await?;
                changed("Saved", reply.topic)
            }
        }
    }
}

/// The title of every Topic, by its id.
pub async fn titles(server: &Server) -> Result<HashMap<String, String>, Error> {
    let request = pb::ListTopicsRequest {};
    let reply = server.call(server.knowledge().list_topics(request)).await?;
    Ok((reply.topics.into_iter())
        .filter_map(|summary| summary.topic)
        .map(|topic| (topic.id, topic.title))
        .collect())
}

pub fn linked<'a>(
    ids: impl IntoIterator<Item = &'a String>,
    titles: &HashMap<String, String>,
) -> Result<Vec<Titled>, Error> {
    ids.into_iter().map(|id| titled(id, titles)).collect()
}

/// The Topics at the end of a line, such as "  [Topic: Running]".
pub fn tags(topics: &[Titled]) -> String {
    (topics.iter())
        .map(|topic| format!("  [Topic: {}]", OneLine(&topic.title)))
        .collect()
}

async fn page(
    server: &Server,
    id: TopicId,
    today: NaiveDate,
) -> Result<pb::GetTopicPageResponse, Error> {
    let request = pb::GetTopicPageRequest {
        id: Uuid::from(id).to_string(),
        today: today.to_string(),
    };
    server
        .call(server.knowledge().get_topic_page(request))
        .await
}

async fn show(server: &Server, id: TopicId, today: NaiveDate) -> Result<Answer, Error> {
    let (page, interactions) =
        tokio::try_join!(page(server, id, today), interaction::since(server, None))?;
    let names = person::names(server).await?;
    let topic = TopicView::new(page.topic)?;
    let mut interactions: Vec<_> = (interactions.into_iter())
        .filter(|interaction| interaction.topic_ids.contains(&topic.id))
        .map(|interaction| {
            Ok(TopicInteraction {
                person: titled(&interaction.person_id, &names)?,
                id: interaction.id,
                on: interaction.on,
            })
        })
        .collect::<Result<_, Error>>()?;
    interactions.sort_by(|a, b| b.on.cmp(&a.on));
    let actions = |actions: Vec<pb::Action>| {
        (actions.into_iter())
            .map(ActionView::new)
            .collect::<Result<Vec<_>, _>>()
    };
    Ok(TopicPage {
        topic,
        goals: (page.goals.into_iter())
            .map(|goal| GoalView::new(&goal))
            .collect::<Result<_, _>>()?,
        open_actions: actions(page.open_actions)?,
        recent_done: actions(page.recent_done)?,
        neurobits: (page.neurobits.into_iter())
            .map(NeuroBitSummary::new)
            .collect::<Result<_, _>>()?,
        people: (page.people.into_iter())
            .map(PersonSummary::new)
            .collect::<Result<_, _>>()?,
        interactions,
    }
    .into())
}

fn changed(did: &'static str, topic: Option<pb::Topic>) -> Result<Answer, Error> {
    let topic = TopicView::new(topic)?;
    Ok(ChangedTopic { did, topic }.into())
}

fn no_topic() -> Error {
    Error::unreadable("an answer without its Topic")
}

#[derive(Debug, Serialize)]
struct TopicsView {
    topics: Vec<TopicSummary>,
}

/// A Topic, and how many of each kind link to it.
#[derive(Debug, Serialize)]
struct TopicSummary {
    #[serde(flatten)]
    topic: Titled,
    goals: u64,
    actions: u64,
    neurobits: u64,
    people: u64,
}

impl TopicsView {
    fn new(reply: pb::ListTopicsResponse) -> Result<Self, Error> {
        Ok(TopicsView {
            topics: (reply.topics.into_iter())
                .map(|summary| {
                    let topic = summary.topic.ok_or_else(no_topic)?;
                    Ok(TopicSummary {
                        topic: Titled {
                            id: topic.id,
                            title: topic.title,
                        },
                        goals: summary.goals,
                        actions: summary.actions,
                        neurobits: summary.neurobits,
                        people: summary.people,
                    })
                })
                .collect::<Result<_, Error>>()?,
        })
    }
}

impl View for TopicsView {
    fn text(&self) -> String {
        if self.topics.is_empty() {
            return "No Topics.".to_owned();
        }
        (self.topics.iter())
            .map(|summary| {
                format!(
                    "{}  {}  [Goals: {}]  [Actions: {}]  [NeuroBits: {}]  [People: {}]\n",
                    summary.topic.id,
                    OneLine(&summary.topic.title),
                    summary.goals,
                    summary.actions,
                    summary.neurobits,
                    summary.people
                )
            })
            .collect()
    }
}

#[derive(Debug, Serialize)]
struct ChangedTopic {
    #[serde(skip)]
    did: &'static str,
    topic: TopicView,
}

#[derive(Debug, Serialize)]
struct TopicView {
    id: String,
    title: String,
    description: String,
}

impl TopicView {
    fn new(topic: Option<pb::Topic>) -> Result<Self, Error> {
        let topic = topic.ok_or_else(no_topic)?;
        Ok(TopicView {
            id: topic.id,
            title: topic.title,
            description: topic.description,
        })
    }

    fn text(&self) -> String {
        let mut text = format!("{}\nId: {}\n", OneLine(&self.title), self.id);
        if !self.description.is_empty() {
            text += &format!("\n{}\n", Paragraphs(&self.description));
        }
        text
    }
}

impl View for ChangedTopic {
    fn text(&self) -> String {
        format!("{} the Topic {}", self.did, self.topic.text())
    }
}

#[derive(Debug, Serialize)]
struct TopicPage {
    topic: TopicView,
    goals: Vec<GoalView>,
    open_actions: Vec<ActionView>,
    recent_done: Vec<ActionView>,
    neurobits: Vec<NeuroBitSummary>,
    people: Vec<PersonSummary>,
    /// Newest first.
    interactions: Vec<TopicInteraction>,
}

/// An interaction without its note, which is private.
#[derive(Debug, Serialize)]
struct TopicInteraction {
    id: String,
    person: Titled,
    on: String,
}

impl View for TopicPage {
    fn text(&self) -> String {
        let action = |action: &ActionView, day: &str| {
            format!("{}  {day}  {}", action.id, OneLine(&action.title))
        };
        let sections: [(&str, Vec<String>); 6] = [
            ("Goals", self.goals.iter().map(GoalView::line).collect()),
            (
                "Open Actions",
                (self.open_actions.iter())
                    .map(|open| action(open, &open.do_date))
                    .collect(),
            ),
            (
                "Done in the last 30 days",
                (self.recent_done.iter())
                    .map(|done| action(done, done.completed_on.as_deref().unwrap_or("")))
                    .collect(),
            ),
            (
                "NeuroBits",
                self.neurobits.iter().map(NeuroBitSummary::line).collect(),
            ),
            (
                "People",
                self.people.iter().map(PersonSummary::line).collect(),
            ),
            (
                "Interactions",
                (self.interactions.iter())
                    .map(|i| format!("{}  {}  {}", i.id, i.on, OneLine(&i.person.title)))
                    .collect(),
            ),
        ];
        let mut text = self.topic.text();
        if sections.iter().all(|(_, lines)| lines.is_empty()) {
            text += "\nNothing links to it.\n";
        }
        for (heading, lines) in sections {
            if !lines.is_empty() {
                text += &format!("\n{heading} ({})\n", lines.len());
                for line in lines {
                    text += &format!("  {line}\n");
                }
            }
        }
        text
    }
}
