use chrono::NaiveDate;
use domain::{
    Activity, AspirationDashboard, Decimal, Dropped, DroppedAction, GoalError, GoalId, GoalStatus,
    GuidingPrinciples, LifeAspirationId, MonthDay, PillarText, PillarsAndPurpose, ProjectHealth,
    ProjectId, ProjectStatus, RoutineDays, RoutineDaysError, RoutineId, RoutineStatus, Title,
    TrackerId,
};
use proto::lifeos::v1 as pb;
use proto::lifeos::v1::alignment_service_server::AlignmentService;
use tonic::{Request, Response, Status};
use uuid::Uuid;

use super::{format_date, invalid, parse_date, parse_uuid, topic_ids};
use crate::app::alignment::{AlignmentError, AlignmentZone};
use crate::app::guiding_principles::{GuidingPrinciplesPage, PageError};
use crate::db::alignment::{PgAspirations, PgGoals, PgPillars, PgProjects, PgRoutines};
use crate::db::branches::PgBranches;
use crate::db::guiding_principles::PgGuidingPrinciples;
use crate::db::trackers::PgTrackers;

type Zone = AlignmentZone<
    PgAspirations,
    PgGoals,
    PgProjects,
    PgPillars,
    PgRoutines,
    PgBranches,
    PgTrackers,
>;

pub struct Alignment {
    zone: Zone,
    principles: GuidingPrinciplesPage<PgGuidingPrinciples>,
}

impl Alignment {
    pub fn new(zone: Zone, principles: GuidingPrinciplesPage<PgGuidingPrinciples>) -> Self {
        Alignment { zone, principles }
    }
}

