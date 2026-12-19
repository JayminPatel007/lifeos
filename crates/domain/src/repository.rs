use std::future::Future;

use chrono::NaiveDate;

use crate::{
    Action, ActionId, DailyEntry, DuoCycle, DuoCycleId, Goal, GoalId, GoalStatus, LifeAspiration,
    LifeAspirationId, LinkTitles, OpenActionCounts, PillarsAndPurpose, Project, ProjectId,
    ProjectStatus, Routine, RoutineId, WeekStart, WeeklyReview,
};

/// What happened when a new Action was offered for storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionInsert {
    Stored,
    /// An Action with the same id is already stored. Nothing changed.
    IdTaken,
    /// The Project or Routine the Action links to is not stored. Nothing changed.
    LinkMissing,
    /// The Routine the Action links to already has an Action on its Do Date.
    /// Nothing changed.
    RoutineDayTaken,
}

/// What happened when a changed Action was offered for storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionUpdate {
    Stored,
    /// The Action is gone or changed since it was loaded. Nothing changed.
    Stale,
    /// The Project or Routine the Action links to is not stored. Nothing changed.
    LinkMissing,
    /// The Routine the Action links to already has another Action on its
    /// Do Date. Nothing changed.
    RoutineDayTaken,
}

/// Loads and stores whole `Action` aggregates. The server implements it over
/// Postgres. The futures are `Send` so a multi-threaded runtime can hold them.
pub trait ActionRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    fn get(&self, id: ActionId)
    -> impl Future<Output = Result<Option<Action>, Self::Error>> + Send;

    /// Stores a new Action. Changes nothing when its id is taken, its link
    /// is not stored, or its Routine already has an Action on its Do Date.
    fn insert(
        &self,
        action: &Action,
    ) -> impl Future<Output = Result<ActionInsert, Self::Error>> + Send;

    /// Stores `action` over the stored Action with its id, if the stored
    /// Action is still `loaded`, the one `action` was changed from. Returns
    /// `Stale` when another write landed since, so that write is never undone.
    fn update(
        &self,
        action: &Action,
        loaded: &Action,
    ) -> impl Future<Output = Result<ActionUpdate, Self::Error>> + Send;

    /// The stored Actions among `ids`, in no set order. An id that is not
    /// stored has no Action in the result.
    fn get_many(
        &self,
        ids: &[ActionId],
    ) -> impl Future<Output = Result<Vec<Action>, Self::Error>> + Send;

    /// Stores an Action that moved to another day, like `update`, and in the
    /// same transaction stores `left_day`, the daily entry of the day it
    /// left, if that entry's stored version is still `left_day_loaded`.
    /// Returns `Stale` and changes nothing when either changed since it was
    /// loaded, including when a star on the left day still names the Action.
    fn update_moved(
        &self,
        action: &Action,
        loaded: &Action,
        left_day: &DailyEntry,
        left_day_loaded: i64,
    ) -> impl Future<Output = Result<ActionUpdate, Self::Error>> + Send;

    /// Every Action that `FocusView::build` could show for `today`: open ones
    /// with a Do Date on or before `today`, and ones completed on `today`.
    /// Beside them, the title of each Project and Routine those Actions link to.
    fn focus_candidates(
        &self,
        today: NaiveDate,
    ) -> impl Future<Output = Result<(Vec<Action>, LinkTitles), Self::Error>> + Send;

    /// The Action that `routine` has on `day`, if any.
    fn routine_action_on(
        &self,
        routine: RoutineId,
        day: NaiveDate,
    ) -> impl Future<Output = Result<Option<Action>, Self::Error>> + Send;

    /// Every Action completed in `week`, and every Action that a daily
    /// entry of `week` stars: what `WeekRollup::build` counts and shows.
    fn completed_or_starred_in(
        &self,
        week: WeekStart,
    ) -> impl Future<Output = Result<Vec<Action>, Self::Error>> + Send;
}

