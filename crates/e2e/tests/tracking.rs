//! The `tracking` scenario: one sequential run through Trackers against the
//! real stack. Part `define` defines three Trackers in the Cycles tab's
//! Trackers view, with a fourth renamed, moved, archived, and restored
//! there, then records today's values in the Focus Zone's End of day
//! section, checks a value with too many decimal places stores nothing,
//! and checks that a rebuilt App shows the same values. Part `rollup`
//! seeds two more days of the week and five earlier days of the year
//! through gRPC, checks each day's values and the week's summaries in the
//! Week view and the year's summaries and monthly bars in the Year view,
//! archives Ran and finds its history still in the Week view, then
//! restarts the server and rebuilds the App.

use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDate;
use client::{App, FixedClock, WINDOW_SIZE};
use e2e::{Stack, shot, wait_for_label, wait_until};
use egui::Key;
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};
use proto::lifeos::v1::tracked_value::Value;

const SCENARIO: &str = "tracking";
/// A Wednesday, so the week holds two days before it.
const TODAY: &str = "2027-06-16";
/// The Monday of TODAY's week.
const WEEK: &str = "2027-06-14";
const WAIT: Duration = Duration::from_secs(10);
const SLEEP: &str = "Sleep";
const ENERGY: &str = "Energy";
const RAN: &str = "Ran";
/// The fourth Tracker, which ends up archived. Defined as "Stretch" and
/// renamed.
const STRETCH: &str = "Stretch";
const STRETCHED: &str = "Stretched";
/// Each row of the Trackers view reads "<name>, <what it records>".
const SLEEP_ROW: &str = "Sleep, h, 1 decimal place";
const ENERGY_ROW: &str = "Energy, 1 to 5";
const RAN_ROW: &str = "Ran, yes or no";
const STRETCHED_ROW: &str = "Stretched, yes or no";
const TOO_PRECISE: &str = "At most 1 decimal place";

/// How a Tracker is defined in the form.
enum Form {
    Number {
        unit: &'static str,
        places: &'static str,
    },
    Scale,
    YesNo,
}

#[test]
fn tracking() {
    let mut stack = Stack::start();
    define(&stack);
    rollup(&mut stack);
}

/// Part `define`.
fn define(stack: &Stack) {
    let mut harness = open_app(stack);
    open_tab(&mut harness, "Cycles");
    select_tab(&mut harness, "Trackers");
    wait_for_label(&mut harness, "No Trackers yet.", WAIT);
    define_tracker(
        &mut harness,
        SLEEP,
        Form::Number {
            unit: "h",
            places: "1 decimal place",
        },
        SLEEP_ROW,
    );
    define_tracker(&mut harness, ENERGY, Form::Scale, ENERGY_ROW);
    define_tracker(&mut harness, RAN, Form::YesNo, RAN_ROW);
    define_tracker(&mut harness, STRETCH, Form::YesNo, "Stretch, yes or no");
    rearrange(&mut harness);
    harness.get_by_label("3 of 8 active");
    // The form ready for a Number, with all its fields.
    choose(&mut harness, "Number");
    shot(&mut harness, SCENARIO, "trackers");

    open_tab(&mut harness, "Focus Zone");
    wait_until(&mut harness, "the Trackers at End of day", WAIT, |h| {
        h.query_by_role_and_label(Role::TextInput, SLEEP).is_some()
    });
    assert_end_of_day(&harness);
    record(&mut harness);
    shot(&mut harness, SCENARIO, "end-of-day-values");
    cross_check(stack);

    too_precise(&mut harness, stack);
    clear_and_record_again(&mut harness, stack);
    drop(harness);

    let mut harness = open_app(stack);
    wait_for_values(&mut harness);
    cross_check(stack);
}

/// Fills the New tracker form and creates the Tracker. Its row shows once
/// the server has it.
fn define_tracker(harness: &mut Harness<'_, App>, name: &str, kind: Form, row: &str) {
    type_into(harness, "New tracker name", name);
    match kind {
        Form::Number { unit, places } => {
            choose(harness, "Number");
            type_into(harness, "Unit", unit);
            choose(harness, places);
        }
        Form::Scale => choose(harness, "Scale"),
        Form::YesNo => choose(harness, "Yes/No"),
    }
    harness
        .get_by_role_and_label(Role::Button, "Create")
        .click();
    wait_until(harness, &format!("the row of {name}"), WAIT, |h| {
        settled(h) && h.query_by_label(row).is_some()
    });
    assert_eq!(
        harness
            .get_by_role_and_label(Role::TextInput, "New tracker name")
            .value()
            .as_deref(),
        Some(""),
        "the form is ready for the next one"
    );
}