#[tonic::async_trait]
impl AlignmentService for Alignment {
    async fn create_aspiration(
        &self,
        request: Request<pb::CreateAspirationRequest>,
    ) -> Result<Response<pb::CreateAspirationResponse>, Status> {
        let req = request.into_inner();
        let id = parse_uuid("id", &req.id)?;
        let title = Title::parse(&req.title).map_err(|e| invalid("title", e))?;
        let aspiration = self
            .zone
            .create_aspiration(id.into(), title, &req.why)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::CreateAspirationResponse {
            aspiration: Some(aspiration_to_proto(&aspiration)),
        }))
    }

    async fn set_aspiration_activity(
        &self,
        request: Request<pb::SetAspirationActivityRequest>,
    ) -> Result<Response<pb::SetAspirationActivityResponse>, Status> {
        let req = request.into_inner();
        let id = parse_uuid("aspiration_id", &req.aspiration_id)?;
        let activity = parse_activity(req.activity)?;
        let (aspiration, changed) = self
            .zone
            .set_aspiration_activity(id.into(), activity)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::SetAspirationActivityResponse {
            aspiration: Some(aspiration_to_proto(&aspiration)),
            changed,
        }))
    }

    async fn create_goal(
        &self,
        request: Request<pb::CreateGoalRequest>,
    ) -> Result<Response<pb::CreateGoalResponse>, Status> {
        let req = request.into_inner();
        let id = parse_uuid("id", &req.id)?;
        let aspiration = parse_uuid("aspiration_id", &req.aspiration_id)?;
        let title = Title::parse(&req.title).map_err(|e| invalid("title", e))?;
        let target = parse_date("target", &req.target)?;
        let created_on = parse_date("created_on", &req.created_on)?;
        let starts_on = start(req.starts_on.as_deref())?;
        let goal = self
            .zone
            .create_goal(
                GoalId::from(id),
                aspiration.into(),
                title,
                target,
                starts_on,
                created_on,
            )
            .await
            .map_err(status)?;
        Ok(Response::new(pb::CreateGoalResponse {
            goal: Some(goal_to_proto(&goal)),
        }))
    }

    async fn edit_goal(
        &self,
        request: Request<pb::EditGoalRequest>,
    ) -> Result<Response<pb::EditGoalResponse>, Status> {
        let req = request.into_inner();
        let id = parse_uuid("goal_id", &req.goal_id)?;
        let aspiration = parse_uuid("aspiration_id", &req.aspiration_id)?;
        let title = Title::parse(&req.title).map_err(|e| invalid("title", e))?;
        let target = parse_date("target", &req.target)?;
        let starts_on = start(req.starts_on.as_deref())?;
        let goal = self
            .zone
            .edit_goal(id.into(), aspiration.into(), title, target, starts_on)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::EditGoalResponse {
            goal: Some(goal_to_proto(&goal)),
        }))
    }

    async fn set_goal_tracker(
        &self,
        request: Request<pb::SetGoalTrackerRequest>,
    ) -> Result<Response<pb::SetGoalTrackerResponse>, Status> {
        let req = request.into_inner();
        let id = parse_uuid("goal_id", &req.goal_id)?;
        let reach = (req.number_to_reach)
            .map(|reach| Decimal::parse(&reach).map_err(|e| invalid("number_to_reach", e)))
            .transpose()?;
        let measure = match (req.tracker_id, reach) {
            (None, None) => None,
            (None, Some(_)) => return Err(invalid("number_to_reach", "it needs a Tracker")),
            (Some(tracker), reach) => {
                let tracker = TrackerId::from(parse_uuid("tracker_id", &tracker)?);
                Some((tracker, reach))
            }
        };
        let goal = self
            .zone
            .set_goal_measure(id.into(), measure)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::SetGoalTrackerResponse {
            goal: Some(goal_to_proto(&goal)),
        }))
    }

    async fn create_project(
        &self,
        request: Request<pb::CreateProjectRequest>,
    ) -> Result<Response<pb::CreateProjectResponse>, Status> {
        let req = request.into_inner();
        let id = parse_uuid("id", &req.id)?;
        let goal = parse_uuid("goal_id", &req.goal_id)?;
        let title = Title::parse(&req.title).map_err(|e| invalid("title", e))?;
        let target = parse_date("target", &req.target)?;
        let project = self
            .zone
            .create_project(ProjectId::from(id), goal.into(), title, target)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::CreateProjectResponse {
            project: Some(project_to_proto(&project)),
        }))
    }

    async fn edit_project(
        &self,
        request: Request<pb::EditProjectRequest>,
    ) -> Result<Response<pb::EditProjectResponse>, Status> {
        let req = request.into_inner();
        let id = parse_uuid("project_id", &req.project_id)?;
        let title = Title::parse(&req.title).map_err(|e| invalid("title", e))?;
        let target = parse_date("target", &req.target)?;
        let project = self
            .zone
            .edit_project(id.into(), title, target)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::EditProjectResponse {
            project: Some(project_to_proto(&project)),
        }))
    }

    async fn set_goal_status(
        &self,
        request: Request<pb::SetGoalStatusRequest>,
    ) -> Result<Response<pb::SetGoalStatusResponse>, Status> {
        let req = request.into_inner();
        let id = parse_uuid("goal_id", &req.goal_id)?;
        let to = parse_goal_status(req.status)?;
        if to == GoalStatus::Dropped {
            return Err(invalid("status", "DropGoal drops a Goal"));
        }
        let goal = self
            .zone
            .set_goal_status(id.into(), to)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::SetGoalStatusResponse {
            goal: Some(goal_to_proto(&goal)),
        }))
    }

    async fn drop_goal(
        &self,
        request: Request<pb::DropGoalRequest>,
    ) -> Result<Response<pb::DropGoalResponse>, Status> {
        let req = request.into_inner();
        let id = parse_uuid("goal_id", &req.goal_id)?;
        let today = parse_date("today", &req.today)?;
        let (goal, dropped) = (self.zone.drop_goal(id.into(), today).await).map_err(status)?;
        Ok(Response::new(pb::DropGoalResponse {
            goal: Some(goal_to_proto(&goal)),
            dropped: Some(dropped_to_proto(&dropped)),
        }))
    }

    async fn drop_project(
        &self,
        request: Request<pb::DropProjectRequest>,
    ) -> Result<Response<pb::DropProjectResponse>, Status> {
        let req = request.into_inner();
        let id = parse_uuid("project_id", &req.project_id)?;
        let today = parse_date("today", &req.today)?;
        let (project, dropped) =
            (self.zone.drop_project(id.into(), today).await).map_err(status)?;
        Ok(Response::new(pb::DropProjectResponse {
            project: Some(project_to_proto(&project)),
            dropped: Some(dropped_to_proto(&dropped)),
        }))
    }

    async fn drop_routine(
        &self,
        request: Request<pb::DropRoutineRequest>,
    ) -> Result<Response<pb::DropRoutineResponse>, Status> {
        let req = request.into_inner();
        let id = parse_uuid("routine_id", &req.routine_id)?;
        let today = parse_date("today", &req.today)?;
        let (routine, dropped) =
            (self.zone.drop_routine(id.into(), today).await).map_err(status)?;
        Ok(Response::new(pb::DropRoutineResponse {
            routine: Some(routine_to_proto(&routine)),
            dropped: Some(dropped_to_proto(&dropped)),
        }))
    }

    async fn take_back_drop(
        &self,
        request: Request<pb::TakeBackDropRequest>,
    ) -> Result<Response<pb::TakeBackDropResponse>, Status> {
        let dropped = parse_dropped(request.into_inner().dropped.unwrap_or_default())?;
        self.zone.take_back_drop(&dropped).await.map_err(status)?;
        Ok(Response::new(pb::TakeBackDropResponse {}))
    }

    async fn list_aspirations(
        &self,
        _request: Request<pb::ListAspirationsRequest>,
    ) -> Result<Response<pb::ListAspirationsResponse>, Status> {
        let aspirations = self.zone.list_aspirations().await.map_err(status)?;
        Ok(Response::new(pb::ListAspirationsResponse {
            aspirations: aspirations.iter().map(aspiration_to_proto).collect(),
        }))
    }

    async fn get_aspiration_dashboard(
        &self,
        request: Request<pb::GetAspirationDashboardRequest>,
    ) -> Result<Response<pb::GetAspirationDashboardResponse>, Status> {
        let id = parse_uuid("aspiration_id", &request.into_inner().aspiration_id)?;
        let dashboard = self
            .zone
            .dashboard(LifeAspirationId::from(id))
            .await
            .map_err(status)?;
        Ok(Response::new(dashboard_to_proto(&dashboard)))
    }

    async fn list_alignment(
        &self,
        _request: Request<pb::ListAlignmentRequest>,
    ) -> Result<Response<pb::ListAlignmentResponse>, Status> {
        let (aspirations, goals, projects, routines) =
            self.zone.everything().await.map_err(status)?;
        Ok(Response::new(pb::ListAlignmentResponse {
            aspirations: aspirations.iter().map(aspiration_to_proto).collect(),
            goals: goals.iter().map(goal_to_proto).collect(),
            projects: projects.iter().map(project_to_proto).collect(),
            routines: routines.iter().map(routine_to_proto).collect(),
        }))
    }

    async fn get_pillars(
        &self,
        _request: Request<pb::GetPillarsRequest>,
    ) -> Result<Response<pb::GetPillarsResponse>, Status> {
        let set = self.zone.pillars().await.map_err(status)?;
        Ok(Response::new(pb::GetPillarsResponse {
            pillars_and_purpose: Some(pillars_to_proto(&set)),
        }))
    }

    async fn set_pillars(
        &self,
        request: Request<pb::SetPillarsRequest>,
    ) -> Result<Response<pb::SetPillarsResponse>, Status> {
        let req = request.into_inner();
        let pillars = req
            .pillars
            .iter()
            .map(|p| PillarText::parse(p))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| invalid("pillars", e))?;
        let set = self
            .zone
            .set_pillars(&req.purpose, pillars, req.expected_version)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::SetPillarsResponse {
            pillars_and_purpose: Some(pillars_to_proto(&set)),
        }))
    }

    async fn get_guiding_principles(
        &self,
        _request: Request<pb::GetGuidingPrinciplesRequest>,
    ) -> Result<Response<pb::GetGuidingPrinciplesResponse>, Status> {
        let page = self.principles.read().await.map_err(page_status)?;
        Ok(Response::new(pb::GetGuidingPrinciplesResponse {
            guiding_principles: Some(page_to_proto(&page)),
        }))
    }

    async fn set_guiding_principles(
        &self,
        request: Request<pb::SetGuidingPrinciplesRequest>,
    ) -> Result<Response<pb::SetGuidingPrinciplesResponse>, Status> {
        let req = request.into_inner();
        let page = self
            .principles
            .rewrite(&req.text, req.expected_version)
            .await
            .map_err(page_status)?;
        Ok(Response::new(pb::SetGuidingPrinciplesResponse {
            guiding_principles: Some(page_to_proto(&page)),
        }))
    }

    async fn create_routine(
        &self,
        request: Request<pb::CreateRoutineRequest>,
    ) -> Result<Response<pb::CreateRoutineResponse>, Status> {
        let req = request.into_inner();
        let id = parse_uuid("id", &req.id)?;
        let goal = (req.goal_id.as_deref())
            .map(|goal| parse_uuid("goal_id", goal))
            .transpose()?;
        let title = Title::parse(&req.title).map_err(|e| invalid("title", e))?;
        let days = routine_days(req.weekdays, req.month_day)?;
        let starts_on = start(req.starts_on.as_deref())?;
        let created_on = parse_date("created_on", &req.created_on)?;
        let routine = self
            .zone
            .create_routine(
                RoutineId::from(id),
                goal.map(Into::into),
                title,
                days,
                starts_on,
                created_on,
            )
            .await
            .map_err(status)?;
        Ok(Response::new(pb::CreateRoutineResponse {
            routine: Some(routine_to_proto(&routine)),
        }))
    }

    async fn edit_routine(
        &self,
        request: Request<pb::EditRoutineRequest>,
    ) -> Result<Response<pb::EditRoutineResponse>, Status> {
        let req = request.into_inner();
        let id = parse_uuid("routine_id", &req.routine_id)?;
        let title = Title::parse(&req.title).map_err(|e| invalid("title", e))?;
        let days = routine_days(req.weekdays, req.month_day)?;
        let starts_on = start(req.starts_on.as_deref())?;
        let routine = self
            .zone
            .edit_routine(id.into(), title, days, starts_on)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::EditRoutineResponse {
            routine: Some(routine_to_proto(&routine)),
        }))
    }

    async fn set_routine_status(
        &self,
        request: Request<pb::SetRoutineStatusRequest>,
    ) -> Result<Response<pb::SetRoutineStatusResponse>, Status> {
        let req = request.into_inner();
        let id = parse_uuid("routine_id", &req.routine_id)?;
        let to = parse_routine_status(req.status)?;
        if to == RoutineStatus::Dropped {
            return Err(invalid("status", "DropRoutine drops a Routine"));
        }
        let routine = self
            .zone
            .set_routine_status(id.into(), to)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::SetRoutineStatusResponse {
            routine: Some(routine_to_proto(&routine)),
        }))
    }

    async fn set_project_status(
        &self,
        request: Request<pb::SetProjectStatusRequest>,
    ) -> Result<Response<pb::SetProjectStatusResponse>, Status> {
        let req = request.into_inner();
        let id = parse_uuid("project_id", &req.project_id)?;
        let to = parse_project_status(req.status)?;
        if to == ProjectStatus::Dropped {
            return Err(invalid("status", "DropProject drops a Project"));
        }
        let project = self
            .zone
            .set_project_status(id.into(), to)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::SetProjectStatusResponse {
            project: Some(project_to_proto(&project)),
        }))
    }

    async fn list_active_projects(
        &self,
        _request: Request<pb::ListActiveProjectsRequest>,
    ) -> Result<Response<pb::ListActiveProjectsResponse>, Status> {
        let projects = self.zone.active_projects().await.map_err(status)?;
        Ok(Response::new(pb::ListActiveProjectsResponse {
            projects: projects.iter().map(project_to_proto).collect(),
        }))
    }
}

