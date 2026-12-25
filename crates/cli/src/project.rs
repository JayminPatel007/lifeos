use chrono::NaiveDate;
use clap::{Args, Subcommand, ValueEnum};
use domain::{GoalId, ProjectId, Title};
use proto::lifeos::v1 as pb;
use serde::Serialize;
use uuid::Uuid;

use crate::alignment;
use crate::args::{parse_id, word};
use crate::date::{Day, parse_coming_day};
use crate::dropped::DroppedView;
use crate::error::Error;
use crate::goal;
use crate::id::{self, IdArg};
use crate::server::Server;
use crate::text::OneLine;
use crate::undo::Left;
use crate::view::{ActionView, Answer, Titled, View, titled};

pub const NAMES: (&str, &str) = ("Project", "project");

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum ProjectCommand {
    /// List the Projects, by target
    List {
        /// Only those of this Goal
        #[arg(long, value_name = "ID")]
        goal: Option<IdArg<GoalId>>,
        /// Only those with this status
        #[arg(long)]
        status: Option<ProjectStatus>,
    },
    /// Show a Project, its Goal, and every Action it has had
    ///
    /// `lifeos action list --project <ID>` says more about its open Actions.
    Show {
        /// An id from `lifeos project list`
        id: IdArg<ProjectId>,
    },
    /// Add a Project to a Goal. It is planned, and not active yet
    #[command(alias = "add")]
    Create(NewProject),
    /// Change a Project's title or target
    Edit {
        /// The id of the Project
        id: IdArg<ProjectId>,
        #[command(flatten)]
        edit: ProjectEdit,
    },
    /// Start, hold, complete, drop, or reopen a Project
    ///
    /// active starts a Project, and reopens a completed or dropped one. A
    /// Project cannot be deleted. Dropping one keeps it, and drops its open
    /// Actions too. `lifeos action reopen` brings one of those back.
    Status {
        /// The id of the Project
        id: IdArg<ProjectId>,
        /// The new status
        status: ProjectStatus,
    },
}

#[derive(Debug, PartialEq, Eq, Args)]
pub struct NewProject {
    /// Its title, in quotes, such as "Build a base"
    #[arg(value_parser = Title::parse)]
    title: Title,
    /// The Goal it moves forward, with an id from `lifeos goal list`
    #[arg(long, value_name = "ID")]
    goal: IdArg<GoalId>,
    /// The day to finish it by: today, tomorrow, monday, 'next monday', 'in 3 weeks', +2d, or YYYY-MM-DD
    #[arg(long, value_name = "DATE", value_parser = parse_coming_day)]
    target: Day,
    /// A UUID for the new Project. A repeat with the same id and fields adds nothing
    #[arg(long, value_name = "UUID", value_parser = parse_id::<ProjectId>)]
    id: Option<ProjectId>,
}

#[derive(Debug, PartialEq, Eq, Args)]
#[group(required = true, multiple = true)]
pub struct ProjectEdit {
    /// The new title, in quotes
    #[arg(long, value_parser = Title::parse)]
    title: Option<Title>,
    /// The new day to finish it by: today, tomorrow, monday, 'next monday', 'in 3 weeks', +2d, or YYYY-MM-DD
    #[arg(long, value_name = "DATE", value_parser = parse_coming_day)]
    target: Option<Day>,
}

/// The words for a status, in arguments and in JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProjectStatus {
    Planned,
    Active,
    OnHold,
    Completed,
    Dropped,
}

impl ProjectStatus {
    fn to_proto(self) -> pb::ProjectStatus {
        match self {
            ProjectStatus::Planned => pb::ProjectStatus::Planned,
            ProjectStatus::Active => pb::ProjectStatus::Active,
            ProjectStatus::OnHold => pb::ProjectStatus::OnHold,
            ProjectStatus::Completed => pb::ProjectStatus::Completed,
            ProjectStatus::Dropped => pb::ProjectStatus::Dropped,
        }
    }

