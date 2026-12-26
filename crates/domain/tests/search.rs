use chrono::NaiveDate;
use domain::{
    ActionId, ActionState, Activity, DuoCycleId, Found, GoalId, GoalStatus, InteractionId,
    LifeAspirationId, NeuroBitId, PersonId, ProjectId, ProjectStatus, RoutineId, SearchEntry,
    SearchItem, SearchKind, SearchQuery, TopicId, WeekStart, Year,
};

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, 1, d).unwrap()
}

fn entry(item: SearchItem, title: &str, texts: &[&str]) -> SearchEntry {
    SearchEntry {
        item,
        title: title.into(),
        texts: texts.iter().map(|text| (*text).to_owned()).collect(),
    }
}

fn topic(title: &str, description: &str) -> SearchEntry {
    entry(SearchItem::Topic(TopicId::new()), title, &[description])
}

fn bit(title: &str, body: &str, url: &str) -> SearchEntry {
    let item = SearchItem::NeuroBit(NeuroBitId::new());
    entry(item, title, &[body, url])
}

fn person(name: &str, note: &str) -> SearchEntry {
    entry(SearchItem::Person(PersonId::new()), name, &[note])
}

fn talk(name: &str, on: NaiveDate, note: &str) -> SearchEntry {
    let item = SearchItem::Interaction {
        id: InteractionId::new(),
        person: PersonId::new(),
        on,
    };
    entry(item, name, &[note])
}

fn aspiration(title: &str, activity: Activity, why: &str) -> SearchEntry {
    let id = LifeAspirationId::new();
    entry(SearchItem::LifeAspiration { id, activity }, title, &[why])
}

fn goal(title: &str, status: GoalStatus) -> SearchEntry {
    let item = SearchItem::Goal {
        id: GoalId::new(),
        aspiration: LifeAspirationId::new(),
        status,
    };
    entry(item, title, &[])
}

fn project(title: &str, status: ProjectStatus) -> SearchEntry {
    let item = SearchItem::Project {
        id: ProjectId::new(),
        goal: GoalId::new(),
        aspiration: LifeAspirationId::new(),
        status,
    };
    entry(item, title, &[])
}

fn action(title: &str, do_date: NaiveDate, state: ActionState, note: &str) -> SearchEntry {
    let item = SearchItem::Action {
        id: ActionId::new(),
        routine: None,
        do_date,
        state,
        waiting_since: None,
    };
    entry(item, title, &[note])
}

fn of_routine(routine: RoutineId, title: &str, do_date: NaiveDate, note: &str) -> SearchEntry {
    let item = SearchItem::Action {
        id: ActionId::new(),
        routine: Some(routine),
        do_date,
        state: ActionState::Done {
            completed_on: do_date,
        },
        waiting_since: None,
    };
    entry(item, title, &[note])
}

/// In no order, as they are stored.
fn life() -> Vec<SearchEntry> {
    let done = |d| ActionState::Done {
        completed_on: day(d),
    };
    let dropped = |d| ActionState::Dropped { dropped_on: day(d) };
    vec![
        talk("Priya Nair", day(19), "Pricing first"),
        talk("Priya Nair", day(28), "Asked about the pricing"),
        talk("René", day(28), ""),
        action("Old pricing draft", day(4), done(20), ""),
        action("Print the pricing", day(5), dropped(22), ""),
        action("Try the new pricing", day(30), ActionState::Open, ""),
        action("Send pricing to Omar", day(12), ActionState::Open, ""),
        action(
            "Call the printer",
            day(12),
            ActionState::Open,
            "Ask about\npricing",
        ),
        person("René", ""),
        person("Priya Nair", "Runs a field team"),
        bit("Race calendar", "", "https://worldathletics.org"),
        bit(
            "What good pricing pages share",
            "One price\nin large type.",
            "",
        ),
        bit(
            "Obviously Awesome",
            "Priya told me about it, for the pricing page.",
            "",
        ),
        topic("Running", ""),
        topic("Pricing", "What it costs"),
    ]
}

fn find(query: &str, entries: Vec<SearchEntry>) -> Found {
    SearchQuery::parse(query).unwrap().find(entries)
}

fn titles(found: &Found) -> Vec<&str> {
    found.hits.iter().map(|hit| hit.title.as_str()).collect()
}

#[test]
fn titles_come_before_texts_and_each_kind_in_its_order() {
    let found = find("pricing", life());

    assert_eq!(
        titles(&found),
        [
            "Pricing",
            "What good pricing pages share",
            // Open ones, the earliest first.
            "Send pricing to Omar",
            "Try the new pricing",
            // Over, the latest first.
            "Print the pricing",
            "Old pricing draft",
            // From here on, only a text has the word.
            "Obviously Awesome",
            "Call the printer",
            "Priya Nair",
            "Priya Nair",
        ]
    );
    let talks: Vec<_> = found.hits[8..].iter().map(|hit| &hit.excerpt).collect();
    assert_eq!(talks, ["Asked about the pricing", "Pricing first"]);
}

#[test]
fn what_is_over_comes_after_the_others_of_its_kind() {
    let found = find(
        "party",
        vec![
            action("Party hats", day(12), ActionState::Open, ""),
            project("A party that was dropped", ProjectStatus::Dropped),
            project("A party that is done", ProjectStatus::Completed),
            project("Plan the party", ProjectStatus::OnHold),
            project("Party music", ProjectStatus::Active),
            project("Party tent", ProjectStatus::Planned),
            goal("A party every week", GoalStatus::Dropped),
            goal("A party last May", GoalStatus::Completed),
            goal("Street party", GoalStatus::Active),
            goal("Party for Ana", GoalStatus::NotStarted),
            aspiration("Life of the party", Activity::Inactive, ""),
            aspiration("Party often", Activity::Active, ""),
            aspiration("A home people visit", Activity::Active, "Room for a party"),
            person("Party planner", ""),
        ],
    );

    assert_eq!(
        titles(&found),
        [
            "Party planner",
            "Party often",
            "Life of the party",
            "Party for Ana",
            "Street party",
            "A party every week",
            "A party last May",
            "Party music",
            "Party tent",
            "Plan the party",
            "A party that is done",
            "A party that was dropped",
            "Party hats",
            // Only why it matters has the word.
            "A home people visit",
        ]
    );
    assert_eq!(found.hits[13].excerpt, "Room for a party");
}