fn status(e: AlignmentError) -> Status {
    match e {
        AlignmentError::AlreadyExists { .. } => Status::already_exists(format!("id: {e}")),
        AlignmentError::AspirationNotFound(_) => Status::not_found(format!("aspiration_id: {e}")),
        AlignmentError::GoalNotFound(_) => Status::not_found(format!("goal_id: {e}")),
        AlignmentError::ProjectNotFound(_) => Status::not_found(format!("project_id: {e}")),
        AlignmentError::RoutineNotFound(_) => Status::not_found(format!("routine_id: {e}")),
        AlignmentError::TrackerNotFound(_) => Status::not_found(format!("tracker_id: {e}")),
        AlignmentError::Goal(GoalError::StartsAfterTarget) => invalid("starts_on", e),
        AlignmentError::Goal(_)
        | AlignmentError::Project(_)
        | AlignmentError::Routine(_)
        | AlignmentError::Drop(_) => Status::failed_precondition(e.to_string()),
        AlignmentError::Measure(_) => invalid("number_to_reach", e),
        AlignmentError::Pillars(_) => invalid("pillars", e),
        AlignmentError::StalePillars(_) => Status::aborted(format!("expected_version: {e}")),
        AlignmentError::Storage(_) => {
            eprintln!("error: {e}");
            Status::internal("internal error")
        }
    }
}

