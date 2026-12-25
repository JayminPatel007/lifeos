use std::collections::BTreeSet;

use chrono::NaiveDate;
use domain::{
    Action, ActionDetails, ActionId, ActionLink, ActionState, Goal, GoalId, LifeAspirationId,
    Priority, Title, Topic, TopicId, TopicPage, TopicSet, TopicSetError, TopicTitle,
    TopicTitleError,
};

fn date(m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, m, d).unwrap()
}

fn ids(n: usize) -> Vec<TopicId> {
    (0..n).map(|_| TopicId::new()).collect()
}

fn running() -> Topic {
    Topic::new(TopicId::new(), TopicTitle::parse("Running").unwrap(), "")
}

fn action(title: &str, do_date: NaiveDate, priority: Priority, state: ActionState) -> Action {
    Action::restore(
        ActionId::new(),
        Title::parse(title).unwrap(),
        do_date,
        priority,
        state,
        ActionLink::None,
        None,
        TopicSet::empty(),
        None,
        BTreeSet::new(),
        ActionDetails::default(),
    )
}

fn done_on(day: NaiveDate) -> ActionState {
    ActionState::Done { completed_on: day }
}

fn goal(title: &str, target: NaiveDate) -> Goal {
    Goal::create(
        GoalId::new(),
        LifeAspirationId::new(),
        Title::parse(title).unwrap(),
        target,
        NaiveDate::from_ymd_opt(2027, 1, 4).unwrap(),
    )
}

fn on(topic: &Topic, mut action: Action) -> Action {
    action.set_topics(TopicSet::new([topic.id()]).unwrap());
    action
}

fn titles(actions: &[Action]) -> Vec<&str> {
    actions.iter().map(|a| a.title().as_str()).collect()
}

#[test]
fn a_title_is_trimmed() {
    assert_eq!(
        TopicTitle::parse("  Running \n").unwrap().as_str(),
        "Running"
    );
}

#[test]
fn a_title_of_only_spaces_is_empty() {
    assert_eq!(TopicTitle::parse("   "), Err(TopicTitleError::Empty));
}

#[test]
fn a_61_character_title_fails_and_60_is_accepted() {
    assert_eq!(
        TopicTitle::parse(&"a".repeat(61)),
        Err(TopicTitleError::TooLong)
    );
    let sixty = "é".repeat(60);
    assert_eq!(TopicTitle::parse(&sixty).unwrap().as_str(), sixty);
}

#[test]
fn running_and_spaced_lowercase_running_are_the_same_title() {
    let a = TopicTitle::parse("Running").unwrap();
    let b = TopicTitle::parse(" running ").unwrap();
    assert_eq!(a.key(), b.key());
    assert_ne!(a.key(), TopicTitle::parse("Runner").unwrap().key());
}

#[test]
fn a_description_is_trimmed_and_may_be_empty() {
    let title = TopicTitle::parse("Running").unwrap();
    assert_eq!(
        Topic::new(TopicId::new(), title.clone(), "  Shoes and pace \n").description(),
        "Shoes and pace"
    );
    assert_eq!(Topic::new(TopicId::new(), title, "   ").description(), "");
}

#[test]
fn five_topics_fit_and_a_sixth_fails_with_too_many() {
    let five = ids(5);
    assert_eq!(TopicSet::new(five.clone()).unwrap().iter().len(), 5);
    assert_eq!(TopicSet::new(ids(6)), Err(TopicSetError::TooMany));
}

#[test]
fn a_repeated_topic_counts_once() {
    let five = ids(5);
    let mut repeated = five.clone();
    repeated.push(five[0]);
    let set = TopicSet::new(repeated).unwrap();
    assert_eq!(set, TopicSet::new(five).unwrap());
}

#[test]
fn set_topics_with_the_same_set_changes_nothing() {
    let topics = TopicSet::new(ids(2)).unwrap();
    let mut a = action("Order shoes", date(1, 11), Priority::P2, ActionState::Open);
    a.set_topics(topics.clone());
    let before = a.clone();

    a.set_topics(topics.clone());

    assert_eq!(a.topics(), before.topics());
    assert!(a.matches_creation(&before));
    assert_eq!(a.state(), before.state());

    let mut g = goal("Run a 10K", date(6, 30));
    g.set_topics(topics.clone());
    g.set_topics(topics.clone());
    assert_eq!(g.topics(), &topics);
}