/// Renames the fourth Tracker, moves it above Ran, archives it, restores
/// it to the end of the active ones, and archives it again.
fn rearrange(harness: &mut Harness<'_, App>) {
    harness.get_by_label(&format!("Rename {STRETCH}")).click();
    let field = format!("Name of {STRETCH}");
    wait_until(harness, "the name's field, focused", WAIT, |h| {
        h.query_by_role_and_label(Role::TextInput, &field)
            .is_some_and(|n| n.accesskit_node().is_focused())
    });
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    harness
        .get_by_role_and_label(Role::TextInput, &field)
        .type_text(STRETCHED);
    harness.key_press(Key::Enter);
    wait_for_rows(
        harness,
        &[SLEEP_ROW, ENERGY_ROW, RAN_ROW, STRETCHED_ROW],
        false,
    );

    harness
        .get_by_label(&format!("Move {STRETCHED} up"))
        .click();
    wait_for_rows(
        harness,
        &[SLEEP_ROW, ENERGY_ROW, STRETCHED_ROW, RAN_ROW],
        false,
    );
    assert!(
        harness
            .query_by_label(&format!("Move {SLEEP} up"))
            .is_none()
            && harness
                .query_by_label(&format!("Move {RAN} down"))
                .is_none(),
        "the first cannot move up, nor the last down"
    );

    harness
        .get_by_label(&format!("Archive {STRETCHED}"))
        .click();
    wait_for_rows(
        harness,
        &[SLEEP_ROW, ENERGY_ROW, RAN_ROW, STRETCHED_ROW],
        true,
    );
    harness
        .get_by_label(&format!("Restore {STRETCHED}"))
        .click();
    wait_for_rows(
        harness,
        &[SLEEP_ROW, ENERGY_ROW, RAN_ROW, STRETCHED_ROW],
        false,
    );
    harness
        .get_by_label(&format!("Archive {STRETCHED}"))
        .click();
    wait_for_rows(
        harness,
        &[SLEEP_ROW, ENERGY_ROW, RAN_ROW, STRETCHED_ROW],
        true,
    );
}

/// Waits until the Trackers view lists exactly `rows`, top to bottom, with
/// "Archived" over the last of them when `archived`.
fn wait_for_rows(harness: &mut Harness<'_, App>, rows: &[&str], archived: bool) {
    let want: Vec<String> = rows.iter().map(|r| (*r).to_owned()).collect();
    wait_until(harness, &format!("the rows {want:?}"), WAIT, |h| {
        let listed: Vec<String> = h
            .query_all(by().role(Role::Label).label_contains(", "))
            .filter_map(|n| n.value())
            .collect();
        let heading = h.query_by_label("Archived").is_some();
        settled(h) && listed == want && heading == archived
    });
}

/// The End of day section shows the three active Trackers, each with its
/// control: a field for Sleep with its unit, five dots for Energy and no
/// sixth, and yes and no for Ran. The archived Tracker is not there.
fn assert_end_of_day(harness: &Harness<'_, App>) {
    for name in [SLEEP, ENERGY, RAN] {
        harness.get_by_role_and_label(Role::Label, name);
    }
    harness.get_by_label("h");
    let dots = harness
        .query_all(by().role(Role::RadioButton).label_contains(ENERGY))
        .count();
    assert_eq!(dots, 5, "Energy has five dots");
    assert!(
        harness.query_by_label(&format!("{ENERGY} 6")).is_none()
            && harness.query_by_label(&format!("{ENERGY} 0")).is_none(),
        "no Energy beyond 1 to 5"
    );
    harness.get_by_role_and_label(Role::RadioButton, &format!("{RAN} yes"));
    harness.get_by_role_and_label(Role::RadioButton, &format!("{RAN} no"));
    assert!(
        harness
            .query_all_by_label_contains(STRETCHED)
            .next()
            .is_none(),
        "an archived Tracker takes no values"
    );
    assert!(
        harness
            .query_all_by_label_contains("Clear ")
            .next()
            .is_none(),
        "nothing is recorded yet"
    );
}

