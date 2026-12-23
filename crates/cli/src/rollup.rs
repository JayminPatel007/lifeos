//! The Trackers in the roll-ups of the weekly and annual reviews.

use std::collections::HashMap;
use std::fmt;

use proto::lifeos::v1 as pb;
use serde::Serialize;

use crate::error::Error;
use crate::server::Server;
use crate::text::OneLine;
use crate::view::{Titled, titled};

/// One Tracker over the days of a review.
#[derive(Debug, Serialize)]
pub struct TrackerRollup {
    tracker: Titled,
    days_recorded: u32,
    /// Exact text. Absent for a Yes/No Tracker, and with no value.
    average: Option<String>,
    /// Absent for a Number or Scale Tracker.
    yes_days: Option<u32>,
}

impl TrackerRollup {
    pub fn new(
        summary: pb::TrackerSummary,
        names: &HashMap<String, String>,
    ) -> Result<Self, Error> {
        Ok(TrackerRollup {
            tracker: titled(&summary.tracker_id, names)?,
            days_recorded: summary.days_recorded,
            average: summary.average,
            yes_days: summary.yes_days,
        })
    }
}

impl fmt::Display for TrackerRollup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: ", OneLine(&self.tracker.title))?;
        if let Some(average) = &self.average {
            write!(f, "average {average}, ")?;
        }
        if let Some(yes_days) = self.yes_days {
            write!(f, "yes on {yes_days}, ")?;
        }
        write!(f, "days recorded {}", self.days_recorded)
    }
}

/// The name of each Tracker, archived ones too, by its id.
pub async fn tracker_names(server: &Server) -> Result<HashMap<String, String>, Error> {
    let request = pb::ListTrackersRequest {};
    let reply = server.call(server.cycles().list_trackers(request)).await?;
    Ok((reply.trackers.into_iter())
        .map(|tracker| (tracker.id, tracker.name))
        .collect())
}

/// A value in the words of the command line: `7.5`, `4`, or `yes`.
pub fn value_text(value: Option<pb::TrackedValue>) -> Result<String, Error> {
    use pb::tracked_value::Value;
    match value.and_then(|value| value.value) {
        Some(Value::Number(number)) => Ok(number),
        Some(Value::Scale(scale)) => Ok(scale.to_string()),
        Some(Value::YesNo(yes)) => Ok(if yes { "yes" } else { "no" }.to_owned()),
        None => Err(Error::unreadable("a Tracker's day without its value")),
    }
}
