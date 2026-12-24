use crate::{GoalId, GoalStatus};

/// What one drop let go of, with the status that each had before, so that the
/// drop can be taken back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dropped {
    pub goal: Option<(GoalId, GoalStatus)>,
}