/// Sleep 7.5, Energy 4, and Ran yes, each saved as it changes.
fn record(harness: &mut Harness<'_, App>) {
    type_number(harness, SLEEP, "7.5");
    harness.key_press(Key::Enter);
    harness
        .get_by_role_and_label(Role::RadioButton, &format!("{ENERGY} 4"))
        .click();
    harness
        .get_by_role_and_label(Role::RadioButton, &format!("{RAN} yes"))
        .click();
    wait_for_values(harness);
}

/// Shows Sleep 7.5, Energy 4, and Ran yes, each with **×**, and nothing
/// saving.
fn wait_for_values(harness: &mut Harness<'_, App>) {
    wait_until(harness, "Sleep 7.5, Energy 4, and Ran yes", WAIT, |h| {
        settled(h)
            && number(h, SLEEP).as_deref() == Some("7.5")
            && chosen(h, &format!("{ENERGY} 4"))
            && !chosen(h, &format!("{ENERGY} 5"))
            && chosen(h, &format!("{RAN} yes"))
            && !chosen(h, &format!("{RAN} no"))
            && [SLEEP, ENERGY, RAN]
                .iter()
                .all(|name| h.query_by_label(&format!("Clear {name}")).is_some())
    });
}

/// "7.55" shows the error beside the field and leaves 7.5 stored. Escape
/// puts 7.5 back.
fn too_precise(harness: &mut Harness<'_, App>, stack: &Stack) {
    type_number(harness, SLEEP, "7.55");
    harness.key_press(Key::Enter);
    wait_for_label(harness, TOO_PRECISE, WAIT);
    shot(harness, SCENARIO, "decimal-error");
    assert!(
        harness.query_by_label("Saving…").is_none(),
        "nothing was sent"
    );
    assert_eq!(sleep_value(stack).as_deref(), Some("7.5"), "7.5 is kept");
    harness
        .get_by_role_and_label(Role::TextInput, SLEEP)
        .focus();
    harness.step();
    harness.key_press(Key::Escape);
    wait_until(harness, "the field closed on 7.5", WAIT, |h| {
        h.query_by_label(TOO_PRECISE).is_none() && number(h, SLEEP).as_deref() == Some("7.5")
    });
}

/// **×** clears Ran on the server, and yes records it again.
fn clear_and_record_again(harness: &mut Harness<'_, App>, stack: &Stack) {
    harness.get_by_label(&format!("Clear {RAN}")).click();
    wait_until(harness, "Ran cleared", WAIT, |h| {
        settled(h) && !chosen(h, &format!("{RAN} yes")) && !chosen(h, &format!("{RAN} no"))
    });
    assert_eq!(
        stack.cycle_api().list_values(TODAY, TODAY).len(),
        2,
        "Ran has no value today"
    );
    harness
        .get_by_role_and_label(Role::RadioButton, &format!("{RAN} yes"))
        .click();
    wait_for_values(harness);
}

/// The server holds the four Trackers in order, the stretch archived, and
/// today's three values.
fn cross_check(stack: &Stack) {
    let mut api = stack.cycle_api();
    let trackers: Vec<(String, bool, u32)> = api
        .list_trackers()
        .into_iter()
        .map(|t| (t.name, t.archived, t.position))
        .collect();
    assert_eq!(
        trackers,
        [
            (SLEEP.to_owned(), false, 0),
            (ENERGY.to_owned(), false, 1),
            (RAN.to_owned(), false, 2),
            (STRETCHED.to_owned(), true, 0),
        ]
    );
    let names: Vec<(String, String)> = api
        .list_trackers()
        .into_iter()
        .map(|t| (t.id, t.name))
        .collect();
    let name = |id: &str| {
        names
            .iter()
            .find(|(i, _)| i == id)
            .map(|(_, n)| n.clone())
            .unwrap_or_default()
    };
    let mut values: Vec<(String, String, Option<Value>)> = api
        .list_values(TODAY, TODAY)
        .into_iter()
        .map(|e| (name(&e.tracker_id), e.on, e.value.and_then(|v| v.value)))
        .collect();
    values.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        values,
        [
            (ENERGY.to_owned(), TODAY.to_owned(), Some(Value::Scale(4))),
            (RAN.to_owned(), TODAY.to_owned(), Some(Value::YesNo(true))),
            (
                SLEEP.to_owned(),
                TODAY.to_owned(),
                Some(Value::Number("7.5".to_owned()))
            ),
        ]
    );
}

