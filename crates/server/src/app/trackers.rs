use std::ops::RangeInclusive;

use chrono::NaiveDate;
use domain::{
    RecordedEntry, TrackedValue, Tracker, TrackerEntry, TrackerEntryRepository, TrackerError,
    TrackerId, TrackerKind, TrackerLineup, TrackerName, TrackerRepository, TrackerRevision,
    TrackerSummary,
};

/// The Tracker use cases. Callers pass already-parsed domain values.
pub struct Trackers<R, E> {
    trackers: R,
    entries: E,
}

#[derive(Debug, thiserror::Error)]
pub enum TrackersError {
    #[error(transparent)]
    Tracker(#[from] TrackerError),
    #[error("storage failed: {0}")]
    Storage(Box<dyn std::error::Error + Send + Sync>),
}

impl<R: TrackerRepository, E: TrackerEntryRepository> Trackers<R, E> {
    pub fn new(trackers: R, entries: E) -> Self {
        Trackers { trackers, entries }
    }

    /// Idempotent on `id`. See `TrackerLineup::define`.
    pub async fn define(
        &self,
        id: TrackerId,
        name: TrackerName,
        kind: TrackerKind,
    ) -> Result<Tracker, TrackersError> {
        let defined = self
            .trackers
            .change(move |lineup| lineup.define(id, name, kind))
            .await
            .map_err(storage)?;
        Ok(defined?)
    }

    /// See `TrackerLineup::save`.
    pub async fn save(
        &self,
        id: TrackerId,
        revision: TrackerRevision,
        expected: i64,
    ) -> Result<Tracker, TrackersError> {
        let saved = self
            .trackers
            .change(move |lineup| lineup.save(id, revision, expected))
            .await
            .map_err(storage)?;
        Ok(saved?)
    }

    pub async fn list(&self) -> Result<TrackerLineup, TrackersError> {
        self.trackers.lineup().await.map_err(storage)
    }

    /// Stores `value` as the Tracker's value on `on`, over any it had. See
    /// `TrackerEntry::recorded_over`.
    pub async fn record(
        &self,
        tracker: TrackerId,
        on: NaiveDate,
        value: TrackedValue,
        today: NaiveDate,
    ) -> Result<RecordedEntry, TrackersError> {
        let entry = self.tracker(tracker).await?.entry(on, value, today)?;
        let recorded = self.entries.record(entry).await.map_err(storage)?;
        Ok(recorded.ok_or(TrackerError::Archived)?)
    }

    /// Removing a value that is not there changes nothing.
    pub async fn clear(&self, tracker: TrackerId, on: NaiveDate) -> Result<(), TrackersError> {
        self.tracker(tracker).await?.check_open()?;
        if !self.entries.clear(tracker, on).await.map_err(storage)? {
            return Err(TrackerError::Archived.into());
        }
        Ok(())
    }

    /// Every value on a day in `days`, by day, then Tracker id.
    pub async fn values(
        &self,
        days: RangeInclusive<NaiveDate>,
    ) -> Result<Vec<TrackerEntry>, TrackersError> {
        self.entries.in_days(days).await.map_err(storage)
    }

    /// The latest value of each Tracker on `until` or before.
    pub async fn latest(&self, until: NaiveDate) -> Result<Vec<TrackerEntry>, TrackersError> {
        self.entries.latest(until).await.map_err(storage)
    }

    /// Each Tracker over `days`. See `TrackerSummary::over`.
    pub async fn summaries(
        &self,
        days: RangeInclusive<NaiveDate>,
    ) -> Result<Vec<TrackerSummary>, TrackersError> {
        let lineup = self.list().await?;
        let entries = self.values(days.clone()).await?;
        Ok(TrackerSummary::over(&lineup, &entries, days))
    }

    async fn tracker(&self, id: TrackerId) -> Result<Tracker, TrackersError> {
        let lineup = self.trackers.lineup().await.map_err(storage)?;
        let tracker = lineup.get(id).ok_or(TrackerError::NotFound(id))?;
        Ok(tracker.clone())
    }
}

fn storage(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> TrackersError {
    TrackersError::Storage(e.into())
}
