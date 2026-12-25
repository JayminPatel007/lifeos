use proto::lifeos::v1 as pb;
use serde::Serialize;

use crate::error::Error;
use crate::project::ProjectStatus;

/// What a drop took along. LifeOS brings none of it back when the Goal or the
/// Project starts again, so an answer names each one.
#[derive(Debug, Serialize)]
pub struct DroppedView {
    /// Only for a Goal.
    #[serde(skip_serializing_if = "Option::is_none")]
    projects: Option<Vec<DroppedProject>>,
    /// Each was open.
    action_ids: Vec<String>,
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
            ..Self::of_project(dropped)
        })
    }

    pub fn of_project(dropped: pb::Dropped) -> Self {
        DroppedView {
            projects: None,
            action_ids: (dropped.actions.into_iter())
                .map(|action| action.action_id)
                .collect(),
        }
    }

    /// Such as `, with 1 Project and 2 Actions`, or nothing.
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
        format!(", with {}", counts.join(" and "))
    }
}