/// Sleep's stored value today, as the server writes it.
fn sleep_value(stack: &Stack) -> Option<String> {
    let mut api = stack.cycle_api();
    let sleep = api
        .list_trackers()
        .into_iter()
        .find(|t| t.name == SLEEP)
        .expect("Sleep is defined")
        .id;
    api.list_values(TODAY, TODAY)
        .into_iter()
        .find(|e| e.tracker_id == sleep)
        .and_then(|e| e.value.and_then(|v| v.value))
        .map(|v| match v {
            Value::Number(text) => text,
            other => panic!("Sleep holds {other:?}"),
        })
}

/// Opens the Number Tracker's field with a click on its value, and types
/// `text` over what it holds.
fn type_number(harness: &mut Harness<'_, App>, name: &str, text: &str) {
    harness.get_by_role_and_label(Role::TextInput, name).click();
    wait_until(
        harness,
        &format!("the field of {name}, focused"),
        WAIT,
        |h| {
            h.query_by_role_and_label(Role::TextInput, name)
                .is_some_and(|n| n.accesskit_node().is_focused())
        },
    );
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    harness
        .get_by_role_and_label(Role::TextInput, name)
        .type_text(text);
    harness.step();
}

/// What the Number Tracker `name` shows.
fn number(harness: &Harness<'_, App>, name: &str) -> Option<String> {
    harness
        .query_by_role_and_label(Role::TextInput, name)?
        .value()
}

fn chosen(harness: &Harness<'_, App>, name: &str) -> bool {
    harness
        .query_by_role_and_label(Role::RadioButton, name)
        .is_some_and(|n| n.accesskit_node().toggled() == Some(Toggled::True))
}

/// Clicks the radio button `name`, such as a kind in the form.
fn choose(harness: &mut Harness<'_, App>, name: &str) {
    harness
        .get_by_role_and_label(Role::RadioButton, name)
        .click();
    wait_until(harness, &format!("{name} chosen"), WAIT, |h| {
        chosen(h, name)
    });
}

/// A fresh client `App` against the stack's server, with its clock on TODAY.
fn open_app(stack: &Stack) -> Harness<'static, App> {
    let server = stack.addr().into();
    let today = NaiveDate::parse_from_str(TODAY, "%Y-%m-%d").unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::Vec2::from(WINDOW_SIZE))
        .build_eframe(move |cc| App::new(cc, server, Arc::new(FixedClock(today))));
    wait_for_label(&mut harness, "Connected to server v", WAIT);
    harness
}

/// Clicks the zone tab or view `name` and waits until it shows.
fn select_tab(harness: &mut Harness<'_, App>, name: &str) {
    wait_until(harness, &format!("the {name} tab"), WAIT, |h| {
        h.query_by_role_and_label(Role::Tab, name).is_some()
    });
    harness.get_by_role_and_label(Role::Tab, name).click();
    wait_until(harness, &format!("{name} selected"), WAIT, |h| {
        h.query_by_role_and_label(Role::Tab, name)
            .is_some_and(|n| n.accesskit_node().is_selected() == Some(true))
    });
}

fn open_tab(harness: &mut Harness<'_, App>, zone: &str) {
    select_tab(harness, zone);
}

/// Nothing is saving.
fn settled(harness: &Harness<'_, App>) -> bool {
    harness.query_by_label("Saving…").is_none()
}

fn type_into(harness: &mut Harness<'_, App>, name: &str, text: &str) {
    harness.get_by_role_and_label(Role::TextInput, name).focus();
    harness.step();
    harness
        .get_by_role_and_label(Role::TextInput, name)
        .type_text(text);
    harness.step();
}

