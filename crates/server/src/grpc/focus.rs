use std::collections::HashMap;

use chrono::NaiveDate;
use domain::{
    Action, ActionBefore, ActionId, ActionLink, ActionState, NeuroBitId, PersonId, Priority,
    ProjectId, RoutineId, SharedChange, TimeOfDay, Timing, Title, Was,
};
use proto::lifeos::v1 as pb;
use proto::lifeos::v1::focus_service_server::FocusService;
use tonic::{Request, Response, Status};
use uuid::Uuid;

use super::{format_date, invalid, parse_date, parse_uuid, topic_ids};
use crate::app::focus::{FocusError, FocusZone};
use crate::app::planning::Planning;
use crate::db::actions::PgActions;
use crate::db::alignment::{PgAspirations, PgGoals, PgRoutines};
use crate::db::cycles::PgDailyEntries;

type Zone = FocusZone<PgActions, PgRoutines, PgDailyEntries>;
type DayPlanning = Planning<PgActions, PgAspirations, PgGoals, PgRoutines>;

/// The longest range `ListActions` takes: a year and the weeks around it.
const MAX_LISTED_DAYS: i64 = 400;

pub struct Focus {
    zone: Zone,
    planning: DayPlanning,
}

impl Focus {
    pub fn new(zone: Zone, planning: DayPlanning) -> Self {
        Focus { zone, planning }
    }
}

#[tonic::async_trait]
impl FocusService for Focus {
    async fn create_action(
        &self,
        request: Request<pb::CreateActionRequest>,
    ) -> Result<Response<pb::CreateActionResponse>, Status> {
        let req = request.into_inner();
        let id = parse_id(&req.id)?;
        let title = Title::parse(&req.title).map_err(|e| invalid("title", e))?;
        let do_date = parse_date("do_date", &req.do_date)?;
        let priority = parse_priority(req.priority)?;
        let link = parse_link(req.project_id.as_deref())?;
        let neurobit = parse_neurobit(req.neurobit_id.as_deref())?;
        let person = parse_person(req.person_id.as_deref())?;
        let time = parse_time(req.time.as_deref())?;
        let deadline = parse_optional_date("deadline", req.deadline.as_deref())?;
        let mut action = Action::create(id, title, do_date, priority, link);
        action.set_time(time);
        action.set_deadline(deadline);
        action.use_neurobit(neurobit);
        action.set_person(person);
        let action = self.zone.create_action(action).await.map_err(status)?;
        Ok(Response::new(pb::CreateActionResponse {
            action: Some(to_proto(&action)),
        }))
    }

    async fn list_focus(
        &self,
        request: Request<pb::ListFocusRequest>,
    ) -> Result<Response<pb::ListFocusResponse>, Status> {
        let today = parse_date("today", &request.into_inner().today)?;
        let (view, link_titles) = self.zone.list_focus(today).await.map_err(status)?;
        let mut project_titles = HashMap::new();
        let mut routine_titles = HashMap::new();
        for (link, title) in link_titles {
            let title = title.as_str().to_owned();
            match link {
                ActionLink::None => {}
                ActionLink::Project(project) => {
                    project_titles.insert(Uuid::from(project).to_string(), title);
                }
                ActionLink::Routine(routine) => {
                    routine_titles.insert(Uuid::from(routine).to_string(), title);
                }
            }
        }
        Ok(Response::new(pb::ListFocusResponse {
            open: view
                .open
                .iter()
                .map(|(action, timing)| pb::FocusAction {
                    action: Some(to_proto(action)),
                    timing: timing_to_proto(*timing).into(),
                })
                .collect(),
            waiting: view.waiting.iter().map(to_proto).collect(),
            completed_today: view.completed_today.iter().map(to_proto).collect(),
            project_titles,
            routine_titles,
        }))
    }

