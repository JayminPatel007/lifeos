use chrono::NaiveDate;

use crate::{Action, ActionError, ActionId, ActionState, DailyEntry, Title};

/// One change that several Actions get at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedChange {
    Move { to: NaiveDate, today: NaiveDate },
    Complete { on: NaiveDate },
    Drop { on: NaiveDate },
}

/// What a shared change took from one Action, so that it can be taken back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionBefore {
    pub id: ActionId,
    pub was: Was,
    /// The place of the star that the Action lost, among the success Actions
    /// of the day it left. 0 is the first.
    pub star: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Was {
    /// It was moved from this Do Date.
    On(NaiveDate),
    /// It was completed or dropped, and was this before.
    In(ActionState),
}

/// The Action that refused a shared change. None of the others changed either.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("“{}”: {reason}", .title.as_str())]
pub struct GroupError {
    pub title: Title,
    pub reason: ActionError,
}

/// Several Actions that change together. They are aggregates of their own.
/// They are loaded and saved together, so that no failure leaves some of them
/// changed and others not.
#[derive(Debug, Clone, Default)]
pub struct ActionGroup {
    pub actions: Vec<Action>,
    /// The entry of every day that one of `actions` is due on, or goes back to.
    pub entries: Vec<DailyEntry>,
}

impl ActionGroup {
    /// The group after `change`, and what each Action was that changed. One
    /// that is already as `change` would make it stays as it is.
    pub fn changed(
        &self,
        change: SharedChange,
    ) -> Result<(ActionGroup, Vec<ActionBefore>), GroupError> {
        let mut group = self.clone();
        let mut before = Vec::new();
        for (action, was) in group.actions.iter_mut().zip(&self.actions) {
            let done = match change {
                SharedChange::Move { to, .. }
                    if to == was.do_date() && was.state() == ActionState::Open =>
                {
                    Ok(())
                }
                SharedChange::Move { to, today } => action.reschedule(to, today),
                SharedChange::Complete { on } => {
                    action.complete(on);
                    Ok(())
                }
                SharedChange::Drop { on } => action.drop_on(on),
            };
            done.map_err(|reason| refused(was, reason))?;
            let was_before = if action.do_date() != was.do_date() {
                Was::On(was.do_date())
            } else if action.state() != was.state() {
                Was::In(was.state())
            } else {
                continue;
            };
            before.push(ActionBefore {
                id: was.id(),
                was: was_before,
                // The place before the first star goes, because the others move up.
                star: self.lost_star(was, action),
            });
        }
        group.unstar_what_left(self);
        Ok((group, before))
    }

    /// The group with what a shared change did taken back. A star returns to
    /// its place, while its day has room for it. With `change`, which is that
    /// change, an Action that is not as it left it refuses.
    pub fn taken_back(
        &self,
        before: &[ActionBefore],
        change: Option<SharedChange>,
        today: NaiveDate,
    ) -> Result<ActionGroup, GroupError> {
        if let Some(change) = change
            && let Some(other) =
                (self.actions.iter()).find(|action| !self.is_as_left(action, change))
        {
            return Err(refused(other, ActionError::ChangedSince));
        }
        let mut group = self.clone();
        for ActionBefore { id, was, .. } in before {
            let Some(action) = group.actions.iter_mut().find(|action| action.id() == *id) else {
                continue;
            };
            match was {
                Was::On(day) => action
                    .reschedule(*day, today)
                    .map_err(|reason| refused(action, reason))?,
                Was::In(state) => {
                    action.reopen();
                    match state {
                        ActionState::Open => {}
                        ActionState::Done { completed_on } => action.complete(*completed_on),
                        ActionState::Dropped { dropped_on } => action
                            .drop_on(*dropped_on)
                            .map_err(|reason| refused(action, reason))?,
                    }
                }
            }
        }
        group.unstar_what_left(self);
        // By place, so that each star finds the ones before it in theirs.
        let mut starred: Vec<_> = (before.iter())
            .filter_map(|before| before.star.map(|place| (place, before.id)))
            .collect();
        starred.sort_unstable_by_key(|(place, _)| *place);
        for (place, id) in starred {
            if let Some(action) = group.actions.iter().find(|action| action.id() == id)
                && let Some(entry) =
                    (group.entries.iter_mut()).find(|entry| entry.date() == action.do_date())
            {
                entry.restore_star(action, place);
            }
        }
        Ok(group)
    }

    fn is_as_left(&self, action: &Action, change: SharedChange) -> bool {
        match change {
            SharedChange::Move { to, today } => {
                // A move brings no star along, but an Action that goes back to
                // a day that has passed still has the one of that day.
                let starred_since = to >= today
                    && (self.entries.iter())
                        .any(|entry| entry.date() == to && entry.success().contains(&action.id()));
                action.state() == ActionState::Open && action.do_date() == to && !starred_since
            }
            SharedChange::Complete { on } => {
                action.state() == ActionState::Done { completed_on: on }
            }
            SharedChange::Drop { on } => action.state() == ActionState::Dropped { dropped_on: on },
        }
    }

    /// A day that had passed keeps the Action, and its star.
    fn lost_star(&self, was: &Action, now: &Action) -> Option<usize> {
        if now.is_on(was.do_date()) {
            return None;
        }
        let entry = (self.entries.iter()).find(|entry| entry.date() == was.do_date())?;
        entry.success().iter().position(|id| *id == was.id())
    }

    fn unstar_what_left(&mut self, loaded: &ActionGroup) {
        for (action, was) in self.actions.iter().zip(&loaded.actions) {
            for entry in &mut self.entries {
                if entry.date() == was.do_date() {
                    entry.unstar_if_gone(action);
                }
            }
        }
    }
}

fn refused(action: &Action, reason: ActionError) -> GroupError {
    GroupError {
        title: action.title().clone(),
        reason,
    }
}
