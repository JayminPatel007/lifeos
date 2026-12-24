use std::cmp::Ordering;
use std::collections::HashMap;

use chrono::NaiveDate;

use crate::{Action, ActionId, ActionLink, ActionState, Priority, TimeOfDay, Title};

/// The title of each Project and Routine that listed Actions link to. The
/// server reads them beside the Actions, so an `Action` keeps only the id.
pub type LinkTitles = HashMap<ActionLink, Title>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Timing {
    Backlog,
    Today,
    Future,
}

pub fn timing(do_date: NaiveDate, today: NaiveDate) -> Timing {
    match do_date.cmp(&today) {
        Ordering::Less => Timing::Backlog,
        Ordering::Equal => Timing::Today,
        Ordering::Greater => Timing::Future,
    }
}

#[derive(Debug, Clone)]
pub struct FocusView {
    /// Open Backlog and Today Actions in Focus Zone order. Future ones are
    /// left out, and so are those that wait.
    pub open: Vec<(Action, Timing)>,
    /// Open Actions that wait for someone else, whatever their Do Date, the
    /// longest wait first.
    pub waiting: Vec<Action>,
    /// Actions completed on `today`, in the same order as `open`.
    pub completed_today: Vec<Action>,
}

impl FocusView {
    /// `today` is the client's local date. The domain never reads a clock.
    pub fn build(actions: impl IntoIterator<Item = Action>, today: NaiveDate) -> Self {
        let mut open = Vec::new();
        let mut waiting = Vec::new();
        let mut completed_today = Vec::new();
        for action in actions {
            match action.state() {
                ActionState::Open if action.waiting_since().is_some() => waiting.push(action),
                ActionState::Open => match timing(action.do_date(), today) {
                    Timing::Future => {}
                    t => open.push((action, t)),
                },
                ActionState::Done { completed_on } if completed_on == today => {
                    completed_today.push(action)
                }
                ActionState::Done { .. } | ActionState::Dropped { .. } => {}
            }
        }
        open.sort_by_key(|(action, _)| focus_order(action));
        waiting.sort_by_key(|action| (action.waiting_since(), focus_order(action)));
        completed_today.sort_by_key(focus_order);
        Self {
            open,
            waiting,
            completed_today,
        }
    }
}

/// Priority, the older Do Date, the earlier time with untimed Actions last,
/// then creation order as the v7 id gives it.
fn focus_order(action: &Action) -> (Priority, NaiveDate, bool, Option<TimeOfDay>, ActionId) {
    let time = action.time();
    (
        action.priority(),
        action.do_date(),
        time.is_none(),
        time,
        action.id(),
    )
}
