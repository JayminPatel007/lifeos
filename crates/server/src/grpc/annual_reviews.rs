use domain::{AnnualReflection, AnnualReview, ReflectionText, Year, YearRollup};
use proto::lifeos::v1 as pb;
use tonic::Status;
use uuid::Uuid;

use super::duo_cycles::{cycle_to_proto, review_to_proto as cycle_review_to_proto};
use super::notables::kind_to_proto;
use super::trackers::summary_to_proto;
use super::{format_date, invalid};
use crate::app::annual_reviews::{AnnualReviews, AnnualReviewsError};
use crate::db::actions::PgActions;
use crate::db::alignment::PgGoals;
use crate::db::annual_reviews::PgAnnualReviews;
use crate::db::duo_cycle_reviews::PgDuoCycleReviews;
use crate::db::duo_cycles::PgDuoCycles;
use crate::db::notables::PgNotables;
use crate::db::trackers::{PgTrackerEntries, PgTrackers};
use crate::db::weekly_reviews::PgWeeklyReviews;

pub type Zone = AnnualReviews<
    PgAnnualReviews,
    PgActions,
    PgGoals,
    PgDuoCycles,
    PgDuoCycleReviews,
    PgWeeklyReviews,
    PgNotables,
    PgTrackers,
    PgTrackerEntries,
>;

/// The annual review RPCs of `CycleService`. Each takes the request message
/// and returns the response message, and `Cycles` hands these two RPCs to it.
pub struct AnnualReviewRpcs {
    zone: Zone,
}

impl AnnualReviewRpcs {
    pub fn new(zone: Zone) -> Self {
        AnnualReviewRpcs { zone }
    }

    pub async fn get(
        &self,
        req: pb::GetAnnualReviewRequest,
    ) -> Result<pb::GetAnnualReviewResponse, Status> {
        let year = parse_year(req.year)?;
        let (review, rollup) = self.zone.get(year).await.map_err(status)?;
        Ok(pb::GetAnnualReviewResponse {
            annual_review: Some(review_to_proto(&review)),
            rollup: Some(rollup_to_proto(&rollup)),
        })
    }

    pub async fn save(
        &self,
        req: pb::SaveAnnualReviewRequest,
    ) -> Result<pb::SaveAnnualReviewResponse, Status> {
        let year = parse_year(req.year)?;
        let text = |field, raw: &str| ReflectionText::parse(raw).map_err(|e| invalid(field, e));
        let reflection = AnnualReflection {
            highlights: text("highlights", &req.highlights)?,
            lessons: text("lessons", &req.lessons)?,
            next_focus: text("next_focus", &req.next_focus)?,
        };
        let review = self
            .zone
            .save(year, reflection, req.completed, req.expected_version)
            .await
            .map_err(status)?;
        Ok(pb::SaveAnnualReviewResponse {
            annual_review: Some(review_to_proto(&review)),
        })
    }
}

/// Only the domain's whole years. `AnnualReview::empty` narrows them to the
/// years a review can have.
fn parse_year(raw: i32) -> Result<Year, Status> {
    Year::new(raw).map_err(|e| invalid("year", e))
}

/// A change to a complete review depends on the stored review, not on the
/// request alone, so it is FAILED_PRECONDITION.
fn status(e: AnnualReviewsError) -> Status {
    match e {
        AnnualReviewsError::AnnualReview(domain::AnnualReviewError::YearOutOfRange { .. }) => {
            invalid("year", e)
        }
        AnnualReviewsError::AnnualReview(domain::AnnualReviewError::Completed) => {
            Status::failed_precondition(e.to_string())
        }
        AnnualReviewsError::Stale(_) => Status::aborted(format!("expected_version: {e}")),
        AnnualReviewsError::Storage(_) => {
            eprintln!("error: {e}");
            Status::internal("internal error")
        }
    }
}

fn review_to_proto(review: &AnnualReview) -> pb::AnnualReview {
    let reflection = review.reflection();
    pb::AnnualReview {
        year: review.year().get(),
        highlights: reflection.highlights.as_str().to_owned(),
        lessons: reflection.lessons.as_str().to_owned(),
        next_focus: reflection.next_focus.as_str().to_owned(),
        completed: review.completed(),
        version: review.version(),
    }
}

fn rollup_to_proto(rollup: &YearRollup) -> pb::YearRollup {
    pb::YearRollup {
        actions_completed: rollup.actions_completed,
        goals_completed: rollup
            .goals_completed
            .iter()
            .map(|g| pb::CompletedGoal {
                id: Uuid::from(g.id()).to_string(),
                title: g.title().as_str().to_owned(),
                target: format_date(g.target()),
            })
            .collect(),
        goals_dropped: rollup
            .goals_dropped
            .iter()
            .map(|g| pb::YearDroppedGoal {
                id: Uuid::from(g.id()).to_string(),
                title: g.title().as_str().to_owned(),
                target: format_date(g.target()),
                dropped_on: g.dropped_on().map(format_date),
            })
            .collect(),
        duo_cycles: rollup
            .duo_cycles
            .iter()
            .map(|of_year| pb::YearDuoCycle {
                duo_cycle: Some(cycle_to_proto(&of_year.cycle)),
                achieved: of_year.achieved.into(),
                review: of_year.review.as_ref().map(cycle_review_to_proto),
            })
            .collect(),
        weekly_reviews_completed: rollup.weekly_reviews_completed,
        weeks: rollup.weeks,
        weeks_since: rollup.weeks_since.map(|week| format_date(week.monday())),
        notables_by_kind: rollup
            .notables_by_kind
            .iter()
            .map(|(kind, count)| pb::NotableCount {
                kind: kind_to_proto(*kind).into(),
                count: *count,
            })
            .collect(),
        trackers: rollup
            .trackers
            .iter()
            .map(|t| pb::TrackerYear {
                summary: Some(summary_to_proto(&t.summary)),
                months: t
                    .months
                    .iter()
                    .map(|month| {
                        let summary = summary_to_proto(&month.summary);
                        pb::MonthAverage {
                            average: month.average.map(|a| a.to_string()),
                            days_recorded: summary.days_recorded,
                            yes_days: summary.yes_days,
                        }
                    })
                    .collect(),
            })
            .collect(),
    }
}
