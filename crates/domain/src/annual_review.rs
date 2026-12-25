use std::ops::RangeInclusive;

use chrono::{Datelike, NaiveDate};

use crate::tracker::rollup_trackers;
use crate::{
    Action, ActionState, Decimal, DuoCycle, DuoCycleReview, Goal, GoalStatus, NotableKind,
    TrackedValue, TrackerEntry, TrackerLineup, TrackerSummary, WeekStart, WeeklyReview, Year,
};

/// The text of one reflection field: free text over any number of lines,
/// trimmed, possibly empty, and at most 10,000 characters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct ReflectionText(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ReflectionTextError {
    #[error("the text is longer than {} characters", ReflectionText::MAX_CHARS)]
    TooLong,
}

impl ReflectionText {
    /// About four pages, far more than one prompt of a year's reflection
    /// needs, and small enough that a review of three full fields stays a
    /// small row and a small reply.
    pub const MAX_CHARS: usize = 10_000;

    pub fn parse(raw: &str) -> Result<Self, ReflectionTextError> {
        let trimmed = raw.trim();
        if trimmed.chars().count() > Self::MAX_CHARS {
            return Err(ReflectionTextError::TooLong);
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The three prompts of the annual review.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AnnualReflection {
    pub highlights: ReflectionText,
    pub lessons: ReflectionText,
    pub next_focus: ReflectionText,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AnnualReviewError {
    #[error(
        "an annual review's year is {} to {}, not {year}",
        AnnualReview::YEARS.start(),
        AnnualReview::YEARS.end()
    )]
    YearOutOfRange { year: i32 },
    #[error("the annual review is complete; reopen it to change it")]
    Completed,
}

/// The review of one calendar year: its reflection and whether it is
/// complete. A complete review refuses changes until it is reopened.
/// `version` counts the saves that changed something, so a year that was
/// never saved is empty at version 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnualReview {
    year: Year,
    reflection: AnnualReflection,
    completed: bool,
    version: i64,
}

impl AnnualReview {
    /// The years a `YYYY` date names, leaving out year 0.
    pub const YEARS: RangeInclusive<i32> = 1..=9999;

    /// A year outside `YEARS` has no review.
    pub fn empty(year: Year) -> Result<Self, AnnualReviewError> {
        if !Self::YEARS.contains(&year.get()) {
            return Err(AnnualReviewError::YearOutOfRange { year: year.get() });
        }
        Ok(Self::restore(year, AnnualReflection::default(), false, 0))
    }

    pub fn restore(
        year: Year,
        reflection: AnnualReflection,
        completed: bool,
        version: i64,
    ) -> Self {
        Self {
            year,
            reflection,
            completed,
            version,
        }
    }

    pub fn year(&self) -> Year {
        self.year
    }

    pub fn reflection(&self) -> &AnnualReflection {
        &self.reflection
    }

    pub fn completed(&self) -> bool {
        self.completed
    }

    pub fn version(&self) -> i64 {
        self.version
    }

    /// Makes the review match one save, like `WeeklyReview::replace`: it
    /// reopens first when `completed` is false, then writes the reflection,
    /// then completes when `completed` is true. A save that changes a
    /// complete review's reflection without reopening it fails with
    /// `Completed` and changes nothing. The version goes up by one only
    /// when something changed.
    pub fn replace(
        &mut self,
        reflection: AnnualReflection,
        completed: bool,
    ) -> Result<(), AnnualReviewError> {
        let mut next = self.clone();
        next.completed &= completed;
        if next.reflection != reflection {
            if next.completed {
                return Err(AnnualReviewError::Completed);
            }
            next.reflection = reflection;
        }
        next.completed = completed;
        if next != *self {
            next.version = self.version + 1;
            *self = next;
        }
        Ok(())
    }
}

/// What the annual review looks back on. It is computed on every read and
/// never stored, so it follows every later change.
#[derive(Debug, Clone)]
pub struct YearRollup {
    /// The Actions completed on a day of the year, whatever their Do Date.
    pub actions_completed: u32,
    /// The Completed Goals whose target date falls in the year, by target
    /// date, then title. A Goal keeps no completion date, so its target
    /// date places it in a year.
    pub goals_completed: Vec<Goal>,
    /// The Dropped Goals that ended in the year, by that day, then title. See
    /// `Goal::ended_on`.
    pub goals_dropped: Vec<Goal>,
    /// The DuoCycles that start in the year, by start.
    pub duo_cycles: Vec<YearDuoCycle>,
    /// The complete weekly reviews of the weeks whose Monday is in the year.
    pub weekly_reviews_completed: u32,
    /// The weeks whose Monday is in the year, from the first week with
    /// anything in it: 52 or 53, fewer in the year LifeOS was first used, and
    /// none in a year before that.
    pub weeks: u32,
    /// The week that `weeks` starts from, when it is not the year's first.
    pub weeks_since: Option<WeekStart>,
    /// In `NotableKind::ALL` order.
    pub notables_by_kind: [(NotableKind, u32); 5],
    /// Every active Tracker, and each archived one with a value in the
    /// year, in lineup order.
    pub trackers: Vec<TrackerYear>,
}

/// One DuoCycle as the year looks back on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YearDuoCycle {
    pub cycle: DuoCycle,
    /// How many of its priorities are.
    pub achieved: u8,
    /// `None` for one that was never reviewed.
    pub review: Option<DuoCycleReview>,
}

