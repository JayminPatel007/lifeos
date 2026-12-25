use std::collections::{BTreeSet, HashMap, HashSet};

use chrono::NaiveDate;

use crate::tracker::rollup_trackers;
use crate::{
    Action, ActionId, ActionState, Activity, DailyEntry, DuoCycle, DuoCycleId, Goal, GoalId,
    LifeAspiration, LifeAspirationId, OpenActionCounts, Project, ProjectHealth, ProjectId, Title,
    TrackedValue, TrackerEntry, TrackerLineup, TrackerSummary, WeekStart,
};

/// One step of the weekly review's checklist. Declared in checklist order,
/// so the derived `Ord` is that order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReviewStep {
    Pillars,
    AspirationsWithoutGoal,
    StalledProjects,
    DuoCyclePriorities,
    PlanNextWeek,
}

impl ReviewStep {
    pub const ALL: [ReviewStep; 5] = [
        ReviewStep::Pillars,
        ReviewStep::AspirationsWithoutGoal,
        ReviewStep::StalledProjects,
        ReviewStep::DuoCyclePriorities,
        ReviewStep::PlanNextWeek,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WeeklyReviewError {
    #[error("the weekly review is complete; reopen it to change it")]
    Completed,
}

/// The review of one week: its checklist, notes, and whether it is
/// complete. A complete review refuses changes until it is reopened.
/// `version` counts the saves that changed something, so a week that was
/// never saved is empty at version 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeeklyReview {
    week: WeekStart,
    done_steps: BTreeSet<ReviewStep>,
    notes: String,
    completed: bool,
    version: i64,
}

impl WeeklyReview {
    pub fn empty(week: WeekStart) -> Self {
        Self::restore(week, BTreeSet::new(), "", false, 0)
    }

    pub fn restore(
        week: WeekStart,
        done_steps: BTreeSet<ReviewStep>,
        notes: &str,
        completed: bool,
        version: i64,
    ) -> Self {
        Self {
            week,
            done_steps,
            notes: notes.trim().to_owned(),
            completed,
            version,
        }
    }

    pub fn week(&self) -> WeekStart {
        self.week
    }

    /// Whether what is missing now belongs to this review. It does until the
    /// week is over, and in the week after it while the review is open,
    /// because that is when a late review plans.
    pub fn asks_for_fixes(&self, today: NaiveDate) -> bool {
        let next = self.week.plus_weeks(1);
        today < next.monday() || !self.completed && today < next.plus_weeks(1).monday()
    }

    /// In checklist order.
    pub fn done_steps(&self) -> &BTreeSet<ReviewStep> {
        &self.done_steps
    }

    pub fn notes(&self) -> &str {
        &self.notes
    }

    pub fn completed(&self) -> bool {
        self.completed
    }

    pub fn version(&self) -> i64 {
        self.version
    }

    /// Checking a checked step changes nothing, even when complete.
    pub fn check(&mut self, step: ReviewStep) -> Result<(), WeeklyReviewError> {
        if !self.done_steps.contains(&step) {
            self.unlocked()?;
            self.done_steps.insert(step);
            self.version += 1;
        }
        Ok(())
    }

    /// Unchecking an unchecked step changes nothing, even when complete.
    pub fn uncheck(&mut self, step: ReviewStep) -> Result<(), WeeklyReviewError> {
        if self.done_steps.contains(&step) {
            self.unlocked()?;
            self.done_steps.remove(&step);
            self.version += 1;
        }
        Ok(())
    }

    /// The notes are free text. They are trimmed and may be empty. Writing
    /// the notes it has changes nothing, even when complete.
    pub fn write_notes(&mut self, text: &str) -> Result<(), WeeklyReviewError> {
        let text = text.trim();
        if self.notes != text {
            self.unlocked()?;
            self.notes = text.to_owned();
            self.version += 1;
        }
        Ok(())
    }

    /// Locks the checklist and notes. Completing a complete review changes nothing.
    pub fn complete(&mut self) {
        if !self.completed {
            self.completed = true;
            self.version += 1;
        }
    }

    /// Unlocks the checklist and notes. Reopening an open review changes nothing.
    pub fn reopen(&mut self) {
        if self.completed {
            self.completed = false;
            self.version += 1;
        }
    }

    /// Makes the review match one save: it reopens first when `completed`
    /// is false, then sets the steps and notes, then completes when
    /// `completed` is true. So a save may reopen and change in one go, and
    /// a save that changes a complete review without reopening it fails
    /// with `Completed` and changes nothing. The version goes up by one
    /// only when something changed.
    pub fn replace(
        &mut self,
        done_steps: BTreeSet<ReviewStep>,
        notes: &str,
        completed: bool,
    ) -> Result<(), WeeklyReviewError> {
        let mut next = self.clone();
        if !completed {
            next.reopen();
        }
        for step in ReviewStep::ALL {
            if done_steps.contains(&step) {
                next.check(step)?;
            } else {
                next.uncheck(step)?;
            }
        }
        next.write_notes(notes)?;
        if completed {
            next.complete();
        }
        if next.version != self.version {
            next.version = self.version + 1;
            *self = next;
        }
        Ok(())
    }

