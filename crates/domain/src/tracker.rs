use std::ops::RangeInclusive;

use chrono::NaiveDate;
use uuid::Uuid;

use crate::{Decimal, TrackerId};

/// A Tracker's name: trimmed, 1 to 40 characters. No two Trackers, active
/// or archived, share a name with case ignored, so a roll-up never shows
/// two "Sleep" rows.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TrackerName(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TrackerNameError {
    #[error("a name is required")]
    Empty,
    #[error("a name is longer than {} characters", TrackerName::MAX_CHARS)]
    TooLong,
}

impl TrackerName {
    pub const MAX_CHARS: usize = 40;

    pub fn parse(raw: &str) -> Result<Self, TrackerNameError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(TrackerNameError::Empty);
        }
        if trimmed.chars().count() > Self::MAX_CHARS {
            return Err(TrackerNameError::TooLong);
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name with case ignored. Two Trackers never share a key.
    pub fn key(&self) -> String {
        self.0.to_lowercase()
    }
}

/// The unit a Number Tracker's values are in, such as "h" or "km": trimmed,
/// 0 to 12 characters. Empty means a plain count.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Unit(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a unit is at most {} characters", Unit::MAX_CHARS)]
pub struct UnitError;

impl Unit {
    pub const MAX_CHARS: usize = 12;

