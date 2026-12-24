use std::collections::HashMap;

use clap::{Args, Subcommand};
use domain::{PersonId, PersonName, TopicId};
use proto::lifeos::v1 as pb;
use serde::Serialize;
use uuid::Uuid;

use crate::args::parse_id;
use crate::error::Error;
use crate::id::{self, IdArg};
use crate::interaction::{InteractionEntry, NoteText};
use crate::long_text::LongText;
use crate::server::Server;
use crate::text::{OneLine, Paragraphs};
use crate::topic;
use crate::topic_flags::{self, TOPIC_FLAGS, TopicFlags};
use crate::version;
use crate::view::{Answer, Titled, View};

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum PersonCommand {
    /// List every Person, with the day of the last interaction
    ///
    /// It leaves out the notes. `lifeos person show` has them.
    List,
    /// Show a Person with their note and every interaction
    Show {
        /// An id from `lifeos person list`
        id: IdArg<PersonId>,
    },
    /// Create a Person
    #[command(alias = "add")]
    Create {
        /// The name, in quotes, such as "Ana Silva". Two People may share one
        #[arg(value_parser = PersonName::parse)]
        name: PersonName,
        #[command(flatten)]
        note: NoteText,
        /// A Topic they link to. Repeat it for more, up to 5
        #[arg(long = "topic", value_name = "ID")]
        topics: Vec<IdArg<TopicId>>,
        /// A UUID for the new Person. A repeat with the same id and fields adds nothing
        #[arg(long, value_name = "UUID", value_parser = parse_id::<PersonId>)]
        id: Option<PersonId>,
    },
    /// Change a Person's name, note, or Topics
    Edit {
        /// An id from `lifeos person list`
        id: IdArg<PersonId>,
        #[command(flatten)]
        edit: PersonEdit,
        /// Save only if they still have this version, from `lifeos person show --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
}

#[derive(Debug, PartialEq, Eq, Args)]
#[group(required = true, multiple = true, args = ["name", "note", "note_file"], args = TOPIC_FLAGS)]
pub struct PersonEdit {
    /// The new name, in quotes
    #[arg(long, value_parser = PersonName::parse)]
    name: Option<PersonName>,
    #[command(flatten)]
    note: NoteText,
    /// Add the text as a paragraph after what is there
    #[arg(long, requires = "NoteText")]
    append: bool,
    #[command(flatten)]
    topics: TopicFlags,
}

impl PersonCommand {
    pub async fn run(self, server: &Server) -> Result<Answer, Error> {
        match self {
            PersonCommand::List => {
                let (people, titles) = tokio::try_join!(list(server), topic::titles(server))?;
                Ok(PeopleView {
                    people: (people.into_iter())
                        .map(|summary| {
                            let topic_ids = summary.person.iter().flat_map(|p| &p.topic_ids);
                            Ok(ListedPerson {
                                topics: topic::linked(topic_ids, &titles)?,
                                summary: PersonSummary::new(summary)?,
                            })
                        })
                        .collect::<Result<_, Error>>()?,
                }
                .into())
            }
            PersonCommand::Show { id } => {
                let id = id.whole(server).await?;
                let page = page(server, id).await?;
                let person = page.person.ok_or_else(no_person)?;
                let titles = topic::titles(server).await?;
                let names = HashMap::from([(person.id.clone(), person.name.clone())]);
                let interactions = (page.interactions.into_iter())
                    .map(|interaction| InteractionEntry::new(interaction, &names, &titles))
                    .collect::<Result<_, _>>()?;
                Ok(PersonView {
                    did: "",
                    person: PersonEntry::new(person, &titles)?,
                    interactions: Some(interactions),
                }
                .into())
            }
            PersonCommand::Create {
                name,
                note,
                topics,
                id,
            } => {
                let topics = id::all_whole(server, topics).await?;
                let id = id.unwrap_or_else(PersonId::new);
                let request = pb::CreatePersonRequest {
                    id: Uuid::from(id).to_string(),
                    name: name.as_str().to_owned(),
                    note: note.read()?.unwrap_or_default(),
                    topic_ids: topic_flags::ids(&topics),
                };
                let titles = topic::titles(server).await?;
                let reply = server
                    .call(server.knowledge().create_person(request))
                    .await
                    .map_err(|e| e.of_create("Person", id))?;
                changed("Added the Person ", reply.person, &titles)
            }
            PersonCommand::Edit {
                id,
                edit,
                if_version,
            } => {
                let id = id.whole(server).await?;
                edit.save(server, id, if_version).await
            }
        }
    }
}

impl PersonEdit {
    async fn save(
        self,
        server: &Server,
        id: PersonId,
        if_version: Option<i64>,
    ) -> Result<Answer, Error> {
        let note = self.note.read()?;
        let topics = self.topics.whole(server).await?;
        let only_members = topics.changes_members() && self.name.is_none() && note.is_none();
        let edit = async || {
            let mut person = page(server, id).await?.person.ok_or_else(no_person)?;
            version::check(person.version, if_version)?;
            if let Some(name) = &self.name {
                person.name = name.as_str().to_owned();
            }
            if let Some(new) = &note {
                person.note = LongText::over(new.clone(), &person.note, self.append);
            }
            topics.apply(&mut person.topic_ids);
            let titles = topic::titles(server).await?;
            let request = pb::SavePersonRequest {
                id: person.id,
                name: person.name,
                note: person.note,
                topic_ids: person.topic_ids,
                expected_version: person.version,
            };
            let reply = server.call(server.knowledge().save_person(request)).await?;
            changed("Saved the Person ", reply.person, &titles)
        };
        if only_members {
            version::retry_when_stale(edit).await
        } else {
            edit().await
        }
    }
}

/// The name of every Person, by their id.
pub async fn names(server: &Server) -> Result<HashMap<String, String>, Error> {
    Ok((list(server).await?.into_iter())
        .filter_map(|summary| summary.person)
        .map(|person| (person.id, person.name))
        .collect())
}

pub async fn list(server: &Server) -> Result<Vec<pb::PersonSummary>, Error> {
    let request = pb::ListPeopleRequest {};
    let reply = server.call(server.knowledge().list_people(request)).await?;
    Ok(reply.people)
}

async fn page(server: &Server, id: PersonId) -> Result<pb::GetPersonResponse, Error> {
    let request = pb::GetPersonRequest {
        id: Uuid::from(id).to_string(),
    };
    server.call(server.knowledge().get_person(request)).await
}

fn changed(
    did: &'static str,
    person: Option<pb::Person>,
    titles: &HashMap<String, String>,
) -> Result<Answer, Error> {
    Ok(PersonView {
        did,
        person: PersonEntry::new(person.ok_or_else(no_person)?, titles)?,
        interactions: None,
    }
    .into())
}

fn no_person() -> Error {
    Error::unreadable("an answer without its Person")
}

/// A Person without their note.
#[derive(Debug, Serialize)]
pub struct PersonSummary {
    id: String,
    name: String,
    last_interaction: Option<String>,
}

impl PersonSummary {
    pub fn new(summary: pb::PersonSummary) -> Result<Self, Error> {
        let person = summary.person.ok_or_else(no_person)?;
        Ok(PersonSummary {
            id: person.id,
            name: person.name,
            last_interaction: summary.last_interaction,
        })
    }

    pub fn line(&self) -> String {
        let last = (self.last_interaction.as_ref())
            .map(|day| format!("  [last interaction: {day}]"))
            .unwrap_or_default();
        format!("{}  {}{last}", self.id, OneLine(&self.name))
    }
}

#[derive(Debug, Serialize)]
struct PeopleView {
    people: Vec<ListedPerson>,
}

#[derive(Debug, Serialize)]
struct ListedPerson {
    #[serde(flatten)]
    summary: PersonSummary,
    topics: Vec<Titled>,
}

impl View for PeopleView {
    fn text(&self) -> String {
        if self.people.is_empty() {
            return "No People.".to_owned();
        }
        (self.people.iter())
            .map(|person| format!("{}{}\n", person.summary.line(), topic::tags(&person.topics)))
            .collect()
    }
}

#[derive(Debug, Serialize)]
struct PersonView {
    #[serde(skip)]
    did: &'static str,
    person: PersonEntry,
    /// Newest first. Absent after a change, which does not read them.
    #[serde(skip_serializing_if = "Option::is_none")]
    interactions: Option<Vec<InteractionEntry>>,
}

#[derive(Debug, Serialize)]
struct PersonEntry {
    id: String,
    name: String,
    note: String,
    topics: Vec<Titled>,
    version: i64,
}

impl PersonEntry {
    fn new(person: pb::Person, titles: &HashMap<String, String>) -> Result<Self, Error> {
        Ok(PersonEntry {
            topics: topic::linked(&person.topic_ids, titles)?,
            id: person.id,
            name: person.name,
            note: person.note,
            version: person.version,
        })
    }
}

impl View for PersonView {
    fn text(&self) -> String {
        let PersonEntry {
            id,
            name,
            note,
            topics,
            ..
        } = &self.person;
        let mut text = format!(
            "{}{}{}\nId: {id}\n",
            self.did,
            OneLine(name),
            topic::tags(topics)
        );
        if !note.is_empty() {
            text += &format!("\n{}\n", Paragraphs(note));
        }
        if let Some(interactions) = &self.interactions {
            text += &format!("\nInteractions ({})\n", interactions.len());
            for interaction in interactions {
                text += &interaction.text();
            }
        }
        text
    }
}
