use std::collections::BTreeSet;

use domain::{ReviewStep, Title, WeekRollup, WeekStart, WeeklyReview};
use proto::lifeos::v1 as pb;
use tonic::Status;
use uuid::Uuid;

use super::trackers::{entry_to_proto, summary_to_proto};
use super::{format_date, invalid, parse_date};
use crate::app::weekly_reviews::{WeeklyReviews, WeeklyReviewsError};
use crate::db::actions::PgActions;
use crate::db::alignment::{PgAspirations, PgGoals, PgProjects};
use crate::db::cycles::PgDailyEntries;
use crate::db::duo_cycles::PgDuoCycles;
use crate::db::trackers::{PgTrackerEntries, PgTrackers};
use crate::db::weekly_reviews::PgWeeklyReviews;

pub type Zone = WeeklyReviews<
    PgWeeklyReviews,
    PgDailyEntries,
    PgActions,
    PgAspirations,
    PgGoals,
    PgProjects,
    PgDuoCycles,
    PgTrackers,
    PgTrackerEntries,
>;

/// The weekly review RPCs of `CycleService`. Each takes the request message
/// and returns the response message, and `Cycles` hands these two RPCs to it.
pub struct WeeklyReviewRpcs {
    zone: Zone,
}

impl WeeklyReviewRpcs {
    pub fn new(zone: Zone) -> Self {
        WeeklyReviewRpcs { zone }
    }

    pub async fn get(
        &self,
        req: pb::GetWeeklyReviewRequest,
    ) -> Result<pb::GetWeeklyReviewResponse, Status> {
        let week = parse_week(&req.week)?;
        let (review, rollup) = self.zone.get(week).await.map_err(status)?;
        Ok(pb::GetWeeklyReviewResponse {
            weekly_review: Some(review_to_proto(&review)),
            rollup: Some(rollup_to_proto(&rollup)),
        })
    }

    pub async fn save(
        &self,
        req: pb::SaveWeeklyReviewRequest,
    ) -> Result<pb::SaveWeeklyReviewResponse, Status> {
        let week = parse_week(&req.week)?;
        let done_steps = req
            .done_steps
            .into_iter()
            .map(parse_step)
            .collect::<Result<BTreeSet<_>, _>>()?;
        let review = self
            .zone
            .save(
                week,
                done_steps,
                &req.notes,
                req.completed,
                req.expected_version,
            )
            .await
            .map_err(status)?;
        Ok(pb::SaveWeeklyReviewResponse {
            weekly_review: Some(review_to_proto(&review)),
        })
    }
}

fn parse_week(raw: &str) -> Result<WeekStart, Status> {
    WeekStart::parse(parse_date("week", raw)?).map_err(|e| invalid("week", e))
}

fn parse_step(raw: i32) -> Result<ReviewStep, Status> {
    let step = pb::ReviewStep::try_from(raw)
        .map_err(|_| invalid("done_steps", format!("{raw} is not a known ReviewStep")))?;
    Ok(match step {
        pb::ReviewStep::Unspecified => {
            return Err(invalid("done_steps", "a ReviewStep is required"));
        }
        pb::ReviewStep::Pillars => ReviewStep::Pillars,
        pb::ReviewStep::AspirationsWithoutGoal => ReviewStep::AspirationsWithoutGoal,
        pb::ReviewStep::StalledProjects => ReviewStep::StalledProjects,
        pb::ReviewStep::DuoCyclePriorities => ReviewStep::DuoCyclePriorities,
        pb::ReviewStep::PlanNextWeek => ReviewStep::PlanNextWeek,
    })
}

fn step_to_proto(step: ReviewStep) -> pb::ReviewStep {
    match step {
        ReviewStep::Pillars => pb::ReviewStep::Pillars,
        ReviewStep::AspirationsWithoutGoal => pb::ReviewStep::AspirationsWithoutGoal,
        ReviewStep::StalledProjects => pb::ReviewStep::StalledProjects,
        ReviewStep::DuoCyclePriorities => pb::ReviewStep::DuoCyclePriorities,
        ReviewStep::PlanNextWeek => pb::ReviewStep::PlanNextWeek,
    }
}

/// A change to a complete review depends on the stored review, not on the
/// request alone, so it is FAILED_PRECONDITION.
fn status(e: WeeklyReviewsError) -> Status {
    match e {
        WeeklyReviewsError::WeeklyReview(_) => Status::failed_precondition(e.to_string()),
        WeeklyReviewsError::Stale(_) => Status::aborted(format!("expected_version: {e}")),
        WeeklyReviewsError::Storage(_) => {
            eprintln!("error: {e}");
            Status::internal("internal error")
        }
    }
}

fn review_to_proto(review: &WeeklyReview) -> pb::WeeklyReview {
    pb::WeeklyReview {
        week: format_date(review.week().monday()),
        done_steps: review
            .done_steps()
            .iter()
            .map(|step| step_to_proto(*step).into())
            .collect(),
        notes: review.notes().to_owned(),
        completed: review.completed(),
        version: review.version(),
    }
}

fn item(id: impl Into<Uuid>, title: &Title) -> pb::RollupItem {
    pb::RollupItem {
        id: id.into().to_string(),
        title: title.as_str().to_owned(),
    }
}

fn rollup_to_proto(rollup: &WeekRollup) -> pb::WeekRollup {
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    pb::WeekRollup {
        days: rollup
            .days
            .iter()
            .map(|day| pb::DayRollup {
                date: format_date(day.date),
                completed: day.completed,
                success: day
                    .success
                    .iter()
                    .map(|s| pb::StarredAction {
                        id: Uuid::from(s.id).to_string(),
                        title: s.title.as_str().to_owned(),
                        done: s.done,
                    })
                    .collect(),
                reflection: day.reflection.clone(),
                values: day.values.iter().map(entry_to_proto).collect(),
            })
            .collect(),
        aspirations_without_goal: count(rollup.aspirations_without_goal.len()),
        stalled_projects: count(rollup.stalled_projects.len()),
        duo_cycle_id: rollup.duo_cycle.map(|(id, _)| Uuid::from(id).to_string()),
        duo_cycle_week: rollup.duo_cycle.map_or(0, |(_, week)| week.into()),
        trackers: rollup.trackers.iter().map(summary_to_proto).collect(),
        unserved_aspirations: (rollup.aspirations_without_goal.iter())
            .map(|(id, title)| item(*id, title))
            .collect(),
        projects_without_action: (rollup.stalled_projects.iter())
            .map(|(id, title)| item(*id, title))
            .collect(),
    }
}