    async fn list_actions(
        &self,
        request: Request<pb::ListActionsRequest>,
    ) -> Result<Response<pb::ListActionsResponse>, Status> {
        let req = request.into_inner();
        let from = parse_date("from", &req.from)?;
        let to = parse_date("to", &req.to)?;
        if to < from {
            return Err(invalid("to", "to is before from"));
        }
        if (to - from).num_days() >= MAX_LISTED_DAYS {
            return Err(invalid(
                "to",
                format!("the range is over {MAX_LISTED_DAYS} days"),
            ));
        }
        let (actions, success, last_done) =
            self.zone.list_actions(from..=to).await.map_err(status)?;
        Ok(Response::new(pb::ListActionsResponse {
            actions: actions.iter().map(to_proto).collect(),
            success_ids: success
                .into_iter()
                .map(|id| Uuid::from(id).to_string())
                .collect(),
            last_done: last_done.iter().map(to_proto).collect(),
        }))
    }

    async fn get_action(
        &self,
        request: Request<pb::GetActionRequest>,
    ) -> Result<Response<pb::GetActionResponse>, Status> {
        let id = parse_id(&request.into_inner().id)?;
        let (action, is_success) = self.zone.get_action(id).await.map_err(status)?;
        Ok(Response::new(pb::GetActionResponse {
            action: Some(to_proto(&action)),
            is_success,
        }))
    }

    async fn list_project_actions(
        &self,
        request: Request<pb::ListProjectActionsRequest>,
    ) -> Result<Response<pb::ListProjectActionsResponse>, Status> {
        let project = parse_uuid("project_id", &request.into_inner().project_id)?.into();
        let actions = self.zone.list_project_actions(project).await;
        Ok(Response::new(pb::ListProjectActionsResponse {
            actions: actions.map_err(status)?.iter().map(to_proto).collect(),
        }))
    }

    async fn link_action(
        &self,
        request: Request<pb::LinkActionRequest>,
    ) -> Result<Response<pb::LinkActionResponse>, Status> {
        let req = request.into_inner();
        let id = parse_id(&req.id)?;
        let link = parse_link(req.project_id.as_deref())?;
        let action = self.zone.link_action(id, link).await.map_err(status)?;
        Ok(Response::new(pb::LinkActionResponse {
            action: Some(to_proto(&action)),
        }))
    }

