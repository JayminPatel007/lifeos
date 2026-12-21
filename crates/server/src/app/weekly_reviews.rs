use std::collections::BTreeSet;

use domain::{
    ActionRepository, DailyEntryRepository, DuoCycleRepository, GoalRepository,
    LifeAspirationRepository, ProjectRepository, ReviewStep, TrackerEntryRepository,
    TrackerRepository, WeekData, WeekRollup, WeekStart, WeeklyReview, WeeklyReviewError,
    WeeklyReviewRepository,
};

/// The weekly review use cases. Callers pass already-parsed domain values.
pub struct WeeklyReviews<W, E, A, L, G, P, D, T, V> {
    reviews: W,
    entries: E,
    actions: A,
    aspirations: L,
    goals: G,
    projects: P,
    cycles: D,
    trackers: T,
    values: V,
}

#[derive(Debug, thiserror::Error)]
pub enum WeeklyReviewsError {
    #[error(transparent)]
    WeeklyReview(#[from] WeeklyReviewError),
    #[error("the weekly review changed since version {0}")]
    Stale(i64),
    #[error("storage failed: {0}")]
    Storage(Box<dyn std::error::Error + Send + Sync>),
}

impl<W, E, A, L, G, P, D, T, V> WeeklyReviews<W, E, A, L, G, P, D, T, V>
where
    W: WeeklyReviewRepository,
    E: DailyEntryRepository,
    A: ActionRepository,
    L: LifeAspirationRepository,
    G: GoalRepository,
    P: ProjectRepository,
    D: DuoCycleRepository,
    T: TrackerRepository,
    V: TrackerEntryRepository,
{
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        reviews: W,
        entries: E,
        actions: A,
        aspirations: L,
        goals: G,
        projects: P,
        cycles: D,
        trackers: T,
        values: V,
    ) -> Self {
        WeeklyReviews {
            reviews,
            entries,
            actions,
            aspirations,
            goals,
            projects,
            cycles,
            trackers,
            values,
        }
    }

    /// The review and its roll-up. The reads run at the same time, each on
    /// its own connection, so they are not one snapshot. The roll-up allows
    /// for that: see `WeekRollup::build`.
    pub async fn get(
        &self,
        week: WeekStart,
    ) -> Result<(WeeklyReview, WeekRollup), WeeklyReviewsError> {
        let days = week.days();
        let (
            review,
            entries,
            actions,
            aspirations,
            goals,
            projects,
            open_actions,
            cycle,
            trackers,
            values,
        ) = tokio::try_join!(
            async { self.reviews.get(week).await.map_err(storage) },
            async { self.entries.in_week(week).await.map_err(storage) },
            async {
                self.actions
                    .completed_or_starred_in(week)
                    .await
                    .map_err(storage)
            },
            async { self.aspirations.list().await.map_err(storage) },
            async { self.goals.list().await.map_err(storage) },
            async { self.projects.list_active().await.map_err(storage) },
            async {
                self.projects
                    .open_action_counts_of_active()
                    .await
                    .map_err(storage)
            },
            async { self.cycles.containing(week.monday()).await.map_err(storage) },
            async { self.trackers.lineup().await.map_err(storage) },
            async {
                self.values
                    .in_days(days[0]..=days[6])
                    .await
                    .map_err(storage)
            },
        )?;
        let rollup = WeekRollup::build(
            week,
            WeekData {
                actions: &actions,
                entries: &entries,
                aspirations: &aspirations,
                goals: &goals,
                projects: &projects,
                open_actions: &open_actions,
                duo_cycle: cycle.as_ref(),
                trackers: &trackers,
                tracker_entries: &values,
            },
        );
        Ok((review, rollup))
    }

    /// Replaces the review read at `expected`. The change is checked before
    /// the version, like `set_pillars`, so a change to a complete review is
    /// refused as such even when it is also stale. A save equal to the
    /// stored review returns it without a write.
    pub async fn save(
        &self,
        week: WeekStart,
        done_steps: BTreeSet<ReviewStep>,
        notes: &str,
        completed: bool,
        expected: i64,
    ) -> Result<WeeklyReview, WeeklyReviewsError> {
        let mut review = self.reviews.get(week).await.map_err(storage)?;
        let loaded = review.version();
        review.replace(done_steps, notes, completed)?;
        if loaded != expected {
            return Err(WeeklyReviewsError::Stale(expected));
        }
        if review.version() == loaded {
            return Ok(review);
        }
        if !self.reviews.save(&review, loaded).await.map_err(storage)? {
            return Err(WeeklyReviewsError::Stale(expected));
        }
        Ok(review)
    }
}

fn storage(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> WeeklyReviewsError {
    WeeklyReviewsError::Storage(e.into())
}
