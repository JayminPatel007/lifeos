use chrono::NaiveDate;
use domain::{Action, ActionId, ActionLink, FocusView, Priority, TimeOfDay, Timing, Title, timing};

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn today() -> NaiveDate {
    date(2027, 1, 11)
}

fn yesterday() -> NaiveDate {
    date(2027, 1, 10)
}

fn tomorrow() -> NaiveDate {
    date(2027, 1, 12)
}

fn action(title: &str, do_date: NaiveDate, priority: Priority) -> Action {
    Action::create(
        ActionId::new(),
        Title::parse(title).unwrap(),
        do_date,
        priority,
        ActionLink::None,
    )
}

fn done(title: &str, do_date: NaiveDate, completed_on: NaiveDate) -> Action {
    let mut a = action(title, do_date, Priority::P2);
    a.complete(completed_on);
    a
}

fn open_rows(view: &FocusView) -> Vec<(&str, Timing)> {
    view.open
        .iter()
        .map(|(a, t)| (a.title().as_str(), *t))
        .collect()
}

fn completed_titles(view: &FocusView) -> Vec<&str> {
    view.completed_today
        .iter()
        .map(|a| a.title().as_str())
        .collect()
}

#[test]
fn a_do_date_one_day_before_today_is_backlog() {
    assert_eq!(timing(yesterday(), today()), Timing::Backlog);
}

#[test]
fn a_do_date_long_before_today_is_backlog() {
    assert_eq!(timing(date(2026, 3, 1), today()), Timing::Backlog);
}

#[test]
fn a_do_date_equal_to_today_is_today() {
    assert_eq!(timing(today(), today()), Timing::Today);
}

#[test]
fn a_do_date_after_today_is_future() {
    assert_eq!(timing(tomorrow(), today()), Timing::Future);
}

#[test]
fn open_lists_backlog_and_today_with_their_timing_and_leaves_out_future() {
    let view = FocusView::build(
        [
            action("Tomorrow", tomorrow(), Priority::P2),
            action("Today", today(), Priority::P2),
            action("Yesterday", yesterday(), Priority::P2),
        ],
        today(),
    );
    assert_eq!(
        open_rows(&view),
        [("Yesterday", Timing::Backlog), ("Today", Timing::Today)]
    );
}

#[test]
fn a_dropped_action_is_in_neither_list() {
    let dropped = |do_date| {
        let mut a = action("Dropped", do_date, Priority::P2);
        a.drop_on(today()).unwrap();
        a
    };
    let view = FocusView::build([dropped(yesterday()), dropped(today())], today());
    assert!(view.open.is_empty());
    assert!(view.completed_today.is_empty());
}

#[test]
fn urgent_sorts_before_p1_even_when_p1_is_older() {
    let view = FocusView::build(
        [
            action("P1 backlog", yesterday(), Priority::P1),
            action("Urgent today", today(), Priority::Urgent),
        ],
        today(),
    );
    assert_eq!(
        open_rows(&view),
        [
            ("Urgent today", Timing::Today),
            ("P1 backlog", Timing::Backlog)
        ]
    );
}

#[test]
fn every_priority_sorts_in_focus_zone_order() {
    let view = FocusView::build(
        [
            action("Reminder", today(), Priority::Reminder),
            action("Quick", today(), Priority::Quick),
            action("P4", today(), Priority::P4),
            action("P3", today(), Priority::P3),
            action("P2", today(), Priority::P2),
            action("P1", today(), Priority::P1),
            action("Scheduled", today(), Priority::Scheduled),
            action("Urgent", today(), Priority::Urgent),
        ],
        today(),
    );
    let titles: Vec<&str> = open_rows(&view).into_iter().map(|(t, _)| t).collect();
    assert_eq!(
        titles,
        [
            "Urgent",
            "Scheduled",
            "P1",
            "P2",
            "P3",
            "P4",
            "Quick",
            "Reminder"
        ]
    );
}