    async fn set_action_neuro_bit(
        &self,
        request: Request<pb::SetActionNeuroBitRequest>,
    ) -> Result<Response<pb::SetActionNeuroBitResponse>, Status> {
        let req = request.into_inner();
        let id = parse_id(&req.id)?;
        let neurobit = parse_neurobit(req.neurobit_id.as_deref())?;
        let action = self
            .zone
            .set_action_neurobit(id, neurobit)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::SetActionNeuroBitResponse {
            action: Some(to_proto(&action)),
        }))
    }

    async fn reschedule_action(
        &self,
        request: Request<pb::RescheduleActionRequest>,
    ) -> Result<Response<pb::RescheduleActionResponse>, Status> {
        let req = request.into_inner();
        let id = parse_id(&req.id)?;
        let to = parse_date("to", &req.to)?;
        let today = parse_date("today", &req.today)?;
        let action = self
            .zone
            .reschedule_action(id, to, today)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::RescheduleActionResponse {
            action: Some(to_proto(&action)),
        }))
    }

    async fn set_action_time(
        &self,
        request: Request<pb::SetActionTimeRequest>,
    ) -> Result<Response<pb::SetActionTimeResponse>, Status> {
        let req = request.into_inner();
        let id = parse_id(&req.id)?;
        let time = parse_time(req.time.as_deref())?;
        let action = self.zone.set_action_time(id, time).await.map_err(status)?;
        Ok(Response::new(pb::SetActionTimeResponse {
            action: Some(to_proto(&action)),
        }))
    }

    async fn set_action_person(
        &self,
        request: Request<pb::SetActionPersonRequest>,
    ) -> Result<Response<pb::SetActionPersonResponse>, Status> {
        let req = request.into_inner();
        let id = parse_id(&req.id)?;
        let person = parse_person(req.person_id.as_deref())?;
        let action = self
            .zone
            .set_action_person(id, person)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::SetActionPersonResponse {
            action: Some(to_proto(&action)),
        }))
    }

    async fn set_action_waiting(
        &self,
        request: Request<pb::SetActionWaitingRequest>,
    ) -> Result<Response<pb::SetActionWaitingResponse>, Status> {
        let req = request.into_inner();
        let id = parse_id(&req.id)?;
        let since = parse_optional_date("since", req.since.as_deref())?;
        let action = self
            .zone
            .set_action_waiting(id, since)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::SetActionWaitingResponse {
            action: Some(to_proto(&action)),
        }))
    }

    async fn set_action_deadline(
        &self,
        request: Request<pb::SetActionDeadlineRequest>,
    ) -> Result<Response<pb::SetActionDeadlineResponse>, Status> {
        let req = request.into_inner();
        let id = parse_id(&req.id)?;
        let deadline = parse_optional_date("deadline", req.deadline.as_deref())?;
        let action = self
            .zone
            .set_action_deadline(id, deadline)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::SetActionDeadlineResponse {
            action: Some(to_proto(&action)),
        }))
    }

    async fn set_action_note(
        &self,
        request: Request<pb::SetActionNoteRequest>,
    ) -> Result<Response<pb::SetActionNoteResponse>, Status> {
        let req = request.into_inner();
        let id = parse_id(&req.id)?;
        let action = self
            .zone
            .set_action_note(id, &req.note)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::SetActionNoteResponse {
            action: Some(to_proto(&action)),
        }))
    }

    async fn complete_action(
        &self,
        request: Request<pb::CompleteActionRequest>,
    ) -> Result<Response<pb::CompleteActionResponse>, Status> {
        let req = request.into_inner();
        let id = parse_id(&req.id)?;
        let on = parse_date("on", &req.on)?;
        let action = self.zone.complete_action(id, on).await.map_err(status)?;
        Ok(Response::new(pb::CompleteActionResponse {
            action: Some(to_proto(&action)),
        }))
    }

    async fn drop_action(
        &self,
        request: Request<pb::DropActionRequest>,
    ) -> Result<Response<pb::DropActionResponse>, Status> {
        let req = request.into_inner();
        let id = parse_id(&req.id)?;
        let on = parse_date("on", &req.on)?;
        let action = self.zone.drop_action(id, on).await.map_err(status)?;
        Ok(Response::new(pb::DropActionResponse {
            action: Some(to_proto(&action)),
        }))
    }

    async fn rename_action(
        &self,
        request: Request<pb::RenameActionRequest>,
    ) -> Result<Response<pb::RenameActionResponse>, Status> {
        let req = request.into_inner();
        let id = parse_id(&req.id)?;
        let title = Title::parse(&req.title).map_err(|e| invalid("title", e))?;
        let action = self.zone.rename_action(id, title).await.map_err(status)?;
        Ok(Response::new(pb::RenameActionResponse {
            action: Some(to_proto(&action)),
        }))
    }

    async fn set_action_priority(
        &self,
        request: Request<pb::SetActionPriorityRequest>,
    ) -> Result<Response<pb::SetActionPriorityResponse>, Status> {
        let req = request.into_inner();
        let id = parse_id(&req.id)?;
        let priority = parse_priority(req.priority)?;
        let action = self
            .zone
            .set_action_priority(id, priority)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::SetActionPriorityResponse {
            action: Some(to_proto(&action)),
        }))
    }

    async fn change_actions(
        &self,
        request: Request<pb::ChangeActionsRequest>,
    ) -> Result<Response<pb::ChangeActionsResponse>, Status> {
        let req = request.into_inner();
        if req.ids.is_empty() {
            return Err(invalid("ids", "at least one id is required"));
        }
        let ids = (req.ids.iter())
            .map(|id| parse_uuid("ids", id).map(ActionId::from))
            .collect::<Result<Vec<_>, _>>()?;
        let change = parse_change(req.change)?;
        let changed = self.zone.change_actions(&ids, change).await;
        let (actions, before) = changed.map_err(status)?;
        Ok(Response::new(pb::ChangeActionsResponse {
            actions: actions.iter().map(to_proto).collect(),
            before: before.into_iter().map(before_to_proto).collect(),
        }))
    }

    async fn take_back_change(
        &self,
        request: Request<pb::TakeBackChangeRequest>,
    ) -> Result<Response<pb::TakeBackChangeResponse>, Status> {
        let req = request.into_inner();
        if req.before.is_empty() {
            return Err(invalid("before", "at least one Action is required"));
        }
        let before = (req.before.iter())
            .map(parse_before)
            .collect::<Result<Vec<_>, _>>()?;
        let today = parse_date("today", &req.today)?;
        let change = (req.made)
            .map(|made| parse_change(made.change))
            .transpose()?;
        let taken_back = self.zone.take_back_change(&before, change, today).await;
        Ok(Response::new(pb::TakeBackChangeResponse {
            actions: taken_back.map_err(status)?.iter().map(to_proto).collect(),
        }))
    }

    async fn reopen_action(
        &self,
        request: Request<pb::ReopenActionRequest>,
    ) -> Result<Response<pb::ReopenActionResponse>, Status> {
        let id = parse_id(&request.into_inner().id)?;
        let action = self.zone.reopen_action(id).await.map_err(status)?;
        Ok(Response::new(pb::ReopenActionResponse {
            action: Some(to_proto(&action)),
        }))
    }

    async fn add_routine_today(
        &self,
        request: Request<pb::AddRoutineTodayRequest>,
    ) -> Result<Response<pb::AddRoutineTodayResponse>, Status> {
        let req = request.into_inner();
        let routine = RoutineId::from(parse_uuid("routine_id", &req.routine_id)?);
        let id = ActionId::from(parse_uuid("action_id", &req.action_id)?);
        let today = parse_date("today", &req.today)?;
        let priority = parse_priority(req.priority)?;
        let action = self
            .zone
            .add_routine_today(routine, id, today, priority)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::AddRoutineTodayResponse {
            action: Some(to_proto(&action)),
        }))
    }

    async fn plan_routines(
        &self,
        request: Request<pb::PlanRoutinesRequest>,
    ) -> Result<Response<pb::PlanRoutinesResponse>, Status> {
        let today = parse_date("today", &request.into_inner().today)?;
        let actions = self.planning.plan(today).await.map_err(status)?;
        Ok(Response::new(pb::PlanRoutinesResponse {
            actions: actions.iter().map(to_proto).collect(),
        }))
    }
}

