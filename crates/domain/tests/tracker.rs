use chrono::NaiveDate;
use domain::{
    Decimal, DecimalError, Decimals, ScaleValue, ScaleValueError, TrackedValue, Tracker,
    TrackerEntry, TrackerError, TrackerId, TrackerKind, TrackerLineup, TrackerName,
    TrackerNameError, TrackerRevision, Unit,
};

const TODAY: NaiveDate = NaiveDate::from_ymd_opt(2027, 3, 10).unwrap();

fn name(raw: &str) -> TrackerName {
    TrackerName::parse(raw).unwrap()
}

fn hours(decimals: u32) -> TrackerKind {
    TrackerKind::Number {
        unit: Unit::parse("h").unwrap(),
        decimals: Decimals::new(decimals).unwrap(),
    }
}

fn number(raw: &str) -> TrackedValue {
    TrackedValue::Number(Decimal::parse(raw).unwrap())
}

fn scale(value: u32) -> TrackedValue {
    TrackedValue::Scale(ScaleValue::new(value).unwrap())
}

/// A lineup of active Trackers named `names`, each a Yes/No.
fn lineup(names: &[&str]) -> (TrackerLineup, Vec<TrackerId>) {
    let mut lineup = TrackerLineup::restore(Vec::new());
    let ids = names
        .iter()
        .map(|n| {
            let id = TrackerId::new();
            lineup.define(id, name(n), TrackerKind::YesNo).unwrap();
            id
        })
        .collect();
    (lineup, ids)
}

fn names(lineup: &TrackerLineup) -> Vec<&str> {
    lineup
        .trackers()
        .iter()
        .map(|t| t.name().as_str())
        .collect()
}

fn get(lineup: &TrackerLineup, id: TrackerId) -> Tracker {
    lineup.get(id).unwrap().clone()
}

/// A revision that keeps everything `tracker` has.
fn same(tracker: &Tracker) -> TrackerRevision {
    TrackerRevision {
        name: tracker.name().clone(),
        archived: tracker.archived(),
        position: tracker.position().unwrap_or(0).into(),
    }
}

fn archive(lineup: &mut TrackerLineup, id: TrackerId) -> Result<Tracker, TrackerError> {
    let tracker = get(lineup, id);
    let revision = TrackerRevision {
        archived: true,
        ..same(&tracker)
    };
    lineup.save(id, revision, tracker.version())
}

fn place(
    lineup: &mut TrackerLineup,
    id: TrackerId,
    position: u32,
) -> Result<Tracker, TrackerError> {
    let tracker = get(lineup, id);
    let revision = TrackerRevision {
        archived: false,
        position,
        ..same(&tracker)
    };
    lineup.save(id, revision, tracker.version())
}

#[test]
fn defined_trackers_are_active_in_definition_order_at_version_1() {
    let (lineup, ids) = lineup(&["Ran", "Read", "Meditated"]);
    assert_eq!(names(&lineup), ["Ran", "Read", "Meditated"]);
    for (position, id) in ids.iter().enumerate() {
        let tracker = get(&lineup, *id);
        assert_eq!(tracker.position(), Some(position as u8));
        assert_eq!(tracker.version(), 1);
        assert!(!tracker.archived());
    }
}

#[test]
fn a_ninth_active_tracker_fails_and_changes_nothing() {
    let (mut lineup, _) = lineup(&["A", "B", "C", "D", "E", "F", "G", "H"]);
    let before = lineup.clone();
    assert_eq!(
        lineup.define(TrackerId::new(), name("I"), TrackerKind::Scale),
        Err(TrackerError::TooManyActive)
    );
    assert_eq!(lineup, before);
}

#[test]
fn an_archived_tracker_frees_a_place_and_restoring_into_a_full_lineup_fails() {
    let (mut lineup, ids) = lineup(&["A", "B", "C", "D", "E", "F", "G", "H"]);
    archive(&mut lineup, ids[0]).unwrap();
    lineup
        .define(TrackerId::new(), name("I"), TrackerKind::Scale)
        .unwrap();
    assert_eq!(lineup.active().count(), 8);
    assert_eq!(
        place(&mut lineup, ids[0], 8),
        Err(TrackerError::TooManyActive)
    );
}

