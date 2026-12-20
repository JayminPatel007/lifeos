use chrono::NaiveDate;
use domain::{
    ActionId, GoalId, NeuroBitId, Notable, NotableId, NotableItem, NotableKind, NotableNote,
    NotableNoteError, PersonId, ProjectId, Year,
};
use uuid::Uuid;

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn note(raw: &str) -> NotableNote {
    NotableNote::parse(raw).unwrap()
}

fn mark(item: NotableItem, on: NaiveDate) -> Notable {
    Notable::new(NotableId::new(), item, on, note("It mattered"))
}

#[test]
fn year_is_the_year_of_the_day_marked() {
    let item = NotableItem::Goal(GoalId::new());

    assert_eq!(
        mark(item, date(2026, 12, 31)).year(),
        Year::new(2026).unwrap()
    );
    assert_eq!(
        mark(item, date(2027, 1, 1)).year(),
        Year::new(2027).unwrap()
    );
}

#[test]
fn a_year_runs_from_1_january_to_31_december() {
    let days = Year::new(2027).unwrap().days();

    assert_eq!(days, date(2027, 1, 1)..=date(2027, 12, 31));
    assert!(!days.contains(&date(2026, 12, 31)));
    assert!(!days.contains(&date(2028, 1, 1)));
}

#[test]
fn a_year_without_whole_dates_fails() {
    assert!(Year::new(i32::MAX).is_err());
    assert!(Year::new(i32::MIN).is_err());
    assert_eq!(Year::new(1).map(Year::get), Ok(1));
}

#[test]
fn a_notable_of_each_kind_builds() {
    let items = [
        NotableItem::Action(ActionId::new()),
        NotableItem::Goal(GoalId::new()),
        NotableItem::Project(ProjectId::new()),
        NotableItem::NeuroBit(NeuroBitId::new()),
        NotableItem::Person(PersonId::new()),
    ];

    for (item, kind) in items.into_iter().zip(NotableKind::ALL) {
        let notable = mark(item, date(2027, 3, 1));
        assert_eq!(notable.item(), item);
        assert_eq!(notable.item().kind(), kind);
        assert_eq!(NotableItem::of(kind, item.id()), item);
    }
}

#[test]
fn the_same_uuid_is_a_different_item_under_another_kind() {
    let id = Uuid::now_v7();

    assert_ne!(
        NotableItem::of(NotableKind::Action, id),
        NotableItem::of(NotableKind::Person, id)
    );
}

#[test]
fn a_note_is_trimmed_and_may_be_empty() {
    assert_eq!(
        note("  First real running shoes \n").as_str(),
        "First real running shoes"
    );
    assert_eq!(note("   ").as_str(), "");
}

#[test]
fn a_note_is_one_line() {
    assert_eq!(
        NotableNote::parse("First line\nsecond line"),
        Err(NotableNoteError::MultiLine)
    );
    assert_eq!(
        NotableNote::parse("First line\r second"),
        Err(NotableNoteError::MultiLine)
    );
}

#[test]
fn a_note_is_at_most_200_characters() {
    assert_eq!(note(&"é".repeat(200)).as_str().chars().count(), 200);
    assert_eq!(
        NotableNote::parse(&"é".repeat(201)),
        Err(NotableNoteError::TooLong)
    );
}

#[test]
fn editing_the_note_keeps_the_item_and_the_day() {
    let item = NotableItem::Person(PersonId::new());
    let mut notable = mark(item, date(2027, 3, 1));

    notable.edit_note(note("Taught me to pace"));

    assert_eq!(notable.note().as_str(), "Taught me to pace");
    assert_eq!(notable.item(), item);
    assert_eq!(notable.marked_on(), date(2027, 3, 1));
}