    pub fn parse(raw: &str) -> Result<Self, UnitError> {
        let trimmed = raw.trim();
        if trimmed.chars().count() > Self::MAX_CHARS {
            return Err(UnitError);
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// How many decimal places a Number Tracker's values may have: 0 to 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Decimals(u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("decimal places are 0 to {max}, not {0}", max = Decimal::MAX_PLACES)]
pub struct DecimalsError(pub u32);

impl Decimals {
    /// Takes a `u32` so a wire value out of `u8` range is refused like 3.
    pub fn new(value: u32) -> Result<Self, DecimalsError> {
        match u8::try_from(value) {
            Ok(v) if v <= Decimal::MAX_PLACES => Ok(Self(v)),
            _ => Err(DecimalsError(value)),
        }
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// What a Tracker records. It is fixed when the Tracker is defined, unit and
/// decimal places included, so every stored value keeps its meaning.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TrackerKind {
    Number { unit: Unit, decimals: Decimals },
    Scale,
    YesNo,
}

/// A point on a Scale Tracker: 1 to 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScaleValue(u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a scale value is {min} to {max}, not {0}", min = ScaleValue::MIN, max = ScaleValue::MAX)]
pub struct ScaleValueError(pub u32);

impl ScaleValue {
    pub const MIN: u8 = 1;
    pub const MAX: u8 = 5;

    /// Takes a `u32` so a wire value out of `u8` range is refused like 6.
    pub fn new(value: u32) -> Result<Self, ScaleValueError> {
        match u8::try_from(value) {
            Ok(v) if (Self::MIN..=Self::MAX).contains(&v) => Ok(Self(v)),
            _ => Err(ScaleValueError(value)),
        }
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// One day's value of one Tracker. Its variant must match the Tracker's kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrackedValue {
    Number(Decimal),
    Scale(ScaleValue),
    YesNo(bool),
}

/// The value a Tracker has on one day. A Tracker has at most one per day,
/// and a day without one is simply not recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackerEntry {
    tracker: TrackerId,
    on: NaiveDate,
    value: TrackedValue,
}

impl TrackerEntry {
    /// For storage, which holds only entries `Tracker::entry` made.
    pub fn restore(tracker: TrackerId, on: NaiveDate, value: TrackedValue) -> Self {
        Self { tracker, on, value }
    }

    pub fn tracker(&self) -> TrackerId {
        self.tracker
    }

    pub fn on(&self) -> NaiveDate {
        self.on
    }

    pub fn value(&self) -> TrackedValue {
        self.value
    }

    /// This entry as stored over `before`, the value its day had until then.
    /// The same value again replaces nothing.
    pub fn recorded_over(self, before: Option<TrackedValue>) -> RecordedEntry {
        RecordedEntry {
            entry: self,
            replaced: before.filter(|before| *before != self.value),
        }
    }
}

/// A stored entry, with the other value that its day had before, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordedEntry {
    entry: TrackerEntry,
    replaced: Option<TrackedValue>,
}

impl RecordedEntry {
    pub fn entry(&self) -> &TrackerEntry {
        &self.entry
    }

    pub fn replaced(&self) -> Option<TrackedValue> {
        self.replaced
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TrackerError {
    #[error("no Tracker has id {}", Uuid::from(*.0))]
    NotFound(TrackerId),
    #[error("a Tracker with id {} already exists with another kind", Uuid::from(*.0))]
    AlreadyDefined(TrackerId),
    #[error("another Tracker is named {0:?}")]
    NameTaken(String),
    #[error(
        "at most {} Trackers are active; archive one first",
        TrackerLineup::MAX_ACTIVE
    )]
    TooManyActive,
    #[error("position {position} is past the last of {active} active Trackers")]
    PositionOutOfRange { position: u32, active: usize },
    #[error("the Tracker changed since version {0}")]
    Stale(i64),
    #[error("an archived Tracker takes no new values; restore it first")]
    Archived,
    #[error("{on} is after today, {today}")]
    FutureDay { on: NaiveDate, today: NaiveDate },
    #[error("this Tracker records {expected}")]
    WrongKind { expected: &'static str },
    #[error("this Tracker allows {allowed} decimal places")]
    TooManyDecimals { allowed: u8 },
}

/// Something you record a value of each day, such as "Sleep" in hours.
/// Active Trackers have a position, their place in the order you set, from
/// 0. An archived one has none: it takes no new values and keeps its
/// history. `version` counts the changes, a shift caused by another
/// Tracker's move included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tracker {
    id: TrackerId,
    name: TrackerName,
    kind: TrackerKind,
    position: Option<u8>,
    version: i64,
}

impl Tracker {
    /// For storage. `position` is `None` for an archived Tracker.
    pub fn restore(
        id: TrackerId,
        name: TrackerName,
        kind: TrackerKind,
        position: Option<u8>,
        version: i64,
    ) -> Self {
        Self {
            id,
            name,
            kind,
            position,
            version,
        }
    }

    pub fn id(&self) -> TrackerId {
        self.id
    }

    pub fn name(&self) -> &TrackerName {
        &self.name
    }

    pub fn kind(&self) -> &TrackerKind {
        &self.kind
    }

    pub fn archived(&self) -> bool {
        self.position.is_none()
    }

    /// `None` when archived.
    pub fn position(&self) -> Option<u8> {
        self.position
    }

    pub fn version(&self) -> i64 {
        self.version
    }

    /// Checks `value` against this Tracker on `on`, `today` being the
    /// caller's date. A future day or a value of the wrong kind is refused
    /// before an archived Tracker is.
    pub fn entry(
        &self,
        on: NaiveDate,
        value: TrackedValue,
        today: NaiveDate,
    ) -> Result<TrackerEntry, TrackerError> {
        if on > today {
            return Err(TrackerError::FutureDay { on, today });
        }
        match (&self.kind, value) {
            (TrackerKind::Number { decimals, .. }, TrackedValue::Number(number)) => {
                if number.places() > decimals.get() {
                    return Err(TrackerError::TooManyDecimals {
                        allowed: decimals.get(),
                    });
                }
            }
            (TrackerKind::Scale, TrackedValue::Scale(_))
            | (TrackerKind::YesNo, TrackedValue::YesNo(_)) => {}
            (kind, _) => {
                return Err(TrackerError::WrongKind {
                    expected: match kind {
                        TrackerKind::Number { .. } => "a number",
                        TrackerKind::Scale => "a scale value",
                        TrackerKind::YesNo => "yes or no",
                    },
                });
            }
        }
        self.check_open()?;
        Ok(TrackerEntry {
            tracker: self.id,
            on,
            value,
        })
    }

    /// An archived Tracker's history is kept as it is, so no value of it
    /// may be recorded or cleared.
    pub fn check_open(&self) -> Result<(), TrackerError> {
        if self.archived() {
            return Err(TrackerError::Archived);
        }
        Ok(())
    }
}

/// Everything a save replaces. The kind is not here: it is fixed when the
/// Tracker is defined.
#[derive(Debug, Clone)]
pub struct TrackerRevision {
    pub name: TrackerName,
    pub archived: bool,
    /// Where an active Tracker goes, from 0. Ignored when archiving.
    pub position: u32,
}

/// Every Tracker, active and archived, as one aggregate: the rules that
/// span Trackers live here. At most eight are active, their positions run
/// from 0 with no gaps, and no two share a name key. Active Trackers come
/// first by position, then archived ones by name key, then id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackerLineup {
    trackers: Vec<Tracker>,
}

impl TrackerLineup {
    pub const MAX_ACTIVE: usize = 8;

    /// For storage, in any order.
    pub fn restore(trackers: Vec<Tracker>) -> Self {
        let mut lineup = Self { trackers };
        lineup.sort();
        lineup
    }

    /// Active first by position, then archived by name key, then id.
    pub fn trackers(&self) -> &[Tracker] {
        &self.trackers
    }

    pub fn get(&self, id: TrackerId) -> Option<&Tracker> {
        self.trackers.iter().find(|t| t.id == id)
    }

    pub fn active(&self) -> impl Iterator<Item = &Tracker> {
        self.trackers.iter().filter(|t| !t.archived())
    }

    /// Adds an active Tracker at the end, at version 1. Idempotent on `id`:
    /// a retry with the same kind returns the stored Tracker as it is now,
    /// even after a rename or an archive, and changes nothing.
    pub fn define(
        &mut self,
        id: TrackerId,
        name: TrackerName,
        kind: TrackerKind,
    ) -> Result<Tracker, TrackerError> {
        if let Some(stored) = self.get(id) {
            if stored.kind != kind {
                return Err(TrackerError::AlreadyDefined(id));
            }
            return Ok(stored.clone());
        }
        self.check_name_free(id, &name)?;
        let active = self.active().count();
        if active >= Self::MAX_ACTIVE {
            return Err(TrackerError::TooManyActive);
        }
        let tracker = Tracker {
            id,
            name,
            kind,
            position: Some(active as u8),
            version: 1,
        };
        self.trackers.push(tracker.clone());
        self.sort();
        Ok(tracker)
    }

    /// Renames, archives, restores, or moves the Tracker read at `expected`.
    /// The change is checked before the version, so a bad change is refused
    /// as such even when it is also stale. Moving or archiving shifts the
    /// active Trackers after it, and each Tracker that changes, shifted ones
    /// included, goes up one version. A save that changes nothing keeps
    /// every version. On an error nothing changes.
    pub fn save(
        &mut self,
        id: TrackerId,
        revision: TrackerRevision,
        expected: i64,
    ) -> Result<Tracker, TrackerError> {
        let stored = self.get(id).ok_or(TrackerError::NotFound(id))?.clone();
        self.check_name_free(id, &revision.name)?;
        let mut active: Vec<Tracker> = self.active().filter(|t| t.id != id).cloned().collect();
        let mut archived: Vec<Tracker> = self
            .trackers
            .iter()
            .filter(|t| t.archived() && t.id != id)
            .cloned()
            .collect();
        let mut tracker = Tracker {
            name: revision.name,
            ..stored.clone()
        };
        if revision.archived {
            tracker.position = None;
            archived.push(tracker);
        } else {
            if active.len() >= Self::MAX_ACTIVE {
                return Err(TrackerError::TooManyActive);
            }
            let at = usize::try_from(revision.position)
                .ok()
                .filter(|at| *at <= active.len())
                .ok_or(TrackerError::PositionOutOfRange {
                    position: revision.position,
                    active: active.len() + 1,
                })?;
            active.insert(at, tracker);
        }
        if stored.version != expected {
            return Err(TrackerError::Stale(expected));
        }
        for (position, t) in active.iter_mut().enumerate() {
            t.position = Some(position as u8);
        }
        let mut next: Vec<Tracker> = active.into_iter().chain(archived).collect();
        for t in &mut next {
            let before = self.get(t.id).expect("every Tracker was in the lineup");
            if (&t.name, t.position) != (&before.name, before.position) {
                t.version = before.version + 1;
            }
        }
        self.trackers = next;
        self.sort();
        Ok(self.get(id).expect("the saved Tracker is kept").clone())
    }

    fn check_name_free(&self, id: TrackerId, name: &TrackerName) -> Result<(), TrackerError> {
        let key = name.key();
        if self
            .trackers
            .iter()
            .any(|t| t.id != id && t.name.key() == key)
        {
            return Err(TrackerError::NameTaken(name.as_str().to_owned()));
        }
        Ok(())
    }

    fn sort(&mut self) {
        self.trackers.sort_by_cached_key(|t| match t.position {
            Some(position) => (0, position, String::new(), t.id),
            None => (1, 0, t.name.key(), t.id),
        });
    }
}

/// What a roll-up shows of one Tracker over a period, beside the days
/// recorded: the average for a Number or a Scale, the yes days for a Yes/No.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackerTally {
    /// `None` when no day of the period has a value.
    Average(Option<Decimal>),
    YesDays(u32),
}

/// One Tracker over a period, such as the days of a roll-up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackerSummary {
    pub tracker: TrackerId,
    pub days_recorded: u32,
    pub tally: TrackerTally,
}

