use chrono::NaiveDate;
use domain::{
    Action, ActionError, ActionId, ActionInsert, ActionLink, ActionRepository, ActionUpdate,
    FocusView, LinkTitles, Priority, ProjectId, Title,
};

/// How many times a change reloads an Action that another request changed
/// after the load.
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
    #[error("no Project with id {}", uuid::Uuid::from(*.0))]
    ProjectNotFound(ProjectId),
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
        link: ActionLink,
    ) -> Result<Action, FocusError> {
        let action = Action::create(id, title, do_date, priority, link);
        match self.actions.insert(&action).await.map_err(storage)? {
            ActionInsert::Stored => return Ok(action),
            ActionInsert::LinkMissing => return Err(link_missing(link)),
            ActionInsert::IdTaken => {}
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

    /// Moves the Action's Do Date. A reschedule that races a completion
    /// fails as `AlreadyDone`.
    pub async fn reschedule_action(
        &self,
        id: ActionId,
        to: NaiveDate,
    ) -> Result<Action, FocusError> {
        self.change(id, |action| action.reschedule(to)).await
    }

    /// Completing a done Action keeps its first completion date, also when
    /// two completions race.
    pub async fn complete_action(&self, id: ActionId, on: NaiveDate) -> Result<Action, FocusError> {
        self.change(id, |action| {
            action.complete(on);
            Ok(())
        })
        .await
    }

    pub async fn reopen_action(&self, id: ActionId) -> Result<Action, FocusError> {
        self.change(id, |action| {
            action.reopen();
            Ok(())
        })
        .await
    }

    /// Sets or clears the link, on an open or a done Action.
    pub async fn link_action(&self, id: ActionId, link: ActionLink) -> Result<Action, FocusError> {
        self.change(id, |action| {
            action.link_to(link);
            Ok(())
        })
        .await
    }

    /// Loads the Action, applies `change`, and stores it if nothing changed
    /// it in between. When something did, it starts over from the new
    /// Action, so a change never undoes a write that landed after its load.
    async fn change(
        &self,
        id: ActionId,
        change: impl Fn(&mut Action) -> Result<(), ActionError>,
    ) -> Result<Action, FocusError> {
        for _ in 0..SAVE_ATTEMPTS {
            let mut action = self
                .actions
                .get(id)
                .await
                .map_err(storage)?
                .ok_or(FocusError::NotFound(id))?;
            let loaded = action.clone();
            change(&mut action)?;
            match self
                .actions
                .update(&action, &loaded)
                .await
                .map_err(storage)?
            {
                ActionUpdate::Stored => return Ok(action),
                ActionUpdate::LinkMissing => return Err(link_missing(action.link())),
                ActionUpdate::Stale => {}
            }
        }
        Err(storage("the Action kept changing while it was saved"))
    }

    /// The Focus Zone, and the title of each Project its Actions link to.
    pub async fn list_focus(
        &self,
        today: NaiveDate,
    ) -> Result<(FocusView, LinkTitles), FocusError> {
        let (candidates, link_titles) = self
            .actions
            .focus_candidates(today)
            .await
            .map_err(storage)?;
        Ok((FocusView::build(candidates, today), link_titles))
    }
}

/// The error for a write that named a Project that is not stored.
fn link_missing(link: ActionLink) -> FocusError {
    match link {
        ActionLink::Project(project) => FocusError::ProjectNotFound(project),
        ActionLink::None => storage("an Action with no link was refused for its link"),
    }
}

fn storage(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> FocusError {
    FocusError::Storage(e.into())
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::sync::Mutex;

    use domain::ActionState;

    use super::*;

    fn date(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 1, d).unwrap()
    }

    type Race = Box<dyn FnOnce(&mut Action) + Send>;

    /// One stored Action. `race` changes it after the first load, as a
    /// request that lands between this one's load and its save would.
    struct OneAction {
        stored: Mutex<Action>,
        race: Mutex<Option<Race>>,
    }

    impl OneAction {
        fn new(action: Action) -> Self {
            OneAction {
                stored: Mutex::new(action),
                race: Mutex::new(None),
            }
        }

        fn racing(action: Action, race: impl FnOnce(&mut Action) + Send + 'static) -> Self {
            OneAction {
                stored: Mutex::new(action),
                race: Mutex::new(Some(Box::new(race))),
            }
        }

        fn stored(&self) -> Action {
            self.stored.lock().unwrap().clone()
        }
    }

    /// Every stored column, so the mock compares what Postgres compares.
    fn columns(a: &Action) -> (Title, NaiveDate, Priority, ActionState, ActionLink) {
        (
            a.title().clone(),
            a.do_date(),
            a.priority(),
            a.state(),
            a.link(),
        )
    }

    impl ActionRepository for OneAction {
        type Error = Infallible;

        async fn get(&self, id: ActionId) -> Result<Option<Action>, Infallible> {
            let stored = self.stored();
            if let Some(race) = self.race.lock().unwrap().take() {
                race(&mut self.stored.lock().unwrap());
            }
            Ok(Some(stored).filter(|a| a.id() == id))
        }

        async fn insert(&self, _: &Action) -> Result<ActionInsert, Infallible> {
            unreachable!("a change never inserts")
        }

        async fn update(
            &self,
            action: &Action,
            loaded: &Action,
        ) -> Result<ActionUpdate, Infallible> {
            let mut stored = self.stored.lock().unwrap();
            if columns(&stored) != columns(loaded) {
                return Ok(ActionUpdate::Stale);
            }
            *stored = action.clone();
            Ok(ActionUpdate::Stored)
        }

        async fn focus_candidates(
            &self,
            _: NaiveDate,
        ) -> Result<(Vec<Action>, LinkTitles), Infallible> {
            unreachable!("a change never lists")
        }
    }

    fn coffee() -> Action {
        Action::create(
            ActionId::new(),
            Title::parse("Buy coffee").unwrap(),
            date(11),
            Priority::Quick,
            ActionLink::None,
        )
    }

    #[tokio::test]
    async fn a_reschedule_that_races_a_completion_fails_and_keeps_it_done() {
        let action = coffee();
        let zone = FocusZone::new(OneAction::racing(action.clone(), |a| a.complete(date(11))));

        let result = zone.reschedule_action(action.id(), date(12)).await;

        assert!(matches!(
            result,
            Err(FocusError::Action(ActionError::AlreadyDone))
        ));
        let stored = zone.actions.stored();
        assert_eq!(stored.do_date(), date(11));
        assert_eq!(
            stored.state(),
            ActionState::Done {
                completed_on: date(11)
            }
        );
    }

    #[tokio::test]
    async fn rescheduling_a_done_action_fails_as_already_done() {
        let mut action = coffee();
        action.complete(date(11));
        let zone = FocusZone::new(OneAction::new(action.clone()));

        let result = zone.reschedule_action(action.id(), date(12)).await;

        assert!(matches!(
            result,
            Err(FocusError::Action(ActionError::AlreadyDone))
        ));
    }

    #[tokio::test]
    async fn a_completion_that_races_another_keeps_the_first_date() {
        let action = coffee();
        let zone = FocusZone::new(OneAction::racing(action.clone(), |a| a.complete(date(11))));

        let completed = zone.complete_action(action.id(), date(12)).await.unwrap();

        let first = ActionState::Done {
            completed_on: date(11),
        };
        assert_eq!(completed.state(), first);
        assert_eq!(zone.actions.stored().state(), first);
    }

    #[tokio::test]
    async fn a_link_that_races_a_reschedule_keeps_both() {
        let action = coffee();
        let zone = FocusZone::new(OneAction::racing(action.clone(), |a| {
            a.reschedule(date(12)).unwrap()
        }));
        let project = ActionLink::Project(ProjectId::new());

        let linked = zone.link_action(action.id(), project).await.unwrap();

        assert_eq!((linked.do_date(), linked.link()), (date(12), project));
        let stored = zone.actions.stored();
        assert_eq!((stored.do_date(), stored.link()), (date(12), project));
    }
}
