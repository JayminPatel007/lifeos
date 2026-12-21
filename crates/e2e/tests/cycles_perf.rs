//! Cycles tab frame time with a full week: each of the seven days has
//! three success Actions, two of them done that day, a reflection, and a
//! value of each of eight Trackers, and the current DuoCycle has three
//! priorities, two toward a Goal. A second probe times the Year view with a
//! full roll-up: eight Completed Goals, six DuoCycles of three priorities
//! with two achieved, 40 complete weekly reviews, Notables of every kind,
//! eight Trackers with a value every day of the year but March, and the
//! three fields written. Run them with
//! `cargo test -p e2e --release --test cycles_perf -- --ignored --nocapture`.
//!
//! A frame is one `harness.step()`: the App's UI pass plus the AccessKit tree
//! update, without GPU rendering. Each probe also times an empty view, a
//! week or a year with no data, so the printout splits the frame into the
//! fixed cost and the cost of the week or year.

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{Days, NaiveDate};
use client::{App, FixedClock, WINDOW_SIZE};
use e2e::{Stack, wait_for_label, wait_until};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use proto::lifeos::v1::tracked_value::Value;
use proto::lifeos::v1::tracker_kind::Kind;
use proto::lifeos::v1::{
    GoalStatus, NeuroBitKind, NotableKind, NumberKind, Priority, ScaleKind, YesNoKind,
};

/// A Monday.
const TODAY: &str = "2027-01-11";
/// A week before every seeded date, with no DuoCycle.
const EMPTY_DAY: &str = "2026-11-02";
const STARS_A_DAY: usize = 3;
const WARMUP: usize = 20;
const FRAMES: usize = 100;
const MEDIAN_BUDGET: Duration = Duration::from_micros(500);
const WAIT: Duration = Duration::from_secs(10);
/// Late in the year the Year probe fills.
const YEAR_TODAY: &str = "2027-12-20";
/// A year with nothing in it.
const EMPTY_YEAR_TODAY: &str = "2031-06-02";
const GOALS: usize = 8;
/// Every eighth Monday of 2027 from the first, so none overlap.
const DUO_STARTS: [&str; 6] = [
    "2027-01-04",
    "2027-03-01",
    "2027-04-26",
    "2027-06-21",
    "2027-08-16",
    "2027-10-11",
];
const WEEKLY_REVIEWS: u64 = 40;
const ACTIONS_COMPLETED: usize = 20;
/// Notables marked in the year, by kind.
const NOTABLES: [(NotableKind, usize); 5] = [
    (NotableKind::Action, 6),
    (NotableKind::Goal, 4),
    (NotableKind::Project, 2),
    (NotableKind::NeuroBit, 3),
    (NotableKind::Person, 2),
];

