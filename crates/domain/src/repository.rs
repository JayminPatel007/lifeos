use std::future::Future;
use std::ops::RangeInclusive;

use chrono::NaiveDate;

use crate::{
    Action, ActionGroup, ActionId, AnnualReview, Branch, DailyEntry, Dropped, DuoCycle, DuoCycleId,
    DuoCycleReview, Goal, GoalId, GoalStatus, GuidingPrinciples, IdKind, IdMatch, IdStart,
    Interaction, InteractionId, LifeAspiration, LifeAspirationId, LinkTitles, NeuroBit, NeuroBitId,
    NeuroBitSummary, Notable, NotableEntry, NotableId, NotableKind, OpenActionCounts, Person,
    PersonId, PillarsAndPurpose, Project, ProjectId, ProjectStatus, RecordedEntry, Routine,
    RoutineId, RoutineStatus, SearchEntry, Topic, TopicId, TopicLinkCounts, TrackerEntry,
    TrackerId, TrackerLineup, WeekStart, WeeklyReview, Year,
};

/// What happened when a new Action was offered for storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionInsert {
    Stored,
    /// An Action with the same id is already stored. Nothing changed.
    IdTaken,
    /// The Project or Routine the Action links to is not stored. Nothing changed.
    LinkMissing,
    /// The NeuroBit the Action puts to use is not stored. Nothing changed.
    NeuroBitMissing(NeuroBitId),
    /// The Person the Action is about is not stored. Nothing changed.
    PersonMissing(PersonId),
    /// The Routine the Action links to already has an Action on its Do Date
    /// that is not dropped. Nothing changed.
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
    /// The NeuroBit the Action puts to use is not stored. Nothing changed.
    NeuroBitMissing(NeuroBitId),
    /// The Person the Action is about is not stored. Nothing changed.
    PersonMissing(PersonId),
    /// The Routine the Action links to already has another Action on its
    /// Do Date that is not dropped. Nothing changed.
    RoutineDayTaken,
    /// The Action links to this Topic, which is not stored. Nothing changed.
    TopicMissing(TopicId),
}

/// What happened when a changed group of Actions was offered for storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupSave {
    Stored,
    /// One of the Actions or days changed since it was loaded. Nothing changed.
    Stale,
    /// The Routine of this Action already has another one on its Do Date that
    /// is not dropped. Nothing changed.
    RoutineDayTaken(ActionId),
}

