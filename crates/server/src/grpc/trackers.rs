use std::ops::RangeInclusive;

use chrono::NaiveDate;
use domain::{
    Decimal, Decimals, ScaleValue, TrackedValue, Tracker, TrackerEntry, TrackerError, TrackerId,
    TrackerKind, TrackerName, TrackerRevision, TrackerSummary, TrackerTally, Unit,
};
use proto::lifeos::v1 as pb;
use proto::lifeos::v1::tracked_value::Value;
use proto::lifeos::v1::tracker_kind::Kind;
use tonic::Status;
use uuid::Uuid;

use super::{format_date, invalid, parse_date, parse_uuid};
use crate::app::trackers::{Trackers, TrackersError};
use crate::db::trackers::{PgTrackerEntries, PgTrackers};

type Zone = Trackers<PgTrackers, PgTrackerEntries>;

/// The most days one `ListValues` or `SummarizeTrackers` reads: a leap year.
const MAX_LISTED_DAYS: i64 = 366;

/// The Tracker RPCs of `CycleService`. Each takes the request message and
/// returns the response message, and `Cycles` hands these RPCs to it.
pub struct TrackerRpcs {
    zone: Zone,
}

impl TrackerRpcs {
    pub fn new(zone: Zone) -> Self {
        TrackerRpcs { zone }
    }

    pub async fn define(
        &self,
        req: pb::DefineTrackerRequest,
    ) -> Result<pb::DefineTrackerResponse, Status> {
        let id = TrackerId::from(parse_uuid("id", &req.id)?);
        let name = parse_name(&req.name)?;
        let kind = parse_kind(req.kind)?;
        let tracker = self
            .zone
            .define(id, name, kind)
            .await
            .map_err(|e| status(e, "id"))?;
        Ok(pb::DefineTrackerResponse {
            tracker: Some(to_proto(&tracker)),
        })
    }

    pub async fn save(
        &self,
        req: pb::SaveTrackerRequest,
    ) -> Result<pb::SaveTrackerResponse, Status> {
        let id = TrackerId::from(parse_uuid("id", &req.id)?);
        let revision = TrackerRevision {
            name: parse_name(&req.name)?,
            archived: req.archived,
            position: req.position,
        };
        let tracker = self
            .zone
            .save(id, revision, req.expected_version)
            .await
            .map_err(|e| status(e, "id"))?;
        Ok(pb::SaveTrackerResponse {
            tracker: Some(to_proto(&tracker)),
        })
    }

    pub async fn list(
        &self,
        _req: pb::ListTrackersRequest,
    ) -> Result<pb::ListTrackersResponse, Status> {
        let lineup = self.zone.list().await.map_err(|e| status(e, "id"))?;
        Ok(pb::ListTrackersResponse {
            trackers: lineup.trackers().iter().map(to_proto).collect(),
        })
    }

    pub async fn record(
        &self,
        req: pb::RecordValueRequest,
    ) -> Result<pb::RecordValueResponse, Status> {
        let tracker = TrackerId::from(parse_uuid("tracker_id", &req.tracker_id)?);
        let on = parse_date("on", &req.on)?;
        let value = parse_value(req.value)?;
        let today = parse_date("today", &req.today)?;
        let recorded = self
            .zone
            .record(tracker, on, value, today)
            .await
            .map_err(|e| status(e, "tracker_id"))?;
        Ok(pb::RecordValueResponse {
            entry: Some(entry_to_proto(recorded.entry())),
            replaced_value: recorded.replaced().map(value_to_proto),
        })
    }

    pub async fn clear(
        &self,
        req: pb::ClearValueRequest,
    ) -> Result<pb::ClearValueResponse, Status> {
        let tracker = TrackerId::from(parse_uuid("tracker_id", &req.tracker_id)?);
        let on = parse_date("on", &req.on)?;
        self.zone
            .clear(tracker, on)
            .await
            .map_err(|e| status(e, "tracker_id"))?;
        Ok(pb::ClearValueResponse {})
    }

    pub async fn values(
        &self,
        req: pb::ListValuesRequest,
    ) -> Result<pb::ListValuesResponse, Status> {
        let days = parse_days(&req.from, &req.to)?;
        let entries = self.zone.values(days).await.map_err(|e| status(e, "id"))?;
        Ok(pb::ListValuesResponse {
            entries: entries.iter().map(entry_to_proto).collect(),
        })
    }

    pub async fn summarize(
        &self,
        req: pb::SummarizeTrackersRequest,
    ) -> Result<pb::SummarizeTrackersResponse, Status> {
        let days = parse_days(&req.from, &req.to)?;
        let latest = self.zone.latest(*days.end()).await;
        let latest = latest.map_err(|e| status(e, "id"))?;
        let summaries = self.zone.summaries(days).await;
        let summaries = summaries.map_err(|e| status(e, "id"))?;
        Ok(pb::SummarizeTrackersResponse {
            trackers: summaries.iter().map(summary_to_proto).collect(),
            latest: latest.iter().map(entry_to_proto).collect(),
        })
    }
}

