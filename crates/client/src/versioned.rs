//! A record the server stores with a version, as the client shows it: the
//! stored copy with the user's edits on top while they save. One save is in
//! flight at a time and carries the version it read. A stale save reads the
//! record again and applies the edits to it once more. A second stale save
//! gives up. The draft only decides: what to send and what was dropped come
//! back as [`Effect`]s for its owner to carry out.

use std::mem;

use domain::{AnnualReview, DailyEntry, DuoCycle, NeuroBit, Person, WeeklyReview};

use crate::worker::SaveError;

pub trait Versioned: Clone {
    /// Goes up with every change, so a changed copy has another version.
    fn version(&self) -> i64;
}

impl Versioned for DailyEntry {
    fn version(&self) -> i64 {
        DailyEntry::version(self)
    }
}

impl Versioned for WeeklyReview {
    fn version(&self) -> i64 {
        WeeklyReview::version(self)
    }
}

impl Versioned for AnnualReview {
    fn version(&self) -> i64 {
        AnnualReview::version(self)
    }
}

impl Versioned for DuoCycle {
    fn version(&self) -> i64 {
        DuoCycle::version(self)
    }
}

impl Versioned for NeuroBit {
    fn version(&self) -> i64 {
        NeuroBit::version(self)
    }
}

impl Versioned for Person {
    fn version(&self) -> i64 {
        Person::version(self)
    }
}

/// One change the user made, applied with the domain's rules. An edit that
/// changes nothing applies.
pub trait Edit<A>: Clone {
    type Refusal;
    fn apply(&self, to: &mut A) -> Result<(), Self::Refusal>;
}

/// What the owner of a draft does next.
pub enum Effect<A, E: Edit<A>> {
    /// Save `next` if the server still holds `expected_version`.
    Save { next: A, expected_version: i64 },
    /// Read the record again.
    Read,
    /// The edit is not saved, for this reason.
    Dropped(E, Why<E::Refusal>),
}

pub enum Why<R> {
    /// The edit does not apply to the record as it is now.
    Refused(R),
    /// The record changed twice under the edit.
    Stale,
    /// The server refused the save or could not be reached. A message for the user.
    Failed(String),
}

pub struct Draft<A, E> {
    stored: Stored<A>,
    /// The stored record with the edits in `save` and `waiting` applied.
    /// `None` until the record loads.
    shown: Option<A>,
    save: Option<Save<E>>,
    /// Edits made while a save was in flight. They go in the next save.
    waiting: Vec<E>,
}

enum Stored<A> {
    Loading,
    Loaded(A),
    Failed(String),
}

struct Save<E> {
    edits: Vec<E>,
    attempt: Attempt,
}

#[derive(PartialEq, Eq)]
enum Attempt {
    /// Sent with the version the client had.
    First,
    /// The server held a newer record. Reading it, to apply the edits again.
    Reloading,
    /// Sent again on the newer record.
    Retry,
}

impl<A: Versioned, E: Edit<A>> Draft<A, E> {
    pub fn loading() -> Self {
        Draft {
            stored: Stored::Loading,
            shown: None,
            save: None,
            waiting: Vec::new(),
        }
    }

    pub fn loaded(record: A) -> Self {
        Draft {
            shown: Some(record.clone()),
            stored: Stored::Loaded(record),
            save: None,
            waiting: Vec::new(),
        }
    }

    /// What the user sees: the stored record with their edits applied.
    pub fn shown(&self) -> Option<&A> {
        self.shown.as_ref()
    }

    /// Why the record could not be read, while none was read before.
    pub fn load_error(&self) -> Option<&str> {
        match &self.stored {
            Stored::Failed(message) => Some(message),
            Stored::Loading | Stored::Loaded(_) => None,
        }
    }

    pub fn is_saving(&self) -> bool {
        self.save.is_some()
    }

    pub fn edit(&mut self, edit: E) -> Vec<Effect<A, E>> {
        let Some(shown) = &mut self.shown else {
            return Vec::new();
        };
        let before = shown.version();
        match edit.apply(shown) {
            Err(refusal) => vec![Effect::Dropped(edit, Why::Refused(refusal))],
            Ok(()) if shown.version() == before => Vec::new(),
            Ok(()) => {
                self.waiting.push(edit);
                self.settle()
            }
        }
    }

