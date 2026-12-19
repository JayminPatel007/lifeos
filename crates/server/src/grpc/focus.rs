use chrono::NaiveDate;
use domain::{ActionId, ActionState, Priority, Timing, Title};
use proto::lifeos::v1 as pb;
use proto::lifeos::v1::focus_service_server::FocusService;
use tonic::{Request, Response, Status};
use uuid::Uuid;

use crate::app::focus::{FocusError, FocusZone};
use crate::db::actions::PgActions;

/// Parses requests into domain values, calls `FocusZone`, and maps the
/// results back to proto messages and status codes.
pub struct Focus {
    zone: FocusZone<PgActions>,
}

impl Focus {
    pub fn new(zone: FocusZone<PgActions>) -> Self {
        Focus { zone }
    }
}

#[tonic::async_trait]
impl FocusService for Focus {
    async fn create_action(
        &self,
        request: Request<pb::CreateActionRequest>,
    ) -> Result<Response<pb::CreateActionResponse>, Status> {
        let req = request.into_inner();
        let id = Uuid::parse_str(&req.id)
            .map_err(|_| invalid("id", format!("{:?} is not a UUID", req.id)))?;
        let title = Title::parse(&req.title).map_err(|e| invalid("title", e))?;
        let do_date = parse_date("do_date", &req.do_date)?;
        let priority = parse_priority(req.priority)?;
        let action = self
            .zone
            .create_action(ActionId::from(id), title, do_date, priority)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::CreateActionResponse {
            action: Some(to_proto(&action)),
        }))
    }

    async fn list_focus(
        &self,
        request: Request<pb::ListFocusRequest>,
    ) -> Result<Response<pb::ListFocusResponse>, Status> {
        let today = parse_date("today", &request.into_inner().today)?;
        let view = self.zone.list_focus(today).await.map_err(status)?;
        Ok(Response::new(pb::ListFocusResponse {
            open: view
                .open
                .iter()
                .map(|(action, timing)| pb::FocusAction {
                    action: Some(to_proto(action)),
                    timing: timing_to_proto(*timing).into(),
                })
                .collect(),
            completed_today: view.completed_today.iter().map(to_proto).collect(),
        }))
    }
}

/// `INVALID_ARGUMENT` whose message starts with the request field's name.
fn invalid(field: &str, reason: impl std::fmt::Display) -> Status {
    Status::invalid_argument(format!("{field}: {reason}"))
}

fn status(e: FocusError) -> Status {
    match e {
        FocusError::AlreadyExists(_) => Status::already_exists(format!("id: {e}")),
        FocusError::Storage(_) => {
            eprintln!("error: {e}");
            Status::internal("internal error")
        }
    }
}

/// Accepts exactly `YYYY-MM-DD`, the form the server writes.
fn parse_date(field: &str, raw: &str) -> Result<NaiveDate, Status> {
    let shaped = raw.len() == 10
        && raw.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        });
    shaped
        .then(|| NaiveDate::parse_from_str(raw, "%Y-%m-%d").ok())
        .flatten()
        .ok_or_else(|| invalid(field, format!("{raw:?} is not a date in YYYY-MM-DD form")))
}

fn format_date(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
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

fn to_proto(action: &domain::Action) -> pb::Action {
    pb::Action {
        id: Uuid::from(action.id()).to_string(),
        title: action.title().as_str().to_owned(),
        do_date: format_date(action.do_date()),
        priority: priority_to_proto(action.priority()).into(),
        completed_on: match action.state() {
            ActionState::Open => None,
            ActionState::Done { completed_on } => Some(format_date(completed_on)),
        },
    }
}