fn page_status(e: PageError) -> Status {
    match e {
        PageError::Text(_) => invalid("text", e),
        PageError::Stale(_) => Status::aborted(format!("expected_version: {e}")),
        PageError::Storage(_) => {
            eprintln!("error: {e}");
            Status::internal("internal error")
        }
    }
}

fn start(raw: Option<&str>) -> Result<Option<NaiveDate>, Status> {
    raw.map(|raw| parse_date("starts_on", raw)).transpose()
}

fn parse_activity(raw: i32) -> Result<Activity, Status> {
    let activity = pb::Activity::try_from(raw)
        .map_err(|_| invalid("activity", format!("{raw} is not a known Activity")))?;
    Ok(match activity {
        pb::Activity::Unspecified => return Err(invalid("activity", "Activity is required")),
        pb::Activity::Active => Activity::Active,
        pb::Activity::Inactive => Activity::Inactive,
    })
}

fn parse_goal_status(raw: i32) -> Result<GoalStatus, Status> {
    let status = pb::GoalStatus::try_from(raw)
        .map_err(|_| invalid("status", format!("{raw} is not a known GoalStatus")))?;
    Ok(match status {
        pb::GoalStatus::Unspecified => return Err(invalid("status", "GoalStatus is required")),
        pb::GoalStatus::NotStarted => GoalStatus::NotStarted,
        pb::GoalStatus::Active => GoalStatus::Active,
        pb::GoalStatus::Completed => GoalStatus::Completed,
        pb::GoalStatus::Dropped => GoalStatus::Dropped,
    })
}