/// What happened when a Goal, Project or Routine was offered for storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChildInsert {
    Stored,
    /// Something with the same id is already stored. Nothing changed.
    IdTaken,
    /// The aspiration or Goal it names is not stored. Nothing changed.
    ParentMissing,
}

/// Loads and stores whole `LifeAspiration` aggregates.
pub trait LifeAspirationRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    fn get(
        &self,
        id: LifeAspirationId,
    ) -> impl Future<Output = Result<Option<LifeAspiration>, Self::Error>> + Send;

    /// Stores a new aspiration. Returns `false` and changes nothing when an
    /// aspiration with the same id is already stored.
    fn insert(
        &self,
        aspiration: &LifeAspiration,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

    /// Every aspiration, oldest first.
    fn list(&self) -> impl Future<Output = Result<Vec<LifeAspiration>, Self::Error>> + Send;
}

/// Loads and stores whole `Goal` aggregates.
pub trait GoalRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    fn get(&self, id: GoalId) -> impl Future<Output = Result<Option<Goal>, Self::Error>> + Send;

    fn insert(&self, goal: &Goal) -> impl Future<Output = Result<ChildInsert, Self::Error>> + Send;

    /// Stores `goal`'s status only if the stored status is still `loaded`,
    /// the one it was loaded with. Returns `false` and changes nothing when
    /// another write got there first.
    fn save_status(
        &self,
        goal: &Goal,
        loaded: GoalStatus,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

    fn list_for_aspiration(
        &self,
        aspiration: LifeAspirationId,
    ) -> impl Future<Output = Result<Vec<Goal>, Self::Error>> + Send;

    /// Every Goal, in no set order.
    fn list(&self) -> impl Future<Output = Result<Vec<Goal>, Self::Error>> + Send;
}

/// Loads and stores whole `Project` aggregates.
pub trait ProjectRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    fn get(
        &self,
        id: ProjectId,
    ) -> impl Future<Output = Result<Option<Project>, Self::Error>> + Send;

    fn insert(
        &self,
        project: &Project,
    ) -> impl Future<Output = Result<ChildInsert, Self::Error>> + Send;

    /// Stores `project`'s status only if the stored status is still
    /// `loaded`, like `GoalRepository::save_status`.
    fn save_status(
        &self,
        project: &Project,
        loaded: ProjectStatus,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

    /// The Projects of every Goal under `aspiration`.
    fn list_for_aspiration(
        &self,
        aspiration: LifeAspirationId,
    ) -> impl Future<Output = Result<Vec<Project>, Self::Error>> + Send;

    /// How many open Actions link to each Project under `aspiration`.
    fn open_action_counts(
        &self,
        aspiration: LifeAspirationId,
    ) -> impl Future<Output = Result<OpenActionCounts, Self::Error>> + Send;

    /// Every Active Project, by title.
    fn list_active(&self) -> impl Future<Output = Result<Vec<Project>, Self::Error>> + Send;

    /// How many open Actions link to each Active Project.
    fn open_action_counts_of_active(
        &self,
    ) -> impl Future<Output = Result<OpenActionCounts, Self::Error>> + Send;
}

/// Loads and stores whole `Routine` aggregates.
pub trait RoutineRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    fn get(
        &self,
        id: RoutineId,
    ) -> impl Future<Output = Result<Option<Routine>, Self::Error>> + Send;

    /// `ParentMissing` when its Goal is not stored.
    fn insert(
        &self,
        routine: &Routine,
    ) -> impl Future<Output = Result<ChildInsert, Self::Error>> + Send;

    /// Stores `routine`'s status. Every status can follow every other, so
    /// the last save wins.
    fn save_status(
        &self,
        routine: &Routine,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send;

    /// The Routines of every Goal under `aspiration`.
    fn list_for_aspiration(
        &self,
        aspiration: LifeAspirationId,
    ) -> impl Future<Output = Result<Vec<Routine>, Self::Error>> + Send;
}

