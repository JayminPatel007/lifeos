use GoalStatus::{Active, Completed, Dropped, NotStarted};
use chrono::NaiveDate;
use domain::{
    Decimal, Decimals, Goal, GoalError, GoalId, GoalMeasure, GoalMeasureError, GoalStatus,
    LifeAspirationId, Title, TopicSet, Tracker, TrackerId, TrackerKind, TrackerName, Unit,
};

const ALL: [GoalStatus; 4] = [NotStarted, Active, Completed, Dropped];

/// Every change between two different statuses that a Goal allows.
const ALLOWED: [(GoalStatus, GoalStatus); 6] = [
    (NotStarted, Active),
    (NotStarted, Dropped),
    (Active, Completed),
    (Active, Dropped),
    (Completed, Active),
    (Dropped, Active),
];

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn goal_in(status: GoalStatus) -> Goal {
    Goal::restore(
        GoalId::new(),
        LifeAspirationId::new(),
        Title::parse("Run a 10K").unwrap(),
        date(2027, 6, 30),
        status,
        TopicSet::empty(),
        NaiveDate::from_ymd_opt(2027, 1, 4).unwrap(),
        None,
        None,
        None,
    )
}

#[test]
fn a_drop_taken_back_leaves_the_goal_as_it_was() {
    for before in [NotStarted, Active] {
        let mut g = goal_in(before);
        g.change_status(Dropped).unwrap();
        // The second is a retry.
        for _ in 0..2 {
            assert_eq!(g.take_back_drop(before), Ok(()));
            assert_eq!(g.status(), before);
        }
    }
}

#[test]
fn a_goal_that_is_no_longer_dropped_stays_as_it_is() {
    for status in [NotStarted, Active, Completed] {
        let mut g = goal_in(status);
        assert_eq!(g.take_back_drop(NotStarted), Ok(()));
        assert_eq!(g.status(), status);
    }
}

#[test]
fn no_drop_comes_from_a_status_that_cannot_be_dropped() {
    for before in [Completed, Dropped] {
        let mut g = goal_in(Dropped);
        let refused = Err(GoalError::NeverDropped(before));
        assert_eq!(g.take_back_drop(before), refused);
        assert_eq!(g.status(), Dropped);
    }
}

#[test]
fn a_created_goal_is_not_started_with_the_given_fields() {
    let id = GoalId::new();
    let aspiration = LifeAspirationId::new();
    let g = Goal::create(
        id,
        aspiration,
        Title::parse("Run a 10K").unwrap(),
        date(2027, 6, 30),
        NaiveDate::from_ymd_opt(2027, 1, 4).unwrap(),
    );
    assert_eq!(g.id(), id);
    assert_eq!(g.aspiration(), aspiration);
    assert_eq!(g.title().as_str(), "Run a 10K");
    assert_eq!(g.target(), date(2027, 6, 30));
    assert_eq!(g.status(), NotStarted);
}

#[test]
fn a_restored_goal_keeps_its_stored_status() {
    for status in ALL {
        assert_eq!(goal_in(status).status(), status);
    }
}

#[test]
fn every_allowed_change_moves_the_goal_to_the_new_status() {
    for (from, to) in ALLOWED {
        let mut g = goal_in(from);
        assert_eq!(g.change_status(to), Ok(()), "{from:?} -> {to:?}");
        assert_eq!(g.status(), to, "{from:?} -> {to:?}");
    }
}

#[test]
fn every_other_change_fails_and_keeps_the_status() {
    for from in ALL {
        for to in ALL {
            if from == to || ALLOWED.contains(&(from, to)) {
                continue;
            }
            let mut g = goal_in(from);
            assert_eq!(
                g.change_status(to),
                Err(GoalError::InvalidTransition { from, to }),
                "{from:?} -> {to:?}"
            );
            assert_eq!(g.status(), from, "{from:?} -> {to:?}");
        }
    }
}

#[test]
fn allowed_next_lists_exactly_the_allowed_changes() {
    for from in ALL {
        let expected: Vec<GoalStatus> = ALL
            .into_iter()
            .filter(|to| ALLOWED.contains(&(from, *to)))
            .collect();
        assert_eq!(
            from.allowed_next().collect::<Vec<_>>(),
            expected,
            "{from:?}"
        );
    }
}

#[test]
fn a_completed_goal_cannot_become_not_started() {
    let mut g = goal_in(NotStarted);
    g.change_status(Active).unwrap();
    g.change_status(Completed).unwrap();
    assert_eq!(
        g.change_status(NotStarted),
        Err(GoalError::InvalidTransition {
            from: Completed,
            to: NotStarted
        })
    );
    assert_eq!(g.status(), Completed);
}

#[test]
fn changing_to_the_current_status_succeeds_and_changes_nothing() {
    for status in ALL {
        let mut g = goal_in(status);
        assert_eq!(g.change_status(status), Ok(()), "{status:?}");
        assert_eq!(g.status(), status);
    }
}

#[test]
fn a_retry_after_a_status_change_matches_the_creation() {
    let mut stored = goal_in(NotStarted);
    let retry = stored.clone();
    stored.change_status(Active).unwrap();
    assert!(stored.matches_creation(&retry));
}

