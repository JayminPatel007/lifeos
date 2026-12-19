use domain::{PillarText, PillarTextError, PillarsAndPurpose, PillarsError};

fn pillars(raw: &[&str]) -> Vec<PillarText> {
    raw.iter().map(|p| PillarText::parse(p).unwrap()).collect()
}

fn texts(set: &PillarsAndPurpose) -> Vec<&str> {
    set.pillars().iter().map(PillarText::as_str).collect()
}

#[test]
fn a_new_install_is_empty_at_version_0() {
    let set = PillarsAndPurpose::empty();
    assert_eq!(set.purpose(), "");
    assert!(set.pillars().is_empty());
    assert_eq!(set.version(), 0);
}

#[test]
fn a_pillar_is_trimmed() {
    assert_eq!(PillarText::parse("  Health \n").unwrap().as_str(), "Health");
}

#[test]
fn a_pillar_of_only_spaces_is_empty() {
    assert_eq!(PillarText::parse("   "), Err(PillarTextError::Empty));
}

#[test]
fn a_61_character_pillar_is_too_long() {
    assert_eq!(
        PillarText::parse(&"a".repeat(61)),
        Err(PillarTextError::TooLong)
    );
}

#[test]
fn a_60_character_pillar_is_accepted() {
    let raw = "é".repeat(60);
    assert_eq!(PillarText::parse(&raw).unwrap().as_str(), raw);
}

#[test]
fn seven_pillars_are_too_many() {
    let mut set = PillarsAndPurpose::empty();
    let seven = pillars(&["A", "B", "C", "D", "E", "F", "G"]);
    assert_eq!(set.replace("", seven), Err(PillarsError::TooMany));
    assert_eq!(set, PillarsAndPurpose::empty());
}

#[test]
fn six_pillars_are_accepted() {
    let mut set = PillarsAndPurpose::empty();
    set.replace("", pillars(&["A", "B", "C", "D", "E", "F"]))
        .unwrap();
    assert_eq!(texts(&set), ["A", "B", "C", "D", "E", "F"]);
}

#[test]
fn pillars_that_match_ignoring_case_and_spaces_are_duplicates() {
    let mut set = PillarsAndPurpose::empty();
    let result = set.replace("", pillars(&["Health", "Craft", " health "]));
    assert_eq!(result, Err(PillarsError::Duplicate { index: 2 }));
    assert_eq!(set, PillarsAndPurpose::empty());
}

#[test]
fn restore_refuses_what_replace_refuses() {
    assert_eq!(
        PillarsAndPurpose::restore("", pillars(&["Health", "HEALTH"]), 3),
        Err(PillarsError::Duplicate { index: 1 })
    );
}

#[test]
fn an_empty_purpose_is_allowed() {
    let mut set = PillarsAndPurpose::empty();
    set.replace("   ", pillars(&["Health"])).unwrap();
    assert_eq!(set.purpose(), "");
    assert_eq!(texts(&set), ["Health"]);
}

#[test]
fn replace_keeps_the_order_trims_the_purpose_and_adds_one_to_the_version() {
    let mut set = PillarsAndPurpose::empty();
    set.replace(
        " Live well and help others grow ",
        pillars(&["Health", "Craft", "Family"]),
    )
    .unwrap();
    assert_eq!(set.purpose(), "Live well and help others grow");
    assert_eq!(texts(&set), ["Health", "Craft", "Family"]);
    assert_eq!(set.version(), 1);
}

#[test]
fn replacing_with_the_same_set_keeps_the_version() {
    let mut set = PillarsAndPurpose::empty();
    set.replace("Live well", pillars(&["Health", "Craft"]))
        .unwrap();
    let saved = set.clone();
    set.replace(" Live well ", pillars(&["Health", "Craft"]))
        .unwrap();
    assert_eq!(set, saved);
}

#[test]
fn a_change_in_case_or_order_is_a_change() {
    let mut set = PillarsAndPurpose::empty();
    set.replace("", pillars(&["Health", "Craft"])).unwrap();
    set.replace("", pillars(&["health", "Craft"])).unwrap();
    assert_eq!(set.version(), 2);
    set.replace("", pillars(&["Craft", "health"])).unwrap();
    assert_eq!(set.version(), 3);
    assert_eq!(texts(&set), ["Craft", "health"]);
}

#[test]
fn fewer_than_two_pillars_need_more() {
    let mut set = PillarsAndPurpose::empty();
    assert!(set.needs_more_pillars());
    set.replace("", pillars(&["Health"])).unwrap();
    assert!(set.needs_more_pillars());
    set.replace("", pillars(&["Health", "Craft"])).unwrap();
    assert!(!set.needs_more_pillars());
}
