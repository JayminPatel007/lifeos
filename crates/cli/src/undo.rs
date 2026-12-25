//! `lifeos undo` takes back the last change that `lifeos` made. Each run is a
//! process of its own, so a file keeps that change, one for each server.
//! Every other change takes its place, so an undo never reaches past one.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;

use chrono::NaiveDate;
use proto::lifeos::v1 as pb;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::action;
use crate::alignment;
use crate::args::word;
use crate::aspiration::{self, AspirationView};
use crate::duo_cycle::{self, CycleView};
use crate::error::{Error, Refusal};
use crate::goal::GoalStatus;
use crate::project::ProjectStatus;
use crate::routine::RoutineStatus;
use crate::server::Server;
use crate::target::Target;
use crate::text::OneLine;
use crate::view::{ActionView, Answer, View};

/// What a change leaves for an undo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Left {
    /// The change cannot be taken back, or nobody knows whether it landed.
    NoWay,
    /// The command found all as it would make it.
    NoChange,
    Step(Step),
    /// An undo took the change back.
    TakenBack,
}

/// The call that takes a change back. The file holds its Protobuf bytes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    #[serde(with = "wire")]
    Change(pb::TakeBackChangeRequest),
    #[serde(with = "wire")]
    Drop(pb::Dropped),
    #[serde(with = "wire")]
    DuoCycle(pb::CreateDuoCycleRequest),
    #[serde(with = "wire")]
    Activity(pb::SetAspirationActivityRequest),
}

mod wire {
    use prost::Message;
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

    pub fn serialize<S: Serializer>(message: &impl Message, to: S) -> Result<S::Ok, S::Error> {
        message.encode_to_vec().serialize(to)
    }

    pub fn deserialize<'de, D: Deserializer<'de>, M: Message + Default>(
        from: D,
    ) -> Result<M, D::Error> {
        let bytes = Vec::<u8>::deserialize(from)?;
        M::decode(bytes.as_slice()).map_err(de::Error::custom)
    }
}

impl Left {
    /// `made` is the call that changed the Actions.
    pub fn by_change(made: pb::ChangeActionsRequest, before: Vec<pb::ActionBefore>) -> Self {
        if before.is_empty() {
            return Left::NoChange;
        }
        Left::Step(Step::Change(pb::TakeBackChangeRequest {
            before,
            // The undo sets the day it runs on.
            today: String::new(),
            made: Some(made),
        }))
    }

    /// `before` is what the Life Aspiration was, until `made` changed it.
    pub fn by_activity(made: pb::SetAspirationActivityRequest, before: pb::Activity) -> Self {
        Left::Step(Step::Activity(pb::SetAspirationActivityRequest {
            activity: before.into(),
            ..made
        }))
    }

    pub fn by_drop(dropped: Option<&pb::Dropped>) -> Self {
        match dropped {
            Some(dropped) if *dropped != pb::Dropped::default() => {
                Left::Step(Step::Drop(dropped.clone()))
            }
            _ => Left::NoChange,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Kept {
    /// Of this one run, so that a run beside it can tell its own from others.
    run: String,
    /// Such as "action move".
    command: String,
    left: Left,
}

/// The file with the last change at one address. Prod and dev have different
/// ones, so what was done in one is never taken back in the other.
pub struct LastChange {
    path: PathBuf,
}

impl LastChange {
    /// None without a home folder.
    pub fn at(target: Target) -> Option<Self> {
        let folder = std::env::var_os("LIFEOS_UNDO_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                let home = PathBuf::from(std::env::var_os("HOME")?);
                Some(home.join("Library/Application Support/LifeOS/undo"))
            })?;
        let name = target.addr().to_string().replace(':', "-");
        Some(LastChange {
            path: folder.join(format!("{name}.json")),
        })
    }

    fn read(&self) -> Result<Option<Kept>, Error> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => {
                return Err(Error::Internal(format!(
                    "cannot read the last change from {}: {e}",
                    self.path.display()
                )));
            }
        };
        // Another version may have written it.
        let kept = serde_json::from_slice(&bytes)
            .map_err(|_| refused("this version of lifeos cannot read what the last change was"))?;
        Ok(Some(kept))
    }

    /// Only the user can read it, because it can hold what they wrote. The
    /// rename leaves no half of it behind.
    fn write(&self, bytes: &[u8]) -> io::Result<()> {
        let folder = self.path.parent().expect("the file is in a folder");
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)?;
        let new = self.path.with_extension(format!("{}.new", Uuid::now_v7()));
        let written = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&new)
            .and_then(|mut file| file.write_all(bytes))
            .and_then(|()| fs::rename(&new, &self.path));
        if written.is_err() {
            let _ = fs::remove_file(&new);
        }
        written
    }

    fn keep(&self, kept: &Kept) -> io::Result<()> {
        self.write(&serde_json::to_vec(kept).expect("a kept change has only string keys"))
    }

    fn is_of(&self, run: &str) -> bool {
        matches!(self.read(), Ok(Some(kept)) if kept.run == run)
    }
}

