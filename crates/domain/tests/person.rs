use chrono::NaiveDate;
use domain::{
    Interaction, InteractionId, Person, PersonId, PersonName, PersonNameError, PersonPage, TopicId,
    TopicSet,
};

fn date(m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, m, d).unwrap()
}

fn sam() -> Person {
    Person::create(
        PersonId::new(),
        PersonName::parse("Sam").unwrap(),
        "Met at the track",
        TopicSet::empty(),
    )
}

fn notes(interactions: &[Interaction]) -> Vec<&str> {
    interactions.iter().map(Interaction::note).collect()
}

#[test]
fn an_empty_name_fails() {
    assert_eq!(PersonName::parse(""), Err(PersonNameError::Empty));
    assert_eq!(PersonName::parse(" \t\n "), Err(PersonNameError::Empty));
}

#[test]
fn an_81_character_name_fails_and_80_fits() {
    assert_eq!(
        PersonName::parse(&"a".repeat(81)),
        Err(PersonNameError::TooLong)
    );
    assert_eq!(
        PersonName::parse(&"é".repeat(80)).unwrap().as_str(),
        "é".repeat(80)
    );
}

#[test]
fn a_name_is_trimmed_before_its_length_counts() {
    let padded = format!("  {}  ", "a".repeat(80));
    assert_eq!(PersonName::parse(&padded).unwrap().as_str(), "a".repeat(80));
}

#[test]
fn a_new_person_is_at_version_1_with_a_trimmed_note() {
    let person = Person::create(
        PersonId::new(),
        PersonName::parse("Coach Maya").unwrap(),
        "  Runs the Tuesday club \n",
        TopicSet::empty(),
    );
    assert_eq!(person.version(), 1);
    assert_eq!(person.note(), "Runs the Tuesday club");
}

#[test]
fn an_edit_that_changes_something_adds_one_to_the_version() {
    let mut person = sam();
    let topics = TopicSet::new([TopicId::new()]).unwrap();

    person.edit(
        PersonName::parse("Sam Lee").unwrap(),
        "Met at the track",
        topics.clone(),
    );

    assert_eq!(person.version(), 2);
    assert_eq!(person.name().as_str(), "Sam Lee");
    assert_eq!(person.topics(), &topics);
}

#[test]
fn an_edit_with_the_same_fields_keeps_the_version() {
    let mut person = sam();
    let before = person.clone();

    person.edit(
        PersonName::parse(" Sam ").unwrap(),
        " Met at the track ",
        TopicSet::empty(),
    );

    assert_eq!(person, before);
}

#[test]
fn a_create_with_the_same_fields_is_a_retry_even_after_a_save() {
    let first = sam();
    let mut saved = first.clone();
    saved.edit(saved.name().clone(), "Moved away", TopicSet::empty());
    saved.edit(saved.name().clone(), "Met at the track", TopicSet::empty());

    assert!(saved.matches_creation(&first));
    let other_note = Person::create(
        first.id(),
        first.name().clone(),
        "Someone else",
        TopicSet::empty(),
    );
    assert!(!first.matches_creation(&other_note));
}

#[test]
fn an_interaction_note_may_be_empty_and_is_trimmed() {
    let person = PersonId::new();
    let empty = Interaction::new(
        InteractionId::new(),
        person,
        date(3, 1),
        "   ",
        TopicSet::empty(),
    );
    let coffee = Interaction::new(
        InteractionId::new(),
        person,
        date(3, 1),
        " Coffee ",
        TopicSet::empty(),
    );

    assert_eq!(empty.note(), "");
    assert_eq!(empty.on(), date(3, 1));
    assert_eq!(coffee.note(), "Coffee");
}

#[test]
fn an_edit_replaces_the_date_note_and_topics_and_keeps_the_person() {
    let person = PersonId::new();
    let topics = |id| TopicSet::new([id]).unwrap();
    let (running, pricing) = (topics(TopicId::new()), topics(TopicId::new()));
    let mut interaction =
        Interaction::new(InteractionId::new(), person, date(3, 1), "Coffee", running);

    interaction.edit(date(3, 2), " Lunch ", pricing.clone());

    assert_eq!(interaction.on(), date(3, 2));
    assert_eq!(interaction.note(), "Lunch");
    assert_eq!(interaction.topics(), &pricing);
    assert_eq!(interaction.person(), person);
}

#[test]
fn the_person_page_lists_interactions_newest_first_then_latest_added_first() {
    let person = sam();
    let at = |on: NaiveDate, note: &str| {
        Interaction::new(
            InteractionId::new(),
            person.id(),
            on,
            note,
            TopicSet::empty(),
        )
    };
    let first_of_two = at(date(3, 5), "Run");
    let older = at(date(1, 9), "Call");
    let second_of_two = at(date(3, 5), "Dinner");
    let newest = at(date(4, 2), "Race");

    let page = PersonPage::build(person, [first_of_two, older, second_of_two, newest]);

    assert_eq!(notes(&page.interactions), ["Race", "Dinner", "Run", "Call"]);
}
