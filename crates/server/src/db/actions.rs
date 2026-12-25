use std::collections::BTreeSet;
use std::iter::zip;
use std::ops::RangeInclusive;

use chrono::{NaiveDate, NaiveTime};
use domain::{
    Action, ActionDetails, ActionGroup, ActionId, ActionInsert, ActionLink, ActionRepository,
    ActionState, ActionUpdate, DailyEntry, DailyEntrySave, GoalId, GroupSave, LinkTitles,
    NeuroBitId, PersonId, Priority, ProjectId, RoutineId, TimeOfDay, Title, TopicId, WeekStart,
};
use sqlx::postgres::PgQueryResult;
use sqlx::{PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

use crate::db::cycles::{self, entries_on, store_entry};
use crate::db::knowledge::{TopicLinks, replace_topics, topic_set};

/// The columns of an `ActionRow` for the Action `a`.
macro_rules! action_columns {
    () => {
        "a.id, a.title, a.do_date, a.priority, a.completed_on, a.project_id, a.routine_id, \
         a.do_time, ARRAY(SELECT l.topic_id FROM action_topics l WHERE l.action_id = a.id \
         ORDER BY l.topic_id) AS topic_ids, a.dropped_on, \
         ARRAY(SELECT p.day FROM action_passed_days p WHERE p.action_id = a.id) AS passed_days, \
         a.neurobit_id, a.note, a.person_id, a.waiting_since, a.deadline"
    };
}

const ACTION_TOPICS: TopicLinks = TopicLinks {
    delete: "DELETE FROM action_topics WHERE action_id = $1",
    insert: "INSERT INTO action_topics (action_id, topic_id) \
             SELECT $1, t.id FROM topics t WHERE t.id = ANY($2) RETURNING topic_id",
};

/// The foreign key from a star to its Action and the day the Action is on.
const STAR_ON_DAY: &str = "daily_entry_stars_action_on_day";

/// The foreign key from an Action to the NeuroBit it puts to use.
const NEUROBIT: &str = "actions_neurobit";

/// The foreign key from an Action to the Person it is about.
const PERSON: &str = "actions_person";

pub struct PgActions {
    pool: PgPool,
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error(transparent)]
    Entry(#[from] cycles::DbError),
    #[error("stored Action {id} has a bad {field}: {reason}")]
    BadRow {
        id: Uuid,
        field: &'static str,
        reason: String,
    },
}

/// One stored Action, as `action_columns!` reads it.
#[derive(sqlx::FromRow)]
struct ActionRow {
    id: Uuid,
    title: String,
    do_date: NaiveDate,
    priority: String,
    completed_on: Option<NaiveDate>,
    project_id: Option<Uuid>,
    routine_id: Option<Uuid>,
    do_time: Option<NaiveTime>,
    topic_ids: Vec<Uuid>,
    dropped_on: Option<NaiveDate>,
    passed_days: Vec<NaiveDate>,
    neurobit_id: Option<Uuid>,
    note: String,
    person_id: Option<Uuid>,
    waiting_since: Option<NaiveDate>,
    deadline: Option<NaiveDate>,
}

#[derive(sqlx::FromRow)]
struct FocusRow {
    #[sqlx(flatten)]
    action: ActionRow,
    /// The title of the Project or Routine it links to.
    link_title: Option<String>,
}

impl PgActions {
    pub fn new(pool: PgPool) -> Self {
        PgActions { pool }
    }
}

impl ActionRepository for PgActions {
    type Error = DbError;

    async fn get(&self, id: ActionId) -> Result<Option<Action>, DbError> {
        let row: Option<ActionRow> = sqlx::query_as(concat!(
            "SELECT ",
            action_columns!(),
            " FROM actions a WHERE a.id = $1"
        ))
        .bind(Uuid::from(id))
        .fetch_optional(&self.pool)
        .await?;
        row.map(parse_row).transpose()
    }

    /// `ON CONFLICT (id) DO NOTHING` skips the row before its foreign key and
    /// the Routine's day are checked, so a taken id wins over both.
    async fn insert(&self, action: &Action) -> Result<ActionInsert, DbError> {
        debug_assert!(action.topics().is_empty(), "a new Action has no Topics");
        debug_assert!(action.note().is_empty(), "a new Action has no note");
        debug_assert!(action.state() == ActionState::Open, "a new Action is open");
        let (project, routine) = link_columns(action.link());
        let result = sqlx::query(
            "INSERT INTO actions \
             (id, title, do_date, priority, project_id, routine_id, neurobit_id, person_id, \
              do_time, deadline) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) ON CONFLICT (id) DO NOTHING",
        )
        .bind(Uuid::from(action.id()))
        .bind(action.title().as_str())
        .bind(action.do_date())
        .bind(priority_column(action.priority()))
        .bind(project)
        .bind(routine)
        .bind(action.neurobit().map(Uuid::from))
        .bind(action.person().map(Uuid::from))
        .bind(action.time().map(TimeOfDay::time))
        .bind(action.deadline())
        .execute(&self.pool)
        .await;
        Ok(match written(result, action)? {
            Written::Rows(1) => ActionInsert::Stored,
            Written::Rows(_) => ActionInsert::IdTaken,
            Written::LinkMissing => ActionInsert::LinkMissing,
            Written::NeuroBitMissing(bit) => ActionInsert::NeuroBitMissing(bit),
            Written::PersonMissing(person) => ActionInsert::PersonMissing(person),
            Written::RoutineDayTaken => ActionInsert::RoutineDayTaken,
        })
    }

    /// Only a change of the Topics or the passed days needs a transaction: the
    /// row's UPDATE takes the row lock that keeps two Topic changes of one
    /// Action from interleaving.
    async fn update(&self, action: &Action, loaded: &Action) -> Result<ActionUpdate, DbError> {
        if action.topics() == loaded.topics() && action.passed_days() == loaded.passed_days() {
            return update_row(&self.pool, action, loaded).await;
        }
        let mut tx = self.pool.begin().await?;
        let updated = update_whole(&mut tx, action, loaded).await?;
        if updated == ActionUpdate::Stored {
            tx.commit().await?;
        }
        Ok(updated)
    }

    async fn get_many(&self, ids: &[ActionId]) -> Result<Vec<Action>, DbError> {
        let ids: Vec<Uuid> = ids.iter().copied().map(Uuid::from).collect();
        let rows: Vec<ActionRow> = sqlx::query_as(concat!(
            "SELECT ",
            action_columns!(),
            " FROM actions a WHERE a.id = ANY($1)"
        ))
        .bind(&ids)
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_row).collect()
    }

    /// The left day's entry is written first, so its star is gone before
    /// the Action's day changes under the star foreign key.
    async fn update_leaving(
        &self,
        action: &Action,
        loaded: &Action,
        left_day: &DailyEntry,
        left_day_loaded: i64,
    ) -> Result<ActionUpdate, DbError> {
        let mut tx = self.pool.begin().await?;
        if left_day.version() != left_day_loaded {
            match store_entry(&mut tx, left_day, left_day_loaded).await? {
                DailyEntrySave::Stored => {}
                DailyEntrySave::Stale | DailyEntrySave::ActionOffDay => {
                    return Ok(ActionUpdate::Stale);
                }
            }
        }
        let updated = update_whole(&mut tx, action, loaded).await?;
        if updated == ActionUpdate::Stored {
            tx.commit().await?;
        }
        Ok(updated)
    }

    /// By id, so that two saves of the same Actions take their locks in one order.
    async fn group(&self, ids: &[ActionId], days: &[NaiveDate]) -> Result<ActionGroup, DbError> {
        let mut actions = self.get_many(ids).await?;
        actions.sort_unstable_by_key(|action| Uuid::from(action.id()));
        let days: BTreeSet<_> = (actions.iter().map(Action::do_date))
            .chain(days.iter().copied())
            .collect();
        let entries = entries_on(&self.pool, &Vec::from_iter(days)).await?;
        Ok(ActionGroup { actions, entries })
    }

    /// A star names an Action on its day. So a star that goes is removed
    /// before the Actions leave the day, and one that comes back is written
    /// after they are there again.
    async fn save_group(
        &self,
        group: &ActionGroup,
        loaded: &ActionGroup,
    ) -> Result<GroupSave, DbError> {
        let days: Vec<NaiveDate> = group.entries.iter().map(DailyEntry::date).collect();
        let mut tx = self.pool.begin().await?;
        // The same first lock as `store_entry`.
        sqlx::query("SELECT FROM daily_entries WHERE date = ANY($1) ORDER BY date FOR UPDATE")
            .bind(&days)
            .execute(&mut *tx)
            .await?;
        let mut stored = Vec::new();
        for (entry, was) in zip(&group.entries, &loaded.entries) {
            let mut left = was.clone();
            for id in was.success() {
                if !entry.success().contains(id) {
                    left.unstar(*id);
                }
            }
            if left.version() != was.version()
                && store_entry(&mut tx, &left, was.version()).await? != DailyEntrySave::Stored
            {
                return Ok(GroupSave::Stale);
            }
            stored.push(left.version());
        }
        for (action, was) in zip(&group.actions, &loaded.actions) {
            if (action.do_date(), action.state()) == (was.do_date(), was.state()) {
                continue;
            }
            match update_whole(&mut tx, action, was).await? {
                ActionUpdate::Stored => {}
                ActionUpdate::RoutineDayTaken => {
                    return Ok(GroupSave::RoutineDayTaken(action.id()));
                }
                // The links are as they were loaded, so any other answer
                // means that another write got there first.
                _ => return Ok(GroupSave::Stale),
            }
        }
        for (entry, version) in zip(&group.entries, stored) {
            if entry.version() != version
                && store_entry(&mut tx, entry, version).await? != DailyEntrySave::Stored
            {
                return Ok(GroupSave::Stale);
            }
        }
        tx.commit().await?;
        Ok(GroupSave::Stored)
    }

    async fn focus_candidates(
        &self,
        today: NaiveDate,
    ) -> Result<(Vec<Action>, LinkTitles), DbError> {
        let rows: Vec<FocusRow> = sqlx::query_as(concat!(
            "SELECT ",
            action_columns!(),
            ", COALESCE(p.title, r.title) AS link_title \
             FROM actions a \
             LEFT JOIN projects p ON p.id = a.project_id \
             LEFT JOIN routines r ON r.id = a.routine_id \
             WHERE (a.completed_on IS NULL AND a.dropped_on IS NULL \
             AND (a.do_date <= $1 OR a.waiting_since IS NOT NULL)) \
             OR a.completed_on = $1"
        ))
        .bind(today)
        .fetch_all(&self.pool)
        .await?;
        let mut actions = Vec::with_capacity(rows.len());
        let mut link_titles = LinkTitles::new();
        for FocusRow { action, link_title } in rows {
            let id = action.id;
            let action = parse_row(action)?;
            if let Some(link_title) = link_title {
                let link_title = Title::parse(&link_title).map_err(|e| DbError::BadRow {
                    id,
                    field: "link title",
                    reason: e.to_string(),
                })?;
                link_titles.insert(action.link(), link_title);
            }
            actions.push(action);
        }
        Ok((actions, link_titles))
    }

    async fn routine_action_on(
        &self,
        routine: RoutineId,
        day: NaiveDate,
    ) -> Result<Option<Action>, DbError> {
        let row: Option<ActionRow> = sqlx::query_as(concat!(
            "SELECT ",
            action_columns!(),
            " FROM actions a WHERE a.routine_id = $1 AND a.do_date = $2 \
             AND a.dropped_on IS NULL"
        ))
        .bind(Uuid::from(routine))
        .bind(day)
        .fetch_optional(&self.pool)
        .await?;
        row.map(parse_row).transpose()
    }

    /// Each half uses an index: completed_on's, and the stars' primary key.
    async fn completed_or_starred_in(&self, week: WeekStart) -> Result<Vec<Action>, DbError> {
        let [monday, .., sunday] = week.days();
        let rows: Vec<ActionRow> = sqlx::query_as(concat!(
            "SELECT ",
            action_columns!(),
            " FROM actions a WHERE a.completed_on BETWEEN $1 AND $2 \
             UNION \
             SELECT ",
            action_columns!(),
            " FROM daily_entry_stars s JOIN actions a ON a.id = s.action_id \
             WHERE s.date BETWEEN $1 AND $2"
        ))
        .bind(monday)
        .bind(sunday)
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_row).collect()
    }

    /// Uses the index on `completed_on`.
    async fn completed_in(&self, days: RangeInclusive<NaiveDate>) -> Result<Vec<Action>, DbError> {
        let rows: Vec<ActionRow> = sqlx::query_as(concat!(
            "SELECT ",
            action_columns!(),
            " FROM actions a WHERE a.completed_on BETWEEN $1 AND $2"
        ))
        .bind(days.start())
        .bind(days.end())
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_row).collect()
    }

    /// Each condition uses an index of its own.
    async fn open_or_on(&self, days: RangeInclusive<NaiveDate>) -> Result<Vec<Action>, DbError> {
        let rows: Vec<ActionRow> = sqlx::query_as(concat!(
            "SELECT ",
            action_columns!(),
            " FROM actions a WHERE a.id IN ( \
             SELECT id FROM actions WHERE (completed_on IS NULL AND dropped_on IS NULL) \
             OR completed_on BETWEEN $1 AND $2 \
             OR dropped_on BETWEEN $1 AND $2 \
             OR do_date BETWEEN $1 AND $2 \
             UNION \
             SELECT action_id FROM action_passed_days WHERE day BETWEEN $1 AND $2) \
             ORDER BY a.do_date, a.id"
        ))
        .bind(days.start())
        .bind(days.end())
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_row).collect()
    }

    async fn last_done(&self) -> Result<Vec<Action>, DbError> {
        let rows: Vec<ActionRow> = sqlx::query_as(concat!(
            "SELECT ",
            action_columns!(),
            " FROM actions a WHERE a.id IN ( \
             SELECT DISTINCT ON (project_id, routine_id) id FROM actions \
             WHERE completed_on IS NOT NULL \
             AND (project_id IS NOT NULL OR routine_id IS NOT NULL) \
             ORDER BY project_id, routine_id, completed_on DESC, created_at DESC, id) \
             ORDER BY a.completed_on DESC, a.created_at DESC, a.id"
        ))
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_row).collect()
    }

    async fn of_project(&self, project: ProjectId) -> Result<Vec<Action>, DbError> {
        let rows: Vec<ActionRow> = sqlx::query_as(concat!(
            "SELECT ",
            action_columns!(),
            " FROM actions a WHERE a.project_id = $1 ORDER BY a.do_date, a.id"
        ))
        .bind(Uuid::from(project))
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_row).collect()
    }

    /// Starts from the Topic's links, through their index on `topic_id`.
    async fn on_topic(
        &self,
        topic: TopicId,
        done_in: RangeInclusive<NaiveDate>,
    ) -> Result<Vec<Action>, DbError> {
        let rows: Vec<ActionRow> = sqlx::query_as(concat!(
            "SELECT ",
            action_columns!(),
            " FROM action_topics t JOIN actions a ON a.id = t.action_id \
             WHERE t.topic_id = $1 \
             AND ((a.completed_on IS NULL AND a.dropped_on IS NULL) \
             OR a.completed_on BETWEEN $2 AND $3)"
        ))
        .bind(Uuid::from(topic))
        .bind(done_in.start())
        .bind(done_in.end())
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_row).collect()
    }
}