/// A change that is under way. Until it ends well, an undo has no way back, so
/// that it does not take back the change before this one instead.
pub struct UnderWay {
    file: LastChange,
    kept: Kept,
    previous: Option<Vec<u8>>,
}

impl UnderWay {
    pub fn begin(target: Target, command: String) -> io::Result<Self> {
        let file = LastChange::at(target).ok_or(io::ErrorKind::NotFound)?;
        let previous = match fs::read(&file.path) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        let kept = Kept {
            run: Uuid::now_v7().to_string(),
            command,
            left: Left::NoWay,
        };
        file.keep(&kept)?;
        Ok(UnderWay {
            file,
            kept,
            previous,
        })
    }

    pub fn end(mut self, answer: &Result<Answer, Error>) -> io::Result<()> {
        match answer {
            Ok(answer) => {
                self.kept.left = answer.left.clone();
                self.file.keep(&self.kept)
            }
            // The change before this one is still the last. Another run may
            // have made one meanwhile, which then is.
            Err(e) if e.changed_nothing() && self.file.is_of(&self.kept.run) => {
                match self.previous {
                    Some(previous) => self.file.write(&previous),
                    None => fs::remove_file(&self.file.path),
                }
            }
            Err(_) => Ok(()),
        }
    }
}

pub async fn run(target: Target, server: &Server, today: NaiveDate) -> Result<Answer, Error> {
    let file = LastChange::at(target)
        .ok_or_else(|| Error::Internal("there is no home folder to keep changes in".to_owned()))?;
    let Some(mut kept) = file.read()? else {
        return Err(refused(
            "there is nothing to take back. `lifeos` has changed nothing here yet",
        ));
    };
    let command = &kept.command;
    let step = match kept.left {
        Left::Step(step) => step,
        Left::NoWay => {
            return Err(refused(format!(
                "the last change was `lifeos {command}`, and undo cannot take that back"
            )));
        }
        Left::NoChange => {
            return Err(refused(format!(
                "the last command was `lifeos {command}`, and it changed nothing"
            )));
        }
        Left::TakenBack => {
            return Err(refused(format!(
                "the last change, `lifeos {command}`, is taken back already. Undo goes back one \
                 change"
            )));
        }
    };
    let back = step.take_back(server, today).await?;
    kept.left = Left::TakenBack;
    if file.is_of(&kept.run) {
        // It is back all the same. A second undo finds it changed since.
        let _ = file.keep(&kept);
    }
    Ok(UndoneView {
        undone: Undone {
            aspiration: back.aspiration,
            goal: back.goal,
            projects: back.projects,
            routine: back.routine,
            actions: with_stars(server, back.actions).await?,
            duo_cycle: back.duo_cycle,
            command: kept.command,
        },
    }
    .into())
}

#[derive(Default)]
struct Back {
    aspiration: Option<AspirationView>,
    goal: Option<Returned<GoalStatus>>,
    projects: Vec<Returned<ProjectStatus>>,
    routine: Option<Returned<RoutineStatus>>,
    /// The id of each, and whether it lost a star.
    actions: Vec<(String, bool)>,
    duo_cycle: Option<CycleView>,
}

impl Step {
    async fn take_back(self, server: &Server, today: NaiveDate) -> Result<Back, Error> {
        match self {
            Step::Change(mut request) => {
                request.today = today.to_string();
                let actions = (request.before.iter())
                    .map(|before| (before.id.clone(), before.star.is_some()))
                    .collect();
                server
                    .call(server.focus().take_back_change(request))
                    .await?;
                Ok(Back {
                    actions,
                    ..Back::default()
                })
            }
            Step::Drop(dropped) => take_back_drop(server, dropped).await,
            Step::DuoCycle(request) => Ok(Back {
                duo_cycle: Some(duo_cycle::put_back(server, request).await?),
                ..Back::default()
            }),
            Step::Activity(request) => {
                let back = aspiration::put_back(server, request).await?;
                let aspiration = back.ok_or_else(|| {
                    refused(
                        "the Life Aspiration was changed back already, so nothing was taken back",
                    )
                })?;
                Ok(Back {
                    aspiration: Some(aspiration),
                    ..Back::default()
                })
            }
        }
    }
}

