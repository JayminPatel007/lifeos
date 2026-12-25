use domain::{
    DuoCycle, DuoCycleError, DuoCycleId, DuoCycleReview, DuoPriority, GoalId, ReflectionText,
    Title, WeekStart,
};
use proto::lifeos::v1 as pb;
use tonic::Status;
use uuid::Uuid;

use super::{format_date, invalid, parse_date, parse_uuid};
use crate::app::duo_cycles::{DuoCycles, DuoCyclesError};
use crate::db::duo_cycle_reviews::PgDuoCycleReviews;
use crate::db::duo_cycles::PgDuoCycles;

type Zone = DuoCycles<PgDuoCycles, PgDuoCycleReviews>;

/// The DuoCycle RPCs of `CycleService`. Each takes the request message and
/// returns the response message, and `Cycles` hands these RPCs to it.
pub struct DuoCycleRpcs {
    zone: Zone,
}

impl DuoCycleRpcs {
    pub fn new(zone: Zone) -> Self {
        DuoCycleRpcs { zone }
    }

    pub async fn create(
        &self,
        req: pb::CreateDuoCycleRequest,
    ) -> Result<pb::CreateDuoCycleResponse, Status> {
        let id = parse_uuid("id", &req.id)?;
        let start = parse_start(&req.start)?;
        let priorities = parse_priorities(req.priorities)?;
        let cycle = self
            .zone
            .create(DuoCycleId::from(id), start, priorities)
            .await
            .map_err(status)?;
        Ok(pb::CreateDuoCycleResponse {
            duo_cycle: Some(cycle_to_proto(&cycle)),
        })
    }

    pub async fn save(
        &self,
        req: pb::SaveDuoCycleRequest,
    ) -> Result<pb::SaveDuoCycleResponse, Status> {
        let id = parse_uuid("id", &req.id)?;
        let start = req.start.as_deref().map(parse_start).transpose()?;
        let priorities = parse_priorities(req.priorities)?;
        let today = parse_date("today", &req.today)?;
        let cycle = self
            .zone
            .save(id.into(), start, priorities, today, req.expected_version)
            .await
            .map_err(status)?;
        Ok(pb::SaveDuoCycleResponse {
            duo_cycle: Some(cycle_to_proto(&cycle)),
        })
    }

    pub async fn remove(
        &self,
        req: pb::RemoveDuoCycleRequest,
    ) -> Result<pb::RemoveDuoCycleResponse, Status> {
        let id = parse_uuid("id", &req.id)?;
        let today = parse_date("today", &req.today)?;
        self.zone
            .remove(id.into(), today, req.expected_version)
            .await
            .map_err(status)?;
        Ok(pb::RemoveDuoCycleResponse {})
    }

    pub async fn list(
        &self,
        _: pb::ListDuoCyclesRequest,
    ) -> Result<pb::ListDuoCyclesResponse, Status> {
        let (cycles, reviews) = self.zone.list().await.map_err(status)?;
        Ok(pb::ListDuoCyclesResponse {
            duo_cycles: cycles.iter().map(cycle_to_proto).collect(),
            reviews: reviews.iter().map(review_to_proto).collect(),
        })
    }

    pub async fn save_review(
        &self,
        req: pb::SaveDuoCycleReviewRequest,
    ) -> Result<pb::SaveDuoCycleReviewResponse, Status> {
        let id = parse_uuid("duo_cycle_id", &req.duo_cycle_id)?;
        let notes = ReflectionText::parse(&req.notes).map_err(|e| invalid("notes", e))?;
        let today = parse_date("today", &req.today)?;
        let review = self
            .zone
            .save_review(id.into(), notes, req.completed, today, req.expected_version)
            .await
            .map_err(status)?;
        Ok(pb::SaveDuoCycleReviewResponse {
            review: Some(review_to_proto(&review)),
        })
    }

    pub async fn current(
        &self,
        req: pb::CurrentDuoCycleRequest,
    ) -> Result<pb::CurrentDuoCycleResponse, Status> {
        let today = parse_date("today", &req.today)?;
        let current = self.zone.current(today).await.map_err(status)?;
        Ok(match current {
            Some((cycle, week)) => pb::CurrentDuoCycleResponse {
                duo_cycle: Some(cycle_to_proto(&cycle)),
                week: week.into(),
            },
            None => pb::CurrentDuoCycleResponse::default(),
        })
    }
}

fn parse_start(raw: &str) -> Result<WeekStart, Status> {
    WeekStart::parse(parse_date("start", raw)?).map_err(|e| invalid("start", e))
}

fn parse_priorities(raw: Vec<pb::DuoPriority>) -> Result<Vec<DuoPriority>, Status> {
    raw.into_iter()
        .map(|p| {
            Ok(DuoPriority {
                title: Title::parse(&p.title).map_err(|e| invalid("priorities", e))?,
                goal: match p.goal_id {
                    Some(goal) => Some(GoalId::from(parse_uuid("priorities", &goal)?)),
                    None => None,
                },
                achieved: p.achieved,
            })
        })
        .collect()
}

fn status(e: DuoCyclesError) -> Status {
    match e {
        DuoCyclesError::AlreadyExists(_) => Status::already_exists(format!("id: {e}")),
        DuoCyclesError::NotFound(_) => Status::not_found(format!("id: {e}")),
        DuoCyclesError::Overlaps(_) => Status::failed_precondition(format!("start: {e}")),
        DuoCyclesError::GoalNotFound => Status::not_found(format!("priorities: {e}")),
        DuoCyclesError::DuoCycle(DuoCycleError::Empty | DuoCycleError::TooMany) => {
            invalid("priorities", e)
        }
        DuoCyclesError::DuoCycle(DuoCycleError::Locked | DuoCycleError::IndexOutOfRange { .. }) => {
            Status::failed_precondition(format!("priorities: {e}"))
        }
        DuoCyclesError::DuoCycle(DuoCycleError::Begun) => {
            Status::failed_precondition(format!("start: {e}"))
        }
        DuoCyclesError::DuoCycle(DuoCycleError::NotOver) | DuoCyclesError::Review(_) => {
            Status::failed_precondition(e.to_string())
        }
        DuoCyclesError::Stale(_) | DuoCyclesError::StaleReview(_) => {
            Status::aborted(format!("expected_version: {e}"))
        }
        DuoCyclesError::Storage(_) => {
            eprintln!("error: {e}");
            Status::internal("internal error")
        }
    }
}

pub(super) fn review_to_proto(review: &DuoCycleReview) -> pb::DuoCycleReview {
    pb::DuoCycleReview {
        duo_cycle_id: Uuid::from(review.cycle()).to_string(),
        notes: review.notes().as_str().to_owned(),
        completed: review.completed(),
        version: review.version(),
    }
}

pub(super) fn cycle_to_proto(cycle: &DuoCycle) -> pb::DuoCycle {
    pb::DuoCycle {
        id: Uuid::from(cycle.id()).to_string(),
        start: format_date(cycle.start().monday()),
        priorities: cycle
            .priorities()
            .iter()
            .map(|p| pb::DuoPriority {
                title: p.title.as_str().to_owned(),
                goal_id: p.goal.map(|g| Uuid::from(g).to_string()),
                achieved: p.achieved,
            })
            .collect(),
        version: cycle.version(),
    }
}