/// The values seeded through gRPC: Sleep, Energy, and Ran on each day.
/// The week's Monday and Tuesday, with TODAY's 7.5, 4, and yes, make Sleep
/// average 7.2 and Ran yes on 2 of 3 days. March has no values, and
/// January and May have Ran on no day of theirs.
const SEEDED: [(&str, &str, u32, bool); 7] = [
    ("2027-01-20", "6.5", 2, false),
    ("2027-02-10", "7.0", 3, true),
    ("2027-04-07", "8.0", 5, true),
    ("2027-04-08", "7.0", 4, true),
    ("2027-05-12", "7.5", 4, false),
    ("2027-06-14", "6.0", 3, true),
    ("2027-06-15", "8.0", 4, false),
];

/// What each day's row of the week reads. The days after TODAY have none.
const WEEK_DAYS: [&str; 3] = [
    "Monday values: Sleep 6.0 h, Energy 3 of 5, Ran yes",
    "Tuesday values: Sleep 8.0 h, Energy 4 of 5, Ran no",
    "Wednesday values: Sleep 7.5 h, Energy 4 of 5, Ran yes",
];
const WEEK_SLEEP: &str = "Sleep: average 7.2 h over 3 days";
const WEEK_ENERGY: &str = "Energy: average 3.7 of 5 over 3 days";
const WEEK_RAN: &str = "Ran: yes on 2 of 3 days";
const WEEK_RAN_ARCHIVED: &str = "Ran, archived: yes on 2 of 3 days";
const YEAR_SLEEP: &str = "Sleep: average 7.2 h over 8 days";
const YEAR_ENERGY: &str = "Energy: average 3.6 of 5 over 8 days";
const YEAR_RAN: &str = "Ran: yes on 5 of 8 days";
const YEAR_RAN_ARCHIVED: &str = "Ran, archived: yes on 5 of 8 days";
/// The year's months as the bars read them. March and July to December
/// have no values, so no bar, and January's Ran is a bar of none.
const YEAR_BARS: [&str; 3] = [
    "Sleep by month: Jan 6.5 h, Feb 7.0 h, Mar no values, Apr 7.5 h, May 7.5 h, Jun 7.2 h, \
     Jul no values, Aug no values, Sep no values, Oct no values, Nov no values, Dec no values",
    "Energy by month: Jan 2.0 of 5, Feb 3.0 of 5, Mar no values, Apr 4.5 of 5, May 4.0 of 5, \
     Jun 3.7 of 5, Jul no values, Aug no values, Sep no values, Oct no values, Nov no values, \
     Dec no values",
    "Ran by month: Jan 0% yes, Feb 100% yes, Mar no values, Apr 100% yes, May 0% yes, \
     Jun 67% yes, Jul no values, Aug no values, Sep no values, Oct no values, Nov no values, \
     Dec no values",
];

/// Part `rollup`.
fn rollup(stack: &mut Stack) {
    seed(stack);
    let mut harness = open_app(stack);
    open_tab(&mut harness, "Cycles");
    wait_for_week(&mut harness, WEEK_RAN);
    shot(&mut harness, SCENARIO, "week-trackers");

    select_tab(&mut harness, "Year");
    wait_for_year(&mut harness, YEAR_RAN);
    shot(&mut harness, SCENARIO, "year-trackers");

    archive_ran(&mut harness);
    select_tab(&mut harness, "Week");
    wait_for_week(&mut harness, WEEK_RAN_ARCHIVED);
    cross_check_rollups(stack);
    drop(harness);

    stack.restart_server();
    let mut harness = open_app(stack);
    open_tab(&mut harness, "Cycles");
    wait_for_week(&mut harness, WEEK_RAN_ARCHIVED);
    shot(&mut harness, SCENARIO, "after-restart");
    select_tab(&mut harness, "Year");
    wait_for_year(&mut harness, YEAR_RAN_ARCHIVED);
}

fn seed(stack: &Stack) {
    let mut api = stack.cycle_api();
    let id = |api: &mut e2e::CycleApi, name: &str| {
        api.list_trackers()
            .into_iter()
            .find(|t| t.name == name)
            .unwrap_or_else(|| panic!("{name} is defined"))
            .id
    };
    let (sleep, energy, ran) = (id(&mut api, SLEEP), id(&mut api, ENERGY), id(&mut api, RAN));
    for (on, hours, energy_point, ran_yes) in SEEDED {
        api.record_value(&sleep, on, Value::Number(hours.to_owned()));
        api.record_value(&energy, on, Value::Scale(energy_point));
        api.record_value(&ran, on, Value::YesNo(ran_yes));
    }
}