#[test]
#[ignore = "perf probe; run with --release -- --ignored --nocapture"]
fn cycles_tab_median_frame_with_a_full_week_is_within_budget() {
    let stack = Stack::start();
    let mut focus = stack.focus_api();
    let mut cycles = stack.cycle_api();
    let monday = date(TODAY);
    for offset in 0..7 {
        let day = monday + Days::new(offset);
        let day_text = day.format("%Y-%m-%d").to_string();
        let weekday = day.format("%A");
        let ids: Vec<String> = (1..=STARS_A_DAY)
            .map(|n| {
                let title = format!("{weekday} success Action number {n} with a long title");
                focus.create_action(&title, &day_text, Priority::P2)
            })
            .collect();
        for id in &ids[..2] {
            focus.complete_action(id, &day_text);
        }
        let reflection = format!(
            "{weekday} went well enough: a slow start, a long walk at lunch, and the \
             evening spent on what mattered most."
        );
        cycles.save_daily_entry(&day_text, &ids, &reflection);
    }
    let mut alignment = stack.alignment_api();
    let health = alignment.create_aspiration("Health that lasts", "");
    let goal = alignment.create_goal(&health, "Run a 10K", "2027-06-30");
    cycles.create_duo_cycle(
        TODAY,
        &[
            ("Run a 10K under 60 minutes", Some(&goal)),
            ("Ship LifeOS phase 4", None),
            ("Train for the spring half marathon", Some(&goal)),
        ],
    );

    let week = (0..7).map(|offset| monday + Days::new(offset));
    seed_trackers(&stack, week);

    let (empty, _) = frame_times(&stack, EMPTY_DAY, "New DuoCycle");
    let (full, shown) = frame_times(&stack, TODAY, "Week 1 of 8");
    report("empty Cycles tab", &empty);
    report(
        &format!(
            "full week, {} stars, {} reflections, {} priorities, {} days of values, and {} \
             Tracker summaries shown",
            shown.stars, shown.reflections, shown.priorities, shown.value_days, shown.summaries
        ),
        &full,
    );
    assert_eq!(
        shown,
        Shown {
            stars: 7 * STARS_A_DAY,
            reflections: 7,
            priorities: 3,
            value_days: 7,
            summaries: TRACKERS.len(),
        },
        "the probe timed the whole week"
    );
    let median = full[FRAMES / 2];
    assert!(
        median <= MEDIAN_BUDGET,
        "median frame {median:?} is over the {MEDIAN_BUDGET:?} budget"
    );
}

#[test]
#[ignore = "perf probe; run with --release -- --ignored --nocapture"]
fn year_view_median_frame_with_a_full_rollup_is_within_budget() {
    let stack = Stack::start();
    seed_year(&stack);
    let (empty, _) = year_frame_times(&stack, EMPTY_YEAR_TODAY, "Actions completed: 0");
    let (full, shown) = year_frame_times(&stack, YEAR_TODAY, "Notable People: 2");
    report("empty Year view", &empty);
    report(
        &format!(
            "full year, {} Goals, {} DuoCycles, {} achieved priorities, {} Notable kinds, and {} \
             Trackers' bars shown",
            shown.goals, shown.duo_cycles, shown.achieved, shown.notable_kinds, shown.bar_rows
        ),
        &full,
    );
    assert_eq!(
        shown,
        YearShown {
            goals: GOALS,
            duo_cycles: DUO_STARTS.len(),
            achieved: 2 * DUO_STARTS.len(),
            notable_kinds: NOTABLES.len(),
            bar_rows: TRACKERS.len(),
        },
        "the probe timed the whole roll-up"
    );
    let median = full[FRAMES / 2];
    assert!(
        median <= MEDIAN_BUDGET,
        "median frame {median:?} is over the {MEDIAN_BUDGET:?} budget"
    );
}

