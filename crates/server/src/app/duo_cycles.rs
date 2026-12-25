use chrono::NaiveDate;
use domain::{
    DuoCycle, DuoCycleError, DuoCycleId, DuoCycleInsert, DuoCycleRepository, DuoCycleReview,
    DuoCycleReviewError, DuoCycleReviewRepository, DuoCycleSave, DuoPriority, ReflectionText,
    WeekStart,
};
use uuid::Uuid;

/// The use cases of DuoCycles and their reviews. Callers pass already-parsed
/// domain values.
pub struct DuoCycles<R, W> {
    cycles: R,
    reviews: W,
}

#[derive(Debug, thiserror::Error)]
pub enum DuoCyclesError {
    #[error("a DuoCycle with id {} already exists with another start", Uuid::from(*.0))]
    AlreadyExists(DuoCycleId),
    #[error("no DuoCycle has id {}", Uuid::from(*.0))]
    NotFound(DuoCycleId),
    #[error("the DuoCycle from {0} shares days with another DuoCycle")]
    Overlaps(NaiveDate),
    #[error("a priority names a Goal that is not stored")]
    GoalNotFound,
    #[error(transparent)]
    DuoCycle(#[from] DuoCycleError),
    #[error(transparent)]
    Review(#[from] DuoCycleReviewError),
    #[error("the DuoCycle changed since version {0}")]
    Stale(i64),
    #[error("the DuoCycle review changed since version {0}")]
    StaleReview(i64),
    #[error("storage failed: {0}")]
    Storage(Box<dyn std::error::Error + Send + Sync>),
}

impl<R: DuoCycleRepository, W: DuoCycleReviewRepository> DuoCycles<R, W> {
    pub fn new(cycles: R, reviews: W) -> Self {
        DuoCycles { cycles, reviews }
    }

    /// Idempotent on `id`. A retry with the same start returns the stored
    /// cycle with the priorities it has now.
    pub async fn create(
        &self,
        id: DuoCycleId,
        start: WeekStart,
        priorities: Vec<DuoPriority>,
    ) -> Result<DuoCycle, DuoCyclesError> {
        let cycle = DuoCycle::create(id, start, priorities)?;
        match self.cycles.insert(&cycle).await.map_err(storage)? {
            DuoCycleInsert::Stored => Ok(cycle),
            DuoCycleInsert::Overlaps => Err(DuoCyclesError::Overlaps(start.monday())),
            DuoCycleInsert::GoalMissing => Err(DuoCyclesError::GoalNotFound),
            DuoCycleInsert::IdTaken => match self.cycles.get(id).await.map_err(storage)? {
                Some(stored) if stored.matches_creation(&cycle) => Ok(stored),
                Some(_) => Err(DuoCyclesError::AlreadyExists(id)),
                None => Err(storage("the DuoCycle that blocked the insert is gone")),
            },
        }
    }

    /// Replaces the priorities of the cycle read at `expected`, and moves it
    /// to `start` if one is given. The new values are checked before the version, so a bad or locked change
    /// is refused as such even when it is also stale. A save equal to the
    /// stored cycle returns it without a write.
    pub async fn save(
        &self,
        id: DuoCycleId,
        start: Option<WeekStart>,
        priorities: Vec<DuoPriority>,
        today: NaiveDate,
        expected: i64,
    ) -> Result<DuoCycle, DuoCyclesError> {
        let mut cycle = self
            .cycles
            .get(id)
            .await
            .map_err(storage)?
            .ok_or(DuoCyclesError::NotFound(id))?;
        let loaded = cycle.version();
        cycle.replan(start.unwrap_or(cycle.start()), priorities, today)?;
        if loaded != expected {
            return Err(DuoCyclesError::Stale(expected));
        }
        if cycle.version() == loaded {
            return Ok(cycle);
        }
        match self.cycles.save(&cycle, loaded).await.map_err(storage)? {
            DuoCycleSave::Stored => Ok(cycle),
            DuoCycleSave::Stale => Err(DuoCyclesError::Stale(expected)),
            DuoCycleSave::Overlaps => Err(DuoCyclesError::Overlaps(cycle.start().monday())),
            DuoCycleSave::GoalMissing => Err(DuoCyclesError::GoalNotFound),
        }
    }

    /// Removes a cycle that has not begun, as it was read at `expected`. One
    /// that is not stored is removed already, so a retry succeeds.
    pub async fn remove(
        &self,
        id: DuoCycleId,
        today: NaiveDate,
        expected: i64,
    ) -> Result<(), DuoCyclesError> {
        let Some(cycle) = self.cycles.get(id).await.map_err(storage)? else {
            return Ok(());
        };
        cycle.check_ahead(today)?;
        if cycle.version() != expected
            || !self.cycles.remove(id, expected).await.map_err(storage)?
        {
            return Err(DuoCyclesError::Stale(expected));
        }
        Ok(())
    }

    /// The past cycles, the current one, and every planned one, and the
    /// reviews that were written, both by start.
    pub async fn list(&self) -> Result<(Vec<DuoCycle>, Vec<DuoCycleReview>), DuoCyclesError> {
        tokio::try_join!(async { self.cycles.list().await.map_err(storage) }, async {
            self.reviews.list().await.map_err(storage)
        },)
    }

    /// Replaces the review read at `expected`. The change is checked before
    /// the version, like the weekly review. A save equal to the stored review
    /// returns it without a write.
    pub async fn save_review(
        &self,
        id: DuoCycleId,
        notes: ReflectionText,
        completed: bool,
        today: NaiveDate,
        expected: i64,
    ) -> Result<DuoCycleReview, DuoCyclesError> {
        let cycle = self.cycles.get(id).await.map_err(storage)?;
        cycle
            .ok_or(DuoCyclesError::NotFound(id))?
            .check_over(today)?;
        let mut review = self.reviews.get(id).await.map_err(storage)?;
        let loaded = review.version();
        review.replace(notes, completed)?;
        if loaded != expected {
            return Err(DuoCyclesError::StaleReview(expected));
        }
        if review.version() != loaded
            && !self.reviews.save(&review, loaded).await.map_err(storage)?
        {
            return Err(DuoCyclesError::StaleReview(expected));
        }
        Ok(review)
    }

    /// The cycle that holds `today`, and its week number from 1 to 8.
    pub async fn current(
        &self,
        today: NaiveDate,
    ) -> Result<Option<(DuoCycle, u8)>, DuoCyclesError> {
        let Some(cycle) = self.cycles.containing(today).await.map_err(storage)? else {
            return Ok(None);
        };
        let week = cycle
            .week_of(today)
            .ok_or_else(|| storage(format!("the DuoCycle stored for {today} does not hold it")))?;
        Ok(Some((cycle, week)))
    }
}

fn storage(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> DuoCyclesError {
    DuoCyclesError::Storage(e.into())
}