#[test]
fn redefining_an_id_with_the_same_kind_returns_the_stored_tracker() {
    let (mut lineup, ids) = lineup(&["Ran"]);
    archive(&mut lineup, ids[0]).unwrap();
    let stored = get(&lineup, ids[0]);
    let before = lineup.clone();
    assert_eq!(
        lineup.define(ids[0], name("Ran"), TrackerKind::YesNo),
        Ok(stored)
    );
    assert_eq!(lineup, before);
}

#[test]
fn changing_a_trackers_kind_fails() {
    let mut lineup = TrackerLineup::restore(Vec::new());
    let id = TrackerId::new();
    lineup.define(id, name("Sleep"), hours(1)).unwrap();
    let before = lineup.clone();
    for other in [
        TrackerKind::Scale,
        TrackerKind::YesNo,
        hours(2),
        TrackerKind::Number {
            unit: Unit::parse("min").unwrap(),
            decimals: Decimals::new(1).unwrap(),
        },
    ] {
        assert_eq!(
            lineup.define(id, name("Sleep"), other),
            Err(TrackerError::AlreadyDefined(id))
        );
    }
    assert_eq!(lineup, before);
}

#[test]
fn names_are_unique_with_case_ignored_among_active_and_archived_trackers() {
    let (mut lineup, ids) = lineup(&["Ran", "Read"]);
    archive(&mut lineup, ids[0]).unwrap();
    assert_eq!(
        lineup.define(TrackerId::new(), name(" RAN "), TrackerKind::YesNo),
        Err(TrackerError::NameTaken("RAN".into()))
    );
    let read = get(&lineup, ids[1]);
    let rename = TrackerRevision {
        name: name("ran"),
        ..same(&read)
    };
    assert_eq!(
        lineup.save(ids[1], rename, read.version()),
        Err(TrackerError::NameTaken("ran".into()))
    );
    let recase = TrackerRevision {
        name: name("READ"),
        ..same(&read)
    };
    // Archiving "Ran" moved "Read" up to position 0, at version 2.
    assert_eq!(read.version(), 2);
    assert_eq!(lineup.save(ids[1], recase, 2).unwrap().version(), 3);
}

#[test]
fn a_name_is_1_to_40_characters_after_trimming() {
    assert_eq!(TrackerName::parse("  "), Err(TrackerNameError::Empty));
    assert_eq!(
        TrackerName::parse(&"é".repeat(41)),
        Err(TrackerNameError::TooLong)
    );
    assert_eq!(
        TrackerName::parse(&format!(" {} ", "é".repeat(40)))
            .unwrap()
            .as_str(),
        "é".repeat(40)
    );
}

#[test]
fn a_unit_is_at_most_12_characters_and_may_be_empty() {
    assert_eq!(Unit::parse(" km ").unwrap().as_str(), "km");
    assert_eq!(Unit::parse("").unwrap().as_str(), "");
    assert!(Unit::parse(&"x".repeat(13)).is_err());
    assert!(Decimals::new(2).is_ok());
    assert!(Decimals::new(3).is_err());
}

#[test]
fn moving_a_tracker_shifts_the_ones_between_and_bumps_each_changed_version() {
    let (mut lineup, ids) = lineup(&["A", "B", "C", "D"]);
    let moved = place(&mut lineup, ids[0], 2).unwrap();
    assert_eq!(names(&lineup), ["B", "C", "A", "D"]);
    assert_eq!(moved.position(), Some(2));
    let versions: Vec<i64> = ids.iter().map(|id| get(&lineup, *id).version()).collect();
    assert_eq!(versions, [2, 2, 2, 1]);
}

#[test]
fn archiving_closes_the_gap_and_restoring_puts_it_where_asked() {
    let (mut lineup, ids) = lineup(&["A", "B", "C"]);
    let archived = archive(&mut lineup, ids[0]).unwrap();
    assert!(archived.archived());
    assert_eq!(archived.position(), None);
    assert_eq!(names(&lineup), ["B", "C", "A"]);
    assert_eq!(get(&lineup, ids[2]).position(), Some(1));

    place(&mut lineup, ids[0], 1).unwrap();
    assert_eq!(names(&lineup), ["B", "A", "C"]);
    assert_eq!(
        place(&mut lineup, ids[0], 3),
        Err(TrackerError::PositionOutOfRange {
            position: 3,
            active: 3
        })
    );
}