/// Loads and stores whole `Action` aggregates. The server implements it over
/// Postgres. The futures are `Send` so a multi-threaded runtime can hold them.
pub trait ActionRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    fn get(&self, id: ActionId)
    -> impl Future<Output = Result<Option<Action>, Self::Error>> + Send;

    /// Stores a new Action, which has no Topics yet. Changes nothing when
    /// its id is taken, its link, NeuroBit or Person is not stored, or its
    /// Routine already has an Action on its Do Date.
    fn insert(
        &self,
        action: &Action,
    ) -> impl Future<Output = Result<ActionInsert, Self::Error>> + Send;

    /// Stores `action` over the stored Action with its id, if the stored
    /// Action is still `loaded`, the one `action` was changed from. Returns
    /// `Stale` when another write landed since, so that write is never undone.
    /// The Topics are the exception: when `action`'s differ from `loaded`'s,
    /// they replace the stored Topics whatever those are now, so the last
    /// Topic change wins. Every Topic change sends the whole set.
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

    /// Stores an Action that left its day, by a move or by a drop, like
    /// `update`, and in the same transaction stores `left_day`, the daily
    /// entry of the day it left, if that entry's stored version is still `left_day_loaded`.
    /// Returns `Stale` and changes nothing when either changed since it was
    /// loaded, including when a star on the left day still names the Action.
    fn update_leaving(
        &self,
        action: &Action,
        loaded: &Action,
        left_day: &DailyEntry,
        left_day_loaded: i64,
    ) -> impl Future<Output = Result<ActionUpdate, Self::Error>> + Send;

    /// The stored Actions among `ids`, with the entry of every day that one of
    /// them is due on, and of each of `days`.
    fn group(
        &self,
        ids: &[ActionId],
        days: &[NaiveDate],
    ) -> impl Future<Output = Result<ActionGroup, Self::Error>> + Send;

    /// Stores what changed in `group` since it was `loaded`, all of it or nothing.
    fn save_group(
        &self,
        group: &ActionGroup,
        loaded: &ActionGroup,
    ) -> impl Future<Output = Result<GroupSave, Self::Error>> + Send;

    /// Every Action that `FocusView::build` could show for `today`: open ones
    /// with a Do Date on or before `today` or that wait, and ones completed on
    /// `today`.
    /// Beside them, the title of each Project and Routine those Actions link to.
    fn focus_candidates(
        &self,
        today: NaiveDate,
    ) -> impl Future<Output = Result<(Vec<Action>, LinkTitles), Self::Error>> + Send;

    /// The Action that `routine` has on `day`, if any. A dropped one does not count.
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

    /// Every Action completed on a day in `days`, in no set order.
    fn completed_in(
        &self,
        days: RangeInclusive<NaiveDate>,
    ) -> impl Future<Output = Result<Vec<Action>, Self::Error>> + Send;

    /// The Actions that link to `topic` and are open or were completed on a
    /// day in `done_in`: what `TopicPage::build` shows.
    fn on_topic(
        &self,
        topic: TopicId,
        done_in: RangeInclusive<NaiveDate>,
    ) -> impl Future<Output = Result<Vec<Action>, Self::Error>> + Send;

    /// Every open Action, every Action completed or dropped on one of `days`,
    /// and every one that is due on one of them or was when it passed, by Do
    /// Date, then id. So it holds all that those days' lists show.
    fn open_or_on(
        &self,
        days: RangeInclusive<NaiveDate>,
    ) -> impl Future<Output = Result<Vec<Action>, Self::Error>> + Send;

    /// For each Project and Routine with a done Action, the one completed
    /// last, latest first. Of two completed on the same day, the one that was
    /// created last.
    fn last_done(&self) -> impl Future<Output = Result<Vec<Action>, Self::Error>> + Send;

    /// Every Action that links to `project`, whatever its state, by Do Date, then id.
    fn of_project(
        &self,
        project: ProjectId,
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

/// What happened when the Topics of a stored Goal were offered for storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopicsSave {
    Stored,
    /// The Goal is not stored. Nothing changed.
    OwnerMissing,
    /// This Topic is not stored. Nothing changed.
    TopicMissing(TopicId),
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

    /// Stores `aspiration`'s activity. Returns `false` when that one is stored
    /// already.
    fn save_activity(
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

    /// Stores a new Goal, which has no Topics yet.
    fn insert(&self, goal: &Goal) -> impl Future<Output = Result<ChildInsert, Self::Error>> + Send;

    /// Stores `goal`'s status, start, and day of a drop only if the stored status is still `loaded`,
    /// the one it was loaded with. Returns `false` and changes nothing when
    /// another write got there first.
    fn save_status(
        &self,
        goal: &Goal,
        loaded: GoalStatus,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

    /// Stores `goal`'s aspiration, title, target and start. The last save wins.
    /// Returns `false` and changes nothing when the aspiration is not stored.
    fn save_details(&self, goal: &Goal) -> impl Future<Output = Result<bool, Self::Error>> + Send;

    /// Stores what measures `goal`. No other save writes it, and the
    /// last save wins. Returns `false` and changes nothing when the Tracker is
    /// not stored.
    fn save_measure(&self, goal: &Goal) -> impl Future<Output = Result<bool, Self::Error>> + Send;

    fn list_for_aspiration(
        &self,
        aspiration: LifeAspirationId,
    ) -> impl Future<Output = Result<Vec<Goal>, Self::Error>> + Send;

    /// Every Goal, by target date, then creation order.
    fn list(&self) -> impl Future<Output = Result<Vec<Goal>, Self::Error>> + Send;

    /// Replaces the stored Topics of `goal` with its Topics. A status change
    /// never writes Topics, so the two never undo each other, and the last
    /// Topic change wins.
    fn save_topics(
        &self,
        goal: &Goal,
    ) -> impl Future<Output = Result<TopicsSave, Self::Error>> + Send;

    /// The Goals that link to `topic`, in no set order.
    fn on_topic(
        &self,
        topic: TopicId,
    ) -> impl Future<Output = Result<Vec<Goal>, Self::Error>> + Send;
}

/// Loads and stores a `Branch`, all of it or nothing.
pub trait BranchRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    /// The Goal with its Projects, and the open Actions of those and of its
    /// Routines. `None` when it is not stored.
    fn of_goal(
        &self,
        goal: GoalId,
    ) -> impl Future<Output = Result<Option<Branch>, Self::Error>> + Send;

    /// The Project with its open Actions. `None` when it is not stored.
    fn of_project(
        &self,
        project: ProjectId,
    ) -> impl Future<Output = Result<Option<Branch>, Self::Error>> + Send;

    /// The Routine with its open Actions. `None` when it is not stored.
    fn of_routine(
        &self,
        routine: RoutineId,
    ) -> impl Future<Output = Result<Option<Branch>, Self::Error>> + Send;

    /// What of `dropped` is stored. Leaves out each Action that is no longer
    /// dropped, and each whose Routine has another Action on that day now.
    fn of_drop(
        &self,
        dropped: &Dropped,
    ) -> impl Future<Output = Result<Branch, Self::Error>> + Send;

    /// Stores the statuses, the states, and the stars that changed since
    /// `branch` was `loaded`. Returns `false` and changes nothing when another
    /// write got to one of them first.
    fn save(
        &self,
        branch: &Branch,
        loaded: &Branch,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;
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

    /// Stores `project`'s title and target. The last save wins.
    fn save_details(
        &self,
        project: &Project,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send;

    /// Every Project, by target date, then creation order.
    fn list(&self) -> impl Future<Output = Result<Vec<Project>, Self::Error>> + Send;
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

    /// Stores `routine`'s status if the stored status is still `loaded`, the
    /// one `routine` was loaded with. Returns `false` and changes nothing
    /// when another change got there first.
    fn save_status(
        &self,
        routine: &Routine,
        loaded: RoutineStatus,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

    /// Stores `routine`'s title, days and start. The last save wins.
    fn save_details(
        &self,
        routine: &Routine,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send;

    /// Stores the last day `routine` was planned for, unless a later one is stored.
    fn save_planned_through(
        &self,
        routine: &Routine,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send;

    /// The Routines of every Goal under `aspiration`.
    fn list_for_aspiration(
        &self,
        aspiration: LifeAspirationId,
    ) -> impl Future<Output = Result<Vec<Routine>, Self::Error>> + Send;

    /// Every Routine, also those without a Goal, in creation order.
    fn list(&self) -> impl Future<Output = Result<Vec<Routine>, Self::Error>> + Send;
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

    /// Those of `actions` that are success Actions of their Do Date, whatever
    /// their state, in no set order.
    fn starred(
        &self,
        actions: &[ActionId],
    ) -> impl Future<Output = Result<Vec<ActionId>, Self::Error>> + Send;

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
    /// It moved onto a day of another DuoCycle. Nothing changed.
    Overlaps,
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

    /// Removes the DuoCycle with its priorities if the stored version is
    /// still `loaded`. `false` when it is not, or the DuoCycle is gone.
    fn remove(
        &self,
        id: DuoCycleId,
        loaded: i64,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

    /// Every DuoCycle, by start.
    fn list(&self) -> impl Future<Output = Result<Vec<DuoCycle>, Self::Error>> + Send;

    /// The DuoCycle that `day` falls in, if any.
    fn containing(
        &self,
        day: NaiveDate,
    ) -> impl Future<Output = Result<Option<DuoCycle>, Self::Error>> + Send;

    /// The DuoCycles that start on a day in `days`, in no set order.
    fn starting_in(
        &self,
        days: RangeInclusive<NaiveDate>,
    ) -> impl Future<Output = Result<Vec<DuoCycle>, Self::Error>> + Send;
}

/// Loads and stores whole `DuoCycleReview` aggregates, one per DuoCycle.
pub trait DuoCycleReviewRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    /// The stored review. A DuoCycle that was never reviewed has
    /// `DuoCycleReview::empty`.
    fn get(
        &self,
        cycle: DuoCycleId,
    ) -> impl Future<Output = Result<DuoCycleReview, Self::Error>> + Send;

    /// Stores `review` if the stored version is still `loaded`, as
    /// `WeeklyReviewRepository::save` does. Its DuoCycle must be stored.
    fn save(
        &self,
        review: &DuoCycleReview,
        loaded: i64,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

    /// Every stored review, by the start of its DuoCycle.
    fn list(&self) -> impl Future<Output = Result<Vec<DuoCycleReview>, Self::Error>> + Send;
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

    /// The stored reviews of the weeks whose Monday is in `mondays`, in no
    /// set order. A week never saved has none.
    fn of_weeks_in(
        &self,
        mondays: RangeInclusive<NaiveDate>,
    ) -> impl Future<Output = Result<Vec<WeeklyReview>, Self::Error>> + Send;
}

/// Loads and stores whole `AnnualReview` aggregates, one per year.
pub trait AnnualReviewRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    /// The stored review, or `None` for a year that was never saved.
    fn get(
        &self,
        year: Year,
    ) -> impl Future<Output = Result<Option<AnnualReview>, Self::Error>> + Send;

    /// Stores `review` if the stored version is still `loaded`, the version
    /// `review` was loaded with. Returns `false` and changes nothing when
    /// another save got there first.
    fn save(
        &self,
        review: &AnnualReview,
        loaded: i64,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

    /// The first day with anything in it: an Action that was on it or was done
    /// on it, a daily entry, a Tracker value, or a day of a week with a
    /// review. Dropped Actions do not count. `None` before the first use.
    fn first_day(&self) -> impl Future<Output = Result<Option<NaiveDate>, Self::Error>> + Send;
}

/// What happened when a new Topic was offered for storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopicInsert {
    Stored,
    /// A Topic with the same id is already stored. Nothing changed.
    IdTaken,
    /// Another Topic has a title with the same key. Nothing changed.
    TitleTaken,
}

/// What happened when a changed Topic was offered for storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopicUpdate {
    Stored,
    /// No Topic has the id. Nothing changed.
    Missing,
    /// Another Topic has a title with the same key. Nothing changed.
    TitleTaken,
}

/// Loads and stores whole `Topic` aggregates. The store, not the caller,
/// keeps two Topics from sharing a title key, so two racing creates of
/// "Running" and "running" cannot both land.
pub trait TopicRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    fn get(&self, id: TopicId) -> impl Future<Output = Result<Option<Topic>, Self::Error>> + Send;

    /// Stores a new Topic. A taken id wins over a taken title, so a retry
    /// finds its id taken.
    fn insert(
        &self,
        topic: &Topic,
    ) -> impl Future<Output = Result<TopicInsert, Self::Error>> + Send;

    /// Stores `topic` over the stored Topic with its id. The last update wins.
    fn update(
        &self,
        topic: &Topic,
    ) -> impl Future<Output = Result<TopicUpdate, Self::Error>> + Send;

    /// Every Topic with how many of each kind link to it, by title key,
    /// then creation order.
    fn list(
        &self,
    ) -> impl Future<Output = Result<Vec<(Topic, TopicLinkCounts)>, Self::Error>> + Send;
}

/// What happened when a new NeuroBit was offered for storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeuroBitInsert {
    Stored,
    /// A NeuroBit with the same id is already stored. Nothing changed.
    IdTaken,
    /// The NeuroBit links to this Topic, which is not stored. Nothing changed.
    TopicMissing(TopicId),
}

/// What happened when a changed NeuroBit was offered for storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeuroBitSave {
    Stored,
    /// The NeuroBit is gone or another save landed since it was loaded.
    /// Nothing changed.
    Stale,
    /// The NeuroBit links to this Topic, which is not stored. Nothing changed.
    TopicMissing(TopicId),
}

/// Loads and stores whole `NeuroBit` aggregates, Topics included.
pub trait NeuroBitRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    fn get(
        &self,
        id: NeuroBitId,
    ) -> impl Future<Output = Result<Option<NeuroBit>, Self::Error>> + Send;

    /// Stores a new NeuroBit and its Topics together. A taken id wins over a
    /// missing Topic, so a retry finds its id taken.
    fn insert(
        &self,
        bit: &NeuroBit,
    ) -> impl Future<Output = Result<NeuroBitInsert, Self::Error>> + Send;

    /// Stores `bit` and its Topics together if the stored version is still
    /// `loaded`, the version `bit` was loaded with.
    fn save(
        &self,
        bit: &NeuroBit,
        loaded: i64,
    ) -> impl Future<Output = Result<NeuroBitSave, Self::Error>> + Send;

    /// Every NeuroBit, by title with case ignored, then creation order.
    fn list(&self) -> impl Future<Output = Result<Vec<NeuroBit>, Self::Error>> + Send;

    /// Every NeuroBit in `list` order, without its body.
    fn summaries(&self) -> impl Future<Output = Result<Vec<NeuroBitSummary>, Self::Error>> + Send;

    /// The NeuroBits that link to `topic`, in `list` order, without their
    /// bodies.
    fn on_topic(
        &self,
        topic: TopicId,
    ) -> impl Future<Output = Result<Vec<NeuroBitSummary>, Self::Error>> + Send;
}

/// What happened when a new Person was offered for storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonInsert {
    Stored,
    /// A Person with the same id is already stored. Nothing changed.
    IdTaken,
    /// The Person links to this Topic, which is not stored. Nothing changed.
    TopicMissing(TopicId),
}