/// The open Actions that link to `project`, by Do Date.
pub async fn open_of_project(pool: &PgPool, project: ProjectId) -> Result<Vec<Action>, DbError> {
    let rows: Vec<ActionRow> = sqlx::query_as(concat!(
        "SELECT ",
        action_columns!(),
        " FROM actions a WHERE a.project_id = $1 \
         AND a.completed_on IS NULL AND a.dropped_on IS NULL ORDER BY a.do_date, a.id"
    ))
    .bind(Uuid::from(project))
    .fetch_all(pool)
    .await?;
    rows.into_iter().map(parse_row).collect()
}

/// The open Actions that link to `routine`, by Do Date.
pub async fn open_of_routine(pool: &PgPool, routine: RoutineId) -> Result<Vec<Action>, DbError> {
    let rows: Vec<ActionRow> = sqlx::query_as(concat!(
        "SELECT ",
        action_columns!(),
        " FROM actions a WHERE a.routine_id = $1 \
         AND a.completed_on IS NULL AND a.dropped_on IS NULL ORDER BY a.do_date, a.id"
    ))
    .bind(Uuid::from(routine))
    .fetch_all(pool)
    .await?;
    rows.into_iter().map(parse_row).collect()
}

/// The open Actions that link to a Project or a Routine of `goal`, by Do Date.
pub async fn open_of_goal(pool: &PgPool, goal: GoalId) -> Result<Vec<Action>, DbError> {
    let rows: Vec<ActionRow> = sqlx::query_as(concat!(
        "SELECT ",
        action_columns!(),
        " FROM actions a WHERE (a.project_id IN (SELECT id FROM projects WHERE goal_id = $1) \
         OR a.routine_id IN (SELECT id FROM routines WHERE goal_id = $1)) \
         AND a.completed_on IS NULL AND a.dropped_on IS NULL ORDER BY a.do_date, a.id"
    ))
    .bind(Uuid::from(goal))
    .fetch_all(pool)
    .await?;
    rows.into_iter().map(parse_row).collect()
}