    /// A read that fails keeps the record already shown. The read a stale
    /// save asked for sends the save again.
    pub fn read(&mut self, result: Result<A, String>) -> Vec<Effect<A, E>> {
        let reloading = self.save.take_if(|s| s.attempt == Attempt::Reloading);
        let mut effects = Vec::new();
        match result {
            Ok(record) => {
                self.stored = Stored::Loaded(record);
                if let Some(save) = reloading {
                    effects = self.send(save.edits, Attempt::Retry);
                }
            }
            Err(message) => {
                if let Some(save) = reloading {
                    effects = dropped(save.edits, || Why::Failed(message.clone()));
                }
                if !matches!(self.stored, Stored::Loaded(_)) {
                    self.stored = Stored::Failed(message);
                }
            }
        }
        effects.extend(self.settle());
        effects
    }

    pub fn saved(&mut self, result: Result<A, SaveError>) -> Vec<Effect<A, E>> {
        let Some(mut save) = self.save.take() else {
            return Vec::new();
        };
        let mut effects = Vec::new();
        match result {
            Ok(record) => self.stored = Stored::Loaded(record),
            Err(SaveError::Stale) if save.attempt == Attempt::First => {
                save.attempt = Attempt::Reloading;
                self.save = Some(save);
                effects.push(Effect::Read);
            }
            Err(SaveError::Stale) => {
                effects = dropped(save.edits, || Why::Stale);
                effects.push(Effect::Read);
            }
            Err(SaveError::Refused(message)) => {
                effects = dropped(save.edits, || Why::Failed(message.clone()));
            }
        }
        effects.extend(self.settle());
        effects
    }

    /// Sends the waiting edits when no save is in flight, and works out
    /// what shows.
    fn settle(&mut self) -> Vec<Effect<A, E>> {
        let mut effects = Vec::new();
        if self.save.is_none() && !self.waiting.is_empty() {
            let edits = mem::take(&mut self.waiting);
            effects = self.send(edits, Attempt::First);
        }
        self.shown = match &self.stored {
            Stored::Loaded(stored) => {
                let mut shown = stored.clone();
                let in_flight = self.save.iter().flat_map(|s| &s.edits);
                for edit in in_flight.chain(&self.waiting) {
                    // An edit that no longer applies is dropped when it is sent.
                    let _ = edit.apply(&mut shown);
                }
                Some(shown)
            }
            Stored::Loading | Stored::Failed(_) => None,
        };
        effects
    }

    /// Applies `edits` to the stored record and saves the result with the
    /// stored version. Nothing is sent when nothing changes.
    fn send(&mut self, edits: Vec<E>, attempt: Attempt) -> Vec<Effect<A, E>> {
        let Stored::Loaded(stored) = &self.stored else {
            return Vec::new();
        };
        let expected_version = stored.version();
        let mut next = stored.clone();
        let mut kept = Vec::with_capacity(edits.len());
        let mut effects = Vec::new();
        for edit in edits {
            match edit.apply(&mut next) {
                Ok(()) => kept.push(edit),
                Err(refusal) => effects.push(Effect::Dropped(edit, Why::Refused(refusal))),
            }
        }
        if next.version() != expected_version {
            effects.push(Effect::Save {
                next,
                expected_version,
            });
            self.save = Some(Save {
                edits: kept,
                attempt,
            });
        }
        effects
    }
}