/// Fills 2027 as the Year probe's doc comment says.
fn seed_year(stack: &Stack) {
    let mut focus = stack.focus_api();
    let mut alignment = stack.alignment_api();
    let mut cycles = stack.cycle_api();
    let mut knowledge = stack.knowledge_api();
    let on = "2027-06-15";
    let actions: Vec<String> = (0..ACTIONS_COMPLETED)
        .map(|n| {
            let id = focus.create_action(&format!("Finished thing {n}"), on, Priority::P2);
            focus.complete_action(&id, on);
            id
        })
        .collect();
    let health = alignment.create_aspiration("Health that lasts", "");
    let goals: Vec<String> = (0..GOALS)
        .map(|n| {
            let target = format!("2027-{:02}-28", n + 2);
            let title = format!("Year goal number {n} with a title long enough to be cut short");
            let id = alignment.create_goal(&health, &title, &target);
            alignment.set_goal_status(&id, GoalStatus::Active);
            alignment.set_goal_status(&id, GoalStatus::Completed);
            id
        })
        .collect();
    for start in DUO_STARTS {
        cycles.create_duo_cycle_achieved(
            start,
            &[
                (
                    "Run a 10K under 60 minutes, then a little faster",
                    Some(&goals[0]),
                    true,
                ),
                ("Ship the next phase of LifeOS on time", None, true),
                ("Read two books on training", None, false),
            ],
        );
    }
    let first = date("2027-01-04");
    for week in 0..WEEKLY_REVIEWS {
        let monday = first + Days::new(7 * week);
        cycles.complete_weekly_review(&monday.format("%Y-%m-%d").to_string());
    }
    let projects: Vec<String> = (0..2)
        .map(|n| alignment.create_project(&goals[0], &format!("Project {n}"), "2027-05-01"))
        .collect();
    let bits: Vec<String> = (0..3)
        .map(|n| {
            let url = format!("https://example.com/{n}");
            let title = format!("Book {n}");
            knowledge
                .create_neurobit(&title, NeuroBitKind::Media, (&url, ""), &[])
                .id
        })
        .collect();
    let people: Vec<String> = (0..2)
        .map(|n| knowledge.create_person(&format!("Person {n}"), "", &[]).id)
        .collect();
    for (kind, count) in NOTABLES {
        let ids = match kind {
            NotableKind::Action => &actions,
            NotableKind::Goal => &goals,
            NotableKind::Project => &projects,
            NotableKind::NeuroBit => &bits,
            NotableKind::Person | NotableKind::Unspecified => &people,
        };
        for id in &ids[..count] {
            knowledge.mark_notable(kind, id, on, "");
        }
    }
    let first = date("2027-01-01");
    let year = (0..365)
        .map(|n| first + Days::new(n))
        .filter(|d| d.format("%m").to_string() != "03");
    seed_trackers(stack, year);
    let paragraph = "A long year of steady work, with a slow spring, a strong summer of \
                     training, and an autumn spent shipping what mattered most.";
    cycles.write_annual_review(2027, [paragraph, paragraph, paragraph]);
}

/// Eight Trackers, the most that can be active: four Numbers, two Scales,
/// and two Yes/Nos.
const TRACKERS: [&str; 8] = [
    "Sleep",
    "Walked",
    "Weight",
    "Pages",
    "Energy",
    "Mood",
    "Ran",
    "Meditated",
];