#[test]
fn archived_trackers_follow_the_active_ones_by_name_with_case_ignored() {
    let (mut lineup, ids) = lineup(&["zinc", "Apples", "beans", "Kale"]);
    for id in &ids[..3] {
        archive(&mut lineup, *id).unwrap();
    }
    assert_eq!(names(&lineup), ["Kale", "Apples", "beans", "zinc"]);
}

#[test]
fn a_stale_save_fails_after_the_change_is_checked_and_a_same_save_keeps_the_version() {
    let (mut lineup, ids) = lineup(&["A", "B"]);
    let a = get(&lineup, ids[0]);
    let rename = TrackerRevision {
        name: name("Alpha"),
        ..same(&a)
    };
    lineup.save(ids[0], rename.clone(), 1).unwrap();
    let before = lineup.clone();
    assert_eq!(
        lineup.save(ids[0], rename.clone(), 1),
        Err(TrackerError::Stale(1))
    );
    let taken = TrackerRevision {
        name: name("b"),
        ..rename
    };
    assert_eq!(
        lineup.save(ids[0], taken, 1),
        Err(TrackerError::NameTaken("b".into()))
    );
    assert_eq!(lineup, before);
    let alpha = get(&lineup, ids[0]);
    assert_eq!(lineup.save(ids[0], same(&alpha), 2), Ok(alpha));
    assert_eq!(lineup, before);
}

#[test]
fn a_scale_value_of_0_or_6_fails() {
    assert_eq!(ScaleValue::new(0), Err(ScaleValueError(0)));
    assert_eq!(ScaleValue::new(6), Err(ScaleValueError(6)));
    assert_eq!(ScaleValue::new(256), Err(ScaleValueError(256)));
    assert_eq!(ScaleValue::new(5).unwrap().get(), 5);
}

#[test]
fn a_number_with_more_decimals_than_allowed_fails() {
    let mut lineup = TrackerLineup::restore(Vec::new());
    let sleep = lineup
        .define(TrackerId::new(), name("Sleep"), hours(1))
        .unwrap();
    assert_eq!(
        sleep.entry(TODAY, number("7.55"), TODAY),
        Err(TrackerError::TooManyDecimals { allowed: 1 })
    );
    let entry = sleep.entry(TODAY, number("7.50"), TODAY).unwrap();
    assert_eq!(entry.value(), number("7.5"));
    assert_eq!(Decimal::parse("7.555"), Err(DecimalError::TooManyPlaces));
}

#[test]
fn a_value_of_another_kind_fails() {
    let mut lineup = TrackerLineup::restore(Vec::new());
    let sleep = lineup
        .define(TrackerId::new(), name("Sleep"), hours(1))
        .unwrap();
    let energy = lineup
        .define(TrackerId::new(), name("Energy"), TrackerKind::Scale)
        .unwrap();
    let ran = lineup
        .define(TrackerId::new(), name("Ran"), TrackerKind::YesNo)
        .unwrap();
    let wrong = |expected| Err(TrackerError::WrongKind { expected });
    assert_eq!(
        sleep.entry(TODAY, TrackedValue::YesNo(true), TODAY),
        wrong("a number")
    );
    assert_eq!(
        energy.entry(TODAY, number("4"), TODAY),
        wrong("a scale value")
    );
    assert_eq!(ran.entry(TODAY, scale(1), TODAY), wrong("yes or no"));
    assert!(ran.entry(TODAY, TrackedValue::YesNo(false), TODAY).is_ok());
    assert!(energy.entry(TODAY, scale(4), TODAY).is_ok());
}

