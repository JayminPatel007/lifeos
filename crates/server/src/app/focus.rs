use chrono::NaiveDate;
use domain::{Action, ActionError, ActionId, ActionRepository, FocusView, Priority, Title};

/// How many times a change reloads an Action whose state another request
/// changed after the load.
const SAVE_ATTEMPTS: usize = 3;

/// The Focus Zone use cases. Callers pass already-parsed domain values.
pub struct FocusZone<R> {
    actions: R,
}

#[derive(Debug, thiserror::Error)]
pub enum FocusError {
    #[error("an Action with id {} already exists with different fields", uuid::Uuid::from(*.0))]
    AlreadyExists(ActionId),
    #[error("no Action with id {}", uuid::Uuid::from(*.0))]
    NotFound(ActionId),
    #[error(transparent)]
    Action(#[from] ActionError),
    #[error("storage failed: {0}")]
    Storage(Box<dyn std::error::Error + Send + Sync>),
}

impl<R: ActionRepository> FocusZone<R> {
    pub fn new(actions: R) -> Self {
        FocusZone { actions }
    }

    /// Idempotent on `id`. A retry with the same fields returns the stored
    /// Action, whatever its state is now.
    pub async fn create_action(
        &self,
        id: ActionId,
        title: Title,
        do_date: NaiveDate,
        priority: Priority,
    ) -> Result<Action, FocusError> {
        let action = Action::create(id, title, do_date, priority);
        if self.actions.insert(&action).await.map_err(storage)? {
            return Ok(action);
        }
        let stored = self
            .actions
            .get(id)
            .await
            .map_err(storage)?
            .ok_or_else(|| storage("the Action that blocked the insert is gone"))?;
        if stored.matches_creation(&action) {
            Ok(stored)
        } else {
            Err(FocusError::AlreadyExists(id))
        }
    }

    /// Loads the Action, moves its Do Date, and stores it if nothing changed
    /// its state in between. When something did, it starts over from the new
    /// state, so a reschedule that races a completion fails as `AlreadyDone`.
    pub async fn reschedule_action(
        &self,
        id: ActionId,
        to: NaiveDate,
    ) -> Result<Action, FocusError> {
        for _ in 0..SAVE_ATTEMPTS {
            let mut action = self
                .actions
                .get(id)
                .await
                .map_err(storage)?
                .ok_or(FocusError::NotFound(id))?;
            let loaded = action.state();
            action.reschedule(to)?;
            if self
                .actions
                .update(&action, loaded)
                .await
                .map_err(storage)?
            {
                return Ok(action);
            }
        }
        Err(storage("the Action kept changing while it was rescheduled"))
    }

    pub async fn list_focus(&self, today: NaiveDate) -> Result<FocusView, FocusError> {
        let candidates = self
            .actions
            .focus_candidates(today)
            .await
            .map_err(storage)?;
        Ok(FocusView::build(candidates, today))
    }
}

fn storage(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> FocusError {
    FocusError::Storage(e.into())
}