/// Waits until the Week view shows each recorded day's values, no values
/// on the days after TODAY, and the Trackers card with Ran's summary read
/// as `ran`.
fn wait_for_week(harness: &mut Harness<'_, App>, ran: &str) {
    wait_until(harness, "the week's values and summaries", WAIT, |h| {
        WEEK_DAYS
            .iter()
            .chain(&[WEEK_SLEEP, WEEK_ENERGY, ran])
            .all(|label| h.query_by_label(label).is_some())
    });
    for day in ["Thursday", "Friday", "Saturday", "Sunday"] {
        assert!(
            harness
                .query_all_by_label_contains(&format!("{day} values"))
                .next()
                .is_none(),
            "{day} has no values"
        );
    }
}

/// Waits until the Year view shows each Tracker's summary, Ran's read as
/// `ran`, and its bars.
fn wait_for_year(harness: &mut Harness<'_, App>, ran: &str) {
    wait_until(harness, "the year's summaries and bars", WAIT, |h| {
        [YEAR_SLEEP, YEAR_ENERGY, ran]
            .iter()
            .chain(&YEAR_BARS)
            .all(|label| h.query_by_label(label).is_some())
    });
}

/// Archives Ran in the Trackers view. It leaves the End of day section,
/// where Sleep and Energy stay.
fn archive_ran(harness: &mut Harness<'_, App>) {
    select_tab(harness, "Trackers");
    wait_for_rows(
        harness,
        &[SLEEP_ROW, ENERGY_ROW, RAN_ROW, STRETCHED_ROW],
        true,
    );
    harness.get_by_label(&format!("Archive {RAN}")).click();
    wait_until(harness, "Ran archived", WAIT, |h| {
        settled(h) && h.query_by_label(&format!("Restore {RAN}")).is_some()
    });
    open_tab(harness, "Focus Zone");
    wait_until(harness, "End of day without Ran", WAIT, |h| {
        h.query_by_role_and_label(Role::TextInput, SLEEP).is_some()
            && h.query_by_role_and_label(Role::RadioButton, &format!("{ENERGY} 4"))
                .is_some()
            && h.query_by_label(RAN).is_none()
            && h.query_by_label(&format!("{RAN} yes")).is_none()
    });
    open_tab(harness, "Cycles");
}

/// The server's week and year roll-ups hold what the views show.
fn cross_check_rollups(stack: &Stack) {
    let mut api = stack.cycle_api();
    let names: Vec<(String, String)> = api
        .list_trackers()
        .into_iter()
        .map(|t| (t.id, t.name))
        .collect();
    let name = |id: &str| {
        names
            .iter()
            .find(|(i, _)| i == id)
            .map(|(_, n)| n.clone())
            .unwrap_or_default()
    };
    let week = api.weekly_review(WEEK).rollup.expect("a week roll-up");
    let summaries: Vec<(String, u32, Option<String>, Option<u32>)> = week
        .trackers
        .iter()
        .map(|t| {
            (
                name(&t.tracker_id),
                t.days_recorded,
                t.average.clone(),
                t.yes_days,
            )
        })
        .collect();
    assert_eq!(
        summaries,
        [
            (SLEEP.to_owned(), 3, Some("7.2".to_owned()), None),
            (ENERGY.to_owned(), 3, Some("3.7".to_owned()), None),
            (RAN.to_owned(), 3, None, Some(2)),
        ],
        "Ran, archived, still sums up its week"
    );
    let year = api.annual_review(2027).rollup.expect("a year roll-up");
    let sleep = year
        .trackers
        .iter()
        .find(|t| {
            t.summary
                .as_ref()
                .is_some_and(|s| name(&s.tracker_id) == SLEEP)
        })
        .expect("Sleep's year");
    let months: Vec<Option<&str>> = sleep.months.iter().map(|m| m.average.as_deref()).collect();
    assert_eq!(
        months,
        [
            Some("6.5"),
            Some("7"),
            None,
            Some("7.5"),
            Some("7.5"),
            Some("7.2"),
            None,
            None,
            None,
            None,
            None,
            None
        ]
    );
}