/// One Tracker over a year.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackerYear {
    pub summary: TrackerSummary,
    /// January to December.
    pub months: [TrackerMonth; 12],
}

/// One Tracker over one month of a year.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackerMonth {
    pub summary: TrackerSummary,
    /// The average as `Tracker::average` gives it: for a Yes/No, the share of
    /// yes days. `None` for a month with no value.
    pub average: Option<Decimal>,
}

/// What `YearRollup::build` reads. Each list may hold more than the year
/// needs, and the build leaves out what does not belong to the year.
pub struct YearData<'a> {
    /// Must hold every Action completed in the year.
    pub actions: &'a [Action],
    /// Must hold every Completed and every Dropped Goal that ended in the year.
    pub goals: &'a [Goal],
    /// Must hold every DuoCycle that starts in the year.
    pub duo_cycles: &'a [DuoCycle],
    /// Must hold the stored review of every DuoCycle that starts in the year.
    pub duo_cycle_reviews: &'a [DuoCycleReview],
    /// Must hold the stored review of every week whose Monday is in the year.
    pub weekly_reviews: &'a [WeeklyReview],
    /// The first day that has anything of the user's, in any year.
    pub first_day: Option<NaiveDate>,
    /// The Notables marked in the year, counted by kind.
    pub notables_by_kind: [(NotableKind, u32); 5],
    /// Every Tracker, archived ones included.
    pub trackers: &'a TrackerLineup,
    /// Must hold every Tracker value of the year.
    pub tracker_entries: &'a [TrackerEntry],
}

impl YearRollup {
    pub fn build(year: Year, data: YearData<'_>) -> Self {
        let in_year = |date| Year::of(date) == year;
        let actions_completed = data
            .actions
            .iter()
            .filter(|a| matches!(a.state(), ActionState::Done { completed_on } if in_year(completed_on)))
            .count();
        let ended = |status| {
            let mut goals: Vec<Goal> = data
                .goals
                .iter()
                .filter(|g| g.status() == status && in_year(g.ended_on()))
                .cloned()
                .collect();
            goals.sort_by(|a, b| {
                (a.ended_on(), a.title().as_str()).cmp(&(b.ended_on(), b.title().as_str()))
            });
            goals
        };
        let mut duo_cycles: Vec<YearDuoCycle> = data
            .duo_cycles
            .iter()
            .filter(|c| in_year(c.start().monday()))
            .map(|c| YearDuoCycle {
                cycle: c.clone(),
                achieved: c.priorities().iter().filter(|p| p.achieved).count() as u8,
                review: (data.duo_cycle_reviews.iter())
                    .find(|review| review.cycle() == c.id())
                    .cloned(),
            })
            .collect();
        duo_cycles.sort_by_key(|of_year| of_year.cycle.start());
        let weekly_reviews_completed = data
            .weekly_reviews
            .iter()
            .filter(|r| r.completed() && in_year(r.week().monday()))
            .count();
        let days = year.days();
        let first_week = data.first_day.map(WeekStart::of);
        let of_year = days
            .start()
            .iter_days()
            .take_while(|d| d <= days.end())
            .filter_map(|d| WeekStart::parse(d).ok());
        let (before, counted): (Vec<_>, Vec<_>) =
            of_year.partition(|week| first_week.is_some_and(|first| *week < first));
        let trackers = rollup_trackers(data.trackers, data.tracker_entries, days)
            .into_iter()
            .map(|(tracker, entries)| {
                let mut months: [Vec<TrackedValue>; 12] = Default::default();
                for e in &entries {
                    months[e.on().month0() as usize].push(e.value());
                }
                let values: Vec<TrackedValue> = months.concat();
                TrackerYear {
                    summary: TrackerSummary::of(tracker, &values),
                    months: months.map(|values| TrackerMonth {
                        summary: TrackerSummary::of(tracker, &values),
                        average: tracker.average(&values),
                    }),
                }
            })
            .collect();
        YearRollup {
            actions_completed: u32::try_from(actions_completed).unwrap_or(u32::MAX),
            goals_completed: ended(GoalStatus::Completed),
            goals_dropped: ended(GoalStatus::Dropped),
            duo_cycles,
            weekly_reviews_completed: u32::try_from(weekly_reviews_completed).unwrap_or(u32::MAX),
            weeks: counted.len() as u32,
            weeks_since: counted.first().copied().filter(|_| !before.is_empty()),
            notables_by_kind: data.notables_by_kind,
            trackers,
        }
    }
}
