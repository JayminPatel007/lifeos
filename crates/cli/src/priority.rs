use domain::Priority;
use proto::lifeos::v1 as pb;

/// The word for a priority, in arguments and in JSON.
pub fn name(priority: Priority) -> &'static str {
    match priority {
        Priority::Urgent => "urgent",
        Priority::Scheduled => "scheduled",
        Priority::P1 => "p1",
        Priority::P2 => "p2",
        Priority::P3 => "p3",
        Priority::P4 => "p4",
        Priority::Quick => "quick",
        Priority::Reminder => "reminder",
    }
}

pub fn from_proto(raw: i32) -> Option<Priority> {
    Some(match pb::Priority::try_from(raw).ok()? {
        pb::Priority::Unspecified => return None,
        pb::Priority::Urgent => Priority::Urgent,
        pb::Priority::Scheduled => Priority::Scheduled,
        pb::Priority::P1 => Priority::P1,
        pb::Priority::P2 => Priority::P2,
        pb::Priority::P3 => Priority::P3,
        pb::Priority::P4 => Priority::P4,
        pb::Priority::Quick => Priority::Quick,
        pb::Priority::Reminder => Priority::Reminder,
    })
}
