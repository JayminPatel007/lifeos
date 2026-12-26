use chrono::NaiveDate;
use domain::{
    ActionState, IdKind, IdMatch, IdStart, SearchEntry, SearchItem, SearchRepository, WeekStart,
    Year,
};
use sqlx::{AssertSqlSafe, PgPool};
use uuid::Uuid;

use crate::db::alignment::{
    DbError, bad_word, parse_activity, parse_goal_status, parse_project_status,
};

pub struct PgSearch {
    pool: PgPool,
}

/// The id, the title, why it matters, and the activity.
type AspirationRow = (Uuid, String, String, String);
/// The id, the Life Aspiration, the title, and the status.
type GoalRow = (Uuid, Uuid, String, String);
/// The id, the Goal, its Life Aspiration, the title, and the status.
type ProjectRow = (Uuid, Uuid, Uuid, String, String);
type InteractionRow = (Uuid, Uuid, String, NaiveDate, String);

#[derive(sqlx::FromRow)]
struct ActionRow {
    id: Uuid,
    title: String,
    note: String,
    routine_id: Option<Uuid>,
    do_date: NaiveDate,
    completed_on: Option<NaiveDate>,
    dropped_on: Option<NaiveDate>,
    waiting_since: Option<NaiveDate>,
}

impl PgSearch {
    pub fn new(pool: PgPool) -> Self {
        PgSearch { pool }
    }
}

impl SearchRepository for PgSearch {
    type Error = DbError;

    /// Reads every text, because Postgres does not know what the domain takes
    /// for the same letter. `search_perf` measures it. The reads share one
    /// connection, so that a search while someone types leaves the rest of
    /// the pool alone.
    async fn entries(&self) -> Result<Vec<SearchEntry>, DbError> {
        let mut db = self.pool.acquire().await?;
        let topics: Vec<(Uuid, String, String)> =
            sqlx::query_as("SELECT id, title, description FROM topics")
                .fetch_all(&mut *db)
                .await?;
        let bits: Vec<(Uuid, String, String, String)> =
            sqlx::query_as("SELECT id, title, body, url FROM neurobits")
                .fetch_all(&mut *db)
                .await?;
        let people: Vec<(Uuid, String, String)> =
            sqlx::query_as("SELECT id, name, note FROM people")
                .fetch_all(&mut *db)
                .await?;
        let aspirations: Vec<AspirationRow> =
            sqlx::query_as("SELECT id, title, why, activity FROM life_aspirations")
                .fetch_all(&mut *db)
                .await?;
        let goals: Vec<GoalRow> =
            sqlx::query_as("SELECT id, aspiration_id, title, status FROM goals")
                .fetch_all(&mut *db)
                .await?;
        let projects: Vec<ProjectRow> = sqlx::query_as(
            "SELECT p.id, p.goal_id, g.aspiration_id, p.title, p.status \
             FROM projects p JOIN goals g ON g.id = p.goal_id",
        )
        .fetch_all(&mut *db)
        .await?;
        let actions: Vec<ActionRow> = sqlx::query_as(
            "SELECT id, title, note, routine_id, do_date, completed_on, dropped_on, waiting_since \
             FROM actions",
        )
        .fetch_all(&mut *db)
        .await?;
        let interactions: Vec<InteractionRow> = sqlx::query_as(
            "SELECT i.id, i.person_id, p.name, i.on_date, i.note \
             FROM interactions i JOIN people p ON p.id = i.person_id",
        )
        .fetch_all(&mut *db)
        .await?;
        let reflections: Vec<(NaiveDate, String)> =
            sqlx::query_as("SELECT date, reflection FROM daily_entries")
                .fetch_all(&mut *db)
                .await?;
        let weeks: Vec<(NaiveDate, String)> =
            sqlx::query_as("SELECT week, notes FROM weekly_reviews")
                .fetch_all(&mut *db)
                .await?;
        let cycles: Vec<(Uuid, NaiveDate, String)> = sqlx::query_as(
            "SELECT c.id, c.start_date, r.notes \
             FROM duo_cycle_reviews r JOIN duo_cycles c ON c.id = r.cycle_id",
        )
        .fetch_all(&mut *db)
        .await?;
        let years: Vec<(NaiveDate, String, String, String)> = sqlx::query_as(
            "SELECT make_date(year, 1, 1), highlights, lessons, next_focus FROM annual_reviews",
        )
        .fetch_all(&mut *db)
        .await?;

        let mut entries = Vec::new();
        entries.extend(topics.into_iter().map(|(id, title, text)| SearchEntry {
            item: SearchItem::Topic(id.into()),
            title,
            texts: vec![text],
        }));
        entries.extend(bits.into_iter().map(|(id, title, body, url)| SearchEntry {
            item: SearchItem::NeuroBit(id.into()),
            title,
            texts: vec![body, url],
        }));
        entries.extend(people.into_iter().map(|(id, title, text)| SearchEntry {
            item: SearchItem::Person(id.into()),
            title,
            texts: vec![text],
        }));
        for row in aspirations {
            entries.push(aspiration_entry(row)?);
        }
        for row in goals {
            entries.push(goal_entry(row)?);
        }
        for row in projects {
            entries.push(project_entry(row)?);
        }
        entries.extend(actions.into_iter().map(action_entry));
        entries.extend(
            interactions
                .into_iter()
                .map(|(id, person, title, on, text)| SearchEntry {
                    item: SearchItem::Interaction {
                        id: id.into(),
                        person: person.into(),
                        on,
                    },
                    title,
                    texts: vec![text],
                }),
        );
        let untitled = |item, texts| SearchEntry {
            item,
            title: String::new(),
            texts,
        };
        entries.extend(
            (reflections.into_iter())
                .map(|(day, text)| untitled(SearchItem::Reflection(day), vec![text])),
        );
        entries.extend(weeks.into_iter().map(|(monday, notes)| {
            untitled(SearchItem::WeeklyReview(WeekStart::of(monday)), vec![notes])
        }));
        entries.extend(cycles.into_iter().map(|(id, monday, notes)| {
            let review = SearchItem::DuoCycleReview {
                cycle: id.into(),
                start: WeekStart::of(monday),
            };
            untitled(review, vec![notes])
        }));
        entries.extend(years.into_iter().map(|(day, highlights, lessons, focus)| {
            untitled(
                SearchItem::AnnualReview(Year::of(day)),
                vec![highlights, lessons, focus],
            )
        }));
        Ok(entries)
    }