fn status(e: FocusError) -> Status {
    match e {
        FocusError::AlreadyExists(_) => Status::already_exists(format!("id: {e}")),
        FocusError::NotFound(_) => Status::not_found(format!("id: {e}")),
        FocusError::ProjectNotFound(_) => Status::not_found(format!("project_id: {e}")),
        FocusError::RoutineNotFound(_) => Status::not_found(format!("routine_id: {e}")),
        FocusError::NeuroBitNotFound(_) => Status::not_found(format!("neurobit_id: {e}")),
        FocusError::PersonNotFound(_) => Status::not_found(format!("person_id: {e}")),
        FocusError::Action(_)
        | FocusError::Routine(_)
        | FocusError::RoutineDayTaken(_)
        | FocusError::Group { .. } => Status::failed_precondition(e.to_string()),
        FocusError::Storage(_) => {
            eprintln!("error: {e}");
            Status::internal("internal error")
        }
    }
}

fn parse_id(raw: &str) -> Result<ActionId, Status> {
    parse_uuid("id", raw).map(ActionId::from)
}

fn parse_change(
    change: Option<pb::change_actions_request::Change>,
) -> Result<SharedChange, Status> {
    use pb::change_actions_request::Change;
    Ok(match change {
        None => return Err(invalid("change", "a change is required")),
        Some(Change::Move(to)) => SharedChange::Move {
            to: parse_date("to", &to.to)?,
            today: parse_date("today", &to.today)?,
        },
        Some(Change::CompleteOn(on)) => SharedChange::Complete {
            on: parse_date("complete_on", &on)?,
        },
        Some(Change::DropOn(on)) => SharedChange::Drop {
            on: parse_date("drop_on", &on)?,
        },
    })
}

fn before_to_proto(before: ActionBefore) -> pb::ActionBefore {
    let mut message = pb::ActionBefore {
        id: Uuid::from(before.id).to_string(),
        star: before.star.map(|place| place as u32),
        ..Default::default()
    };
    match before.was {
        Was::On(day) => message.moved_from = Some(format_date(day)),
        Was::In(ActionState::Open) => {}
        Was::In(ActionState::Done { completed_on }) => {
            message.completed_on = Some(format_date(completed_on));
        }
        Was::In(ActionState::Dropped { dropped_on }) => {
            message.dropped_on = Some(format_date(dropped_on));
        }
    }
    message
}