fn parse_project_status(raw: i32) -> Result<ProjectStatus, Status> {
    let status = pb::ProjectStatus::try_from(raw)
        .map_err(|_| invalid("status", format!("{raw} is not a known ProjectStatus")))?;
    Ok(match status {
        pb::ProjectStatus::Unspecified => {
            return Err(invalid("status", "ProjectStatus is required"));
        }
        pb::ProjectStatus::Planned => ProjectStatus::Planned,
        pb::ProjectStatus::Active => ProjectStatus::Active,
        pb::ProjectStatus::OnHold => ProjectStatus::OnHold,
        pb::ProjectStatus::Completed => ProjectStatus::Completed,
        pb::ProjectStatus::Dropped => ProjectStatus::Dropped,
    })
}

pub(super) fn goal_status_to_proto(status: GoalStatus) -> pb::GoalStatus {
    match status {
        GoalStatus::NotStarted => pb::GoalStatus::NotStarted,
        GoalStatus::Active => pb::GoalStatus::Active,
        GoalStatus::Completed => pb::GoalStatus::Completed,
        GoalStatus::Dropped => pb::GoalStatus::Dropped,
    }
}

pub(super) fn project_status_to_proto(status: ProjectStatus) -> pb::ProjectStatus {
    match status {
        ProjectStatus::Planned => pb::ProjectStatus::Planned,
        ProjectStatus::Active => pb::ProjectStatus::Active,
        ProjectStatus::OnHold => pb::ProjectStatus::OnHold,
        ProjectStatus::Completed => pb::ProjectStatus::Completed,
        ProjectStatus::Dropped => pb::ProjectStatus::Dropped,
    }
}

