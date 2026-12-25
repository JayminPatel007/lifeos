use domain::{
    ActionRepository, AnnualReflection, AnnualReview, AnnualReviewError, AnnualReviewRepository,
    DuoCycleRepository, DuoCycleReviewRepository, GoalRepository, NotableRepository,
    TrackerEntryRepository, TrackerRepository, WeeklyReviewRepository, Year, YearData, YearRollup,
};

/// The annual review use cases. Callers pass already-parsed domain values.
pub struct AnnualReviews<R, A, G, D, E, W, N, T, V> {
    reviews: R,
    actions: A,
    goals: G,
    cycles: D,
    cycle_reviews: E,
    weekly: W,
    notables: N,
    trackers: T,
    values: V,
}

#[derive(Debug, thiserror::Error)]
pub enum AnnualReviewsError {
    #[error(transparent)]
    AnnualReview(#[from] AnnualReviewError),
    #[error("the annual review changed since version {0}")]
    Stale(i64),
    #[error("storage failed: {0}")]
    Storage(Box<dyn std::error::Error + Send + Sync>),
}

impl<R, A, G, D, E, W, N, T, V> AnnualReviews<R, A, G, D, E, W, N, T, V>
where
    R: AnnualReviewRepository,
    A: ActionRepository,
    G: GoalRepository,
    D: DuoCycleRepository,
    E: DuoCycleReviewRepository,
    W: WeeklyReviewRepository,
    N: NotableRepository,
    T: TrackerRepository,
    V: TrackerEntryRepository,
{
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        reviews: R,
        actions: A,
        goals: G,
        cycles: D,
        cycle_reviews: E,
        weekly: W,
        notables: N,
        trackers: T,
        values: V,
    ) -> Self {
        AnnualReviews {
            reviews,
            actions,
            goals,
            cycles,
            cycle_reviews,
            weekly,
            notables,
            trackers,
            values,
        }
    }

    /// The review and its roll-up. The reads run at the same time, each on
    /// its own connection, so they are not one snapshot. Each part of the
    /// roll-up comes from one read, so each count is whole.
    pub async fn get(&self, year: Year) -> Result<(AnnualReview, YearRollup), AnnualReviewsError> {
        let empty = AnnualReview::empty(year)?;
        let days = year.days();
        let (
            (review, first_day),
            actions,
            goals,
            cycles,
            cycle_reviews,
            weekly,
            notables_by_kind,
            trackers,
            values,
        ) = tokio::try_join!(
            async {
                let review = self.reviews.get(year).await.map_err(storage)?;
                Ok((review, self.reviews.first_day().await.map_err(storage)?))
            },
            async {
                self.actions
                    .completed_in(days.clone())
                    .await
                    .map_err(storage)
            },
            async { self.goals.list().await.map_err(storage) },
            async { self.cycles.starting_in(days.clone()).await.map_err(storage) },
            async { self.cycle_reviews.list().await.map_err(storage) },
            async { self.weekly.of_weeks_in(days.clone()).await.map_err(storage) },
            async { self.notables.count_by_kind(year).await.map_err(storage) },
            async { self.trackers.lineup().await.map_err(storage) },
            async { self.values.in_days(days.clone()).await.map_err(storage) },
        )?;
        let rollup = YearRollup::build(
            year,
            YearData {
                actions: &actions,
                goals: &goals,
                duo_cycles: &cycles,
                duo_cycle_reviews: &cycle_reviews,
                weekly_reviews: &weekly,
                first_day,
                notables_by_kind,
                trackers: &trackers,
                tracker_entries: &values,
            },
        );
        Ok((review.unwrap_or(empty), rollup))
    }

    /// Replaces the review read at `expected`. The change is checked before
    /// the version, like the weekly review, so a change to a complete review
    /// is refused as such even when it is also stale. A save equal to the
    /// stored review returns it without a write.
    pub async fn save(
        &self,
        year: Year,
        reflection: AnnualReflection,
        completed: bool,
        expected: i64,
    ) -> Result<AnnualReview, AnnualReviewsError> {
        let empty = AnnualReview::empty(year)?;
        let mut review = self
            .reviews
            .get(year)
            .await
            .map_err(storage)?
            .unwrap_or(empty);
        let loaded = review.version();
        review.replace(reflection, completed)?;
        if loaded != expected {
            return Err(AnnualReviewsError::Stale(expected));
        }
        if review.version() == loaded {
            return Ok(review);
        }
        if !self.reviews.save(&review, loaded).await.map_err(storage)? {
            return Err(AnnualReviewsError::Stale(expected));
        }
        Ok(review)
    }
}

fn storage(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> AnnualReviewsError {
    AnnualReviewsError::Storage(e.into())
}