#[test]
fn what_shares_a_place_goes_by_title() {
    let found = find("a", vec![topic("Éa", ""), topic("fa", ""), topic("Da", "")]);

    assert_eq!(titles(&found), ["Da", "Éa", "fa"]);
}

#[test]
fn every_word_has_to_be_there() {
    for (query, expected) in [
        ("page priya", &["Obviously Awesome"] as &[&str]),
        ("PRIYA", &["Priya Nair", "Obviously Awesome"]),
        ("priya asked", &["Priya Nair"]),
        ("printer pricing", &["Call the printer"]),
        ("rene", &["René"]),
        ("RENÉ", &["René"]),
        ("athletics", &["Race calendar"]),
        ("large pricing", &["What good pricing pages share"]),
        ("swimming", &[]),
        ("pricing swimming", &[]),
    ] {
        assert_eq!(titles(&find(query, life())), expected, "{query}");
    }
    for blank in ["", "  ", "\u{301}"] {
        assert!(SearchQuery::parse(blank).is_err(), "{blank:?}");
    }
}

#[test]
fn the_title_of_a_routine_finds_its_latest_action_and_a_note_finds_its_own() {
    let (run, stretch) = (RoutineId::new(), RoutineId::new());
    let entries = vec![
        of_routine(run, "Morning run", day(4), ""),
        of_routine(run, "Morning run", day(6), "Knee hurt after the run"),
        of_routine(run, "Morning run", day(11), ""),
        of_routine(run, "Morning run", day(8), ""),
        of_routine(stretch, "Stretch after the run", day(5), ""),
    ];
    let days = |query| -> Vec<_> {
        (find(query, entries.clone()).hits.iter())
            .map(|hit| match hit.item {
                SearchItem::Action { do_date, .. } => do_date,
                _ => panic!("only Actions are there"),
            })
            .collect()
    };

    assert_eq!(days("run"), [day(11), day(6), day(5)]);
    assert_eq!(days("morning knee"), [day(6)]);
}

#[test]
fn reflections_and_reviews_come_last_the_latest_first() {
    let mut entries = life();
    let texts: [(SearchItem, &[&str]); 7] = [
        (
            SearchItem::AnnualReview(Year::new(2026).unwrap()),
            &["", "Set the pricing sooner"],
        ),
        (
            SearchItem::AnnualReview(Year::new(2025).unwrap()),
            &["No pricing yet"],
        ),
        (
            SearchItem::WeeklyReview(WeekStart::of(day(20))),
            &["Pricing took all week"],
        ),
        (
            SearchItem::Reflection(day(12)),
            &["Slept badly over the pricing"],
        ),
        (SearchItem::Reflection(day(13)), &["Pricing is done"]),
        (SearchItem::Reflection(day(14)), &[""]),
        (
            SearchItem::DuoCycleReview {
                cycle: DuoCycleId::new(),
                start: WeekStart::of(day(4)),
            },
            &["Eight weeks of pricing"],
        ),
    ];
    let of = |at: usize| texts[at].0.clone();
    let expected = [of(4), of(3), of(2), of(6), of(0), of(1)];
    entries.extend((texts.iter()).map(|(item, texts)| entry(item.clone(), "", texts)));

    let found = find("pricing", entries.clone());

    let items: Vec<_> = found.hits.iter().map(|hit| hit.item.clone()).collect();
    assert_eq!((found.total, &items[10..]), (16, &expected[..]));
    assert_eq!(found.hits[14].excerpt, "Set the pricing sooner");

    let kinds = vec![SearchKind::Reflection, SearchKind::Topic];
    let kept = (SearchQuery::parse("pricing").unwrap())
        .only(kinds)
        .find(entries);
    let items: Vec<_> = kept.hits.into_iter().map(|hit| hit.item).collect();
    assert!(matches!(items[0], SearchItem::Topic(_)));
    assert_eq!((kept.total, &items[1..]), (3, &expected[..2]));
}

#[test]
fn it_shows_the_first_ones_and_counts_all() {
    let many = (0..Found::SHOWN + 1).map(|n| topic(&format!("Topic {n:03}"), ""));

    let found = find("topic", many.collect());

    assert_eq!((found.hits.len(), found.total), (200, 201));
    assert_eq!(found.hits[199].title, "Topic 199");
}

#[test]
fn an_excerpt_is_one_line_from_just_before_what_was_found() {
    let excerpt = |body: &str, query| {
        let found = find(query, vec![bit("Knee", body, "")]);
        found.hits[0].excerpt.clone()
    };
    let long = "It starts two days after a hill session, never after a long flat run. \
                Shoes made no difference.";

    assert_eq!(
        excerpt(long, "shoes"),
        "…session, never after a long flat run. Shoes made no difference."
    );
    assert_eq!(excerpt(long, "starts"), long);
    assert_eq!(
        excerpt("First line\nand the second", "knee"),
        "First line and the second"
    );
    assert_eq!(excerpt("", "knee"), "");
    let cut = excerpt(&"é".repeat(200), "e");
    assert_eq!(cut, format!("{}…", "é".repeat(160)));
}