fn parse_days(from: &str, to: &str) -> Result<RangeInclusive<NaiveDate>, Status> {
    let from = parse_date("from", from)?;
    let to = parse_date("to", to)?;
    if to < from {
        return Err(invalid("to", format!("{to} is before {from}")));
    }
    if (to - from).num_days() >= MAX_LISTED_DAYS {
        return Err(invalid(
            "to",
            format!("a list covers at most {MAX_LISTED_DAYS} days"),
        ));
    }
    Ok(from..=to)
}

fn parse_name(raw: &str) -> Result<TrackerName, Status> {
    TrackerName::parse(raw).map_err(|e| invalid("name", e))
}

fn parse_kind(raw: Option<pb::TrackerKind>) -> Result<TrackerKind, Status> {
    let kind = raw
        .and_then(|k| k.kind)
        .ok_or_else(|| invalid("kind", "a kind is required"))?;
    Ok(match kind {
        Kind::Number(number) => TrackerKind::Number {
            unit: Unit::parse(&number.unit).map_err(|e| invalid("kind", e))?,
            decimals: Decimals::new(number.decimals).map_err(|e| invalid("kind", e))?,
        },
        Kind::Scale(_) => TrackerKind::Scale,
        Kind::YesNo(_) => TrackerKind::YesNo,
    })
}

fn parse_value(raw: Option<pb::TrackedValue>) -> Result<TrackedValue, Status> {
    let value = raw
        .and_then(|v| v.value)
        .ok_or_else(|| invalid("value", "a value is required"))?;
    Ok(match value {
        Value::Number(text) => {
            TrackedValue::Number(Decimal::parse(&text).map_err(|e| invalid("value", e))?)
        }
        Value::Scale(point) => {
            TrackedValue::Scale(ScaleValue::new(point).map_err(|e| invalid("value", e))?)
        }
        Value::YesNo(yes) => TrackedValue::YesNo(yes),
    })
}

/// A full lineup, a position past the end, or an archived Tracker depend on
/// the stored Trackers, not on the request alone, so they are
/// FAILED_PRECONDITION. `id_field` names the request's Tracker id.
fn status(e: TrackersError, id_field: &str) -> Status {
    let TrackersError::Tracker(error) = &e else {
        eprintln!("error: {e}");
        return Status::internal("internal error");
    };
    match error {
        TrackerError::NotFound(_) => Status::not_found(format!("{id_field}: {e}")),
        TrackerError::AlreadyDefined(_) => Status::already_exists(format!("id: {e}")),
        TrackerError::NameTaken(_) => Status::already_exists(format!("name: {e}")),
        TrackerError::TooManyActive => Status::failed_precondition(e.to_string()),
        TrackerError::PositionOutOfRange { .. } => {
            Status::failed_precondition(format!("position: {e}"))
        }
        TrackerError::Stale(_) => Status::aborted(format!("expected_version: {e}")),
        TrackerError::Archived => Status::failed_precondition(format!("{id_field}: {e}")),
        TrackerError::FutureDay { .. } => invalid("on", e),
        TrackerError::WrongKind { .. } | TrackerError::TooManyDecimals { .. } => {
            invalid("value", e)
        }
    }
}

fn to_proto(tracker: &Tracker) -> pb::Tracker {
    let kind = match tracker.kind() {
        TrackerKind::Number { unit, decimals } => Kind::Number(pb::NumberKind {
            unit: unit.as_str().to_owned(),
            decimals: decimals.get().into(),
        }),
        TrackerKind::Scale => Kind::Scale(pb::ScaleKind {}),
        TrackerKind::YesNo => Kind::YesNo(pb::YesNoKind {}),
    };
    pb::Tracker {
        id: Uuid::from(tracker.id()).to_string(),
        name: tracker.name().as_str().to_owned(),
        kind: Some(pb::TrackerKind { kind: Some(kind) }),
        archived: tracker.archived(),
        position: tracker.position().unwrap_or(0).into(),
        version: tracker.version(),
    }
}

pub(super) fn entry_to_proto(entry: &TrackerEntry) -> pb::TrackerEntry {
    pb::TrackerEntry {
        tracker_id: Uuid::from(entry.tracker()).to_string(),
        on: format_date(entry.on()),
        value: Some(value_to_proto(entry.value())),
    }
}

fn value_to_proto(value: TrackedValue) -> pb::TrackedValue {
    let value = match value {
        TrackedValue::Number(number) => Value::Number(number.to_string()),
        TrackedValue::Scale(point) => Value::Scale(point.get().into()),
        TrackedValue::YesNo(yes) => Value::YesNo(yes),
    };
    pb::TrackedValue { value: Some(value) }
}

pub(super) fn summary_to_proto(summary: &TrackerSummary) -> pb::TrackerSummary {
    let (average, yes_days) = match summary.tally {
        TrackerTally::Average(average) => (average.map(|a| a.to_string()), None),
        TrackerTally::YesDays(days) => (None, Some(days)),
    };
    pb::TrackerSummary {
        tracker_id: Uuid::from(summary.tracker).to_string(),
        days_recorded: summary.days_recorded,
        average,
        yes_days,
    }
}
