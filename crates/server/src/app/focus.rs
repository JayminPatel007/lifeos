use std::ops::RangeInclusive;

use chrono::NaiveDate;
use domain::{
    Action, ActionBefore, ActionError, ActionGroup, ActionId, ActionInsert, ActionLink,
    ActionRepository, ActionUpdate, DailyEntryRepository, FocusView, GroupError, GroupSave,
    LinkTitles, NeuroBitId, PersonId, Priority, ProjectId, RoutineError, RoutineId,
    RoutineRepository, SharedChange, TimeOfDay, Title, Was,
};

/// How many times a change reloads an Action that another request changed
/// after the load.
pub(crate) const SAVE_ATTEMPTS: usize = 3;

/// The Focus Zone use cases. Callers pass already-parsed domain values.
pub struct FocusZone<A, R, E> {
    actions: A,
    routines: R,
    entries: E,
}

#[derive(Debug, thiserror::Error)]
pub enum FocusError {
    #[error("an Action with id {} already exists with different fields", uuid::Uuid::from(*.0))]
    AlreadyExists(ActionId),
    #[error("no Action with id {}", uuid::Uuid::from(*.0))]
    NotFound(ActionId),
    #[error("no Project with id {}", uuid::Uuid::from(*.0))]
    ProjectNotFound(ProjectId),
    #[error("no Routine with id {}", uuid::Uuid::from(*.0))]
    RoutineNotFound(RoutineId),
    #[error("no NeuroBit with id {}", uuid::Uuid::from(*.0))]
    NeuroBitNotFound(NeuroBitId),
    #[error("no Person with id {}", uuid::Uuid::from(*.0))]
    PersonNotFound(PersonId),
    #[error(transparent)]
    Action(#[from] ActionError),
    #[error(transparent)]
    Routine(#[from] RoutineError),
    #[error("the Routine already has an Action that day")]
    RoutineDayTaken(NaiveDate),
    #[error("{0}. None of them changed")]
    Group(#[from] GroupError),
    #[error("“{}”: the Routine already has an Action that day. None of them changed", .0.as_str())]
    RoutineDayTakenInGroup(Title),
    #[error("storage failed: {0}")]
    Storage(Box<dyn std::error::Error + Send + Sync>),
}

impl<A: ActionRepository, R: RoutineRepository, E: DailyEntryRepository> FocusZone<A, R, E> {
    pub fn new(actions: A, routines: R, entries: E) -> Self {
        FocusZone {
            actions,
            routines,
            entries,
        }
    }

    /// Stores a new Action. Idempotent on its id: a retry with the same fields
    /// returns the stored Action, whatever its state is now.
    pub async fn create_action(&self, action: Action) -> Result<Action, FocusError> {
        let id = action.id();
        match self.actions.insert(&action).await.map_err(storage)? {
            ActionInsert::Stored => return Ok(action),
            ActionInsert::LinkMissing => return Err(link_missing(action.link())),
            ActionInsert::NeuroBitMissing(bit) => return Err(FocusError::NeuroBitNotFound(bit)),
            ActionInsert::PersonMissing(person) => return Err(FocusError::PersonNotFound(person)),
            ActionInsert::RoutineDayTaken => {
                return Err(FocusError::RoutineDayTaken(action.do_date()));
            }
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

    /// Stores today's Action for the Routine. Once the Routine has an Action
    /// on `today`, returns that one as stored, whatever `id` and `priority`
    /// say, so a retry or a double click lands once.
    pub async fn add_routine_today(
        &self,
        routine: RoutineId,
        id: ActionId,
        today: NaiveDate,
        priority: Priority,
    ) -> Result<Action, FocusError> {
        let action = self
            .routines
            .get(routine)
            .await
            .map_err(storage)?
            .ok_or(FocusError::RoutineNotFound(routine))?
            .action_for(id, today, priority)?;
        match self.actions.insert(&action).await.map_err(storage)? {
            ActionInsert::Stored => Ok(action),
            ActionInsert::LinkMissing => Err(FocusError::RoutineNotFound(routine)),
            ActionInsert::NeuroBitMissing(bit) => Err(FocusError::NeuroBitNotFound(bit)),
            ActionInsert::PersonMissing(person) => Err(FocusError::PersonNotFound(person)),
            ActionInsert::IdTaken | ActionInsert::RoutineDayTaken => self
                .actions
                .routine_action_on(routine, today)
                .await
                .map_err(storage)?
                .ok_or(FocusError::AlreadyExists(id)),
        }
    }

    /// Puts each Routine that is due by today on the list, once, and returns
    /// the Actions it stored. An Action the Routine already has today counts.
    pub async fn plan_routines(&self, today: NaiveDate) -> Result<Vec<Action>, FocusError> {
        let mut planned = Vec::new();
        for (mut routine, goal) in self
            .routines
            .list_with_goal_status()
            .await
            .map_err(storage)?
        {
            let before = routine.planned_through();
            let Some(action) = routine.plan(ActionId::new(), goal, today) else {
                if routine.planned_through() != before {
                    self.routines
                        .save_planned_through(&routine)
                        .await
                        .map_err(storage)?;
                }
                continue;
            };
            match self.actions.insert(&action).await.map_err(storage)? {
                ActionInsert::Stored => planned.push(action),
                ActionInsert::RoutineDayTaken => {}
                ActionInsert::LinkMissing => {
                    return Err(FocusError::RoutineNotFound(routine.id()));
                }
                ActionInsert::NeuroBitMissing(bit) => {
                    return Err(FocusError::NeuroBitNotFound(bit));
                }
                ActionInsert::PersonMissing(person) => {
                    return Err(FocusError::PersonNotFound(person));
                }
                ActionInsert::IdTaken => return Err(FocusError::AlreadyExists(action.id())),
            }
            // After the insert: a failure in between is retried, and the
            // stored Action then counts.
            self.routines
                .save_planned_through(&routine)
                .await
                .map_err(storage)?;
        }
        Ok(planned)
    }

    /// Moves the Action's Do Date. A day before `today` keeps the Action, and
    /// its star. A reschedule that races a completion fails as `AlreadyDone`.
    pub async fn reschedule_action(
        &self,
        id: ActionId,
        to: NaiveDate,
        today: NaiveDate,
    ) -> Result<Action, FocusError> {
        self.change(id, |action| action.reschedule(to, today)).await
    }

    /// Completing a done Action keeps the earlier completion date, also when
    /// two completions race.
    pub async fn complete_action(&self, id: ActionId, on: NaiveDate) -> Result<Action, FocusError> {
        self.change(id, |action| {
            action.complete(on);
            Ok(())
        })
        .await
    }

    /// Dropping a dropped Action keeps the day it was first dropped.
    pub async fn drop_action(&self, id: ActionId, on: NaiveDate) -> Result<Action, FocusError> {
        self.change(id, |action| action.drop_on(on)).await
    }

    /// Makes a done or dropped Action open again.
    pub async fn reopen_action(&self, id: ActionId) -> Result<Action, FocusError> {
        self.change(id, |action| {
            action.reopen();
            Ok(())
        })
        .await
    }

    pub async fn rename_action(&self, id: ActionId, title: Title) -> Result<Action, FocusError> {
        self.change(id, |action| {
            action.rename(title.clone());
            Ok(())
        })
        .await
    }

    pub async fn set_action_priority(
        &self,
        id: ActionId,
        priority: Priority,
    ) -> Result<Action, FocusError> {
        self.change(id, |action| {
            action.prioritize(priority);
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

    /// Sets or clears the NeuroBit the Action puts to use, whatever its state.
    pub async fn set_action_neurobit(
        &self,
        id: ActionId,
        neurobit: Option<NeuroBitId>,
    ) -> Result<Action, FocusError> {
        self.change(id, |action| {
            action.use_neurobit(neurobit);
            Ok(())
        })
        .await
    }

    /// Sets or clears the Person the Action is about, whatever its state.
    pub async fn set_action_person(
        &self,
        id: ActionId,
        person: Option<PersonId>,
    ) -> Result<Action, FocusError> {
        self.change(id, |action| {
            action.set_person(person);
            Ok(())
        })
        .await
    }

    /// Makes an open Action wait since a day, or ends its wait.
    pub async fn set_action_waiting(
        &self,
        id: ActionId,
        since: Option<NaiveDate>,
    ) -> Result<Action, FocusError> {
        self.change(id, |action| match since {
            Some(since) => action.wait(since),
            None => {
                action.stop_waiting();
                Ok(())
            }
        })
        .await
    }

    /// Sets or clears the deadline, whatever the state of the Action.
    pub async fn set_action_deadline(
        &self,
        id: ActionId,
        deadline: Option<NaiveDate>,
    ) -> Result<Action, FocusError> {
        self.change(id, |action| {
            action.set_deadline(deadline);
            Ok(())
        })
        .await
    }

    /// Replaces the note, whatever the state of the Action.
    pub async fn set_action_note(&self, id: ActionId, note: &str) -> Result<Action, FocusError> {
        self.change(id, |action| {
            action.set_note(note);
            Ok(())
        })
        .await
    }

    /// Sets or clears the time of day, on an open or a done Action.
    pub async fn set_action_time(
        &self,
        id: ActionId,
        time: Option<TimeOfDay>,
    ) -> Result<Action, FocusError> {
        self.change(id, |action| {
            action.set_time(time);
            Ok(())
        })
        .await
    }

    /// Changes all of `ids`, or none of them. Returns the Actions, and what
    /// each one was that changed.
    pub async fn change_actions(
        &self,
        ids: &[ActionId],
        change: SharedChange,
    ) -> Result<(Vec<Action>, Vec<ActionBefore>), FocusError> {
        let (group, before) = self
            .change_group(ids, &[], |group| group.changed(change))
            .await?;
        Ok((group.actions, before))
    }

    /// Takes back what `change_actions` did, all of it or nothing.
    pub async fn take_back_change(
        &self,
        before: &[ActionBefore],
        today: NaiveDate,
    ) -> Result<Vec<Action>, FocusError> {
        let ids: Vec<_> = before.iter().map(|before| before.id).collect();
        let days: Vec<_> = (before.iter())
            .filter_map(|before| match before.was {
                Was::On(day) => Some(day),
                Was::In(_) => None,
            })
            .collect();
        let (group, ()) = self
            .change_group(&ids, &days, |group| {
                Ok((group.taken_back(before, today)?, ()))
            })
            .await?;
        Ok(group.actions)
    }

    /// Like `change`, for several Actions in one write.
    async fn change_group<T>(
        &self,
        ids: &[ActionId],
        days: &[NaiveDate],
        change: impl Fn(&ActionGroup) -> Result<(ActionGroup, T), GroupError>,
    ) -> Result<(ActionGroup, T), FocusError> {
        for _ in 0..SAVE_ATTEMPTS {
            let loaded = self.actions.group(ids, days).await.map_err(storage)?;
            let is_stored = |id: &ActionId| loaded.actions.iter().any(|a| a.id() == *id);
            if let Some(missing) = ids.iter().find(|id| !is_stored(id)) {
                return Err(FocusError::NotFound(*missing));
            }
            let (group, result) = change(&loaded)?;
            match (self.actions.save_group(&group, &loaded).await).map_err(storage)? {
                GroupSave::Stored => return Ok((group, result)),
                GroupSave::RoutineDayTaken(id) => {
                    let action = group.actions.into_iter().find(|action| action.id() == id);
                    let action = action.ok_or(FocusError::NotFound(id))?;
                    return Err(FocusError::RoutineDayTakenInGroup(action.title().clone()));
                }
                GroupSave::Stale => {}
            }
        }
        Err(storage("the Actions kept changing while they were saved"))
    }

    /// Loads the Action, applies `change`, and stores it if nothing changed
    /// it in between. When something did, it starts over from the new
    /// Action, so a change never undoes a write that landed after its load.
    /// A change that takes the Action off its day, such as a move or a drop,
    /// also unstars it there, in the same write.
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
            let day = loaded.do_date();
            let updated = if action.is_on(day) || !loaded.is_on(day) {
                self.actions.update(&action, &loaded).await
            } else {
                let mut left_day = self.entries.get(day).await.map_err(storage)?;
                let left_day_loaded = left_day.version();
                left_day.unstar_if_gone(&action);
                self.actions
                    .update_leaving(&action, &loaded, &left_day, left_day_loaded)
                    .await
            };
            match updated.map_err(storage)? {
                ActionUpdate::Stored => return Ok(action),
                ActionUpdate::LinkMissing => return Err(link_missing(action.link())),
                ActionUpdate::NeuroBitMissing(bit) => {
                    return Err(FocusError::NeuroBitNotFound(bit));
                }
                ActionUpdate::PersonMissing(person) => {
                    return Err(FocusError::PersonNotFound(person));
                }
                ActionUpdate::RoutineDayTaken => {
                    return Err(FocusError::RoutineDayTaken(action.do_date()));
                }
                ActionUpdate::TopicMissing(_) => {
                    return Err(storage("a Focus Zone change never changes Topics"));
                }
                ActionUpdate::Stale => {}
            }
        }
        Err(storage("the Action kept changing while it was saved"))
    }

    /// The Focus Zone, and the title of each Project and Routine its Actions link to.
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

    /// Every open Action, and every Action that `days` show. Beside them, the
    /// open ones that are success Actions of their Do Date, and what was last
    /// done for each Project and Routine.
    pub async fn list_actions(
        &self,
        days: RangeInclusive<NaiveDate>,
    ) -> Result<(Vec<Action>, Vec<ActionId>, Vec<Action>), FocusError> {
        let actions = self.actions.open_or_on(days).await.map_err(storage)?;
        let open_success = self.entries.open_success().await.map_err(storage)?;
        let last_done = self.actions.last_done().await.map_err(storage)?;
        Ok((actions, open_success, last_done))
    }

    /// Every Action of `project`, by Do Date.
    pub async fn list_project_actions(
        &self,
        project: ProjectId,
    ) -> Result<Vec<Action>, FocusError> {
        self.actions.of_project(project).await.map_err(storage)
    }
}

/// The error for a write that named a Project or Routine that is not stored.
fn link_missing(link: ActionLink) -> FocusError {
    match link {
        ActionLink::Project(project) => FocusError::ProjectNotFound(project),
        ActionLink::Routine(routine) => FocusError::RoutineNotFound(routine),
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

    use domain::{
        ActionDetails, ActionState, DailyEntry, DailyEntrySave, LifeAspirationId, Routine,
        WeekStart,
    };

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
    fn columns(
        a: &Action,
    ) -> (
        Title,
        NaiveDate,
        Priority,
        ActionState,
        ActionLink,
        Option<NeuroBitId>,
        Option<TimeOfDay>,
        ActionDetails,
    ) {
        (
            a.title().clone(),
            a.do_date(),
            a.priority(),
            a.state(),
            a.link(),
            a.neurobit(),
            a.time(),
            a.details().clone(),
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

        async fn get_many(&self, _: &[ActionId]) -> Result<Vec<Action>, Infallible> {
            unreachable!("a change loads one Action")
        }

        /// No Action under test is starred, so only the Action is compared.
        async fn update_leaving(
            &self,
            action: &Action,
            loaded: &Action,
            _: &DailyEntry,
            _: i64,
        ) -> Result<ActionUpdate, Infallible> {
            self.update(action, loaded).await
        }

        async fn group(&self, _: &[ActionId], _: &[NaiveDate]) -> Result<ActionGroup, Infallible> {
            unreachable!("a change of one Action loads no group")
        }

        async fn save_group(
            &self,
            _: &ActionGroup,
            _: &ActionGroup,
        ) -> Result<GroupSave, Infallible> {
            unreachable!("a change of one Action saves no group")
        }

        async fn focus_candidates(
            &self,
            _: NaiveDate,
        ) -> Result<(Vec<Action>, LinkTitles), Infallible> {
            unreachable!("a change never lists")
        }

        async fn routine_action_on(
            &self,
            _: RoutineId,
            _: NaiveDate,
        ) -> Result<Option<Action>, Infallible> {
            unreachable!("a change never adds a Routine's Action")
        }

        async fn completed_or_starred_in(&self, _: WeekStart) -> Result<Vec<Action>, Infallible> {
            unreachable!("a change never rolls up a week")
        }

        async fn on_topic(
            &self,
            _: domain::TopicId,
            _: std::ops::RangeInclusive<NaiveDate>,
        ) -> Result<Vec<Action>, Infallible> {
            unreachable!("a change never reads a Topic page")
        }

        async fn completed_in(
            &self,
            _: std::ops::RangeInclusive<NaiveDate>,
        ) -> Result<Vec<Action>, Infallible> {
            unreachable!("a change never reads a year")
        }

        async fn open_or_on(
            &self,
            _: std::ops::RangeInclusive<NaiveDate>,
        ) -> Result<Vec<Action>, Infallible> {
            unreachable!("a change never lists Actions")
        }

        async fn last_done(&self) -> Result<Vec<Action>, Infallible> {
            unreachable!("a change never lists Actions")
        }

        async fn of_project(&self, _: ProjectId) -> Result<Vec<Action>, Infallible> {
            unreachable!("a change never lists Actions")
        }
    }

    /// The changes under test never touch a Routine.
    struct NoRoutines;

    impl RoutineRepository for NoRoutines {
        type Error = Infallible;

        async fn get(&self, _: RoutineId) -> Result<Option<Routine>, Infallible> {
            unreachable!()
        }

        async fn insert(&self, _: &Routine) -> Result<domain::ChildInsert, Infallible> {
            unreachable!()
        }

        async fn save_status(&self, _: &Routine) -> Result<(), Infallible> {
            unreachable!()
        }

        async fn save_details(&self, _: &Routine) -> Result<(), Infallible> {
            unreachable!()
        }

        async fn save_planned_through(&self, _: &Routine) -> Result<(), Infallible> {
            unreachable!()
        }

        async fn list_with_goal_status(
            &self,
        ) -> Result<Vec<(Routine, domain::GoalStatus)>, Infallible> {
            unreachable!()
        }

        async fn list_for_aspiration(
            &self,
            _: LifeAspirationId,
        ) -> Result<Vec<Routine>, Infallible> {
            unreachable!()
        }

        async fn list(&self) -> Result<Vec<Routine>, Infallible> {
            unreachable!("a change never lists Routines")
        }
    }

    /// Every day is empty, as for Actions that were never starred.
    struct EmptyDays;

    impl DailyEntryRepository for EmptyDays {
        type Error = Infallible;

        async fn get(&self, date: NaiveDate) -> Result<DailyEntry, Infallible> {
            Ok(DailyEntry::empty(date))
        }

        async fn in_week(&self, _: WeekStart) -> Result<Vec<DailyEntry>, Infallible> {
            unreachable!("a change never rolls up a week")
        }

        async fn open_success(&self) -> Result<Vec<ActionId>, Infallible> {
            unreachable!("a change never lists Actions")
        }

        async fn save(&self, _: &DailyEntry, _: i64) -> Result<DailyEntrySave, Infallible> {
            unreachable!("a change stores a daily entry only with its Action")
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
        let zone = FocusZone::new(
            OneAction::racing(action.clone(), |a| a.complete(date(11))),
            NoRoutines,
            EmptyDays,
        );

        let result = zone
            .reschedule_action(action.id(), date(12), date(11))
            .await;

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
        let zone = FocusZone::new(OneAction::new(action.clone()), NoRoutines, EmptyDays);

        let result = zone
            .reschedule_action(action.id(), date(12), date(11))
            .await;

        assert!(matches!(
            result,
            Err(FocusError::Action(ActionError::AlreadyDone))
        ));
    }

    #[tokio::test]
    async fn a_completion_that_races_another_keeps_the_first_date() {
        let action = coffee();
        let zone = FocusZone::new(
            OneAction::racing(action.clone(), |a| a.complete(date(11))),
            NoRoutines,
            EmptyDays,
        );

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
        let zone = FocusZone::new(
            OneAction::racing(action.clone(), |a| {
                a.reschedule(date(12), date(11)).unwrap()
            }),
            NoRoutines,
            EmptyDays,
        );
        let project = ActionLink::Project(ProjectId::new());

        let linked = zone.link_action(action.id(), project).await.unwrap();

        assert_eq!((linked.do_date(), linked.link()), (date(12), project));
        let stored = zone.actions.stored();
        assert_eq!((stored.do_date(), stored.link()), (date(12), project));
    }
}