/// Loads and stores the one `PillarsAndPurpose` of the app.
pub trait PillarsRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    /// The stored set. Before the first save it is `PillarsAndPurpose::empty()`.
    fn get(&self) -> impl Future<Output = Result<PillarsAndPurpose, Self::Error>> + Send;

    /// Stores `set` if the stored version is still `loaded`, the version
    /// `set` was loaded with. Returns `false` and changes nothing when
    /// another save got there first.
    fn save(
        &self,
        set: &PillarsAndPurpose,
        loaded: i64,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;
}

/// What happened when a daily entry was offered for storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DailyEntrySave {
    Stored,
    /// Another save landed since the entry was loaded. Nothing changed.
    Stale,
    /// A success Action is not stored, or its Do Date is no longer the
    /// entry's date. Nothing changed.
    ActionOffDay,
}

/// Loads and stores whole `DailyEntry` aggregates, one per date.
pub trait DailyEntryRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    /// The stored entry. A date that was never saved is `DailyEntry::empty`.
    fn get(&self, date: NaiveDate) -> impl Future<Output = Result<DailyEntry, Self::Error>> + Send;

    /// The stored entries of the days in `week`. A day never saved has none.
    fn in_week(
        &self,
        week: WeekStart,
    ) -> impl Future<Output = Result<Vec<DailyEntry>, Self::Error>> + Send;

    /// Stores `entry` if the stored version is still `loaded`, the version
    /// `entry` was loaded with, and every success Action is still on its day.
    fn save(
        &self,
        entry: &DailyEntry,
        loaded: i64,
    ) -> impl Future<Output = Result<DailyEntrySave, Self::Error>> + Send;
}

/// What happened when a new DuoCycle was offered for storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuoCycleInsert {
    Stored,
    /// A DuoCycle with the same id is already stored. Nothing changed.
    IdTaken,
    /// Another stored DuoCycle shares at least one day with it. Nothing changed.
    Overlaps,
    /// A priority names a Goal that is not stored. Nothing changed.
    GoalMissing,
}

/// What happened when a changed DuoCycle was offered for storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuoCycleSave {
    Stored,
    /// The DuoCycle is gone or another save landed since it was loaded.
    /// Nothing changed.
    Stale,
    /// A priority names a Goal that is not stored. Nothing changed.
    GoalMissing,
}

/// Loads and stores whole `DuoCycle` aggregates. The store, not the caller,
/// keeps DuoCycles from overlapping, so two racing creates cannot both land.
pub trait DuoCycleRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    fn get(
        &self,
        id: DuoCycleId,
    ) -> impl Future<Output = Result<Option<DuoCycle>, Self::Error>> + Send;

    /// Stores a new DuoCycle. A taken id wins over an overlap, and a create
    /// sees every create that finished before it, so a retry that races its
    /// first attempt finds the id taken.
    fn insert(
        &self,
        cycle: &DuoCycle,
    ) -> impl Future<Output = Result<DuoCycleInsert, Self::Error>> + Send;

    /// Stores `cycle` if the stored version is still `loaded`, the version
    /// `cycle` was loaded with.
    fn save(
        &self,
        cycle: &DuoCycle,
        loaded: i64,
    ) -> impl Future<Output = Result<DuoCycleSave, Self::Error>> + Send;

    /// The DuoCycle that `day` falls in, if any.
    fn containing(
        &self,
        day: NaiveDate,
    ) -> impl Future<Output = Result<Option<DuoCycle>, Self::Error>> + Send;
}

/// Loads and stores whole `WeeklyReview` aggregates, one per week.
pub trait WeeklyReviewRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    /// The stored review. A week that was never saved is `WeeklyReview::empty`.
    fn get(
        &self,
        week: WeekStart,
    ) -> impl Future<Output = Result<WeeklyReview, Self::Error>> + Send;

    /// Stores `review` if the stored version is still `loaded`, the version
    /// `review` was loaded with. Returns `false` and changes nothing when
    /// another save got there first.
    fn save(
        &self,
        review: &WeeklyReview,
        loaded: i64,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;
}
