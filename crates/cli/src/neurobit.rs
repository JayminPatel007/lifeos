use std::collections::HashMap;

use clap::{Args, Subcommand};
use domain::{NeuroBitId, Rating, Title, TopicId, Url};
use proto::lifeos::v1 as pb;
use serde::Serialize;
use uuid::Uuid;

use crate::args::parse_id;
use crate::error::Error;
use crate::id::{self, IdArg};
use crate::long_text::{LongText, long_text_args};
use crate::server::Server;
use crate::text::{OneLine, Paragraphs};
use crate::topic;
use crate::topic_flags::{self, TOPIC_FLAGS, TopicFlags};
use crate::version;
use crate::view::{Answer, Titled, View};
use crate::words::Words;

const KINDS: Words<pb::NeuroBitKind> = Words(&[
    ("media", pb::NeuroBitKind::Media),
    ("note", pb::NeuroBitKind::Note),
    ("document", pb::NeuroBitKind::Document),
]);

const STAGES: Words<pb::MediaStage> = Words(&[
    ("plan", pb::MediaStage::Plan),
    ("viewing", pb::MediaStage::Viewing),
    ("completed", pb::MediaStage::Completed),
]);

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum NeurobitCommand {
    /// List the NeuroBits, by title
    ///
    /// It leaves out their texts. `lifeos neurobit show` has them.
    List {
        /// media, note, or document
        #[arg(long, value_parser = |raw: &str| KINDS.parse(raw))]
        kind: Option<pb::NeuroBitKind>,
        /// Only Media at this stage: plan, viewing, or completed
        #[arg(long, value_parser = |raw: &str| STAGES.parse(raw))]
        stage: Option<pb::MediaStage>,
    },
    /// Show a NeuroBit with its text
    Show {
        /// An id from `lifeos neurobit list`
        id: IdArg<NeuroBitId>,
    },
    /// Create a NeuroBit. New Media is in the stage plan, unless you name another
    ///
    /// To save Media that you finished, add --stage completed, and --rating to
    /// rate it.
    #[command(alias = "add")]
    Create(NewNeuroBit),
    /// Change a NeuroBit's title, URL, text, or Topics. Its kind never changes
    Edit {
        /// An id from `lifeos neurobit list`
        id: IdArg<NeuroBitId>,
        #[command(flatten)]
        edit: NeuroBitEdit,
        /// Save only if it still has this version, from `lifeos neurobit show --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
    /// Move Media to another stage
    ///
    /// Completed Media can go back to viewing, which clears its rating.
    /// Nothing goes back to plan.
    Stage {
        /// The id of Media
        id: IdArg<NeuroBitId>,
        /// viewing or completed
        #[arg(value_parser = |raw: &str| STAGES.parse(raw))]
        stage: pb::MediaStage,
        /// Save only if it still has this version, from `lifeos neurobit show --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
    /// Rate completed Media, or clear its rating
    ///
    /// `lifeos neurobit stage <ID> completed` completes it first.
    Rate {
        /// The id of completed Media
        id: IdArg<NeuroBitId>,
        /// 1 to 5
        #[arg(value_name = "1-5", value_parser = parse_rating)]
        #[arg(required_unless_present = "no_rating", conflicts_with = "no_rating")]
        rating: Option<Rating>,
        /// Clear the rating
        #[arg(long)]
        no_rating: bool,
        /// Save only if it still has this version, from `lifeos neurobit show --json`
        #[arg(long, value_name = "N")]
        if_version: Option<i64>,
    },
}

#[derive(Debug, PartialEq, Eq, Args)]
pub struct NewNeuroBit {
    /// The title, in quotes, such as "Why We Sleep"
    #[arg(value_parser = Title::parse)]
    title: Title,
    /// media, note, or document
    #[arg(long, value_parser = |raw: &str| KINDS.parse(raw))]
    kind: pb::NeuroBitKind,
    /// Where it is, such as https://example.com/sleep
    #[arg(long, value_parser = parse_url)]
    url: Option<Url>,
    /// Where you are with Media: plan, viewing, or completed [default: plan]
    #[arg(long, value_parser = |raw: &str| STAGES.parse(raw))]
    stage: Option<pb::MediaStage>,
    /// How good it was, for Media with --stage completed
    #[arg(long, value_name = "1-5", value_parser = parse_rating, requires = "stage")]
    rating: Option<Rating>,
    #[command(flatten)]
    body: BodyText,
    /// A Topic it links to. Repeat it for more, up to 5
    #[arg(long = "topic", value_name = "ID")]
    topics: Vec<IdArg<TopicId>>,
    /// A UUID for the new NeuroBit. A repeat with the same id and kind adds nothing
    #[arg(long, value_name = "UUID", value_parser = parse_id::<NeuroBitId>)]
    id: Option<NeuroBitId>,
}

#[derive(Debug, PartialEq, Eq, Args)]
#[group(required = true, multiple = true, args = ["title", "url", "no_url", "body", "body_file"], args = TOPIC_FLAGS)]
pub struct NeuroBitEdit {
    /// The new title, in quotes
    #[arg(long, value_parser = Title::parse)]
    title: Option<Title>,
    /// The new URL
    #[arg(long, value_parser = parse_url, conflicts_with = "no_url")]
    url: Option<Url>,
    /// Clear the URL
    #[arg(long)]
    no_url: bool,
    #[command(flatten)]
    body: BodyText,
    /// Add the text as a paragraph after what is there
    #[arg(long, requires = "BodyText")]
    append: bool,
    #[command(flatten)]
    topics: TopicFlags,
}

long_text_args!(BodyText, body, body_file);

fn parse_url(raw: &str) -> Result<Url, String> {
    match Url::parse(raw) {
        Ok(Some(url)) => Ok(url),
        Ok(None) => Err("it is empty. Leave it out, or clear a stored one with --no-url".into()),
        Err(e) => Err(e.to_string()),
    }
}

fn parse_rating(raw: &str) -> Result<Rating, String> {
    (raw.parse().ok())
        .and_then(|rating| Rating::new(rating).ok())
        .ok_or_else(|| "a rating is 1 to 5".to_owned())
}

impl NeurobitCommand {
    pub async fn run(self, server: &Server) -> Result<Answer, Error> {
        match self {
            NeurobitCommand::List { kind, stage } => {
                let (bits, titles) =
                    tokio::try_join!(list(server, kind, stage), topic::titles(server))?;
                Ok(NeuroBitsView {
                    neurobits: (bits.into_iter())
                        .map(|bit| {
                            Ok(ListedNeuroBit {
                                topics: topic::linked(&bit.topic_ids, &titles)?,
                                summary: NeuroBitSummary::new(without_body(bit))?,
                            })
                        })
                        .collect::<Result<_, Error>>()?,
                }
                .into())
            }
            NeurobitCommand::Show { id } => {
                let id = id.whole(server).await?;
                let bit = read(server, id).await?;
                let titles = topic::titles(server).await?;
                Ok(NeuroBitView::new("", bit, &titles)?.into())
            }
            NeurobitCommand::Create(new) => new.create(server).await,
            NeurobitCommand::Edit {
                id,
                edit,
                if_version,
            } => {
                let id = id.whole(server).await?;
                edit.save(server, id, if_version).await
            }
            NeurobitCommand::Stage {
                id,
                stage,
                if_version,
            } => {
                let id = id.whole(server).await?;
                change(server, id, if_version, |bit| {
                    bit.stage = Some(stage.into());
                    if stage != pb::MediaStage::Completed {
                        bit.rating = None;
                    }
                })
                .await
            }
            NeurobitCommand::Rate {
                id,
                rating,
                if_version,
                ..
            } => {
                let id = id.whole(server).await?;
                change(server, id, if_version, |bit| {
                    bit.rating = rating.map(|rating| rating.get().into());
                })
                .await
            }
        }
    }
}

impl NewNeuroBit {
    async fn create(self, server: &Server) -> Result<Answer, Error> {
        let topics = id::all_whole(server, self.topics).await?;
        let id = self.id.unwrap_or_else(NeuroBitId::new);
        let request = pb::CreateNeuroBitRequest {
            id: Uuid::from(id).to_string(),
            title: self.title.as_str().to_owned(),
            kind: self.kind.into(),
            url: self.url.map_or_else(String::new, |url| url.as_str().into()),
            body: self.body.read()?.unwrap_or_default(),
            topic_ids: topic_flags::ids(&topics),
            stage: self.stage.map(Into::into),
            rating: self.rating.map(|rating| rating.get().into()),
        };
        let titles = topic::titles(server).await?;
        let reply = server
            .call(server.knowledge().create_neuro_bit(request))
            .await
            .map_err(|e| e.of_create("NeuroBit", id))?;
        let bit = reply.neurobit.ok_or_else(no_neurobit)?;
        Ok(NeuroBitView::new("Added the NeuroBit ", bit, &titles)?.into())
    }
}

impl NeuroBitEdit {
    async fn save(
        self,
        server: &Server,
        id: NeuroBitId,
        if_version: Option<i64>,
    ) -> Result<Answer, Error> {
        let body = self.body.read()?;
        let topics = self.topics.whole(server).await?;
        let only_members = topics.changes_members()
            && self.title.is_none()
            && self.url.is_none()
            && !self.no_url
            && body.is_none();
        let edit = async || {
            change(server, id, if_version, |bit| {
                if let Some(title) = &self.title {
                    bit.title = title.as_str().to_owned();
                }
                if self.no_url {
                    bit.url.clear();
                }
                if let Some(url) = &self.url {
                    bit.url = url.as_str().to_owned();
                }
                if let Some(new) = &body {
                    bit.body = LongText::over(new.clone(), &bit.body, self.append);
                }
                topics.apply(&mut bit.topic_ids);
            })
            .await
        };
        if only_members {
            version::retry_when_stale(edit).await
        } else {
            edit().await
        }
    }
}

/// Reads the NeuroBit, changes it, and saves it over the version it read.
async fn change(
    server: &Server,
    id: NeuroBitId,
    if_version: Option<i64>,
    change: impl FnOnce(&mut pb::NeuroBit),
) -> Result<Answer, Error> {
    let mut bit = read(server, id).await?;
    version::check(bit.version, if_version)?;
    change(&mut bit);
    let titles = topic::titles(server).await?;
    let request = pb::SaveNeuroBitRequest {
        id: bit.id,
        title: bit.title,
        url: bit.url,
        body: bit.body,
        topic_ids: bit.topic_ids,
        stage: bit.stage,
        rating: bit.rating,
        expected_version: bit.version,
    };
    let reply = server
        .call(server.knowledge().save_neuro_bit(request))
        .await?;
    let saved = reply.neurobit.ok_or_else(no_neurobit)?;
    Ok(NeuroBitView::new("Saved the NeuroBit ", saved, &titles)?.into())
}

pub async fn list(
    server: &Server,
    kind: Option<pb::NeuroBitKind>,
    stage: Option<pb::MediaStage>,
) -> Result<Vec<pb::NeuroBit>, Error> {
    let request = pb::ListNeuroBitsRequest {
        kind: kind.map(Into::into),
        stage: stage.map(Into::into),
    };
    let reply = server
        .call(server.knowledge().list_neuro_bits(request))
        .await?;
    Ok(reply.neurobits)
}

async fn read(server: &Server, id: NeuroBitId) -> Result<pb::NeuroBit, Error> {
    let wanted = Uuid::from(id).to_string();
    (list(server, None, None).await?.into_iter())
        .find(|bit| bit.id == wanted)
        .ok_or_else(|| Error::not_found("NeuroBit", &wanted, "neurobit"))
}

fn without_body(bit: pb::NeuroBit) -> pb::NeuroBitSummary {
    pb::NeuroBitSummary {
        id: bit.id,
        title: bit.title,
        kind: bit.kind,
        stage: bit.stage,
        rating: bit.rating,
        url: bit.url,
    }
}

fn no_neurobit() -> Error {
    Error::unreadable("an answer without its NeuroBit")
}

/// A NeuroBit without its text.
#[derive(Debug, Serialize)]
pub struct NeuroBitSummary {
    id: String,
    title: String,
    kind: &'static str,
    /// `None` for a Note or a Document.
    stage: Option<&'static str>,
    rating: Option<u32>,
    url: Option<String>,
}

impl NeuroBitSummary {
    pub fn new(bit: pb::NeuroBitSummary) -> Result<Self, Error> {
        Ok(NeuroBitSummary {
            kind: KINDS.of(bit.kind)?,
            stage: bit.stage.map(|stage| STAGES.of(stage)).transpose()?,
            id: bit.id,
            title: bit.title,
            rating: bit.rating,
            url: (!bit.url.is_empty()).then_some(bit.url),
        })
    }

    pub fn line(&self) -> String {
        let rated = self
            .rating
            .map(|rating| format!("  [rated {rating} of 5]"))
            .unwrap_or_default();
        format!(
            "{}  {:<8}  {:<9}  {}{rated}",
            self.id,
            self.kind,
            self.stage.unwrap_or(""),
            OneLine(&self.title)
        )
    }
}

#[derive(Debug, Serialize)]
struct NeuroBitsView {
    neurobits: Vec<ListedNeuroBit>,
}

#[derive(Debug, Serialize)]
struct ListedNeuroBit {
    #[serde(flatten)]
    summary: NeuroBitSummary,
    topics: Vec<Titled>,
}

impl View for NeuroBitsView {
    fn text(&self) -> String {
        if self.neurobits.is_empty() {
            return "No NeuroBits.".to_owned();
        }
        (self.neurobits.iter())
            .map(|bit| format!("{}{}\n", bit.summary.line(), topic::tags(&bit.topics)))
            .collect()
    }
}

#[derive(Debug, Serialize)]
struct NeuroBitView {
    #[serde(skip)]
    did: &'static str,
    neurobit: NeuroBitEntry,
}

#[derive(Debug, Serialize)]
struct NeuroBitEntry {
    #[serde(flatten)]
    summary: NeuroBitSummary,
    body: String,
    topics: Vec<Titled>,
    version: i64,
}

impl NeuroBitView {
    fn new(
        did: &'static str,
        bit: pb::NeuroBit,
        titles: &HashMap<String, String>,
    ) -> Result<Self, Error> {
        Ok(NeuroBitView {
            did,
            neurobit: NeuroBitEntry {
                topics: topic::linked(&bit.topic_ids, titles)?,
                version: bit.version,
                body: bit.body.clone(),
                summary: NeuroBitSummary::new(without_body(bit))?,
            },
        })
    }
}

impl View for NeuroBitView {
    fn text(&self) -> String {
        let NeuroBitEntry {
            summary,
            body,
            topics,
            ..
        } = &self.neurobit;
        let mut text = format!(
            "{}{}{}\nId: {}\nKind: {}\n",
            self.did,
            OneLine(&summary.title),
            topic::tags(topics),
            summary.id,
            summary.kind
        );
        if let Some(stage) = summary.stage {
            text += &format!("Stage: {stage}\n");
        }
        if let Some(rating) = summary.rating {
            text += &format!("Rating: {rating} of 5\n");
        }
        if let Some(url) = &summary.url {
            text += &format!("URL: {}\n", OneLine(url));
        }
        if !body.is_empty() {
            text += &format!("\n{}\n", Paragraphs(body));
        }
        text
    }
}