/// What happened when a changed Person was offered for storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonSave {
    Stored,
    /// The Person is gone or another save landed since it was loaded.
    /// Nothing changed.
    Stale,
    /// The Person links to this Topic, which is not stored. Nothing changed.
    TopicMissing(TopicId),
}

/// Loads and stores whole `Person` aggregates, each beside the date of its
/// newest interaction where a list shows it.
pub trait PersonRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    fn get(&self, id: PersonId)
    -> impl Future<Output = Result<Option<Person>, Self::Error>> + Send;

    /// Stores a new Person with its Topics. A taken id wins over a missing
    /// Topic, so a retry finds its id taken.
    fn insert(
        &self,
        person: &Person,
    ) -> impl Future<Output = Result<PersonInsert, Self::Error>> + Send;

    /// Stores `person` if the stored version is still `loaded`, the version
    /// `person` was loaded with.
    fn save(
        &self,
        person: &Person,
        loaded: i64,
    ) -> impl Future<Output = Result<PersonSave, Self::Error>> + Send;

    /// Every Person and the date of their newest interaction, by name with
    /// case ignored, then creation order.
    fn list(
        &self,
    ) -> impl Future<Output = Result<Vec<(Person, Option<NaiveDate>)>, Self::Error>> + Send;

    /// The People that link to `topic`, ordered and dated like `list`.
    fn on_topic(
        &self,
        topic: TopicId,
    ) -> impl Future<Output = Result<Vec<(Person, Option<NaiveDate>)>, Self::Error>> + Send;
}

