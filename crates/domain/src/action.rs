use std::collections::BTreeSet;

use chrono::NaiveDate;

use crate::{ActionId, NeuroBitId, PersonId, ProjectId, RoutineId, TimeOfDay, Title, TopicSet};

/// Declared in Focus Zone sort order, so the derived `Ord` is that order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Priority {
    Urgent,
    Scheduled,
    P1,
    P2,
    P3,
    P4,
    Quick,
    Reminder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionState {
    Open,
    Done {
        completed_on: NaiveDate,
    },
    /// Let go. It is not done and not to do.
    Dropped {
        dropped_on: NaiveDate,
    },
}

/// What an Action belongs to. It belongs to at most one thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionLink {
    None,
    Project(ProjectId),
    Routine(RoutineId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ActionError {
    #[error("a done Action cannot be moved or dropped, and cannot wait")]
    AlreadyDone,
    #[error("a dropped Action cannot be moved, and cannot wait")]
    Dropped,
    #[error("it changed after that, so it cannot go back")]
    ChangedSince,
}

/// What an Action can hold beside its plan. A new Action has none of it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ActionDetails {
    /// Free text over any number of lines. `''` is no note.
    pub note: String,
    /// The Person it is about, such as the one to call.
    pub person: Option<PersonId>,
    /// The day it began to wait for someone else. A done or dropped Action
    /// keeps it, and waits again when it is reopened.
    pub waiting_since: Option<NaiveDate>,
    /// The last day on which doing it still counts. The Do Date is the day
    /// you plan to do it.
    pub deadline: Option<NaiveDate>,
}

#[derive(Debug, Clone)]
pub struct Action {
    id: ActionId,
    title: Title,
    do_date: NaiveDate,
    priority: Priority,
    state: ActionState,
    link: ActionLink,
    neurobit: Option<NeuroBitId>,
    topics: TopicSet,
    time: Option<TimeOfDay>,
    /// Never holds the Do Date.
    passed_days: BTreeSet<NaiveDate>,
    details: ActionDetails,
}

impl Action {
    /// A new Action is open and has no NeuroBit, no Topics, no time, no
    /// passed days, and no details.
    pub fn create(
        id: ActionId,
        title: Title,
        do_date: NaiveDate,
        priority: Priority,
        link: ActionLink,
    ) -> Self {
        Self::restore(
            id,
            title,
            do_date,
            priority,
            ActionState::Open,
            link,
            None,
            TopicSet::empty(),
            None,
            BTreeSet::new(),
            ActionDetails::default(),
        )
    }

