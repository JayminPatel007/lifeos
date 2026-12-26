use std::collections::HashMap;

use clap::{Args, Subcommand, ValueEnum};
use domain::{LifeAspirationId, Title};
use proto::lifeos::v1 as pb;
use serde::Serialize;
use uuid::Uuid;

use crate::args::{parse_id, word};
use crate::error::Error;
use crate::goal::GoalView;
use crate::id::IdArg;
use crate::long_text::LongText;
use crate::project::ProjectView;
use crate::routine::RoutineView;
use crate::server::Server;
use crate::text::{OneLine, Paragraphs};
use crate::undo::Left;
use crate::view::{Answer, View};

pub const NAMES: (&str, &str) = ("Life Aspiration", "aspiration");

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum AspirationCommand {
    /// List every Life Aspiration, oldest first
    ///
    /// It leaves out why each one matters. `lifeos aspiration show` has that.
    List,
    /// Show a Life Aspiration with its Goals, and their Projects and Routines
    Show {
        /// An id from `lifeos aspiration list`
        id: IdArg<LifeAspirationId>,
    },
    /// Add an active Life Aspiration
    #[command(alias = "add")]
    Create(NewAspiration),
    /// Make a Life Aspiration inactive, or active again
    ///
    /// An inactive one asks for nothing. Its Goals, Projects, and Routines keep
    /// their status, but nothing in it is listed as missing, and its Routines
    /// bring no Actions. Actions that are there already stay.
    Status {
        /// The id of the Life Aspiration
        id: IdArg<LifeAspirationId>,
        activity: Activity,
    },
}

#[derive(Debug, PartialEq, Eq, Args)]
pub struct NewAspiration {
    /// Its title, in quotes, such as "Health that lasts"
    #[arg(value_parser = Title::parse)]
    title: Title,
    /// Why it matters, in quotes
    #[arg(long, value_name = "TEXT", value_parser = LongText::typed)]
    #[arg(allow_hyphen_values = true)]
    why: Option<LongText>,
    /// A file that says why it matters, or - for stdin
    #[arg(long, value_name = "PATH", value_parser = LongText::file)]
    #[arg(allow_hyphen_values = true, conflicts_with = "why")]
    why_file: Option<LongText>,
    /// A UUID for it. A repeat with the same id and fields adds nothing
    #[arg(long, value_name = "UUID", value_parser = parse_id::<LifeAspirationId>)]
    id: Option<LifeAspirationId>,
}

impl AspirationCommand {
    pub async fn run(self, server: &Server) -> Result<Answer, Error> {
        match self {
            AspirationCommand::List => {
                let request = pb::ListAspirationsRequest {};
                let reply = server
                    .call(server.alignment().list_aspirations(request))
                    .await?;
                Ok(AspirationsView {
                    aspirations: (reply.aspirations.iter())
                        .map(AspirationView::new)
                        .collect::<Result<_, _>>()?,
                }
                .into())
            }
            AspirationCommand::Show { id } => {
                let id = id.whole(server).await?;
                let request = pb::GetAspirationDashboardRequest {
                    aspiration_id: Uuid::from(id).to_string(),
                };
                let reply = server
                    .call(server.alignment().get_aspiration_dashboard(request))
                    .await?;
                Ok(ShownView::new(reply)?.into())
            }
            AspirationCommand::Create(new) => new.create(server).await,
            AspirationCommand::Status { id, activity } => {
                let request = pb::SetAspirationActivityRequest {
                    aspiration_id: Uuid::from(id.whole(server).await?).to_string(),
                    activity: activity.to_proto().into(),
                };
                let reply = server
                    .call(server.alignment().set_aspiration_activity(request.clone()))
                    .await?;
                let left = if reply.changed {
                    Left::by_activity(request, activity.other())
                } else {
                    Left::NoChange
                };
                let aspiration = reply.aspiration.ok_or_else(no_aspiration)?;
                let answer = Answer::from(ChangedView {
                    aspiration: WithWhy::new(aspiration)?,
                });
                Ok(answer.leaving(left))
            }
        }
    }
}