/// What happened when a new Interaction was offered for storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionInsert {
    Stored,
    /// An Interaction with the same id is already stored. Nothing changed.
    IdTaken,
    /// The Person it belongs to is not stored. Nothing changed.
    PersonMissing,
    /// The Interaction links to this Topic, which is not stored. Nothing changed.
    TopicMissing(TopicId),
}

/// What happened when a changed Interaction was offered for storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionUpdate {
    Stored,
    /// No Interaction has the id. Nothing changed.
    Missing,
    /// The Interaction links to this Topic, which is not stored. Nothing changed.
    TopicMissing(TopicId),
}

/// Loads and stores whole `Interaction` aggregates. None is ever deleted.
pub trait InteractionRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    fn get(
        &self,
        id: InteractionId,
    ) -> impl Future<Output = Result<Option<Interaction>, Self::Error>> + Send;

    /// Stores a new Interaction with its Topics. A taken id wins over a
    /// missing Person or Topic.
    fn insert(
        &self,
        interaction: &Interaction,
    ) -> impl Future<Output = Result<InteractionInsert, Self::Error>> + Send;

    /// Stores `interaction` and its Topics over the stored one with its id.
    /// The last update wins.
    fn update(
        &self,
        interaction: &Interaction,
    ) -> impl Future<Output = Result<InteractionUpdate, Self::Error>> + Send;

    /// Every Interaction of `person`, in no set order.
    fn of_person(
        &self,
        person: PersonId,
    ) -> impl Future<Output = Result<Vec<Interaction>, Self::Error>> + Send;

    /// Every Person's interactions on or after `from`, by Person id, then
    /// newest first.
    fn since(
        &self,
        from: NaiveDate,
    ) -> impl Future<Output = Result<Vec<Interaction>, Self::Error>> + Send;
}