    async fn starting_with(
        &self,
        kind: IdKind,
        start: IdStart,
        limit: usize,
    ) -> Result<Vec<IdMatch>, DbError> {
        // Each has the ids as `id` and what they are called as `title`.
        let things = match kind {
            IdKind::Action => "SELECT id, title FROM actions",
            IdKind::LifeAspiration => "SELECT id, title FROM life_aspirations",
            IdKind::Goal => "SELECT id, title FROM goals",
            IdKind::Project => "SELECT id, title FROM projects",
            IdKind::Routine => "SELECT id, title FROM routines",
            IdKind::Topic => "SELECT id, title FROM topics",
            IdKind::NeuroBit => "SELECT id, title FROM neurobits",
            IdKind::Person => "SELECT id, name AS title FROM people",
            IdKind::Tracker => "SELECT id, name AS title FROM trackers",
            IdKind::Interaction => {
                "SELECT i.id, p.name || ', ' || i.on_date AS title \
                 FROM interactions i JOIN people p ON p.id = i.person_id"
            }
            IdKind::Notable => {
                "SELECT n.id, COALESCE(a.title, g.title, p.title, b.title, h.name) AS title \
                 FROM notables n \
                 LEFT JOIN actions a ON a.id = n.action_id \
                 LEFT JOIN goals g ON g.id = n.goal_id \
                 LEFT JOIN projects p ON p.id = n.project_id \
                 LEFT JOIN neurobits b ON b.id = n.neurobit_id \
                 LEFT JOIN people h ON h.id = n.person_id"
            }
        };
        let rows: Vec<(Uuid, String)> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT id, title FROM ({things}) AS things \
             WHERE id BETWEEN $1 AND $2 ORDER BY id DESC LIMIT $3"
        )))
        .bind(start.lowest())
        .bind(start.highest())
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, title)| IdMatch { id, title })
            .collect())
    }
}

fn aspiration_entry((id, title, why, activity): AspirationRow) -> Result<SearchEntry, DbError> {
    let activity = parse_activity(&activity)
        .ok_or_else(|| bad_word("Life Aspiration", id, "activity", &activity))?;
    Ok(SearchEntry {
        item: SearchItem::LifeAspiration {
            id: id.into(),
            activity,
        },
        title,
        texts: vec![why],
    })
}

fn goal_entry((id, aspiration, title, status): GoalRow) -> Result<SearchEntry, DbError> {
    let status =
        parse_goal_status(&status).ok_or_else(|| bad_word("Goal", id, "status", &status))?;
    Ok(SearchEntry {
        item: SearchItem::Goal {
            id: id.into(),
            aspiration: aspiration.into(),
            status,
        },
        title,
        texts: Vec::new(),
    })
}

fn project_entry(
    (id, goal, aspiration, title, status): ProjectRow,
) -> Result<SearchEntry, DbError> {
    let status =
        parse_project_status(&status).ok_or_else(|| bad_word("Project", id, "status", &status))?;
    Ok(SearchEntry {
        item: SearchItem::Project {
            id: id.into(),
            goal: goal.into(),
            aspiration: aspiration.into(),
            status,
        },
        title,
        texts: Vec::new(),
    })
}

fn action_entry(row: ActionRow) -> SearchEntry {
    let state = match (row.completed_on, row.dropped_on) {
        (Some(completed_on), _) => ActionState::Done { completed_on },
        (None, Some(dropped_on)) => ActionState::Dropped { dropped_on },
        (None, None) => ActionState::Open,
    };
    SearchEntry {
        item: SearchItem::Action {
            id: row.id.into(),
            routine: row.routine_id.map(Into::into),
            do_date: row.do_date,
            waiting_since: row.waiting_since.filter(|_| state == ActionState::Open),
            state,
        },
        title: row.title,
        texts: vec![row.note],
    }
}
