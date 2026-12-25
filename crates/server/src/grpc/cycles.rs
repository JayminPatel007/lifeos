use domain::{ActionId, DailyEntry, DailyEntryError};
use proto::lifeos::v1 as pb;
use proto::lifeos::v1::cycle_service_server::CycleService;
use tonic::{Request, Response, Status};
use uuid::Uuid;

use super::annual_reviews::AnnualReviewRpcs;
use super::duo_cycles::DuoCycleRpcs;
use super::trackers::TrackerRpcs;
use super::weekly_reviews::WeeklyReviewRpcs;
use super::{format_date, invalid, parse_date, parse_uuid};
use crate::app::cycles::{CyclesError, CyclesZone};
use crate::db::actions::PgActions;
use crate::db::cycles::PgDailyEntries;

type Zone = CyclesZone<PgActions, PgDailyEntries>;

pub struct Cycles {
    zone: Zone,
    duo: DuoCycleRpcs,
    weekly: WeeklyReviewRpcs,
    annual: AnnualReviewRpcs,
    trackers: TrackerRpcs,
}

impl Cycles {
    pub fn new(
        zone: Zone,
        duo: DuoCycleRpcs,
        weekly: WeeklyReviewRpcs,
        annual: AnnualReviewRpcs,
        trackers: TrackerRpcs,
    ) -> Self {
        Cycles {
            zone,
            duo,
            weekly,
            annual,
            trackers,
        }
    }
}

#[tonic::async_trait]
impl CycleService for Cycles {
    async fn get_daily_entry(
        &self,
        request: Request<pb::GetDailyEntryRequest>,
    ) -> Result<Response<pb::GetDailyEntryResponse>, Status> {
        let date = parse_date("date", &request.into_inner().date)?;
        let entry = self.zone.daily_entry(date).await.map_err(status)?;
        Ok(Response::new(pb::GetDailyEntryResponse {
            daily_entry: Some(entry_to_proto(&entry)),
        }))
    }

    async fn save_daily_entry(
        &self,
        request: Request<pb::SaveDailyEntryRequest>,
    ) -> Result<Response<pb::SaveDailyEntryResponse>, Status> {
        let req = request.into_inner();
        let date = parse_date("date", &req.date)?;
        let success = req
            .success_ids
            .iter()
            .map(|raw| parse_uuid("success_ids", raw).map(ActionId::from))
            .collect::<Result<Vec<_>, _>>()?;
        let entry = self
            .zone
            .save_daily_entry(date, &success, &req.reflection, req.expected_version)
            .await
            .map_err(status)?;
        Ok(Response::new(pb::SaveDailyEntryResponse {
            daily_entry: Some(entry_to_proto(&entry)),
        }))
    }

    async fn create_duo_cycle(
        &self,
        request: Request<pb::CreateDuoCycleRequest>,
    ) -> Result<Response<pb::CreateDuoCycleResponse>, Status> {
        self.duo
            .create(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn save_duo_cycle(
        &self,
        request: Request<pb::SaveDuoCycleRequest>,
    ) -> Result<Response<pb::SaveDuoCycleResponse>, Status> {
        self.duo.save(request.into_inner()).await.map(Response::new)
    }

    async fn remove_duo_cycle(
        &self,
        request: Request<pb::RemoveDuoCycleRequest>,
    ) -> Result<Response<pb::RemoveDuoCycleResponse>, Status> {
        self.duo
            .remove(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn list_duo_cycles(
        &self,
        request: Request<pb::ListDuoCyclesRequest>,
    ) -> Result<Response<pb::ListDuoCyclesResponse>, Status> {
        self.duo.list(request.into_inner()).await.map(Response::new)
    }

    async fn save_duo_cycle_review(
        &self,
        request: Request<pb::SaveDuoCycleReviewRequest>,
    ) -> Result<Response<pb::SaveDuoCycleReviewResponse>, Status> {
        self.duo
            .save_review(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn current_duo_cycle(
        &self,
        request: Request<pb::CurrentDuoCycleRequest>,
    ) -> Result<Response<pb::CurrentDuoCycleResponse>, Status> {
        self.duo
            .current(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn get_weekly_review(
        &self,
        request: Request<pb::GetWeeklyReviewRequest>,
    ) -> Result<Response<pb::GetWeeklyReviewResponse>, Status> {
        self.weekly
            .get(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn save_weekly_review(
        &self,
        request: Request<pb::SaveWeeklyReviewRequest>,
    ) -> Result<Response<pb::SaveWeeklyReviewResponse>, Status> {
        self.weekly
            .save(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn get_annual_review(
        &self,
        request: Request<pb::GetAnnualReviewRequest>,
    ) -> Result<Response<pb::GetAnnualReviewResponse>, Status> {
        self.annual
            .get(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn save_annual_review(
        &self,
        request: Request<pb::SaveAnnualReviewRequest>,
    ) -> Result<Response<pb::SaveAnnualReviewResponse>, Status> {
        self.annual
            .save(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn define_tracker(
        &self,
        request: Request<pb::DefineTrackerRequest>,
    ) -> Result<Response<pb::DefineTrackerResponse>, Status> {
        self.trackers
            .define(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn save_tracker(
        &self,
        request: Request<pb::SaveTrackerRequest>,
    ) -> Result<Response<pb::SaveTrackerResponse>, Status> {
        self.trackers
            .save(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn list_trackers(
        &self,
        request: Request<pb::ListTrackersRequest>,
    ) -> Result<Response<pb::ListTrackersResponse>, Status> {
        self.trackers
            .list(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn record_value(
        &self,
        request: Request<pb::RecordValueRequest>,
    ) -> Result<Response<pb::RecordValueResponse>, Status> {
        self.trackers
            .record(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn clear_value(
        &self,
        request: Request<pb::ClearValueRequest>,
    ) -> Result<Response<pb::ClearValueResponse>, Status> {
        self.trackers
            .clear(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn list_values(
        &self,
        request: Request<pb::ListValuesRequest>,
    ) -> Result<Response<pb::ListValuesResponse>, Status> {
        self.trackers
            .values(request.into_inner())
            .await
            .map(Response::new)
    }

    async fn summarize_trackers(
        &self,
        request: Request<pb::SummarizeTrackersRequest>,
    ) -> Result<Response<pb::SummarizeTrackersResponse>, Status> {
        self.trackers
            .summarize(request.into_inner())
            .await
            .map(Response::new)
    }
}

/// A wrong day or a dropped Action depends on what is stored, not on the
/// request alone, so it is FAILED_PRECONDITION. Too many stars is wrong in any state.
fn status(e: CyclesError) -> Status {
    match e {
        CyclesError::ActionNotFound(_) => Status::not_found(format!("success_ids: {e}")),
        CyclesError::DailyEntry(DailyEntryError::WrongDay { .. } | DailyEntryError::Dropped(_)) => {
            Status::failed_precondition(format!("success_ids: {e}"))
        }
        CyclesError::DailyEntry(DailyEntryError::TooMany | DailyEntryError::Repeated(_)) => {
            invalid("success_ids", e)
        }
        CyclesError::StaleDailyEntry(_) => Status::aborted(format!("expected_version: {e}")),
        CyclesError::Storage(_) => {
            eprintln!("error: {e}");
            Status::internal("internal error")
        }
    }
}

fn entry_to_proto(entry: &DailyEntry) -> pb::DailyEntry {
    pb::DailyEntry {
        date: format_date(entry.date()),
        success_ids: entry
            .success()
            .iter()
            .map(|id| Uuid::from(*id).to_string())
            .collect(),
        reflection: entry.reflection().to_owned(),
        version: entry.version(),
    }
}