fn dropped_to_proto(dropped: &Dropped) -> pb::Dropped {
    pb::Dropped {
        goal: dropped.goal.map(|(id, before)| pb::DroppedGoal {
            goal_id: Uuid::from(id).to_string(),
            status: goal_status_to_proto(before).into(),
        }),
        projects: (dropped.projects.iter())
            .map(|(id, before)| pb::DroppedProject {
                project_id: Uuid::from(*id).to_string(),
                status: project_status_to_proto(*before).into(),
            })
            .collect(),
        actions: (dropped.actions.iter())
            .map(|action| pb::DroppedAction {
                action_id: Uuid::from(action.id).to_string(),
                star: action.star.map(|place| place as u32),
            })
            .collect(),
        routine: dropped.routine.map(|(id, before)| pb::DroppedRoutine {
            routine_id: Uuid::from(id).to_string(),
            status: routine_status_to_proto(before).into(),
        }),
    }
}

fn parse_dropped(dropped: pb::Dropped) -> Result<Dropped, Status> {
    let goal = dropped.goal.map(|goal| {
        let id = parse_uuid("dropped.goal.goal_id", &goal.goal_id)?;
        Ok::<_, Status>((GoalId::from(id), parse_goal_status(goal.status)?))
    });
    let projects = dropped.projects.iter().map(|project| {
        let id = parse_uuid("dropped.projects.project_id", &project.project_id)?;
        Ok((id.into(), parse_project_status(project.status)?))
    });
    let routine = dropped.routine.map(|routine| {
        let id = parse_uuid("dropped.routine.routine_id", &routine.routine_id)?;
        Ok::<_, Status>((id.into(), parse_routine_status(routine.status)?))
    });
    let actions = dropped.actions.iter().map(|action| {
        let id = parse_uuid("dropped.actions.action_id", &action.action_id)?;
        let star = action.star.map(|place| place as usize);
        Ok(DroppedAction {
            id: id.into(),
            star,
        })
    });
    Ok(Dropped {
        goal: goal.transpose()?,
        projects: projects.collect::<Result<_, Status>>()?,
        routine: routine.transpose()?,
        actions: actions.collect::<Result<_, Status>>()?,
    })
}

pub(super) fn activity_to_proto(activity: Activity) -> pb::Activity {
    match activity {
        Activity::Active => pb::Activity::Active,
        Activity::Inactive => pb::Activity::Inactive,
    }
}

fn aspiration_to_proto(aspiration: &domain::LifeAspiration) -> pb::LifeAspiration {
    pb::LifeAspiration {
        id: Uuid::from(aspiration.id()).to_string(),
        title: aspiration.title().as_str().to_owned(),
        why: aspiration.why().to_owned(),
        activity: activity_to_proto(aspiration.activity()).into(),
    }
}

pub(super) fn goal_to_proto(goal: &domain::Goal) -> pb::Goal {
    let measure = goal.measure();
    pb::Goal {
        id: Uuid::from(goal.id()).to_string(),
        aspiration_id: Uuid::from(goal.aspiration()).to_string(),
        title: goal.title().as_str().to_owned(),
        target: format_date(goal.target()),
        status: goal_status_to_proto(goal.status()).into(),
        topic_ids: topic_ids(goal.topics()),
        created_on: format_date(goal.created_on()),
        tracker_id: measure.map(|measure| Uuid::from(measure.tracker()).to_string()),
        number_to_reach: measure.and_then(|measure| Some(measure.reach()?.to_string())),
        starts_on: goal.starts_on().map(format_date),
    }
}