/// The server leaves what is no longer dropped as it is. When that is the Goal
/// or the Project itself, someone took it up again, and the rest stays too.
async fn take_back_drop(server: &Server, dropped: pb::Dropped) -> Result<Back, Error> {
    let goal_id = dropped.goal.as_ref().map(|goal| goal.goal_id.clone());
    let project_ids: Vec<_> = (dropped.projects.iter())
        .map(|project| project.project_id.clone())
        .collect();
    let routine_id = (dropped.routine.as_ref()).map(|routine| routine.routine_id.clone());
    let actions = (dropped.actions.iter())
        .map(|action| (action.action_id.clone(), action.star.is_some()))
        .collect();

    let now = alignment::read(server).await?;
    let (thing, is_dropped) = if let Some(id) = &goal_id {
        let mut goals = now.goals.iter();
        let is_dropped =
            goals.any(|goal| goal.id == *id && goal.status() == pb::GoalStatus::Dropped);
        ("Goal", is_dropped)
    } else if let Some(id) = &routine_id {
        let mut routines = now.routines.iter();
        let is_dropped = routines
            .any(|routine| routine.id == *id && routine.status() == pb::RoutineStatus::Dropped);
        ("Routine", is_dropped)
    } else {
        let is_dropped = (now.projects.iter()).any(|project| {
            project_ids.contains(&project.id) && project.status() == pb::ProjectStatus::Dropped
        });
        ("Project", is_dropped)
    };
    if !is_dropped {
        return Err(refused(format!(
            "the {thing} is not dropped any more, so nothing was taken back"
        )));
    }
    let request = pb::TakeBackDropRequest {
        dropped: Some(dropped),
    };
    server
        .call(server.alignment().take_back_drop(request))
        .await?;

    let now = alignment::read(server).await?;
    let goal = (now.goals.iter()).find(|goal| Some(&goal.id) == goal_id.as_ref());
    Ok(Back {
        goal: (goal.map(|goal| {
            Ok::<_, Error>(Returned {
                id: goal.id.clone(),
                title: goal.title.clone(),
                status: GoalStatus::from_proto(goal.status())?,
            })
        }))
        .transpose()?,
        projects: (now.projects.iter())
            .filter(|project| project_ids.contains(&project.id))
            .map(|project| {
                Ok(Returned {
                    id: project.id.clone(),
                    title: project.title.clone(),
                    status: ProjectStatus::from_proto(project.status())?,
                })
            })
            .collect::<Result<_, Error>>()?,
        routine: (now.routines.iter())
            .find(|routine| Some(&routine.id) == routine_id.as_ref())
            .map(|routine| {
                Ok::<_, Error>(Returned {
                    id: routine.id.clone(),
                    title: routine.title.clone(),
                    status: RoutineStatus::from_proto(routine.status())?,
                })
            })
            .transpose()?,
        actions,
        ..Back::default()
    })
}

async fn with_stars(
    server: &Server,
    actions: Vec<(String, bool)>,
) -> Result<Vec<UndoneAction>, Error> {
    let mut read = Vec::new();
    for (id, lost_star) in actions {
        let (action, starred) = action::get(server, action::action_id(&id)?).await?;
        read.push(UndoneAction {
            action: ActionView::new(action)?,
            starred,
            star_stays_lost: lost_star && !starred,
        });
    }
    Ok(read)
}

fn refused(message: impl Into<String>) -> Error {
    Error::Refused {
        refusal: Refusal::NotAllowed,
        message: message.into(),
    }
}

#[derive(Debug, Serialize)]
struct UndoneView {
    undone: Undone,
}

/// The change that was taken back, and all it reached, as it is now.
#[derive(Debug, Serialize)]
struct Undone {
    command: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    aspiration: Option<AspirationView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    goal: Option<Returned<GoalStatus>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    projects: Vec<Returned<ProjectStatus>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    routine: Option<Returned<RoutineStatus>>,
    actions: Vec<UndoneAction>,
    #[serde(skip_serializing_if = "Option::is_none")]
    duo_cycle: Option<CycleView>,
}

#[derive(Debug, Serialize)]
struct Returned<S> {
    id: String,
    title: String,
    status: S,
}

#[derive(Debug, Serialize)]
struct UndoneAction {
    #[serde(flatten)]
    action: ActionView,
    /// Whether it is a success Action of its Do Date.
    starred: bool,
    /// It lost a star by the change, and has none now, such as when its day has
    /// three others.
    star_stays_lost: bool,
}

impl View for UndoneView {
    fn text(&self) -> String {
        let Undone {
            command,
            aspiration,
            goal,
            projects,
            routine,
            actions,
            duo_cycle,
        } = &self.undone;
        let mut text = format!("Took back `lifeos {command}`.\n");
        if let Some(aspiration) = aspiration {
            text += &format!("  {}\n", aspiration.line());
        }
        if let Some(Returned { id, title, status }) = goal {
            text += &format!("  {id}  Goal: {}  [{}]\n", OneLine(title), word(*status));
        }
        for Returned { id, title, status } in projects {
            text += &format!("  {id}  Project: {}  [{}]\n", OneLine(title), word(*status));
        }
        if let Some(Returned { id, title, status }) = routine {
            text += &format!("  {id}  Routine: {}  [{}]\n", OneLine(title), word(*status));
        }
        for UndoneAction {
            action,
            starred,
            star_stays_lost,
        } in actions
        {
            let star = if *starred { "★ " } else { "" };
            let state = match (&action.completed_on, &action.dropped_on) {
                (Some(day), _) => format!("done {day}"),
                (_, Some(day)) => format!("dropped {day}"),
                (None, None) => format!("for {}", action.do_date),
            };
            text += &format!(
                "  {}  {star}{}  [{state}]",
                action.id,
                OneLine(&action.title)
            );
            if *star_stays_lost {
                text += "  [its star did not come back]";
            }
            text.push('\n');
        }
        if let Some(cycle) = duo_cycle {
            text += &cycle.lines();
        }
        text
    }
}