    pub fn from_proto(status: pb::ProjectStatus) -> Result<Self, Error> {
        Ok(match status {
            pb::ProjectStatus::Unspecified => {
                return Err(Error::unreadable("a Project with an unknown status"));
            }
            pb::ProjectStatus::Planned => ProjectStatus::Planned,
            pb::ProjectStatus::Active => ProjectStatus::Active,
            pb::ProjectStatus::OnHold => ProjectStatus::OnHold,
            pb::ProjectStatus::Completed => ProjectStatus::Completed,
            pb::ProjectStatus::Dropped => ProjectStatus::Dropped,
        })
    }
}

impl ProjectCommand {
    pub async fn run(self, server: &Server, today: NaiveDate) -> Result<Answer, Error> {
        let mut alignment = server.alignment();
        match self {
            ProjectCommand::List { goal, status } => {
                let goal = id::whole(server, goal).await?;
                let all = alignment::read(server).await?;
                let mut projects = listed(&all)?;
                if let Some(id) = goal {
                    let only = alignment::find(goal::NAMES, id, all.goals, |goal| &goal.id)?;
                    projects.retain(|project| project.goal.id == only.id);
                }
                if let Some(status) = status {
                    projects.retain(|project| project.project.status == status);
                }
                Ok(ProjectsView { projects }.into())
            }
            ProjectCommand::Show { id } => {
                let id = id.whole(server).await?;
                let all = listed(&alignment::read(server).await?)?;
                let project = alignment::find(NAMES, id, all, |project| &project.project.id)?;
                let actions = (server.project_actions(id).await?.into_iter())
                    .map(ActionView::new)
                    .collect::<Result<_, _>>()?;
                Ok(ShownView { project, actions }.into())
            }
            ProjectCommand::Create(new) => {
                let goal = new.goal.whole(server).await?;
                let id = new.id.unwrap_or_else(ProjectId::new);
                let request = pb::CreateProjectRequest {
                    id: Uuid::from(id).to_string(),
                    goal_id: Uuid::from(goal).to_string(),
                    title: new.title.as_str().to_owned(),
                    target: new.target.date(today).to_string(),
                };
                let reply = server.call(alignment.create_project(request)).await;
                let project = reply.map_err(|e| e.of_create("Project", id))?.project;
                changed(project, None, |project, title| {
                    format!(
                        "Added the Project \"{title}\", to finish by {}.",
                        project.target
                    )
                })
            }
            ProjectCommand::Edit { id, edit } => {
                let id = id.whole(server).await?;
                let stored = alignment::read(server).await?.projects;
                let stored = alignment::find(NAMES, id, stored, |project| &project.id)?;
                let request = pb::EditProjectRequest {
                    project_id: stored.id,
                    title: (edit.title).map_or(stored.title, |title| title.as_str().to_owned()),
                    target: (edit.target)
                        .map_or(stored.target, |target| target.date(today).to_string()),
                };
                let reply = server.call(alignment.edit_project(request)).await?;
                changed(reply.project, None, |project, title| {
                    format!(
                        "Saved the Project \"{title}\", to finish by {}.",
                        project.target
                    )
                })
            }
            ProjectCommand::Status { id, status } => {
                let id = id.whole(server).await?;
                let project_id = Uuid::from(id).to_string();
                let (project, dropped, left) = if status == ProjectStatus::Dropped {
                    let request = pb::DropProjectRequest {
                        project_id,
                        today: today.to_string(),
                    };
                    let reply = server.call(alignment.drop_project(request)).await?;
                    let left = Left::by_drop(reply.dropped.as_ref());
                    (
                        reply.project,
                        reply.dropped.map(DroppedView::of_actions),
                        left,
                    )
                } else {
                    let request = pb::SetProjectStatusRequest {
                        project_id,
                        status: status.to_proto().into(),
                    };
                    let reply = server.call(alignment.set_project_status(request)).await?;
                    (reply.project, None, Left::NoWay)
                };
                let with = dropped.as_ref().map(DroppedView::with).unwrap_or_default();
                let answer = changed(project, dropped, |project, title| {
                    let status = word(project.status);
                    format!("The Project \"{title}\" is {status} now{with}.")
                })?;
                Ok(answer.leaving(left))
            }
        }
    }
}