/// `None` when it is `activity` already.
pub async fn put_back(
    server: &Server,
    request: pb::SetAspirationActivityRequest,
) -> Result<Option<AspirationView>, Error> {
    let reply = server
        .call(server.alignment().set_aspiration_activity(request))
        .await?;
    let aspiration = reply.aspiration.ok_or_else(no_aspiration)?;
    let view = AspirationView::new(&aspiration)?;
    Ok(reply.changed.then_some(view))
}

impl NewAspiration {
    async fn create(self, server: &Server) -> Result<Answer, Error> {
        let why = self.why.or(self.why_file).map(LongText::read).transpose()?;
        let id = self.id.unwrap_or_else(LifeAspirationId::new);
        let request = pb::CreateAspirationRequest {
            id: Uuid::from(id).to_string(),
            title: self.title.as_str().to_owned(),
            why: why.unwrap_or_default(),
        };
        let reply = server
            .call(server.alignment().create_aspiration(request))
            .await
            .map_err(|e| e.of_create("Life Aspiration", id))?;
        let aspiration = reply.aspiration.ok_or_else(no_aspiration)?;
        Ok(CreatedView {
            aspiration: WithWhy::new(aspiration)?,
        }
        .into())
    }
}

fn no_aspiration() -> Error {
    Error::unreadable("an answer without its Life Aspiration")
}

#[derive(Debug, Serialize)]
pub struct AspirationView {
    id: String,
    title: String,
    activity: Activity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Activity {
    Active,
    Inactive,
}

impl Activity {
    fn to_proto(self) -> pb::Activity {
        match self {
            Activity::Active => pb::Activity::Active,
            Activity::Inactive => pb::Activity::Inactive,
        }
    }

    pub fn from_proto(activity: pb::Activity) -> Result<Self, Error> {
        Ok(match activity {
            pb::Activity::Unspecified => {
                return Err(Error::unreadable(
                    "a Life Aspiration that is neither active nor inactive",
                ));
            }
            pb::Activity::Active => Activity::Active,
            pb::Activity::Inactive => Activity::Inactive,
        })
    }