fn parse_before(before: &pb::ActionBefore) -> Result<ActionBefore, Status> {
    let moved_from = parse_optional_date("moved_from", before.moved_from.as_deref())?;
    let completed_on = parse_optional_date("completed_on", before.completed_on.as_deref())?;
    let dropped_on = parse_optional_date("dropped_on", before.dropped_on.as_deref())?;
    let was = match (moved_from, completed_on, dropped_on) {
        (Some(day), None, None) => Was::On(day),
        (None, None, None) => Was::In(ActionState::Open),
        (None, Some(completed_on), None) => Was::In(ActionState::Done { completed_on }),
        (None, None, Some(dropped_on)) => Was::In(ActionState::Dropped { dropped_on }),
        _ => return Err(invalid("before", "an Action was one of these, not several")),
    };
    Ok(ActionBefore {
        id: ActionId::from(parse_uuid("before", &before.id)?),
        was,
        star: before.star.map(|place| place as usize),
    })
}

fn parse_link(project_id: Option<&str>) -> Result<ActionLink, Status> {
    Ok(match project_id {
        None => ActionLink::None,
        Some(raw) => ActionLink::Project(ProjectId::from(parse_uuid("project_id", raw)?)),
    })
}

fn parse_neurobit(raw: Option<&str>) -> Result<Option<NeuroBitId>, Status> {
    raw.map(|raw| parse_uuid("neurobit_id", raw).map(NeuroBitId::from))
        .transpose()
}

fn parse_time(raw: Option<&str>) -> Result<Option<TimeOfDay>, Status> {
    raw.map(TimeOfDay::parse)
        .transpose()
        .map_err(|e| invalid("time", e))
}

fn parse_optional_date(
    field: &'static str,
    raw: Option<&str>,
) -> Result<Option<NaiveDate>, Status> {
    raw.map(|raw| parse_date(field, raw)).transpose()
}

fn parse_person(raw: Option<&str>) -> Result<Option<PersonId>, Status> {
    raw.map(|raw| parse_uuid("person_id", raw).map(PersonId::from))
        .transpose()
}

fn parse_priority(raw: i32) -> Result<Priority, Status> {
    let priority = pb::Priority::try_from(raw)
        .map_err(|_| invalid("priority", format!("{raw} is not a known Priority")))?;
    Ok(match priority {
        pb::Priority::Unspecified => return Err(invalid("priority", "Priority is required")),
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

fn priority_to_proto(priority: Priority) -> pb::Priority {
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

fn timing_to_proto(timing: Timing) -> pb::Timing {
    match timing {
        Timing::Backlog => pb::Timing::Backlog,
        Timing::Today => pb::Timing::Today,
        Timing::Future => pb::Timing::Future,
    }
}

pub(super) fn to_proto(action: &Action) -> pb::Action {
    pb::Action {
        id: Uuid::from(action.id()).to_string(),
        title: action.title().as_str().to_owned(),
        do_date: format_date(action.do_date()),
        priority: priority_to_proto(action.priority()).into(),
        completed_on: match action.state() {
            ActionState::Done { completed_on } => Some(format_date(completed_on)),
            ActionState::Open | ActionState::Dropped { .. } => None,
        },
        dropped_on: match action.state() {
            ActionState::Dropped { dropped_on } => Some(format_date(dropped_on)),
            ActionState::Open | ActionState::Done { .. } => None,
        },
        project_id: match action.link() {
            ActionLink::Project(project) => Some(Uuid::from(project).to_string()),
            ActionLink::None | ActionLink::Routine(_) => None,
        },
        routine_id: match action.link() {
            ActionLink::Routine(routine) => Some(Uuid::from(routine).to_string()),
            ActionLink::None | ActionLink::Project(_) => None,
        },
        neurobit_id: action.neurobit().map(|bit| Uuid::from(bit).to_string()),
        topic_ids: topic_ids(action.topics()),
        note: action.note().to_owned(),
        person_id: action.person().map(|person| Uuid::from(person).to_string()),
        waiting_since: action.waiting_since().map(format_date),
        deadline: action.deadline().map(format_date),
        time: action.time().map(|t| t.to_string()),
        passed_days: action
            .passed_days()
            .iter()
            .copied()
            .map(format_date)
            .collect(),
    }
}