fn listed(all: &pb::ListAlignmentResponse) -> Result<Vec<ListedProject>, Error> {
    let goals = goal::titles(&all.goals);
    (all.projects.iter())
        .map(|project| {
            Ok(ListedProject {
                project: ProjectView::new(project)?,
                goal: titled(&project.goal_id, &goals)?,
            })
        })
        .collect()
}

fn changed(
    project: Option<pb::Project>,
    dropped: Option<DroppedView>,
    says: impl Fn(&ProjectView, OneLine) -> String,
) -> Result<Answer, Error> {
    let project = project.ok_or_else(|| Error::unreadable("an answer without its Project"))?;
    let view = ProjectView::new(&project)?;
    Ok(ChangedView {
        says: says(&view, OneLine(&project.title)),
        project: ChangedProject {
            project: view,
            goal_id: project.goal_id,
        },
        dropped,
    }
    .into())
}

/// What every answer says about a Project.
#[derive(Debug, Serialize)]
pub struct ProjectView {
    id: String,
    title: String,
    status: ProjectStatus,
    target: String,
}

#[derive(Debug, Serialize)]
struct ProjectsView {
    /// By target.
    projects: Vec<ListedProject>,
}

#[derive(Debug, Serialize)]
struct ShownView {
    project: ListedProject,
    /// Open, done, and dropped, by Do Date.
    actions: Vec<ActionView>,
}

#[derive(Debug, Serialize)]
struct ListedProject {
    #[serde(flatten)]
    project: ProjectView,
    goal: Titled,
}

#[derive(Debug, Serialize)]
struct ChangedView {
    #[serde(skip)]
    says: String,
    project: ChangedProject,
    /// Only after a drop.
    #[serde(skip_serializing_if = "Option::is_none")]
    dropped: Option<DroppedView>,
}

/// A Project as a change returns it, with the id of its Goal and no title.
#[derive(Debug, Serialize)]
struct ChangedProject {
    #[serde(flatten)]
    project: ProjectView,
    goal_id: String,
}

impl ProjectView {
    pub fn new(project: &pb::Project) -> Result<Self, Error> {
        Ok(ProjectView {
            status: ProjectStatus::from_proto(project.status())?,
            id: project.id.clone(),
            title: project.title.clone(),
            target: project.target.clone(),
        })
    }

    pub fn line(&self) -> String {
        format!(
            "{}  {}  {:<9}  {}",
            self.id,
            self.target,
            word(self.status),
            OneLine(&self.title)
        )
    }
}

impl View for ProjectsView {
    fn text(&self) -> String {
        if self.projects.is_empty() {
            return "No Projects found.".to_owned();
        }
        (self.projects.iter())
            .map(|project| {
                let goal = OneLine(&project.goal.title);
                format!("{}  [Goal: {goal}]\n", project.project.line())
            })
            .collect()
    }
}

impl View for ShownView {
    fn text(&self) -> String {
        let ListedProject { project, goal } = &self.project;
        let mut text = format!(
            "{}\nId: {}\nStatus: {}\nTarget: {}\nGoal: {}  {}",
            OneLine(&project.title),
            project.id,
            word(project.status),
            project.target,
            goal.id,
            OneLine(&goal.title)
        );
        if !self.actions.is_empty() {
            text += "\nActions:";
        }
        for action in &self.actions {
            text += &format!(
                "\n  {}  {}  {:<7}  {}",
                action.id,
                action.do_date,
                word(action.state),
                OneLine(&action.title)
            );
        }
        text
    }
}

impl View for ChangedView {
    fn text(&self) -> String {
        format!("{}\nId: {}", self.says, self.project.project.id)
    }
}
