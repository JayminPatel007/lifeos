use std::future::Future;

use chrono::NaiveDate;

use crate::{Action, ActionId};

/// Loads and stores whole `Action` aggregates. The server implements it over
/// Postgres. The futures are `Send` so a multi-threaded runtime can hold them.
pub trait ActionRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    fn get(&self, id: ActionId)
    -> impl Future<Output = Result<Option<Action>, Self::Error>> + Send;

    /// Stores a new Action. Returns `false` and changes nothing when an
    /// Action with the same id is already stored.
    fn insert(&self, action: &Action) -> impl Future<Output = Result<bool, Self::Error>> + Send;

    /// Every Action that `FocusView::build` could show for `today`: open ones
    /// with a Do Date on or before `today`, and ones completed on `today`.
    fn focus_candidates(
        &self,
        today: NaiveDate,
    ) -> impl Future<Output = Result<Vec<Action>, Self::Error>> + Send;
}