#[test]
fn a_new_action_and_goal_have_no_topics() {
    let a = Action::create(
        ActionId::new(),
        Title::parse("Order shoes").unwrap(),
        date(1, 11),
        Priority::P2,
        ActionLink::None,
    );
    assert!(a.topics().is_empty());
    assert!(goal("Run a 10K", date(6, 30)).topics().is_empty());
}

#[test]
fn the_page_keeps_completions_from_the_30_days_up_to_today() {
    let topic = running();
    let today = date(3, 1);
    let actions = [
        on(&topic, action("Today", today, Priority::P2, done_on(today))),
        on(
            &topic,
            action("29 days ago", today, Priority::P2, done_on(date(1, 31))),
        ),
        on(
            &topic,
            action("30 days ago", today, Priority::P2, done_on(date(1, 30))),
        ),
        on(
            &topic,
            action("Tomorrow", today, Priority::P2, done_on(date(3, 2))),
        ),
    ];

    let page = TopicPage::build(topic, [], actions, today);

    assert_eq!(titles(&page.recent_done), ["Today", "29 days ago"]);
    assert!(page.open_actions.is_empty());
}

#[test]
fn the_page_lists_only_what_links_to_the_topic() {
    let topic = running();
    let today = date(3, 1);
    let mut linked_goal = goal("Run a 10K", date(6, 30));
    linked_goal.set_topics(TopicSet::new([topic.id()]).unwrap());
    let other_goal = goal("Read more", date(6, 30));
    let linked = on(
        &topic,
        action("Order shoes", today, Priority::P2, ActionState::Open),
    );
    let other = action("Call bank", today, Priority::P2, ActionState::Open);
    let let_go = ActionState::Dropped { dropped_on: today };
    let dropped = on(&topic, action("Try spikes", today, Priority::P2, let_go));

    let actions = [linked, other, dropped];
    let page = TopicPage::build(topic, [linked_goal, other_goal], actions, today);

    let goals: Vec<&str> = page.goals.iter().map(|g| g.title().as_str()).collect();
    assert_eq!(goals, ["Run a 10K"]);
    assert_eq!(titles(&page.open_actions), ["Order shoes"]);
    assert!(page.recent_done.is_empty());
}

#[test]
fn the_page_orders_goals_by_target_open_actions_by_do_date_and_done_newest_first() {
    let topic = running();
    let today = date(3, 1);
    let set = TopicSet::new([topic.id()]).unwrap();
    let goals = [
        goal("Marathon", date(12, 1)),
        goal("10K", date(6, 30)),
        goal("Half", date(9, 1)),
    ]
    .map(|mut g| {
        g.set_topics(set.clone());
        g
    });
    let open = [
        action(
            "Later urgent",
            date(3, 5),
            Priority::Urgent,
            ActionState::Open,
        ),
        action("Sooner P4", date(3, 2), Priority::P4, ActionState::Open),
        action("Sooner P1", date(3, 2), Priority::P1, ActionState::Open),
    ];
    let done = [
        action("Older", date(2, 1), Priority::P1, done_on(date(2, 20))),
        action("Newer", date(2, 1), Priority::P1, done_on(date(2, 27))),
    ];
    let actions: Vec<Action> = open
        .into_iter()
        .chain(done)
        .map(|a| on(&topic, a))
        .collect();

    let page = TopicPage::build(topic, goals, actions, today);

    let goals: Vec<&str> = page.goals.iter().map(|g| g.title().as_str()).collect();
    assert_eq!(goals, ["10K", "Half", "Marathon"]);
    assert_eq!(
        titles(&page.open_actions),
        ["Sooner P1", "Sooner P4", "Later urgent"]
    );
    assert_eq!(titles(&page.recent_done), ["Newer", "Older"]);
}
