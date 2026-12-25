use proto::lifeos::v1 as pb;
use serde::Serialize;

use crate::error::Error;
use crate::project::ProjectStatus;

/// What a drop took along. LifeOS brings none of it back when the Goal, the
/// Project, or the Routine starts again, so an answer names each one.
#[derive(Debug, Serialize)]
pub struct DroppedView {
    /// Only for a Goal.
    #[serde(skip_serializing_if = "Option::is_none")]
    projects: Option<Vec<DroppedProject>>,
    /// Each was open.
    action_ids: Vec<String>,
    /// Those of them that were success Actions of their day, and lost the star.
    star_lost_ids: Vec<String>,
}

#[derive(Debug, Serialize)]
struct DroppedProject {
    id: String,
    status_before: ProjectStatus,
}

impl DroppedView {
    pub fn of_goal(dropped: pb::Dropped) -> Result<Self, Error> {
        let projects = (dropped.projects.iter())
            .map(|project| {
                Ok(DroppedProject {
                    id: project.project_id.clone(),
                    status_before: ProjectStatus::from_proto(project.status())?,
                })
            })
            .collect::<Result<_, Error>>()?;
        Ok(DroppedView {
            projects: Some(projects),
            ..Self::of_actions(dropped)
        })
    }

    /// For a Project or a Routine.
    pub fn of_actions(dropped: pb::Dropped) -> Self {
        let starred = (dropped.actions.iter()).filter(|action| action.star.is_some());
        DroppedView {
            projects: None,
            star_lost_ids: starred.map(|action| action.action_id.clone()).collect(),
            action_ids: (dropped.actions.into_iter())
                .map(|action| action.action_id)
                .collect(),
        }
    }

    /// Such as `, with 1 Project and 2 Actions (1 of them starred)`, or nothing.
    pub fn with(&self) -> String {
        let projects = self.projects.as_ref().map_or(0, Vec::len);
        let counts = [(projects, "Project"), (self.action_ids.len(), "Action")];
        let counts: Vec<String> = (counts.into_iter())
            .filter(|(count, _)| *count > 0)
            .map(|(count, name)| format!("{count} {name}{}", if count == 1 { "" } else { "s" }))
            .collect();
        if counts.is_empty() {
            return String::new();
        }
        let stars = match self.star_lost_ids.len() {
            0 => String::new(),
            stars => format!(" ({stars} of them starred)"),
        };
        format!(", with {}{stars}", counts.join(" and "))
    }
}
