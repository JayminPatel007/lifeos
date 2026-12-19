use domain::{Title, TitleError};

#[test]
fn a_title_of_only_spaces_is_empty() {
    assert_eq!(Title::parse("   "), Err(TitleError::Empty));
}

#[test]
fn an_empty_string_is_empty() {
    assert_eq!(Title::parse(""), Err(TitleError::Empty));
}

#[test]
fn a_201_character_title_is_too_long() {
    assert_eq!(Title::parse(&"a".repeat(201)), Err(TitleError::TooLong));
}

#[test]
fn a_200_character_title_is_accepted() {
    let raw = "a".repeat(200);
    assert_eq!(Title::parse(&raw).unwrap().as_str(), raw);
}

#[test]
fn length_counts_characters_not_bytes() {
    // "é" is two bytes in UTF-8, so 200 of them is 400 bytes but 200 characters.
    let raw = "é".repeat(200);
    assert_eq!(Title::parse(&raw).unwrap().as_str(), raw);
}

#[test]
fn surrounding_whitespace_is_trimmed() {
    assert_eq!(
        Title::parse("  Call bank \n").unwrap().as_str(),
        "Call bank"
    );
}

#[test]
fn trimming_happens_before_the_length_check() {
    let raw = format!("  {}  ", "a".repeat(200));
    assert_eq!(Title::parse(&raw).unwrap().as_str(), "a".repeat(200));
}