/// What happened when a new Notable was offered for storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotableInsert {
    Stored,
    /// A Notable with the same id is already stored. Nothing changed.
    IdTaken,
    /// Another Notable marks the same item. Nothing changed.
    ItemTaken,
    /// The item is not stored. Nothing changed.
    ItemMissing,
}

/// Loads and stores whole `Notable` aggregates. The store, not the caller,
/// keeps an item to one Notable, so two racing marks cannot both land.
pub trait NotableRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    /// The Notable and its item's title.
    fn get(
        &self,
        id: NotableId,
    ) -> impl Future<Output = Result<Option<NotableEntry>, Self::Error>> + Send;

    /// Stores a new Notable. A taken id wins over a taken or missing item,
    /// so a retry finds its id taken.
    fn insert(
        &self,
        notable: &Notable,
    ) -> impl Future<Output = Result<NotableInsert, Self::Error>> + Send;

    /// Stores `notable`'s note over the stored one. The last edit wins.
    /// Returns `false` and changes nothing when none has the id.
    fn save_note(
        &self,
        notable: &Notable,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

    /// Removes the Notable if it is stored.
    fn delete(&self, id: NotableId) -> impl Future<Output = Result<(), Self::Error>> + Send;

    /// The Notables marked in `year`, or every Notable when `None`, each
    /// with its item's title, by day marked, newest first, then the one
    /// marked later first.
    fn list(
        &self,
        year: Option<Year>,
    ) -> impl Future<Output = Result<Vec<NotableEntry>, Self::Error>> + Send;

    /// How many Notables of each kind were marked in `year`, in
    /// `NotableKind::ALL` order, zero counts included.
    fn count_by_kind(
        &self,
        year: Year,
    ) -> impl Future<Output = Result<[(NotableKind, u32); 5], Self::Error>> + Send;
}