/// The dropped Actions among `ids`, without those that have to stay so because
/// their Routine has another Action on that day now.
pub async fn reopenable(pool: &PgPool, ids: &[ActionId]) -> Result<Vec<Action>, DbError> {
    let ids: Vec<Uuid> = ids.iter().copied().map(Uuid::from).collect();
    let rows: Vec<ActionRow> = sqlx::query_as(concat!(
        "SELECT ",
        action_columns!(),
        " FROM actions a WHERE a.id = ANY($1) AND a.dropped_on IS NOT NULL \
         AND NOT EXISTS (SELECT FROM actions o WHERE o.routine_id = a.routine_id \
         AND o.do_date = a.do_date AND o.dropped_on IS NULL) ORDER BY a.do_date, a.id"
    ))
    .bind(&ids)
    .fetch_all(pool)
    .await?;
    rows.into_iter().map(parse_row).collect()
}

/// Stores each of `actions` that was dropped or reopened since it was `loaded`,
/// and nothing else of it. `false` when one of them changed since. The caller
/// commits only on `true`.
pub async fn store_drops(
    executor: impl PgExecutor<'_>,
    actions: &[Action],
    loaded: &[Action],
) -> Result<bool, DbError> {
    let changed: Vec<(Uuid, Option<NaiveDate>, Option<NaiveDate>)> = zip(actions, loaded)
        .map(|(now, was)| {
            (
                now.id().into(),
                dropped_on(now.state()),
                dropped_on(was.state()),
            )
        })
        .filter(|(_, now, was)| now != was)
        .collect();
    let (ids, now, was) = changed.into_iter().fold(
        (Vec::new(), Vec::new(), Vec::new()),
        |mut columns, (id, now, was)| {
            columns.0.push(id);
            columns.1.push(now);
            columns.2.push(was);
            columns
        },
    );
    let result = sqlx::query(
        "UPDATE actions a SET dropped_on = c.now \
         FROM unnest($1::uuid[], $2::date[], $3::date[]) AS c(id, now, was) \
         WHERE a.id = c.id AND a.completed_on IS NULL AND a.dropped_on IS NOT DISTINCT FROM c.was",
    )
    .bind(&ids)
    .bind(&now)
    .bind(&was)
    .execute(executor)
    .await;
    match result {
        Ok(done) => Ok(done.rows_affected() == ids.len() as u64),
        // A star or a Routine's Action that landed since the load.
        Err(sqlx::Error::Database(e))
            if e.is_foreign_key_violation() || e.is_unique_violation() =>
        {
            Ok(false)
        }
        Err(e) => Err(e.into()),
    }
}

