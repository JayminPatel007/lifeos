//! `--topic`, `--add-topic`, `--remove-topic`, and `--no-topics`, for each
//! thing that links to Topics.

use clap::Args;
use domain::TopicId;
use uuid::Uuid;

use crate::args::parse_id;

/// Their ids, for the group of a command that needs at least one change.
pub const TOPIC_FLAGS: [&str; 4] = ["topic", "add_topic", "remove_topic", "no_topics"];

#[derive(Debug, PartialEq, Eq, Args)]
pub struct TopicFlags {
    /// A Topic it links to, in place of all it has. Repeat it for more, up to 5
    #[arg(long, value_name = "ID", value_parser = parse_id::<TopicId>)]
    #[arg(conflicts_with_all = ["add_topic", "remove_topic", "no_topics"])]
    topic: Vec<TopicId>,
    /// One more Topic. It keeps the others. Can be repeated
    #[arg(long, value_name = "ID", value_parser = parse_id::<TopicId>)]
    #[arg(conflicts_with = "no_topics")]
    add_topic: Vec<TopicId>,
    /// A Topic to unlink. It keeps the others. Can be repeated
    #[arg(long, value_name = "ID", value_parser = parse_id::<TopicId>)]
    #[arg(conflicts_with = "no_topics")]
    remove_topic: Vec<TopicId>,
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

impl TopicFlags {
    /// The new set, when the flags name all of it. It needs no read.
    pub fn whole_set(&self) -> Option<Vec<String>> {
        (self.no_topics || !self.topic.is_empty()).then(|| ids(&self.topic))
    }

    pub fn changes_members(&self) -> bool {
        !self.add_topic.is_empty() || !self.remove_topic.is_empty()
    }

    pub fn apply(&self, stored: &mut Vec<String>) {
        if let Some(whole) = self.whole_set() {
            *stored = whole;
            return;
        }
        let removed = ids(&self.remove_topic);
        stored.retain(|id| !removed.contains(id));
        stored.extend(ids(&self.add_topic));
    }
}

pub fn ids(topics: &[TopicId]) -> Vec<String> {
    (topics.iter())
        .map(|id| Uuid::from(*id).to_string())
        .collect()
}
