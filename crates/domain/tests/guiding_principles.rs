use domain::{GuidingPrinciples, GuidingPrinciplesError};

#[test]
fn a_rewrite_keeps_the_paragraphs_and_counts_only_a_change() {
    let mut page = GuidingPrinciples::restore("", 0).unwrap();

    page.rewrite("\n Tell the truth.\n\n- Early\n- Kindly \n")
        .unwrap();
    assert_eq!(page.text(), "Tell the truth.\n\n- Early\n- Kindly");
    assert_eq!(page.version(), 1);

    page.rewrite("Tell the truth.\n\n- Early\n- Kindly\n")
        .unwrap();
    assert_eq!(page.version(), 1);

    page.rewrite("").unwrap();
    assert_eq!((page.text(), page.version()), ("", 2));
}

#[test]
fn a_text_over_the_limit_changes_nothing() {
    let longest = "é".repeat(GuidingPrinciples::MAX_CHARS);
    let mut page = GuidingPrinciples::restore(&longest, 3).unwrap();

    assert_eq!(
        page.rewrite(&format!("{longest}é")),
        Err(GuidingPrinciplesError::TooLong)
    );
    assert_eq!((page.text(), page.version()), (longest.as_str(), 3));
}
