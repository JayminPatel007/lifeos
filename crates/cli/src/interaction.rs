use std::collections::HashMap;

use chrono::{Days, NaiveDate};
use clap::{Args, Subcommand};
use domain::{InteractionId, PersonId, TopicId};
use proto::lifeos::v1 as pb;
use serde::Serialize;
use uuid::Uuid;

use crate::args::parse_id;
use crate::date::{Day, parse_day, parse_past_day};
use crate::error::Error;
use crate::id::{self, IdArg};
use crate::long_text::{LongText, long_text_args};
use crate::person;
use crate::server::Server;
use crate::text::{OneLine, Paragraphs};
use crate::topic;
use crate::topic_flags::{self, TOPIC_FLAGS, TopicFlags};
use crate::view::{Answer, Titled, View, iso_date, titled};

/// The first day that a request can name.
const FIRST_DAY: NaiveDate = NaiveDate::from_ymd_opt(1, 1, 1).expect("a real day");
const LISTED_DAYS: Days = Days::new(30);

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum InteractionCommand {
    /// List the interactions with everyone, newest first, with their notes
    ///
    /// `lifeos person show` has every interaction with one Person.
    List {
        /// The first day [default: 30 days before today]
        #[arg(long, value_name = "DATE", value_parser = parse_day)]
        from: Option<Day>,
    },
    /// Add an interaction with a Person. It can be edited, but not deleted
    #[command(alias = "create")]
    Add {
        /// The Person's id, from `lifeos person list`
        #[arg(value_name = "PERSON_ID")]
        person: IdArg<PersonId>,
        /// The day of it: today, yesterday, or an earlier YYYY-MM-DD
        #[arg(long, value_name = "DATE", default_value = "today", value_parser = parse_past_day)]
        on: Day,
        #[command(flatten)]
        note: NoteText,
        /// A Topic you talked about. Repeat it for more, up to 5
        #[arg(long = "topic", value_name = "ID")]
        topics: Vec<IdArg<TopicId>>,
        /// A UUID for the new interaction. A repeat with the same id and fields adds nothing
        #[arg(long, value_name = "UUID", value_parser = parse_id::<InteractionId>)]
        id: Option<InteractionId>,
    },
    /// Change an interaction's day, note, or Topics. Its Person never changes
    Edit {
        /// An id from `lifeos interaction list` or `lifeos person show`
        id: IdArg<InteractionId>,
        #[command(flatten)]
        edit: InteractionEdit,
    },
}

#[derive(Debug, PartialEq, Eq, Args)]
#[group(required = true, multiple = true, args = ["on", "note", "note_file"], args = TOPIC_FLAGS)]
pub struct InteractionEdit {
    /// The day of it: today, yesterday, or an earlier YYYY-MM-DD
    #[arg(long, value_name = "DATE", value_parser = parse_past_day)]
    on: Option<Day>,
    #[command(flatten)]
    note: NoteText,
    /// Add the text as a paragraph after what is there
    #[arg(long, requires = "NoteText")]
    append: bool,
    #[command(flatten)]
    topics: TopicFlags,
}

long_text_args!(NoteText, note, note_file);

impl InteractionCommand {
    pub async fn run(self, server: &Server, today: NaiveDate) -> Result<Answer, Error> {
        match self {
            InteractionCommand::List { from } => {
                let from = from.map_or(today - LISTED_DAYS, |day| day.date(today));
                let mut interactions = since(server, Some(from)).await?;
                // The server has them by Person. This keeps its order in a day.
                interactions.sort_by(|a, b| b.on.cmp(&a.on));
                let (names, titles) =
                    tokio::try_join!(person::names(server), topic::titles(server))?;
                Ok(InteractionsView {
                    from,
                    interactions: (interactions.into_iter())
                        .map(|interaction| InteractionEntry::new(interaction, &names, &titles))
                        .collect::<Result<_, _>>()?,
                }
                .into())
            }
            InteractionCommand::Add {
                person,
                on,
                note,
                topics,
                id,
            } => {
                let person = person.whole(server).await?;
                let topics = id::all_whole(server, topics).await?;
                let id = id.unwrap_or_else(InteractionId::new);
                let request = pb::AddInteractionRequest {
                    id: Uuid::from(id).to_string(),
                    person_id: Uuid::from(person).to_string(),
                    on: on.date(today).to_string(),
                    note: note.read()?.unwrap_or_default(),
                    topic_ids: topic_flags::ids(&topics),
                };
                let (names, titles) =
                    tokio::try_join!(person::names(server), topic::titles(server))?;
                let reply = server
                    .call(server.knowledge().add_interaction(request))
                    .await
                    .map_err(|e| e.of_create("interaction", id))?;
                changed("Added", reply.interaction, &names, &titles)
            }
            InteractionCommand::Edit { id, edit } => {
                let id = id.whole(server).await?;
                edit.save(server, id, today).await
            }
        }
    }
}