impl TrackerSummary {
    /// Each Tracker of `lineup` over `days`, as a roll-up of those days shows
    /// it. `entries` may hold other days too.
    pub fn over(
        lineup: &TrackerLineup,
        entries: &[TrackerEntry],
        days: RangeInclusive<NaiveDate>,
    ) -> Vec<Self> {
        rollup_trackers(lineup, entries, days)
            .into_iter()
            .map(|(tracker, entries)| {
                let values: Vec<TrackedValue> = entries.iter().map(TrackerEntry::value).collect();
                Self::of(tracker, &values)
            })
            .collect()
    }

    /// Summarizes `values`, the Tracker's values in one period.
    pub fn of(tracker: &Tracker, values: &[TrackedValue]) -> Self {
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        let tally = match tracker.kind {
            TrackerKind::YesNo => TrackerTally::YesDays(count(
                values
                    .iter()
                    .filter(|v| **v == TrackedValue::YesNo(true))
                    .count(),
            )),
            _ => TrackerTally::Average(tracker.average(values)),
        };
        Self {
            tracker: tracker.id,
            days_recorded: count(values.len()),
            tally,
        }
    }
}

impl Tracker {
    /// The mean of `values`, `None` when there are none, rounded as
    /// `Decimal::mean` does to the places a roll-up shows: the Tracker's
    /// own for a Number, one for a Scale, and two for a Yes/No, whose mean
    /// is the share of yes days, yes being 1 and no 0.
    pub fn average(&self, values: &[TrackedValue]) -> Option<Decimal> {
        let places = match self.kind {
            TrackerKind::Number { decimals, .. } => decimals.get(),
            TrackerKind::Scale => 1,
            TrackerKind::YesNo => 2,
        };
        let whole = |n: u8| Decimal::from_hundredths(i64::from(n) * 100).expect("5 is in range");
        let as_decimal = |v: &TrackedValue| match *v {
            TrackedValue::Number(n) => n,
            TrackedValue::Scale(s) => whole(s.get()),
            TrackedValue::YesNo(yes) => whole(u8::from(yes)),
        };
        Decimal::mean(values.iter().map(as_decimal), places)
    }
}

/// The Trackers a roll-up of `days` shows, each with its values on those
/// days: every active Tracker, and each archived one with a value in
/// `days`, in lineup order. `entries` may hold days outside `days`. An
/// entry of a Tracker not in the lineup is left out: the Tracker was
/// defined after the lineup was read.
pub(crate) fn rollup_trackers<'a>(
    lineup: &'a TrackerLineup,
    entries: &[TrackerEntry],
    days: RangeInclusive<NaiveDate>,
) -> Vec<(&'a Tracker, Vec<TrackerEntry>)> {
    lineup
        .trackers()
        .iter()
        .map(|t| {
            let values: Vec<TrackerEntry> = entries
                .iter()
                .filter(|e| e.tracker == t.id && days.contains(&e.on))
                .copied()
                .collect();
            (t, values)
        })
        .filter(|(t, values)| !t.archived() || !values.is_empty())
        .collect()
}