/// Defines the eight Trackers and records a value of each on every day of
/// `days`.
fn seed_trackers(stack: &Stack, days: impl Iterator<Item = NaiveDate>) {
    let mut cycles = stack.cycle_api();
    let number = |unit: &str, decimals| {
        Kind::Number(NumberKind {
            unit: unit.to_owned(),
            decimals,
        })
    };
    let kinds = [
        number("h", 1),
        number("km", 2),
        number("kg", 1),
        number("", 0),
        Kind::Scale(ScaleKind {}),
        Kind::Scale(ScaleKind {}),
        Kind::YesNo(YesNoKind {}),
        Kind::YesNo(YesNoKind {}),
    ];
    let ids: Vec<(String, Kind)> = TRACKERS
        .iter()
        .zip(kinds)
        .map(|(name, kind)| (cycles.define_tracker(name, kind.clone()), kind))
        .collect();
    for (n, day) in days.enumerate() {
        let on = day.format("%Y-%m-%d").to_string();
        for (id, kind) in &ids {
            let value = match kind {
                Kind::Number(_) => Value::Number(format!("{}", 5 + n % 7)),
                Kind::Scale(_) => Value::Scale(1 + (n % 5) as u32),
                Kind::YesNo(_) => Value::YesNo(n % 3 != 0),
            };
            cycles.record_value(id, &on, value);
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct YearShown {
    goals: usize,
    duo_cycles: usize,
    achieved: usize,
    notable_kinds: usize,
    bar_rows: usize,
}

/// Sorted step times of the Year view of an App whose clock reads `today`,
/// once `ready` shows, and what the last frame showed of the roll-up.
fn year_frame_times(stack: &Stack, today: &str, ready: &str) -> (Vec<Duration>, YearShown) {
    let server = stack.addr().into();
    let today = date(today);
    let mut harness = Harness::builder()
        .with_size(egui::Vec2::from(WINDOW_SIZE))
        .build_eframe(|cc| App::new(cc, server, Arc::new(FixedClock(today))));
    wait_for_label(&mut harness, "Connected to server v", WAIT);
    harness.get_by_role_and_label(Role::Tab, "Cycles").click();
    wait_for_label(&mut harness, "Week of", WAIT);
    harness.get_by_role_and_label(Role::Tab, "Year").click();
    wait_for_label(&mut harness, ready, WAIT);
    wait_until(&mut harness, "the three fields", WAIT, |h| {
        h.query_all_by_role(Role::MultilineTextInput).count() == 3
    });
    harness.run_steps(WARMUP);
    let mut times: Vec<Duration> = (0..FRAMES)
        .map(|_| {
            let start = Instant::now();
            harness.step();
            start.elapsed()
        })
        .collect();
    times.sort();
    let count = |part: &str| harness.query_all_by_label_contains(part).count();
    let shown = YearShown {
        goals: count(", target "),
        duo_cycles: count("DuoCycle "),
        achieved: count("Achieved: "),
        notable_kinds: count("Notable "),
        bar_rows: count(" by month: "),
    };
    (times, shown)
}

/// Sorted step times of the Cycles tab of an App whose clock reads `today`,
/// once `ready` shows and the week has loaded, and what the last frame
/// showed of it.
#[derive(Debug, PartialEq, Eq)]
struct Shown {
    stars: usize,
    reflections: usize,
    priorities: usize,
    value_days: usize,
    summaries: usize,
}

fn frame_times(stack: &Stack, today: &str, ready: &str) -> (Vec<Duration>, Shown) {
    let server = stack.addr().into();
    let today = date(today);
    let mut harness = Harness::builder()
        .with_size(egui::Vec2::from(WINDOW_SIZE))
        .build_eframe(|cc| App::new(cc, server, Arc::new(FixedClock(today))));
    wait_for_label(&mut harness, "Connected to server v", WAIT);
    harness.get_by_role_and_label(Role::Tab, "Cycles").click();
    wait_for_label(&mut harness, ready, WAIT);
    wait_until(&mut harness, "the review steps", WAIT, |h| {
        h.query_by_role_and_label(Role::Button, "Complete")
            .is_some()
    });
    harness.run_steps(WARMUP);
    let mut times: Vec<Duration> = (0..FRAMES)
        .map(|_| {
            let start = Instant::now();
            harness.step();
            start.elapsed()
        })
        .collect();
    times.sort();
    let stars = harness.query_all_by_role(Role::ListItem).count();
    let reflections = harness.query_all_by_label_contains(" reflection: ").count();
    let priorities = harness
        .query_all_by_role(Role::CheckBox)
        .filter(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.ends_with(" achieved"))
        })
        .count();
    let summaries = TRACKERS
        .iter()
        .filter(|name| {
            harness
                .query_all_by_label_contains(&format!("{name}: average"))
                .chain(harness.query_all_by_label_contains(&format!("{name}: yes on")))
                .next()
                .is_some()
        })
        .count();
    let shown = Shown {
        stars,
        reflections,
        priorities,
        value_days: harness.query_all_by_label_contains(" values: ").count(),
        summaries,
    };
    (times, shown)
}

fn report(what: &str, sorted: &[Duration]) {
    let at = |q: f64| sorted[((sorted.len() - 1) as f64 * q).round() as usize];
    println!(
        "{what}: median {:?}, p95 {:?}, min {:?}, max {:?} over {} frames",
        at(0.5),
        at(0.95),
        sorted[0],
        sorted[sorted.len() - 1],
        sorted.len()
    );
}

fn date(raw: &str) -> NaiveDate {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d").unwrap()
}