/// Loads and stores the one `TrackerLineup`, every Tracker together. The
/// store runs one change at a time, so two racing defines at the limit of
/// active Trackers cannot both land.
pub trait TrackerRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    /// Every Tracker, archived ones included.
    fn lineup(&self) -> impl Future<Output = Result<TrackerLineup, Self::Error>> + Send;

    /// Loads the lineup, applies `change` to it, and stores each Tracker
    /// that `change` added or changed, with no other change in between.
    /// When `change` fails, nothing is stored and its error comes back
    /// inside `Ok`.
    fn change<T, X, F>(
        &self,
        change: F,
    ) -> impl Future<Output = Result<Result<T, X>, Self::Error>> + Send
    where
        F: FnOnce(&mut TrackerLineup) -> Result<T, X> + Send,
        T: Send,
        X: Send;
}

/// Loads and stores Tracker values, at most one per Tracker per day.
pub trait TrackerEntryRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    /// Stores `entry` over any value its Tracker has on its day, with no
    /// other change of that value in between. Returns `None` and changes
    /// nothing when the Tracker is archived or gone by the time of the
    /// write, so a value never lands after an archive.
    fn record(
        &self,
        entry: TrackerEntry,
    ) -> impl Future<Output = Result<Option<RecordedEntry>, Self::Error>> + Send;

    /// Removes the value `tracker` has on `on`, if any. Returns `false` and
    /// changes nothing when the Tracker is archived or gone.
    fn clear(
        &self,
        tracker: TrackerId,
        on: NaiveDate,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

    /// The latest value of each Tracker on `until` or before, by Tracker id.
    fn latest(
        &self,
        until: NaiveDate,
    ) -> impl Future<Output = Result<Vec<TrackerEntry>, Self::Error>> + Send;

    /// Every value on a day in `days`, archived Trackers' included, by day,
    /// then Tracker id.
    fn in_days(
        &self,
        days: RangeInclusive<NaiveDate>,
    ) -> impl Future<Output = Result<Vec<TrackerEntry>, Self::Error>> + Send;
}

/// Reads the texts of every aggregate that a search looks through.
pub trait SearchRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    /// In any order.
    fn entries(&self) -> impl Future<Output = Result<Vec<SearchEntry>, Self::Error>> + Send;

    /// What of `kind` has an id that starts with `start`, at most `limit`, by
    /// id from the highest, which is the newest first.
    fn starting_with(
        &self,
        kind: IdKind,
        start: IdStart,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<IdMatch>, Self::Error>> + Send;
}

/// Loads and stores the one page of Guiding Principles.
pub trait GuidingPrinciplesRepository {
    type Error: std::error::Error + Send + Sync + 'static;

    /// The stored page. Before the first save it is empty, at version 0.
    fn get(&self) -> impl Future<Output = Result<GuidingPrinciples, Self::Error>> + Send;

    /// Stores `page` if the stored version is still `loaded`. Returns `false`
    /// and changes nothing when another save got there first.
    fn save(
        &self,
        page: &GuidingPrinciples,
        loaded: i64,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;
}
