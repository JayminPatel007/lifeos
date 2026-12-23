use domain::Priority;
use proto::lifeos::v1 as pb;

const ALL: [Priority; 8] = [
    Priority::Urgent,
    Priority::Scheduled,
    Priority::P1,
    Priority::P2,
    Priority::P3,
    Priority::P4,
    Priority::Quick,
    Priority::Reminder,
];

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

/// Takes `P1` as well, the way the app writes it.
pub fn parse(raw: &str) -> Result<Priority, String> {
    ALL.into_iter()
        .find(|priority| name(*priority).eq_ignore_ascii_case(raw))
        .ok_or_else(|| format!("use one of {}", ALL.map(name).join(", ")))
}

pub fn to_proto(priority: Priority) -> pb::Priority {
    match priority {
        Priority::Urgent => pb::Priority::Urgent,
        Priority::Scheduled => pb::Priority::Scheduled,
        Priority::P1 => pb::Priority::P1,
        Priority::P2 => pb::Priority::P2,
        Priority::P3 => pb::Priority::P3,
        Priority::P4 => pb::Priority::P4,
        Priority::Quick => pb::Priority::Quick,
        Priority::Reminder => pb::Priority::Reminder,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_priority_has_a_word_that_survives_the_trip() {
        for word in [
            "urgent",
            "scheduled",
            "p1",
            "p2",
            "p3",
            "p4",
            "quick",
            "reminder",
        ] {
            let sent = to_proto(parse(word).unwrap());
            assert_eq!(from_proto(sent.into()).map(name), Some(word));
        }
        assert_eq!(parse("P1"), Ok(Priority::P1));
        assert!(parse("p5").is_err());
    }
}