#[test]
fn a_create_that_differs_in_any_creation_field_does_not_match() {
    let stored = goal_in(NotStarted);
    let with = |aspiration, title: &str, target| {
        Goal::create(
            stored.id(),
            aspiration,
            Title::parse(title).unwrap(),
            target,
            NaiveDate::from_ymd_opt(2027, 1, 4).unwrap(),
        )
    };
    let aspiration = stored.aspiration();
    for other in [
        with(LifeAspirationId::new(), "Run a 10K", date(2027, 6, 30)),
        with(aspiration, "Run a 5K", date(2027, 6, 30)),
        with(aspiration, "Run a 10K", date(2027, 7, 1)),
        goal_in(NotStarted),
    ] {
        assert!(!stored.matches_creation(&other), "{other:?}");
    }
}

#[test]
fn an_edit_moves_a_goal_and_keeps_its_status_and_first_day() {
    let mut g = goal_in(GoalStatus::Completed);
    let (id, first_day, elsewhere) = (g.id(), g.created_on(), LifeAspirationId::new());
    let target = date(2027, 9, 30);
    g.edit(elsewhere, Title::parse("Run a half").unwrap(), target, None)
        .unwrap();
    assert_eq!((g.id(), g.aspiration()), (id, elsewhere));
    assert_eq!((g.title().as_str(), g.target()), ("Run a half", target));
    assert_eq!(
        (g.status(), g.created_on()),
        (GoalStatus::Completed, first_day)
    );
}

#[test]
fn a_goal_begins_by_itself_once_its_start_has_come() {
    let start = date(2027, 3, 1);
    let mut g = goal_in(NotStarted);
    assert!(!g.begin(start), "it has none");
    g.start_on(Some(start)).unwrap();
    assert!(!g.begin(date(2027, 2, 28)));
    assert_eq!(g.status(), NotStarted);
    // LifeOS was closed on the day itself.
    assert!(g.begin(date(2027, 3, 5)));
    assert_eq!((g.status(), g.starts_on()), (Active, Some(start)));
    assert!(!g.begin(date(2027, 3, 6)), "once");
    let other = Some(date(2027, 4, 1));
    assert_eq!(g.start_on(other), Err(GoalError::AlreadyStarted(Active)));

    g.change_status(Dropped).unwrap();
    assert!(!g.begin(date(2027, 3, 6)), "a dropped one stays dropped");
}

#[test]
fn a_goal_that_you_activate_begins_now() {
    let mut g = goal_in(NotStarted);
    g.start_on(Some(date(2027, 3, 1))).unwrap();
    g.change_status(Active).unwrap();
    assert_eq!(g.starts_on(), None);
}

#[test]
fn a_goal_starts_by_its_target() {
    let mut g = goal_in(NotStarted);
    let (title, target) = (g.title().clone(), g.target());
    g.start_on(Some(target)).unwrap();
    let after = Some(target + chrono::Days::new(1));
    assert_eq!(g.start_on(after), Err(GoalError::StartsAfterTarget));
    let earlier = target - chrono::Days::new(1);
    let refused = g.edit(g.aspiration(), title, earlier, Some(target));
    assert_eq!(refused, Err(GoalError::StartsAfterTarget));
    assert_eq!((g.target(), g.starts_on()), (target, Some(target)));
}

#[test]
fn only_a_number_can_be_reached_and_only_with_the_places_of_its_tracker() {
    let tracker = |kind| {
        let name = TrackerName::parse("Beta users").unwrap();
        Tracker::restore(TrackerId::new(), name, kind, Some(0), 1)
    };
    let hours = tracker(TrackerKind::Number {
        unit: Unit::parse("h").unwrap(),
        decimals: Decimals::new(1).unwrap(),
    });
    let reach = |text: &str| Some(Decimal::parse(text).unwrap());
    let measure = GoalMeasure::new(&hours, reach("7.5")).unwrap();
    assert_eq!(
        (measure.tracker(), measure.reach()),
        (hours.id(), reach("7.5"))
    );
    assert_eq!(
        GoalMeasure::new(&hours, reach("7.55")),
        Err(GoalMeasureError::TooManyDecimals { allowed: 1 })
    );
    for kind in [TrackerKind::Scale, TrackerKind::YesNo] {
        let other = tracker(kind);
        assert_eq!(
            GoalMeasure::new(&other, reach("4")),
            Err(GoalMeasureError::NotANumber)
        );
        assert!(GoalMeasure::new(&other, None).is_ok());
    }
}

#[test]
fn a_goal_names_at_most_one_tracker_whatever_its_status() {
    let by = |reach: Option<&str>| {
        let reach = reach.map(|reach| Decimal::parse(reach).unwrap());
        Some(GoalMeasure::restore(TrackerId::new(), reach))
    };
    for status in ALL {
        let mut goal = goal_in(status);
        let created = goal.clone();
        assert_eq!(goal.measure(), None);
        for measure in [by(None), by(Some("20")), None] {
            goal.measure_by(measure);
            assert_eq!(goal.measure(), measure);
            assert_eq!(goal.status(), status);
            assert!(
                goal.matches_creation(&created),
                "a retried create still matches"
            );
        }
    }
}

#[test]
fn a_goal_keeps_the_day_it_was_dropped_until_it_is_no_longer_dropped() {
    let (first, later) = (date(2027, 2, 1), date(2027, 3, 1));
    let mut g = goal_in(Active);
    g.drop_on(first).unwrap();
    g.drop_on(later).unwrap();
    assert_eq!(g.dropped_on(), Some(first));
    assert_eq!(g.ended_on(), first);

    g.take_back_drop(NotStarted).unwrap();
    assert_eq!((g.status(), g.dropped_on()), (NotStarted, None));

    g.drop_on(later).unwrap();
    g.change_status(Active).unwrap();
    assert_eq!(g.dropped_on(), None);
    assert_eq!(g.ended_on(), g.target());
}
