use proto::lifeos::v1 as pb;
use serde::Serialize;

/// What a drop took along. LifeOS brings none of it back when the Project
/// starts again, so an answer names each one.
#[derive(Debug, Serialize)]
pub struct DroppedView {
    /// Each was open.
    action_ids: Vec<String>,
}

impl DroppedView {
    pub fn new(dropped: pb::Dropped) -> Self {
        DroppedView {
            action_ids: (dropped.actions.into_iter())
                .map(|action| action.action_id)
                .collect(),
        }
    }

    /// Such as `, with 2 Actions`, or nothing.
    pub fn with(&self) -> String {
        match self.action_ids.len() {
            0 => String::new(),
            1 => ", with 1 Action".to_owned(),
            n => format!(", with {n} Actions"),
        }
    }
}
