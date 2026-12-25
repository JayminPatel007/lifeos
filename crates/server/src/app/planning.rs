use std::collections::HashMap;

use chrono::NaiveDate;
use domain::{
    Action, ActionId, ActionInsert, ActionRepository, GoalRepository, GoalStatus, LifeAspiration,
    LifeAspirationRepository, RoutineRepository,
};

use crate::app::focus::FocusError;

/// What a new day brings by itself: Goals whose start has come, and the
/// Actions of Routines.
pub struct Planning<A, L, G, R> {
    actions: A,
    aspirations: L,
    goals: G,
    routines: R,
}

impl<A, L, G, R> Planning<A, L, G, R>
where
    A: ActionRepository,
    L: LifeAspirationRepository,
    G: GoalRepository,
    R: RoutineRepository,
{
    pub fn new(actions: A, aspirations: L, goals: G, routines: R) -> Self {
        Planning {
            actions,
            aspirations,
            goals,
            routines,
        }
    }

    /// Begins each Goal whose start has come. Then it puts each Routine that is
    /// due by today on the list, once, and returns the Actions it stored. An
    /// Action the Routine already has today counts.
    pub async fn plan(&self, today: NaiveDate) -> Result<Vec<Action>, FocusError> {
        let mut goals = HashMap::new();
        for mut goal in self.goals.list().await.map_err(storage)? {
            // Someone else changed it since the load, so the next call plans for it.
            if goal.begin(today)
                && !(self.goals.save_status(&goal, GoalStatus::NotStarted).await)
                    .map_err(storage)?
            {
                continue;
            }
            goals.insert(goal.id(), goal);
        }
        // After the Goals, so that each of them finds its own.
        let activities: HashMap<_, _> = (self.aspirations.list().await.map_err(storage)?.iter())
            .map(|aspiration| (aspiration.id(), LifeAspiration::activity(aspiration)))
            .collect();
        let mut planned = Vec::new();
        for mut routine in self.routines.list().await.map_err(storage)? {
            let serves = match routine.goal() {
                None => None,
                Some(goal) => {
                    let Some(goal) = goals.get(&goal) else {
                        continue;
                    };
                    let Some(activity) = activities.get(&goal.aspiration()) else {
                        continue;
                    };
                    Some((goal, *activity))
                }
            };
            let before = routine.planned_through();
            let Some(action) = routine.plan(ActionId::new(), serves, today) else {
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
}

fn storage(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> FocusError {
    FocusError::Storage(e.into())
}