fn project_to_proto(project: &domain::Project) -> pb::Project {
    pb::Project {
        id: Uuid::from(project.id()).to_string(),
        goal_id: Uuid::from(project.goal()).to_string(),
        title: project.title().as_str().to_owned(),
        target: format_date(project.target()),
        status: project_status_to_proto(project.status()).into(),
    }
}

fn dashboard_to_proto(dashboard: &AspirationDashboard) -> pb::GetAspirationDashboardResponse {
    pb::GetAspirationDashboardResponse {
        aspiration: Some(aspiration_to_proto(&dashboard.aspiration)),
        goals: dashboard
            .goals
            .iter()
            .map(|section| pb::DashboardGoal {
                goal: Some(goal_to_proto(&section.goal)),
                projects: section
                    .projects
                    .iter()
                    .map(|(project, _)| project_to_proto(project))
                    .collect(),
                routines: section.routines.iter().map(routine_to_proto).collect(),
                project_health: section
                    .projects
                    .iter()
                    .filter_map(|(project, health)| health_to_proto(project, *health))
                    .collect(),
            })
            .collect(),
        needs_active_goal: dashboard.needs_active_goal,
    }
}

/// `None` for a Project that is not Active, which has no health to show.
fn health_to_proto(project: &domain::Project, health: ProjectHealth) -> Option<pb::ProjectHealth> {
    let open_actions = match health {
        ProjectHealth::NotActive => return None,
        ProjectHealth::NoNextAction => 0,
        ProjectHealth::OpenActions(n) => n.get(),
    };
    Some(pb::ProjectHealth {
        project_id: Uuid::from(project.id()).to_string(),
        open_actions,
    })
}

fn pillars_to_proto(set: &PillarsAndPurpose) -> pb::PillarsAndPurpose {
    pb::PillarsAndPurpose {
        purpose: set.purpose().to_owned(),
        pillars: set
            .pillars()
            .iter()
            .map(|p| p.as_str().to_owned())
            .collect(),
        version: set.version(),
        needs_more_pillars: set.needs_more_pillars(),
    }
}

fn page_to_proto(page: &GuidingPrinciples) -> pb::GuidingPrinciples {
    pb::GuidingPrinciples {
        text: page.text().to_owned(),
        version: page.version(),
    }
}

fn parse_routine_status(raw: i32) -> Result<RoutineStatus, Status> {
    let status = pb::RoutineStatus::try_from(raw)
        .map_err(|_| invalid("status", format!("{raw} is not a known RoutineStatus")))?;
    Ok(match status {
        pb::RoutineStatus::Unspecified => {
            return Err(invalid("status", "RoutineStatus is required"));
        }
        pb::RoutineStatus::Active => RoutineStatus::Active,
        pb::RoutineStatus::Paused => RoutineStatus::Paused,
        pb::RoutineStatus::Dropped => RoutineStatus::Dropped,
    })
}

fn routine_status_to_proto(status: RoutineStatus) -> pb::RoutineStatus {
    match status {
        RoutineStatus::Active => pb::RoutineStatus::Active,
        RoutineStatus::Paused => pb::RoutineStatus::Paused,
        RoutineStatus::Dropped => pb::RoutineStatus::Dropped,
    }
}

fn routine_days(weekdays: Vec<u32>, month_day: Option<u32>) -> Result<RoutineDays, Status> {
    RoutineDays::from_fields(weekdays, month_day).map_err(|e| {
        let field = match e {
            RoutineDaysError::Weekdays(_) => "weekdays",
            RoutineDaysError::MonthDay(_) | RoutineDaysError::Both => "month_day",
        };
        invalid(field, e)
    })
}

fn routine_to_proto(routine: &domain::Routine) -> pb::Routine {
    pb::Routine {
        id: Uuid::from(routine.id()).to_string(),
        goal_id: routine.goal().map(|goal| Uuid::from(goal).to_string()),
        title: routine.title().as_str().to_owned(),
        status: routine_status_to_proto(routine.status()).into(),
        weekdays: routine.days().weekdays().iso_numbers().collect(),
        month_day: routine.days().month_day().map(MonthDay::number),
        created_on: format_date(routine.created_on()),
        starts_on: routine.starts_on().map(format_date),
    }
}