/// `update_row` inside `conn`'s transaction, with the passed days and the
/// Topics if they changed. The caller commits only on `Stored`.
///
/// A star names the Action either on its day or on a passed day. So a new
/// passed day takes its star before the row moves off it, and one that the
/// row moves back to gives its star up after.
async fn update_whole(
    conn: &mut PgConnection,
    action: &Action,
    loaded: &Action,
) -> Result<ActionUpdate, DbError> {
    let id = Uuid::from(action.id());
    let days = |of: &Action, but_not: &Action| -> Vec<NaiveDate> {
        let days = of.passed_days().difference(but_not.passed_days());
        days.copied().collect()
    };
    let (kept, back) = (days(action, loaded), days(loaded, action));
    // The same first lock as `store_entry`, which writes the stars too.
    sqlx::query("SELECT FROM daily_entries WHERE date = ANY($1 || $2) FOR UPDATE")
        .bind(&kept)
        .bind(&back)
        .execute(&mut *conn)
        .await?;
    if !kept.is_empty() {
        sqlx::query(
            "INSERT INTO action_passed_days (action_id, day) SELECT $1, unnest($2::date[]) \
             ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .bind(&kept)
        .execute(&mut *conn)
        .await?;
        set_star_passed(conn, id, &kept, true).await?;
    }
    let updated = update_row(&mut *conn, action, loaded).await?;
    if updated != ActionUpdate::Stored {
        return Ok(updated);
    }
    if !back.is_empty() {
        set_star_passed(conn, id, &back, false).await?;
        sqlx::query("DELETE FROM action_passed_days WHERE action_id = $1 AND day = ANY($2)")
            .bind(id)
            .bind(&back)
            .execute(&mut *conn)
            .await?;
    }
    if action.topics() == loaded.topics() {
        return Ok(updated);
    }
    let missing = replace_topics(conn, &ACTION_TOPICS, action.id().into(), action.topics()).await?;
    Ok(missing.map_or(ActionUpdate::Stored, ActionUpdate::TopicMissing))
}

async fn set_star_passed(
    conn: &mut PgConnection,
    action: Uuid,
    days: &[NaiveDate],
    has_passed: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE daily_entry_stars SET has_passed = $3 WHERE action_id = $1 AND date = ANY($2)",
    )
    .bind(action)
    .bind(days)
    .bind(has_passed)
    .execute(conn)
    .await
    .map(|_| ())
}

