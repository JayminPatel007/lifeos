//! `--topic`, `--add-topic`, `--remove-topic`, and `--no-topics`, for each
//! thing that links to Topics.

use clap::Args;
use domain::TopicId;
use uuid::Uuid;

use crate::error::Error;
use crate::id::{self, IdArg};
use crate::server::Server;

/// Their ids, for the group of a command that needs at least one change.
pub const TOPIC_FLAGS: [&str; 4] = ["topic", "add_topic", "remove_topic", "no_topics"];

#[derive(Debug, PartialEq, Eq, Args)]
pub struct TopicFlags {
    /// A Topic it links to, in place of all it has. Repeat it for more, up to 5
    #[arg(long, value_name = "ID")]
    #[arg(conflicts_with_all = ["add_topic", "remove_topic", "no_topics"])]
    topic: Vec<IdArg<TopicId>>,
    /// One more Topic. It keeps the others. Can be repeated
    #[arg(long, value_name = "ID")]
    #[arg(conflicts_with = "no_topics")]
    add_topic: Vec<IdArg<TopicId>>,
    /// A Topic to unlink. It keeps the others. Can be repeated
    #[arg(long, value_name = "ID")]
    #[arg(conflicts_with = "no_topics")]
    remove_topic: Vec<IdArg<TopicId>>,
    /// Unlink every Topic
    #[arg(long)]
    no_topics: bool,
}

/// The same flags for a command that changes nothing else.
#[derive(Debug, PartialEq, Eq, Args)]
#[group(required = true, multiple = true, args = TOPIC_FLAGS)]
pub struct RequiredTopicFlags {
    #[command(flatten)]
    pub flags: TopicFlags,
}

/// What the flags say, with whole ids.
#[derive(Debug)]
pub enum TopicChange {
    /// All that it links to from now on.
    Set(Vec<String>),
    Members {
        add: Vec<String>,
        remove: Vec<String>,
    },
}

impl TopicFlags {
    pub async fn whole(self, server: &Server) -> Result<TopicChange, Error> {
        if self.no_topics || !self.topic.is_empty() {
            let topics = id::all_whole(server, self.topic).await?;
            return Ok(TopicChange::Set(ids(&topics)));
        }
        Ok(TopicChange::Members {
            add: ids(&id::all_whole(server, self.add_topic).await?),
            remove: ids(&id::all_whole(server, self.remove_topic).await?),
        })
    }
}

impl TopicChange {
    /// Whether it only adds or removes some, so that it fits any other change.
    pub fn changes_members(&self) -> bool {
        matches!(self, TopicChange::Members { add, remove } if !add.is_empty() || !remove.is_empty())
    }

    pub fn apply(&self, stored: &mut Vec<String>) {
        match self {
            TopicChange::Set(whole) => stored.clone_from(whole),
            TopicChange::Members { add, remove } => {
                stored.retain(|id| !remove.contains(id));
                stored.extend(add.iter().cloned());
            }
        }
    }
}

pub fn ids(topics: &[TopicId]) -> Vec<String> {
    (topics.iter())
        .map(|id| Uuid::from(*id).to_string())
        .collect()
}