    /// Rebuilds a stored Action. Every combination of valid fields is a valid
    /// Action, including one completed before its Do Date.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: ActionId,
        title: Title,
        do_date: NaiveDate,
        priority: Priority,
        state: ActionState,
        link: ActionLink,
        neurobit: Option<NeuroBitId>,
        topics: TopicSet,
        time: Option<TimeOfDay>,
        mut passed_days: BTreeSet<NaiveDate>,
        details: ActionDetails,
    ) -> Self {
        passed_days.remove(&do_date);
        Self {
            id,
            title,
            do_date,
            priority,
            state,
            link,
            neurobit,
            topics,
            time,
            passed_days,
            details,
        }
    }

    pub fn id(&self) -> ActionId {
        self.id
    }

    pub fn title(&self) -> &Title {
        &self.title
    }

    pub fn do_date(&self) -> NaiveDate {
        self.do_date
    }

    pub fn priority(&self) -> Priority {
        self.priority
    }

    pub fn state(&self) -> ActionState {
        self.state
    }

    pub fn link(&self) -> ActionLink {
        self.link
    }

    /// The NeuroBit that the Action puts to use.
    pub fn neurobit(&self) -> Option<NeuroBitId> {
        self.neurobit
    }

    pub fn topics(&self) -> &TopicSet {
        &self.topics
    }

    pub fn time(&self) -> Option<TimeOfDay> {
        self.time
    }

    /// The days that passed with the Action still open on them, before it was
    /// moved to another day.
    pub fn passed_days(&self) -> &BTreeSet<NaiveDate> {
        &self.passed_days
    }

    pub fn details(&self) -> &ActionDetails {
        &self.details
    }

    /// What the Action says beside its title, trimmed, or `""`.
    pub fn note(&self) -> &str {
        &self.details.note
    }

    /// The Person that the Action is about.
    pub fn person(&self) -> Option<PersonId> {
        self.details.person
    }

    /// The day the Action began to wait for someone else, and `None` when it
    /// does not wait. Only an open Action waits.
    pub fn waiting_since(&self) -> Option<NaiveDate> {
        match self.state {
            ActionState::Open => self.details.waiting_since,
            ActionState::Done { .. } | ActionState::Dropped { .. } => None,
        }
    }

    /// The last day on which doing the Action still counts.
    pub fn deadline(&self) -> Option<NaiveDate> {
        self.details.deadline
    }

    /// True when the Action belongs to `day`: its Do Date is `day`, and it was
    /// not dropped before `day` had passed. A day that has passed keeps the
    /// Actions it had, so dropping or moving one later changes nothing there.
    pub fn is_on(&self, day: NaiveDate) -> bool {
        let is_gone =
            matches!(self.state, ActionState::Dropped { dropped_on } if dropped_on <= day);
        self.passed_days.contains(&day) || (self.do_date == day && !is_gone)
    }

    /// True when the Action was done by the end of `day`. What `day` records
    /// as done, since doing an Action later does not change that day.
    pub fn is_done_by(&self, day: NaiveDate) -> bool {
        matches!(self.state, ActionState::Done { completed_on } if completed_on <= day)
    }

    /// True when `other` carries the id, title, Do Date, priority, link,
    /// NeuroBit and Person that created `self`, so a create of `other` is a retry of it.
    /// The state, the Topics, the time, the deadline and the note are not
    /// compared: a retry after one of them changed still matches.
    pub fn matches_creation(&self, other: &Action) -> bool {
        self.id == other.id
            && self.title == other.title
            && self.do_date == other.do_date
            && self.priority == other.priority
            && self.link == other.link
            && self.neurobit == other.neurobit
            && self.person() == other.person()
    }

    /// Moves the Do Date to `to`. A move before the old Do Date has passed is a
    /// change of plan, and the Action leaves that day. After that, the old
    /// day keeps it. Moving back to a day that kept it undoes the move.
    pub fn reschedule(&mut self, to: NaiveDate, today: NaiveDate) -> Result<(), ActionError> {
        match self.state {
            ActionState::Open => {
                if self.do_date < today {
                    self.passed_days.insert(self.do_date);
                }
                self.passed_days.remove(&to);
                self.do_date = to;
                Ok(())
            }
            ActionState::Done { .. } => Err(ActionError::AlreadyDone),
            ActionState::Dropped { .. } => Err(ActionError::Dropped),
        }
    }

    /// A done Action keeps the earlier completion date, so one that was
    /// completed late can still get the day it was done. A dropped one that
    /// was done after all becomes done.
    pub fn complete(&mut self, on: NaiveDate) {
        let completed_on = match self.state {
            ActionState::Done { completed_on } => completed_on.min(on),
            ActionState::Open | ActionState::Dropped { .. } => on,
        };
        self.state = ActionState::Done { completed_on };
    }

    /// Lets the Action go. A dropped one keeps the day it was first dropped.
    pub fn drop_on(&mut self, on: NaiveDate) -> Result<(), ActionError> {
        match self.state {
            ActionState::Open => {
                self.state = ActionState::Dropped { dropped_on: on };
                Ok(())
            }
            ActionState::Dropped { .. } => Ok(()),
            ActionState::Done { .. } => Err(ActionError::AlreadyDone),
        }
    }

    /// Makes a done or dropped Action open again with the Do Date it had.
    pub fn reopen(&mut self) {
        self.state = ActionState::Open;
    }

    /// Corrects the title, whatever the state.
    pub fn rename(&mut self, title: Title) {
        self.title = title;
    }

    /// Changes the priority, whatever the state.
    pub fn prioritize(&mut self, priority: Priority) {
        self.priority = priority;
    }

    /// Sets or clears the time of day, open or done. A move to another day
    /// keeps it.
    pub fn set_time(&mut self, time: Option<TimeOfDay>) {
        self.time = time;
    }

    /// Sets or clears what the Action belongs to, open or done.
    pub fn link_to(&mut self, link: ActionLink) {
        self.link = link;
    }

    /// Sets or clears the NeuroBit that the Action puts to use, whatever the
    /// state. It sits beside the link and the Topics.
    pub fn use_neurobit(&mut self, neurobit: Option<NeuroBitId>) {
        self.neurobit = neurobit;
    }

    /// Sets or clears the Person that the Action is about, whatever the state.
    pub fn set_person(&mut self, person: Option<PersonId>) {
        self.details.person = person;
    }

    /// Says that the next move is someone else's since `since`. One that
    /// waits already keeps the earlier day.
    pub fn wait(&mut self, since: NaiveDate) -> Result<(), ActionError> {
        match self.state {
            ActionState::Open => {
                let first = self
                    .details
                    .waiting_since
                    .map_or(since, |day| day.min(since));
                self.details.waiting_since = Some(first);
                Ok(())
            }
            ActionState::Done { .. } => Err(ActionError::AlreadyDone),
            ActionState::Dropped { .. } => Err(ActionError::Dropped),
        }
    }

    /// Says that the next move is yours again, whatever the state.
    pub fn stop_waiting(&mut self) {
        self.details.waiting_since = None;
    }

    /// Sets or clears the deadline, whatever the state. It says nothing about
    /// the Do Date, which can be after it. A move keeps it.
    pub fn set_deadline(&mut self, deadline: Option<NaiveDate>) {
        self.details.deadline = deadline;
    }

    /// Replaces the note, whatever the state. A blank one clears it.
    pub fn set_note(&mut self, note: &str) {
        self.details.note = note.trim().to_owned();
    }

    /// Replaces the Topics, open or done. The Topics sit beside the link:
    /// an Action can have a Project and Topics.
    pub fn set_topics(&mut self, topics: TopicSet) {
        self.topics = topics;
    }
}