#[test]
fn an_older_do_date_sorts_first_within_one_priority() {
    // The newer Action is created first, so creation order alone would put it first.
    let view = FocusView::build(
        [
            action("Today", today(), Priority::P1),
            action("Two days ago", date(2027, 1, 9), Priority::P1),
            action("Yesterday", yesterday(), Priority::P1),
        ],
        today(),
    );
    assert_eq!(
        open_rows(&view),
        [
            ("Two days ago", Timing::Backlog),
            ("Yesterday", Timing::Backlog),
            ("Today", Timing::Today)
        ]
    );
}

#[test]
fn creation_order_breaks_a_tie_on_priority_and_do_date() {
    let first = action("First", today(), Priority::P2);
    let second = action("Second", today(), Priority::P2);
    let third = action("Third", today(), Priority::P2);
    let view = FocusView::build([third, first, second], today());
    assert_eq!(
        open_rows(&view),
        [
            ("First", Timing::Today),
            ("Second", Timing::Today),
            ("Third", Timing::Today)
        ]
    );
}

#[test]
fn done_actions_are_never_in_open() {
    let view = FocusView::build(
        [
            done("Done backlog", yesterday(), today()),
            done("Done today", today(), today()),
            done("Done future", tomorrow(), today()),
        ],
        today(),
    );
    assert_eq!(open_rows(&view), []);
}

#[test]
fn completed_today_holds_only_actions_completed_on_today() {
    let view = FocusView::build(
        [
            done("Completed yesterday", yesterday(), yesterday()),
            done("Completed today", today(), today()),
            action("Still open", today(), Priority::P2),
        ],
        today(),
    );
    assert_eq!(completed_titles(&view), ["Completed today"]);
}

#[test]
fn completed_today_ignores_the_do_date() {
    let view = FocusView::build(
        [
            done("Was backlog", yesterday(), today()),
            done("Done early", tomorrow(), today()),
        ],
        today(),
    );
    assert_eq!(completed_titles(&view), ["Was backlog", "Done early"]);
}

#[test]
fn completed_today_sorts_by_priority() {
    let mut quick = action("Quick", today(), Priority::Quick);
    let mut urgent = action("Urgent", today(), Priority::Urgent);
    quick.complete(today());
    urgent.complete(today());
    let view = FocusView::build([quick, urgent], today());
    assert_eq!(completed_titles(&view), ["Urgent", "Quick"]);
}

#[test]
fn an_empty_list_gives_an_empty_view() {
    let view = FocusView::build([], today());
    assert_eq!(open_rows(&view), []);
    assert_eq!(completed_titles(&view), Vec::<&str>::new());
}

#[test]
fn a_time_orders_actions_of_one_priority_and_day_and_survives_a_move() {
    let at = |title, raw| {
        let mut a = action(title, today(), Priority::P2);
        a.set_time(Some(TimeOfDay::parse(raw).unwrap()));
        a
    };
    let view = FocusView::build(
        [
            action("Any time", today(), Priority::P2),
            at("Dentist", "15:30"),
            at("Standup", "09:30"),
            action("Fire", today(), Priority::Urgent),
        ],
        today(),
    );
    let titles: Vec<_> = open_rows(&view)
        .into_iter()
        .map(|(title, _)| title)
        .collect();
    assert_eq!(titles, ["Fire", "Standup", "Dentist", "Any time"]);

    let mut moved = at("Dentist", "15:30");
    moved.reschedule(tomorrow(), today()).unwrap();
    assert_eq!(moved.time(), Some(TimeOfDay::parse("15:30").unwrap()));
}

#[test]
fn what_waits_is_in_a_list_of_its_own_and_never_in_the_backlog() {
    let waiting = |title, do_date, since| {
        let mut a = action(title, do_date, Priority::P2);
        a.wait(since).unwrap();
        a
    };
    let mut answered = waiting("answered", today(), yesterday());
    answered.complete(today());
    let actions = [
        waiting("later", tomorrow(), today()),
        waiting("overdue", yesterday(), yesterday()),
        waiting("today", today(), today()),
        action("mine", yesterday(), Priority::P2),
        answered,
    ];

    let view = FocusView::build(actions, today());

    assert_eq!(open_rows(&view), [("mine", Timing::Backlog)]);
    let titles: Vec<_> = view.waiting.iter().map(|a| a.title().as_str()).collect();
    assert_eq!(titles, ["overdue", "today", "later"]);
    assert_eq!(completed_titles(&view), ["answered"]);
}