#[test]
fn a_future_day_fails_and_today_and_past_days_are_fine() {
    let mut lineup = TrackerLineup::restore(Vec::new());
    let ran = lineup
        .define(TrackerId::new(), name("Ran"), TrackerKind::YesNo)
        .unwrap();
    let tomorrow = TODAY.succ_opt().unwrap();
    assert_eq!(
        ran.entry(tomorrow, TrackedValue::YesNo(true), TODAY),
        Err(TrackerError::FutureDay {
            on: tomorrow,
            today: TODAY
        })
    );
    let long_ago = NaiveDate::from_ymd_opt(2001, 1, 1).unwrap();
    let entry = ran
        .entry(long_ago, TrackedValue::YesNo(true), TODAY)
        .unwrap();
    assert_eq!((entry.tracker(), entry.on()), (ran.id(), long_ago));
}

#[test]
fn an_archived_tracker_takes_no_value() {
    let (mut lineup, ids) = lineup(&["Ran"]);
    let ran = archive(&mut lineup, ids[0]).unwrap();
    assert_eq!(
        ran.entry(TODAY, TrackedValue::YesNo(true), TODAY),
        Err(TrackerError::Archived)
    );
    assert_eq!(ran.check_open(), Err(TrackerError::Archived));
}

#[test]
fn a_recorded_entry_names_only_another_value_as_replaced() {
    let entry = TrackerEntry::restore(TrackerId::new(), TODAY, number("7"));

    for (before, replaced) in [
        (None, None),
        (Some(number("7.4")), Some(number("7.4"))),
        (Some(number("7.0")), None),
    ] {
        let recorded = entry.recorded_over(before);

        assert_eq!(recorded.entry(), &entry);
        assert_eq!(recorded.replaced(), replaced, "{before:?}");
    }
}

#[test]
fn a_decimal_round_trips_exactly_in_its_shortest_form() {
    for (raw, shown, hundredths) in [
        ("7.5", "7.5", 750),
        ("7.50", "7.5", 750),
        ("8", "8", 800),
        ("0.07", "0.07", 7),
        ("-0.5", "-0.5", -50),
        ("-0", "0", 0),
        (" 007.25 ", "7.25", 725),
        ("999999999.99", "999999999.99", 99_999_999_999),
    ] {
        let d = Decimal::parse(raw).unwrap();
        assert_eq!(
            (d.to_string().as_str(), d.hundredths()),
            (shown, hundredths)
        );
        assert_eq!(Decimal::from_hundredths(hundredths), Ok(d));
        assert_eq!(Decimal::parse(&d.to_string()), Ok(d));
    }
    for bad in [
        "", "-", ".5", "7.", "7,5", "+7", "1e3", "7.5.1", "NaN", "- 7",
    ] {
        assert_eq!(Decimal::parse(bad), Err(DecimalError::Invalid), "{bad:?}");
    }
    assert_eq!(Decimal::parse("1000000000"), Err(DecimalError::TooLarge));
    assert_eq!(
        Decimal::from_hundredths(100_000_000_000),
        Err(DecimalError::TooLarge)
    );
}

// --- Decimal::mean -----------------------------------------------------------

#[test]
fn a_mean_rounds_half_away_from_zero_to_the_places_asked() {
    let mean = |values: &[&str], places| {
        Decimal::mean(values.iter().map(|v| Decimal::parse(v).unwrap()), places)
            .map(|d| d.to_string())
    };

    assert_eq!(mean(&["7.5", "6.0", "8.0"], 1).as_deref(), Some("7.2"));
    assert_eq!(mean(&["7.5", "7"], 1).as_deref(), Some("7.3"));
    assert_eq!(mean(&["-7.5", "-7"], 1).as_deref(), Some("-7.3"));
    assert_eq!(mean(&["7.4", "7"], 1).as_deref(), Some("7.2"));
    assert_eq!(mean(&["1", "2"], 0).as_deref(), Some("2"));
    assert_eq!(mean(&["-1", "-2"], 0).as_deref(), Some("-2"));
    assert_eq!(mean(&["1", "1", "0"], 2).as_deref(), Some("0.67"));
    assert_eq!(mean(&["0.01", "0"], 2).as_deref(), Some("0.01"));
    assert_eq!(mean(&[], 1), None);
}