/// Stores `action` over the row that still holds `loaded`.
async fn update_row(
    executor: impl PgExecutor<'_>,
    action: &Action,
    loaded: &Action,
) -> Result<ActionUpdate, DbError> {
    let (project, routine) = link_columns(action.link());
    let (loaded_project, loaded_routine) = link_columns(loaded.link());
    let result = sqlx::query(
        "UPDATE actions SET title = $2, do_date = $3, priority = $4, completed_on = $5, \
         project_id = $6, routine_id = $7, do_time = $8, dropped_on = $9, \
         neurobit_id = $10, note = $11, person_id = $12, waiting_since = $13, deadline = $14 \
         WHERE id = $1 \
         AND (title, do_date, priority, completed_on, project_id, routine_id, do_time, \
         dropped_on, neurobit_id, note, person_id, waiting_since, deadline) \
         IS NOT DISTINCT FROM ($15, $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26, $27)",
    )
    .bind(Uuid::from(action.id()))
    .bind(action.title().as_str())
    .bind(action.do_date())
    .bind(priority_column(action.priority()))
    .bind(completed_on(action.state()))
    .bind(project)
    .bind(routine)
    .bind(action.time().map(TimeOfDay::time))
    .bind(dropped_on(action.state()))
    .bind(action.neurobit().map(Uuid::from))
    .bind(action.note())
    .bind(action.person().map(Uuid::from))
    .bind(action.details().waiting_since)
    .bind(action.deadline())
    .bind(loaded.title().as_str())
    .bind(loaded.do_date())
    .bind(priority_column(loaded.priority()))
    .bind(completed_on(loaded.state()))
    .bind(loaded_project)
    .bind(loaded_routine)
    .bind(loaded.time().map(TimeOfDay::time))
    .bind(dropped_on(loaded.state()))
    .bind(loaded.neurobit().map(Uuid::from))
    .bind(loaded.note())
    .bind(loaded.person().map(Uuid::from))
    .bind(loaded.details().waiting_since)
    .bind(loaded.deadline())
    .execute(executor)
    .await;
    Ok(match written(result, action)? {
        Written::Rows(1) => ActionUpdate::Stored,
        Written::Rows(_) => ActionUpdate::Stale,
        Written::LinkMissing => ActionUpdate::LinkMissing,
        Written::NeuroBitMissing(bit) => ActionUpdate::NeuroBitMissing(bit),
        Written::PersonMissing(person) => ActionUpdate::PersonMissing(person),
        Written::RoutineDayTaken => ActionUpdate::RoutineDayTaken,
    })
}