    fn other(self) -> pb::Activity {
        match self {
            Activity::Active => pb::Activity::Inactive,
            Activity::Inactive => pb::Activity::Active,
        }
    }
}

#[derive(Debug, Serialize)]
struct WithWhy {
    #[serde(flatten)]
    aspiration: AspirationView,
    why: String,
}

#[derive(Debug, Serialize)]
struct AspirationsView {
    /// Oldest first.
    aspirations: Vec<AspirationView>,
}

#[derive(Debug, Serialize)]
struct CreatedView {
    aspiration: WithWhy,
}

#[derive(Debug, Serialize)]
struct ChangedView {
    aspiration: WithWhy,
}

#[derive(Debug, Serialize)]
struct ShownView {
    aspiration: ShownAspiration,
}

#[derive(Debug, Serialize)]
struct ShownAspiration {
    #[serde(flatten)]
    aspiration: WithWhy,
    /// It is active, and none of its Goals is.
    needs_active_goal: bool,
    /// By target.
    goals: Vec<GoalOfAspiration>,
}

#[derive(Debug, Serialize)]
struct GoalOfAspiration {
    #[serde(flatten)]
    goal: GoalView,
    projects: Vec<ProjectOfGoal>,
    routines: Vec<RoutineView>,
}

#[derive(Debug, Serialize)]
struct ProjectOfGoal {
    #[serde(flatten)]
    project: ProjectView,
    /// `None` for a Project that is not Active. With 0 it has no next Action.
    open_actions: Option<u32>,
}

impl AspirationView {
    fn new(aspiration: &pb::LifeAspiration) -> Result<Self, Error> {
        Ok(AspirationView {
            activity: Activity::from_proto(aspiration.activity())?,
            id: aspiration.id.clone(),
            title: aspiration.title.clone(),
        })
    }
}

impl WithWhy {
    fn new(aspiration: pb::LifeAspiration) -> Result<Self, Error> {
        Ok(WithWhy {
            aspiration: AspirationView::new(&aspiration)?,
            why: aspiration.why,
        })
    }
}

impl ShownView {
    fn new(dashboard: pb::GetAspirationDashboardResponse) -> Result<Self, Error> {
        let aspiration = dashboard.aspiration.ok_or_else(no_aspiration)?;
        Ok(ShownView {
            aspiration: ShownAspiration {
                aspiration: WithWhy::new(aspiration)?,
                needs_active_goal: dashboard.needs_active_goal,
                goals: (dashboard.goals.into_iter())
                    .map(GoalOfAspiration::new)
                    .collect::<Result<_, _>>()?,
            },
        })
    }
}

impl GoalOfAspiration {
    fn new(section: pb::DashboardGoal) -> Result<Self, Error> {
        let open_actions: HashMap<_, _> = (section.project_health.into_iter())
            .map(|health| (health.project_id, health.open_actions))
            .collect();
        let goal = section
            .goal
            .ok_or_else(|| Error::unreadable("a Life Aspiration with an empty Goal"))?;
        Ok(GoalOfAspiration {
            goal: GoalView::new(&goal)?,
            projects: (section.projects.iter())
                .map(|project| {
                    Ok(ProjectOfGoal {
                        project: ProjectView::new(project)?,
                        open_actions: open_actions.get(&project.id).copied(),
                    })
                })
                .collect::<Result<_, Error>>()?,
            routines: (section.routines.iter())
                .map(RoutineView::new)
                .collect::<Result<_, _>>()?,
        })
    }
}

impl View for AspirationsView {
    fn text(&self) -> String {
        if self.aspirations.is_empty() {
            return "No Life Aspirations.".to_owned();
        }
        (self.aspirations.iter())
            .map(|aspiration| {
                let AspirationView { id, title, .. } = aspiration;
                format!("{id}  {}{}\n", OneLine(title), aspiration.if_inactive())
            })
            .collect()
    }
}

impl View for CreatedView {
    fn text(&self) -> String {
        let AspirationView { id, title, .. } = &self.aspiration.aspiration;
        format!(
            "Added the Life Aspiration \"{}\".\nId: {id}",
            OneLine(title)
        )
    }
}

impl View for ChangedView {
    fn text(&self) -> String {
        let AspirationView {
            id,
            title,
            activity,
        } = &self.aspiration.aspiration;
        format!(
            "The Life Aspiration \"{}\" is {} now.\nId: {id}",
            OneLine(title),
            word(*activity)
        )
    }
}

impl View for ShownView {
    fn text(&self) -> String {
        let ShownAspiration {
            aspiration: WithWhy { aspiration, why },
            needs_active_goal,
            goals,
        } = &self.aspiration;
        let mut text = format!(
            "{}{}\nId: {}\n",
            OneLine(&aspiration.title),
            aspiration.if_inactive(),
            aspiration.id
        );
        if !why.is_empty() {
            text += &format!("\nWhy\n{}\n", Paragraphs(why));
        }
        if *needs_active_goal {
            text += "\nIt needs an Active Goal.\n";
        }
        text += &format!("\nGoals ({})\n", goals.len());
        for goal in goals {
            text += &format!("  {}\n", goal.goal.line());
            for ProjectOfGoal {
                project,
                open_actions,
            } in &goal.projects
            {
                let open = match open_actions {
                    None => String::new(),
                    Some(0) => "  [no next Action]".to_owned(),
                    Some(open) => format!("  [open Actions: {open}]"),
                };
                text += &format!("    Project  {}{open}\n", project.line());
            }
            for routine in &goal.routines {
                text += &format!("    Routine  {}\n", routine.line());
            }
        }
        text
    }
}

impl AspirationView {
    /// Such as `0198b1c2-…  Life Aspiration: Health  [active]`.
    pub fn line(&self) -> String {
        let AspirationView {
            id,
            title,
            activity,
        } = self;
        format!(
            "{id}  Life Aspiration: {}  [{}]",
            OneLine(title),
            word(*activity)
        )
    }

    fn if_inactive(&self) -> &'static str {
        match self.activity {
            Activity::Active => "",
            Activity::Inactive => "  [inactive]",
        }
    }
}
