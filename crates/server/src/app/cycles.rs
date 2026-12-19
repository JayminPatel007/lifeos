use chrono::NaiveDate;
use domain::{
    Action, ActionId, ActionRepository, DailyEntry, DailyEntryError, DailyEntryRepository,
    DailyEntrySave,
};

/// How many times a save reloads its success Actions when one moved to
/// another day after the load.
const SAVE_ATTEMPTS: usize = 3;

/// The Cycles use cases. Callers pass already-parsed domain values.
pub struct CyclesZone<A, E> {
    actions: A,
    entries: E,
}

#[derive(Debug, thiserror::Error)]
pub enum CyclesError {
    #[error("no Action with id {}", uuid::Uuid::from(*.0))]
    ActionNotFound(ActionId),
    #[error(transparent)]
    DailyEntry(#[from] DailyEntryError),
    #[error("the daily entry changed since version {0}")]
    StaleDailyEntry(i64),
    #[error("storage failed: {0}")]
    Storage(Box<dyn std::error::Error + Send + Sync>),
}

impl<A: ActionRepository, E: DailyEntryRepository> CyclesZone<A, E> {
    pub fn new(actions: A, entries: E) -> Self {
        CyclesZone { actions, entries }
    }

    pub async fn daily_entry(&self, date: NaiveDate) -> Result<DailyEntry, CyclesError> {
        self.entries.get(date).await.map_err(storage)
    }

    /// Replaces the entry read at `expected`. Input is checked before the
    /// version, like `set_pillars`. A save equal to the stored entry returns
    /// it without a write. When a success Action moves to another day
    /// between the check and the write, it checks again.
    pub async fn save_daily_entry(
        &self,
        date: NaiveDate,
        success: &[ActionId],
        reflection: &str,
        expected: i64,
    ) -> Result<DailyEntry, CyclesError> {
        for _ in 0..SAVE_ATTEMPTS {
            let mut entry = self.entries.get(date).await.map_err(storage)?;
            let loaded = entry.version();
            let actions = self.load_in_order(success).await?;
            entry.replace(&actions, reflection)?;
            if loaded != expected {
                return Err(CyclesError::StaleDailyEntry(expected));
            }
            if entry.version() == loaded {
                return Ok(entry);
            }
            match self.entries.save(&entry, loaded).await.map_err(storage)? {
                DailyEntrySave::Stored => return Ok(entry),
                DailyEntrySave::Stale => return Err(CyclesError::StaleDailyEntry(expected)),
                DailyEntrySave::ActionOffDay => {}
            }
        }
        Err(storage(
            "the success Actions kept moving while the entry was saved",
        ))
    }

    /// The Action for each id, in the order of `ids`.
    async fn load_in_order(&self, ids: &[ActionId]) -> Result<Vec<Action>, CyclesError> {
        let found = self.actions.get_many(ids).await.map_err(storage)?;
        ids.iter()
            .map(|id| {
                found
                    .iter()
                    .find(|action| action.id() == *id)
                    .cloned()
                    .ok_or(CyclesError::ActionNotFound(*id))
            })
            .collect()
    }
}

fn storage(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> CyclesError {
    CyclesError::Storage(e.into())
}