/// How an INSERT or UPDATE of one Action ended.
enum Written {
    Rows(u64),
    /// The Project or Routine the Action links to is not stored.
    LinkMissing,
    /// The NeuroBit the Action puts to use is not stored.
    NeuroBitMissing(NeuroBitId),
    /// The Person the Action is about is not stored.
    PersonMissing(PersonId),
    /// The Routine already has another Action on the Do Date. The id is
    /// never the clash: an INSERT skips a taken id and an UPDATE keeps it.
    RoutineDayTaken,
}

fn written(
    result: Result<PgQueryResult, sqlx::Error>,
    action: &Action,
) -> Result<Written, DbError> {
    let error = match result {
        Ok(done) => return Ok(Written::Rows(done.rows_affected())),
        Err(sqlx::Error::Database(e)) => e,
        Err(e) => return Err(e.into()),
    };
    match (error.constraint(), action.neurobit(), action.person()) {
        // A star still names the Action on the day it is leaving, so the
        // daily entry changed since it was loaded: the write is stale.
        (Some(STAR_ON_DAY), _, _) => Ok(Written::Rows(0)),
        (Some(NEUROBIT), Some(bit), _) => Ok(Written::NeuroBitMissing(bit)),
        (Some(PERSON), _, Some(person)) => Ok(Written::PersonMissing(person)),
        _ if error.is_foreign_key_violation() => Ok(Written::LinkMissing),
        _ if error.is_unique_violation() => Ok(Written::RoutineDayTaken),
        _ => Err(sqlx::Error::Database(error).into()),
    }
}