    fn unlocked(&self) -> Result<(), WeeklyReviewError> {
        if self.completed {
            Err(WeeklyReviewError::Completed)
        } else {
            Ok(())
        }
    }
}

/// A success Action as the week's roll-up shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarredAction {
    pub id: ActionId,
    pub title: Title,
    /// It was done by the end of the day it is starred on.
    pub done: bool,
}

/// One day of the week's roll-up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayRollup {
    pub date: NaiveDate,
    /// The Actions completed on this day, whatever their Do Date.
    pub completed: u32,
    /// The day's success Actions, in star order.
    pub success: Vec<StarredAction>,
    pub reflection: String,
    /// The day's Tracker values, in the order of the week's `trackers`.
    pub values: Vec<TrackerEntry>,
}

/// What the weekly review looks back on. It is computed on every read and
/// never stored, so it follows every later change to an Action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeekRollup {
    /// Monday to Sunday.
    pub days: [DayRollup; 7],
    /// Active aspirations with no active Goal, as of now, in `WeekData` order.
    pub aspirations_without_goal: Vec<(LifeAspirationId, Title)>,
    /// Active Projects with no open Action, as of now, in `WeekData` order.
    /// Those under an Inactive aspiration are left out.
    pub stalled_projects: Vec<(ProjectId, Title)>,
    /// The DuoCycle that holds the week, and which of its weeks it is, 1 to 8.
    pub duo_cycle: Option<(DuoCycleId, u8)>,
    /// Every active Tracker, and each archived one with a value in the
    /// week, in lineup order.
    pub trackers: Vec<TrackerSummary>,
}

/// What `WeekRollup::build` reads. Each field may hold more than the week
/// needs, and the build leaves out what does not belong to the week.
pub struct WeekData<'a> {
    /// Must hold every Action completed in the week and every Action a
    /// daily entry of the week stars.
    pub actions: &'a [Action],
    /// The week's daily entries. A day with no entry reads as empty.
    pub entries: &'a [DailyEntry],
    pub aspirations: &'a [LifeAspiration],
    pub goals: &'a [Goal],
    pub projects: &'a [Project],
    pub open_actions: &'a OpenActionCounts,
    /// The DuoCycle that holds the week's Monday, if any.
    pub duo_cycle: Option<&'a DuoCycle>,
    /// Every Tracker, archived ones included.
    pub trackers: &'a TrackerLineup,
    /// Must hold every Tracker value of the week.
    pub tracker_entries: &'a [TrackerEntry],
}

impl WeekRollup {
    pub fn build(week: WeekStart, data: WeekData<'_>) -> Self {
        let by_id: HashMap<ActionId, &Action> = data.actions.iter().map(|a| (a.id(), a)).collect();
        let days = week.days();
        let trackers = rollup_trackers(data.trackers, data.tracker_entries, days[0]..=days[6]);
        let days = days.map(|date| {
            let completed = data
                .actions
                .iter()
                .filter(|a| a.state() == ActionState::Done { completed_on: date })
                .count();
            let entry = data.entries.iter().find(|e| e.date() == date);
            DayRollup {
                date,
                completed: u32::try_from(completed).unwrap_or(u32::MAX),
                // A star whose Action is missing names one that moved to
                // another week between the reads of entries and Actions.
                success: entry
                    .map(|e| e.success())
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|id| by_id.get(id))
                    .map(|a| StarredAction {
                        id: a.id(),
                        title: a.title().clone(),
                        done: a.is_done_by(date),
                    })
                    .collect(),
                reflection: entry.map(|e| e.reflection().to_owned()).unwrap_or_default(),
                values: trackers
                    .iter()
                    .filter_map(|(_, values)| values.iter().find(|e| e.on() == date).copied())
                    .collect(),
            }
        });
        let aspirations_without_goal = data
            .aspirations
            .iter()
            .filter(|a| a.needs_active_goal(data.goals))
            .map(|a| (a.id(), a.title().clone()))
            .collect();
        let inactive: HashSet<LifeAspirationId> = (data.aspirations.iter())
            .filter(|a| a.activity() == Activity::Inactive)
            .map(LifeAspiration::id)
            .collect();
        let resting: HashSet<GoalId> = (data.goals.iter())
            .filter(|goal| inactive.contains(&goal.aspiration()))
            .map(Goal::id)
            .collect();
        let stalled_projects = data
            .projects
            .iter()
            .filter(|p| {
                let open = data.open_actions.get(&p.id()).copied().unwrap_or(0);
                p.health(open) == ProjectHealth::NoNextAction && !resting.contains(&p.goal())
            })
            .map(|p| (p.id(), p.title().clone()))
            .collect();
        WeekRollup {
            days,
            aspirations_without_goal,
            stalled_projects,
            duo_cycle: data
                .duo_cycle
                .and_then(|c| c.week_of(week.monday()).map(|n| (c.id(), n))),
            trackers: trackers
                .iter()
                .map(|(t, entries)| {
                    let values: Vec<TrackedValue> = entries.iter().map(|e| e.value()).collect();
                    TrackerSummary::of(t, &values)
                })
                .collect(),
        }
    }
}