impl InteractionEdit {
    async fn save(
        self,
        server: &Server,
        id: InteractionId,
        today: NaiveDate,
    ) -> Result<Answer, Error> {
        let note = self.note.read()?;
        let topics = self.topics.whole(server).await?;
        let wanted = Uuid::from(id).to_string();
        let mut interaction = (since(server, None).await?.into_iter())
            .find(|interaction| interaction.id == wanted)
            .ok_or_else(|| Error::not_found("interaction", &wanted, "interaction"))?;
        if let Some(on) = self.on {
            interaction.on = on.date(today).to_string();
        }
        if let Some(new) = note {
            interaction.note = LongText::over(new, &interaction.note, self.append);
        }
        topics.apply(&mut interaction.topic_ids);
        let (names, titles) = tokio::try_join!(person::names(server), topic::titles(server))?;
        let request = pb::EditInteractionRequest {
            id: interaction.id,
            on: interaction.on,
            note: interaction.note,
            topic_ids: interaction.topic_ids,
        };
        let reply = server
            .call(server.knowledge().edit_interaction(request))
            .await?;
        changed("Saved", reply.interaction, &names, &titles)
    }
}

/// The interactions with everyone, on or after `from` or of all time.
pub async fn since(
    server: &Server,
    from: Option<NaiveDate>,
) -> Result<Vec<pb::Interaction>, Error> {
    let request = pb::ListInteractionsRequest {
        from: from.unwrap_or(FIRST_DAY).to_string(),
    };
    let reply = server
        .call(server.knowledge().list_interactions(request))
        .await?;
    Ok(reply.interactions)
}

fn changed(
    did: &'static str,
    interaction: Option<pb::Interaction>,
    names: &HashMap<String, String>,
    titles: &HashMap<String, String>,
) -> Result<Answer, Error> {
    let interaction = interaction
        .ok_or_else(|| Error::unreadable("an answer without its interaction"))
        .and_then(|interaction| InteractionEntry::new(interaction, names, titles))?;
    Ok(ChangedInteraction { did, interaction }.into())
}

#[derive(Debug, Serialize)]
pub struct InteractionEntry {
    id: String,
    /// The title is the Person's name.
    person: Titled,
    on: String,
    note: String,
    topics: Vec<Titled>,
}

impl InteractionEntry {
    pub fn new(
        interaction: pb::Interaction,
        names: &HashMap<String, String>,
        titles: &HashMap<String, String>,
    ) -> Result<Self, Error> {
        Ok(InteractionEntry {
            person: titled(&interaction.person_id, names)?,
            topics: topic::linked(&interaction.topic_ids, titles)?,
            id: interaction.id,
            on: interaction.on,
            note: interaction.note,
        })
    }

    pub fn text(&self) -> String {
        let mut text = format!(
            "{}  {}  {}{}\n",
            self.id,
            self.on,
            OneLine(&self.person.title),
            topic::tags(&self.topics)
        );
        for line in self.note.lines() {
            text += &format!("    {}\n", Paragraphs(line));
        }
        text
    }
}

#[derive(Debug, Serialize)]
struct InteractionsView {
    #[serde(serialize_with = "iso_date")]
    from: NaiveDate,
    /// Newest first.
    interactions: Vec<InteractionEntry>,
}

impl View for InteractionsView {
    fn text(&self) -> String {
        if self.interactions.is_empty() {
            return format!("No interactions since {}.", self.from);
        }
        self.interactions
            .iter()
            .map(InteractionEntry::text)
            .collect()
    }
}

#[derive(Debug, Serialize)]
struct ChangedInteraction {
    #[serde(skip)]
    did: &'static str,
    interaction: InteractionEntry,
}

impl View for ChangedInteraction {
    fn text(&self) -> String {
        format!("{} the interaction\n{}", self.did, self.interaction.text())
    }
}