fn dropped<A, E: Edit<A>>(edits: Vec<E>, why: impl Fn() -> Why<E::Refusal>) -> Vec<Effect<A, E>> {
    edits
        .into_iter()
        .map(|edit| Effect::Dropped(edit, why()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A counter that refuses to go past 3.
    #[derive(Clone, Debug, PartialEq)]
    struct Counter {
        value: u8,
        version: i64,
    }

    impl Versioned for Counter {
        fn version(&self) -> i64 {
            self.version
        }
    }

    #[derive(Clone, Debug, PartialEq)]
    struct Add(u8);

    impl Edit<Counter> for Add {
        type Refusal = ();
        fn apply(&self, to: &mut Counter) -> Result<(), ()> {
            if to.value + self.0 > 3 {
                return Err(());
            }
            if self.0 > 0 {
                to.value += self.0;
                to.version += 1;
            }
            Ok(())
        }
    }

    fn counter(value: u8, version: i64) -> Counter {
        Counter { value, version }
    }

    /// What the effects send or drop, in order.
    fn sent(effects: &[Effect<Counter, Add>]) -> Vec<String> {
        effects
            .iter()
            .map(|e| match e {
                Effect::Save {
                    next,
                    expected_version,
                } => format!("save {} at v{expected_version}", next.value),
                Effect::Read => "read".to_owned(),
                Effect::Dropped(Add(n), Why::Refused(())) => format!("refused +{n}"),
                Effect::Dropped(Add(n), Why::Stale) => format!("stale +{n}"),
                Effect::Dropped(Add(n), Why::Failed(m)) => format!("failed +{n}: {m}"),
            })
            .collect()
    }

    #[test]
    fn an_edit_saves_with_the_stored_version_and_edits_meanwhile_wait_for_it() {
        let mut draft = Draft::loaded(counter(0, 4));
        assert_eq!(sent(&draft.edit(Add(1))), ["save 1 at v4"]);
        assert!(draft.edit(Add(1)).is_empty(), "one save at a time");
        assert_eq!(draft.shown().unwrap().value, 2);
        assert_eq!(sent(&draft.saved(Ok(counter(1, 5)))), ["save 2 at v5"]);
        assert!(draft.saved(Ok(counter(2, 6))).is_empty());
        assert!(!draft.is_saving());
        assert_eq!(draft.shown(), Some(&counter(2, 6)));
    }

    #[test]
    fn an_edit_that_changes_nothing_sends_nothing_and_a_refused_one_is_dropped() {
        let mut draft = Draft::loaded(counter(3, 1));
        assert!(draft.edit(Add(0)).is_empty());
        assert_eq!(sent(&draft.edit(Add(1))), ["refused +1"]);
        assert_eq!(draft.shown(), Some(&counter(3, 1)));
    }

    #[test]
    fn a_stale_save_reads_again_and_applies_the_edit_to_the_newer_record() {
        let mut draft = Draft::loaded(counter(0, 1));
        draft.edit(Add(1));
        assert_eq!(sent(&draft.saved(Err(SaveError::Stale))), ["read"]);
        assert!(
            draft.is_saving(),
            "the edit still shows while it is retried"
        );
        assert_eq!(draft.shown().unwrap().value, 1);
        assert_eq!(sent(&draft.read(Ok(counter(1, 2)))), ["save 2 at v2"]);
        draft.saved(Ok(counter(2, 3)));
        assert_eq!(draft.shown(), Some(&counter(2, 3)));
    }

    #[test]
    fn a_second_stale_save_gives_up_and_reads_again() {
        let mut draft = Draft::loaded(counter(0, 1));
        draft.edit(Add(1));
        draft.saved(Err(SaveError::Stale));
        draft.read(Ok(counter(1, 2)));
        assert_eq!(
            sent(&draft.saved(Err(SaveError::Stale))),
            ["stale +1", "read"]
        );
        assert!(!draft.is_saving());
        assert_eq!(draft.shown(), Some(&counter(1, 2)));
    }

    #[test]
    fn a_retry_drops_an_edit_the_newer_record_refuses() {
        let mut draft = Draft::loaded(counter(0, 1));
        draft.edit(Add(2));
        draft.saved(Err(SaveError::Stale));
        assert_eq!(sent(&draft.read(Ok(counter(3, 2)))), ["refused +2"]);
        assert!(!draft.is_saving());
        assert_eq!(draft.shown(), Some(&counter(3, 2)));
    }

    #[test]
    fn a_refused_save_drops_its_edits_with_the_message() {
        let mut draft = Draft::loaded(counter(0, 1));
        draft.edit(Add(1));
        let effects = draft.saved(Err(SaveError::Refused("no".to_owned())));
        assert_eq!(sent(&effects), ["failed +1: no"]);
        assert_eq!(draft.shown(), Some(&counter(0, 1)));
    }

    #[test]
    fn a_failed_read_keeps_the_record_shown() {
        let mut draft: Draft<Counter, Add> = Draft::loading();
        assert!(draft.shown().is_none());
        draft.read(Err("down".to_owned()));
        assert_eq!(draft.load_error(), Some("down"));
        draft.read(Ok(counter(1, 1)));
        draft.read(Err("down".to_owned()));
        assert_eq!(draft.load_error(), None);
        assert_eq!(draft.shown(), Some(&counter(1, 1)));
    }
}
