use std::ops::RangeInclusive;

use chrono::NaiveDate;
use domain::{
    Decimal, Decimals, RecordedEntry, ScaleValue, TrackedValue, Tracker, TrackerEntry,
    TrackerEntryRepository, TrackerId, TrackerKind, TrackerLineup, TrackerName, TrackerRepository,
    Unit,
};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

pub struct PgTrackers {
    pool: PgPool,
}

pub struct PgTrackerEntries {
    pool: PgPool,
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error("stored Tracker {id} has a bad {field}: {reason}")]
    BadRow {
        id: Uuid,
        field: &'static str,
        reason: String,
    },
}

/// id, name, kind, unit, decimals, position, version.
type Row = (
    Uuid,
    String,
    String,
    Option<String>,
    Option<i16>,
    Option<i16>,
    i64,
);

/// tracker_id, on_date, hundredths, scale, yes_no.
type EntryRow = (Uuid, NaiveDate, Option<i64>, Option<i16>, Option<bool>);

impl PgTrackers {
    pub fn new(pool: PgPool) -> Self {
        PgTrackers { pool }
    }
}

impl PgTrackerEntries {
    pub fn new(pool: PgPool) -> Self {
        PgTrackerEntries { pool }
    }
}

impl TrackerRepository for PgTrackers {
    type Error = DbError;

    async fn lineup(&self) -> Result<TrackerLineup, DbError> {
        load(&mut *self.pool.acquire().await?).await
    }

    /// The table lock conflicts with itself, so changes take turns and each
    /// loads every change committed before it. Reads and value writes do not
    /// wait for it.
    async fn change<T, X, F>(&self, change: F) -> Result<Result<T, X>, DbError>
    where
        F: FnOnce(&mut TrackerLineup) -> Result<T, X> + Send,
        T: Send,
        X: Send,
    {
        let mut tx = self.pool.begin().await?;
        sqlx::query("LOCK TABLE trackers IN SHARE ROW EXCLUSIVE MODE")
            .execute(&mut *tx)
            .await?;
        let before = load(&mut tx).await?;
        let mut after = before.clone();
        let outcome = match change(&mut after) {
            Ok(outcome) => outcome,
            Err(e) => return Ok(Err(e)),
        };
        for tracker in after.trackers() {
            match before.get(tracker.id()) {
                None => insert(&mut tx, tracker).await?,
                Some(stored) if stored != tracker => update(&mut tx, tracker).await?,
                Some(_) => {}
            }
        }
        tx.commit().await?;
        Ok(Ok(outcome))
    }
}

impl TrackerEntryRepository for PgTrackerEntries {
    type Error = DbError;

    async fn record(&self, entry: TrackerEntry) -> Result<Option<RecordedEntry>, DbError> {
        let mut tx = self.pool.begin().await?;
        if !lock_active(&mut tx, entry.tracker()).await? {
            return Ok(None);
        }
        let before: Option<EntryRow> = sqlx::query_as(
            "SELECT tracker_id, on_date, hundredths, scale, yes_no FROM tracker_entries \
             WHERE tracker_id = $1 AND on_date = $2",
        )
        .bind(Uuid::from(entry.tracker()))
        .bind(entry.on())
        .fetch_optional(&mut *tx)
        .await?;
        let before = before.map(parse_entry).transpose()?;
        let (kind, hundredths, scale, yes_no) = value_columns(entry.value());
        sqlx::query(
            "INSERT INTO tracker_entries (tracker_id, kind, on_date, hundredths, scale, yes_no) \
             VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (tracker_id, on_date) DO UPDATE \
             SET hundredths = EXCLUDED.hundredths, scale = EXCLUDED.scale, \
             yes_no = EXCLUDED.yes_no",
        )
        .bind(Uuid::from(entry.tracker()))
        .bind(kind)
        .bind(entry.on())
        .bind(hundredths)
        .bind(scale)
        .bind(yes_no)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Some(entry.recorded_over(before.map(|b| b.value()))))
    }

    async fn clear(&self, tracker: TrackerId, on: NaiveDate) -> Result<bool, DbError> {
        let mut tx = self.pool.begin().await?;
        if !lock_active(&mut tx, tracker).await? {
            return Ok(false);
        }
        sqlx::query("DELETE FROM tracker_entries WHERE tracker_id = $1 AND on_date = $2")
            .bind(Uuid::from(tracker))
            .bind(on)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(true)
    }

    async fn latest(&self, until: NaiveDate) -> Result<Vec<TrackerEntry>, DbError> {
        let rows: Vec<EntryRow> = sqlx::query_as(
            "SELECT DISTINCT ON (tracker_id) tracker_id, on_date, hundredths, scale, yes_no \
             FROM tracker_entries WHERE on_date <= $1 ORDER BY tracker_id, on_date DESC",
        )
        .bind(until)
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_entry).collect()
    }

    async fn in_days(&self, days: RangeInclusive<NaiveDate>) -> Result<Vec<TrackerEntry>, DbError> {
        let rows: Vec<EntryRow> = sqlx::query_as(
            "SELECT tracker_id, on_date, hundredths, scale, yes_no FROM tracker_entries \
             WHERE on_date BETWEEN $1 AND $2 ORDER BY on_date, tracker_id",
        )
        .bind(days.start())
        .bind(days.end())
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(parse_entry).collect()
    }
}