/// The one place a stored row becomes an `Action`. A row the domain rejects
/// is an error for the request, not a panic.
fn parse_row(row: ActionRow) -> Result<Action, DbError> {
    let id = row.id;
    let bad = |field, reason: String| DbError::BadRow { id, field, reason };
    let title = Title::parse(&row.title).map_err(|e| bad("title", e.to_string()))?;
    let priority = parse_priority(&row.priority)
        .ok_or_else(|| bad("priority", format!("{:?}", row.priority)))?;
    let state = match (row.completed_on, row.dropped_on) {
        (None, None) => ActionState::Open,
        (Some(completed_on), None) => ActionState::Done { completed_on },
        (None, Some(dropped_on)) => ActionState::Dropped { dropped_on },
        (Some(_), Some(_)) => return Err(bad("state", "both done and dropped".into())),
    };
    let link = match (row.project_id, row.routine_id) {
        (None, None) => ActionLink::None,
        (Some(project), None) => ActionLink::Project(ProjectId::from(project)),
        (None, Some(routine)) => ActionLink::Routine(RoutineId::from(routine)),
        (Some(_), Some(_)) => return Err(bad("link", "both a Project and a Routine".into())),
    };
    let topics = topic_set(row.topic_ids).map_err(|reason| bad("topics", reason))?;
    let time = row
        .do_time
        .map(TimeOfDay::try_from)
        .transpose()
        .map_err(|e| bad("do_time", e.to_string()))?;
    Ok(Action::restore(
        id.into(),
        title,
        row.do_date,
        priority,
        state,
        link,
        row.neurobit_id.map(NeuroBitId::from),
        topics,
        time,
        BTreeSet::from_iter(row.passed_days),
        ActionDetails {
            note: row.note,
            person: row.person_id.map(PersonId::from),
            waiting_since: row.waiting_since,
            deadline: row.deadline,
        },
    ))
}

/// The `project_id` and `routine_id` columns for `link`.
fn link_columns(link: ActionLink) -> (Option<Uuid>, Option<Uuid>) {
    match link {
        ActionLink::None => (None, None),
        ActionLink::Project(project) => (Some(project.into()), None),
        ActionLink::Routine(routine) => (None, Some(routine.into())),
    }
}

fn completed_on(state: ActionState) -> Option<NaiveDate> {
    match state {
        ActionState::Done { completed_on } => Some(completed_on),
        ActionState::Open | ActionState::Dropped { .. } => None,
    }
}

fn dropped_on(state: ActionState) -> Option<NaiveDate> {
    match state {
        ActionState::Dropped { dropped_on } => Some(dropped_on),
        ActionState::Open | ActionState::Done { .. } => None,
    }
}

/// The words the migration's CHECK on `priority` allows.
fn priority_column(priority: Priority) -> &'static str {
    match priority {
        Priority::Urgent => "urgent",
        Priority::Scheduled => "scheduled",
        Priority::P1 => "p1",
        Priority::P2 => "p2",
        Priority::P3 => "p3",
        Priority::P4 => "p4",
        Priority::Quick => "quick",
        Priority::Reminder => "reminder",
    }
}

fn parse_priority(column: &str) -> Option<Priority> {
    Some(match column {
        "urgent" => Priority::Urgent,
        "scheduled" => Priority::Scheduled,
        "p1" => Priority::P1,
        "p2" => Priority::P2,
        "p3" => Priority::P3,
        "p4" => Priority::P4,
        "quick" => Priority::Quick,
        "reminder" => Priority::Reminder,
        _ => return None,
    })
}
