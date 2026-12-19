use chrono::NaiveDate;
use domain::{
    DuoCycle, DuoCycleError, DuoCycleId, DuoCycleInsert, DuoCycleRepository, DuoCycleSave,
    DuoPriority, WeekStart,
};
use uuid::Uuid;

/// The DuoCycle use cases. Callers pass already-parsed domain values.
pub struct DuoCycles<R> {
    cycles: R,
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
    #[error("the DuoCycle changed since version {0}")]
    Stale(i64),
    #[error("storage failed: {0}")]
    Storage(Box<dyn std::error::Error + Send + Sync>),
}

impl<R: DuoCycleRepository> DuoCycles<R> {
    pub fn new(cycles: R) -> Self {
        DuoCycles { cycles }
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
        let outcome = self.cycles.insert(&cycle).await.map_err(storage)?;
        match outcome {
            DuoCycleInsert::Stored => return Ok(cycle),
            DuoCycleInsert::GoalMissing => return Err(DuoCyclesError::GoalNotFound),
            DuoCycleInsert::IdTaken | DuoCycleInsert::Overlaps => {}
        }
        // A retry that races its own first attempt can see that attempt as an
        // overlap, so an overlap also looks for a stored cycle with this id.
        match self.cycles.get(id).await.map_err(storage)? {
            Some(stored) if stored.matches_creation(&cycle) => Ok(stored),
            Some(_) => Err(DuoCyclesError::AlreadyExists(id)),
            None if outcome == DuoCycleInsert::Overlaps => {
                Err(DuoCyclesError::Overlaps(start.monday()))
            }
            None => Err(storage("the DuoCycle that blocked the insert is gone")),
        }
    }

    /// Replaces the priorities of the cycle read at `expected`. The new
    /// priorities are checked before the version, so a bad or locked change
    /// is refused as such even when it is also stale. A save equal to the
    /// stored cycle returns it without a write.
    pub async fn save(
        &self,
        id: DuoCycleId,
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
        cycle.set_priorities(priorities, today)?;
        if loaded != expected {
            return Err(DuoCyclesError::Stale(expected));
        }
        if cycle.version() == loaded {
            return Ok(cycle);
        }
        match self.cycles.save(&cycle, loaded).await.map_err(storage)? {
            DuoCycleSave::Stored => Ok(cycle),
            DuoCycleSave::Stale => Err(DuoCyclesError::Stale(expected)),
            DuoCycleSave::GoalMissing => Err(DuoCyclesError::GoalNotFound),
        }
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