/// Locks the Tracker's row when it is active. An archive waits for the lock,
/// and a write that waited on an archive sees it and stops. Value writes of
/// one Tracker take turns too, so each reads the value that it replaces.
async fn lock_active(conn: &mut PgConnection, tracker: TrackerId) -> Result<bool, DbError> {
    let row: Option<(i32,)> = sqlx::query_as(
        "SELECT 1 FROM trackers WHERE id = $1 AND position IS NOT NULL FOR NO KEY UPDATE",
    )
    .bind(Uuid::from(tracker))
    .fetch_optional(conn)
    .await?;
    Ok(row.is_some())
}

async fn load(conn: &mut PgConnection) -> Result<TrackerLineup, DbError> {
    let rows: Vec<Row> =
        sqlx::query_as("SELECT id, name, kind, unit, decimals, position, version FROM trackers")
            .fetch_all(conn)
            .await?;
    let trackers = rows
        .into_iter()
        .map(parse_tracker)
        .collect::<Result<_, _>>()?;
    Ok(TrackerLineup::restore(trackers))
}

async fn insert(conn: &mut PgConnection, tracker: &Tracker) -> Result<(), sqlx::Error> {
    let (kind, unit, decimals) = kind_columns(tracker.kind());
    sqlx::query(
        "INSERT INTO trackers (id, name, name_key, kind, unit, decimals, position, version) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(Uuid::from(tracker.id()))
    .bind(tracker.name().as_str())
    .bind(tracker.name().key())
    .bind(kind)
    .bind(unit)
    .bind(decimals)
    .bind(tracker.position().map(i16::from))
    .bind(tracker.version())
    .execute(conn)
    .await?;
    Ok(())
}

/// The kind is never written: it is fixed when the Tracker is defined.
async fn update(conn: &mut PgConnection, tracker: &Tracker) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE trackers SET name = $2, name_key = $3, position = $4, version = $5 \
         WHERE id = $1",
    )
    .bind(Uuid::from(tracker.id()))
    .bind(tracker.name().as_str())
    .bind(tracker.name().key())
    .bind(tracker.position().map(i16::from))
    .bind(tracker.version())
    .execute(conn)
    .await?;
    Ok(())
}

/// The word, unit, and decimal places the migration's CHECKs allow.
fn kind_columns(kind: &TrackerKind) -> (&'static str, Option<&str>, Option<i16>) {
    match kind {
        TrackerKind::Number { unit, decimals } => (
            "number",
            Some(unit.as_str()),
            Some(i16::from(decimals.get())),
        ),
        TrackerKind::Scale => ("scale", None, None),
        TrackerKind::YesNo => ("yes_no", None, None),
    }
}

/// The kind word and the one value column of that kind.
fn value_columns(value: TrackedValue) -> (&'static str, Option<i64>, Option<i16>, Option<bool>) {
    match value {
        TrackedValue::Number(n) => ("number", Some(n.hundredths()), None, None),
        TrackedValue::Scale(s) => ("scale", None, Some(i16::from(s.get())), None),
        TrackedValue::YesNo(yes) => ("yes_no", None, None, Some(yes)),
    }
}

fn parse_tracker(
    (id, name, kind, unit, decimals, position, version): Row,
) -> Result<Tracker, DbError> {
    let bad = |field: &'static str, reason: String| DbError::BadRow { id, field, reason };
    let name = TrackerName::parse(&name).map_err(|e| bad("name", e.to_string()))?;
    let kind = match (kind.as_str(), unit, decimals) {
        ("number", Some(unit), Some(decimals)) => TrackerKind::Number {
            unit: Unit::parse(&unit).map_err(|e| bad("unit", e.to_string()))?,
            decimals: Decimals::new(u32::try_from(decimals).unwrap_or(u32::MAX))
                .map_err(|e| bad("decimals", e.to_string()))?,
        },
        ("scale", None, None) => TrackerKind::Scale,
        ("yes_no", None, None) => TrackerKind::YesNo,
        (kind, unit, decimals) => {
            return Err(bad(
                "kind",
                format!("{kind:?} with unit {unit:?} and decimals {decimals:?}"),
            ));
        }
    };
    let position = position
        .map(u8::try_from)
        .transpose()
        .map_err(|e| bad("position", e.to_string()))?;
    Ok(Tracker::restore(id.into(), name, kind, position, version))
}

fn parse_entry(
    (tracker, on, hundredths, scale, yes_no): EntryRow,
) -> Result<TrackerEntry, DbError> {
    let bad = |reason: String| DbError::BadRow {
        id: tracker,
        field: "value",
        reason: format!("on {on}: {reason}"),
    };
    let value = match (hundredths, scale, yes_no) {
        (Some(h), None, None) => {
            TrackedValue::Number(Decimal::from_hundredths(h).map_err(|e| bad(e.to_string()))?)
        }
        (None, Some(s), None) => TrackedValue::Scale(
            ScaleValue::new(u32::try_from(s).unwrap_or(0)).map_err(|e| bad(e.to_string()))?,
        ),
        (None, None, Some(yes)) => TrackedValue::YesNo(yes),
        other => return Err(bad(format!("{other:?} is not one value"))),
    };
    Ok(TrackerEntry::restore(tracker.into(), on, value))
}
