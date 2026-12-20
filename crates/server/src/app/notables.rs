use chrono::NaiveDate;
use domain::{
    Notable, NotableEntry, NotableId, NotableInsert, NotableItem, NotableNote, NotableRepository,
    Year,
};
use uuid::Uuid;

/// The Notable use cases of the Knowledge Zone. Callers pass already-parsed
/// domain values.
pub struct Notables<R> {
    notables: R,
}

#[derive(Debug, thiserror::Error)]
pub enum NotablesError {
    #[error("a Notable with id {} already marks another item", Uuid::from(*.0))]
    AlreadyExists(NotableId),
    #[error("no Notable has id {}", Uuid::from(*.0))]
    NotFound(NotableId),
    #[error("the {:?} {} is already Notable", .0.kind(), .0.id())]
    ItemTaken(NotableItem),
    #[error("no {:?} has id {}", .0.kind(), .0.id())]
    ItemNotFound(NotableItem),
    #[error("storage failed: {0}")]
    Storage(Box<dyn std::error::Error + Send + Sync>),
}

impl<R: NotableRepository> Notables<R> {
    pub fn new(notables: R) -> Self {
        Notables { notables }
    }

    /// Idempotent on `id`. A retry with the same item returns the stored
    /// Notable as it is now, whatever its day and note.
    pub async fn mark(
        &self,
        id: NotableId,
        item: NotableItem,
        today: NaiveDate,
        note: NotableNote,
    ) -> Result<NotableEntry, NotablesError> {
        let notable = Notable::new(id, item, today, note);
        match self.notables.insert(&notable).await.map_err(storage)? {
            NotableInsert::Stored => self.get(id).await,
            NotableInsert::ItemTaken => Err(NotablesError::ItemTaken(item)),
            NotableInsert::ItemMissing => Err(NotablesError::ItemNotFound(item)),
            NotableInsert::IdTaken => match self.notables.get(id).await.map_err(storage)? {
                Some(stored) if stored.notable.item() == item => Ok(stored),
                Some(_) => Err(NotablesError::AlreadyExists(id)),
                None => Err(storage("the Notable that blocked the insert is gone")),
            },
        }
    }

    /// Replaces the note. The last edit wins.
    pub async fn edit(
        &self,
        id: NotableId,
        note: NotableNote,
    ) -> Result<NotableEntry, NotablesError> {
        let mut entry = self.get(id).await?;
        entry.notable.edit_note(note);
        if self
            .notables
            .save_note(&entry.notable)
            .await
            .map_err(storage)?
        {
            Ok(entry)
        } else {
            Err(NotablesError::NotFound(id))
        }
    }

    /// Idempotent: an id that is not stored is already unmarked.
    pub async fn unmark(&self, id: NotableId) -> Result<(), NotablesError> {
        self.notables.delete(id).await.map_err(storage)
    }

    pub async fn list(&self, year: Option<Year>) -> Result<Vec<NotableEntry>, NotablesError> {
        self.notables.list(year).await.map_err(storage)
    }

    async fn get(&self, id: NotableId) -> Result<NotableEntry, NotablesError> {
        self.notables
            .get(id)
            .await
            .map_err(storage)?
            .ok_or(NotablesError::NotFound(id))
    }
}

fn storage(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> NotablesError {
    NotablesError::Storage(e.into())
}
